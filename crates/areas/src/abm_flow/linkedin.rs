//! ABM flow campaigns on the customer's own LinkedIn ad account (Node `abm-flow/linkedin.ts`).
//! "Create on LinkedIn" makes the group, campaign and ad as DRAFT; "Start campaign" (approvers) sets them ACTIVE.
//! Companies are matched on LinkedIn by exact name and remembered on the document.

use super::store::{load, mutate};
use crate::abm_linkedin::campaigns::{
    MAX_COMPANIES, MIN_AUDIENCE, SENIORITIES, decode_uri_component, post_urn_from, too_many,
};
use crate::abm_linkedin::connection::LiRow;
use crate::abm_linkedin::util::{
    DAY, Fail, R, cut, encode_uri_component, id_of, js_num, js_str, now_iso, now_ms, parse_ms, rli,
    sha_hex, truthy, urn_list,
};
use crate::abm_linkedin::{Li, campaigns::urn_or};
use gtm_db::effects::Key;
use serde_json::{Map, Value, json};

pub const LI_FUNCTIONS: &[&str] = &[
    "Accounting",
    "Administrative",
    "Arts and Design",
    "Business Development",
    "Community and Social Services",
    "Consulting",
    "Customer Success and Support",
    "Education",
    "Engineering",
    "Entrepreneurship",
    "Finance",
    "Healthcare Services",
    "Human Resources",
    "Information Technology",
    "Legal",
    "Marketing",
    "Media and Communication",
    "Military and Protective Services",
    "Operations",
    "Product Management",
    "Program and Project Management",
    "Purchasing",
    "Quality Assurance",
    "Real Estate",
    "Research",
    "Sales",
];
const OBJECTIVES: &[(&str, &str)] = &[
    ("awareness", "Brand awareness"),
    ("visits", "Website visits"),
    ("engagement", "Engagement"),
    ("video", "Video views"),
    ("leads", "Lead generation"),
    ("conversions", "Website conversions"),
];
const FORMATS: &[(&str, &str)] = &[
    ("image", "Single image"),
    ("carousel", "Carousel"),
    ("video", "Video"),
    ("document", "Document"),
    ("thought", "Thought leader"),
    ("event", "Event"),
    ("text", "Text ad"),
    ("spotlight", "Spotlight"),
    ("follower", "Follower ad"),
    ("conversation", "Conversation ad"),
    ("message", "Message ad"),
];
const CTA: &[(&str, &str)] = &[
    ("Learn more", "LEARN_MORE"),
    ("Download", "DOWNLOAD"),
    ("Request demo", "REQUEST_DEMO"),
    ("Register", "REGISTER"),
    ("Sign up", "SIGN_UP"),
    ("Subscribe", "SUBSCRIBE"),
    ("Join", "JOIN"),
    ("Attend", "ATTEND"),
    ("View quote", "VIEW_QUOTE"),
    ("Apply", "APPLY"),
    ("See more", "SEE_MORE"),
];
const LOCALE: &[(&str, &str)] = &[
    ("English", "en_US"),
    ("French", "fr_FR"),
    ("German", "de_DE"),
    ("Spanish", "es_ES"),
    ("Portuguese", "pt_BR"),
    ("Italian", "it_IT"),
    ("Dutch", "nl_NL"),
    ("Japanese", "ja_JP"),
    ("Swedish", "sv_SE"),
    ("Danish", "da_DK"),
    ("Norwegian", "no_NO"),
    ("Polish", "pl_PL"),
    ("Turkish", "tr_TR"),
    ("Russian", "ru_RU"),
    ("Korean", "ko_KR"),
    ("Indonesian", "in_ID"),
    ("Malay", "ms_MY"),
    ("Czech", "cs_CZ"),
    ("Romanian", "ro_RO"),
    ("Arabic", "ar_AE"),
    ("Thai", "th_TH"),
    ("Tagalog", "tl_PH"),
    ("Chinese (Simplified)", "zh_CN"),
    ("Chinese (Traditional)", "zh_TW"),
];

/// JS `Number(v ?? 0)`.
fn num0(v: &Value) -> f64 {
    if v.is_null() { 0.0 } else { js_num(v) }
}
fn look<'a>(t: &'a [(&str, &'a str)], k: &str) -> Option<&'a str> {
    t.iter().find(|x| x.0 == k).map(|x| x.1)
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn is_running(c: &Value) -> bool {
    matches!(c["linkedin"]["state"].as_str(), Some("active" | "paused"))
}

/// What LinkedIn needs that can't be sent from here yet (Node `li-spec.ts` notYet).
pub fn not_yet(li: &Value) -> Vec<String> {
    let mut out = vec![];
    let obj = js_str(&li["objective"]);
    if !["awareness", "visits", "engagement"].contains(&obj.as_str()) {
        out.push(format!(
            "{} · set it up in Campaign Manager for now, or pick Brand awareness, Website visits or Engagement",
            look(OBJECTIVES, &obj).unwrap_or("This objective")
        ));
    }
    let fmt = js_str(&li["format"]);
    if !["image", "thought"].contains(&fmt.as_str()) {
        out.push(format!(
            "{} · Single image or Thought leader go from here; set others up in Campaign Manager",
            look(FORMATS, &fmt).unwrap_or("This format")
        ));
    }
    if fmt == "thought" {
        let post = if li["ad"]["post"].is_null() {
            String::new()
        } else {
            js_str(&li["ad"]["post"])
        };
        let ok = decode_uri_component(&post).is_some_and(|t| {
            regex::Regex::new(r"urn:li:(share|ugcPost):\d{6,}")
                .expect("re")
                .is_match(&t)
        });
        if !ok {
            out.push("Thought leader post: on LinkedIn use the post's … › Embed this post, and paste the code".into());
        }
    }
    out
}

fn campaign_ix(doc: &Value, id: &str) -> R<usize> {
    doc["campaigns"]
        .as_array()
        .and_then(|a| a.iter().position(|c| c["id"] == id))
        .ok_or_else(|| Fail::abm(404, "Not found"))
}

/// Where an org was found (or not): the account, a lookalike, or a stage/industry account.
enum Slot {
    Account(String),
    Lookalike(String, String),
}
struct Target {
    name: String,
    known: Option<Value>,
    slot: Slot,
}
fn targets_of(doc: &Value, c: &Value) -> Vec<Target> {
    let accounts = doc["accounts"].as_array().cloned().unwrap_or_default();
    let known = |v: &Value| v.get("liOrg").cloned();
    if truthy(&c["accountId"]) {
        let mut out = vec![];
        if let Some(a) = accounts.iter().find(|x| x["id"] == c["accountId"]) {
            out.push(Target {
                name: js_str(&a["name"]),
                known: known(a),
                slot: Slot::Account(js_str(&a["id"])),
            });
        }
        for l in c["lookalikes"].as_array().cloned().unwrap_or_default() {
            out.push(Target {
                name: js_str(&l["name"]),
                known: known(&l),
                slot: Slot::Lookalike(js_str(&c["id"]), js_str(&l["name"])),
            });
        }
        return out;
    }
    accounts
        .iter()
        .filter(|a| {
            a["stage"] == c["stage"] && (!truthy(&c["industry"]) || a["industry"] == c["industry"])
        })
        .map(|a| Target {
            name: js_str(&a["name"]),
            known: known(a),
            slot: Slot::Account(js_str(&a["id"])),
        })
        .collect()
}

pub struct Flow<'a> {
    pub li: &'a Li,
    pub store: &'a gtm_files::Store,
}

impl Flow<'_> {
    fn db(&self) -> &sqlx::PgPool {
        &self.li.db
    }
    async fn save_campaign(&self, company: &str, id: &str, f: impl Fn(&mut Value)) -> R<()> {
        mutate(self.db(), company, |doc| {
            if let Some(c) = doc["campaigns"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|x| x["id"] == id))
            {
                f(c);
            }
        })
        .await?;
        Ok(())
    }
    async fn fail(&self, company: &str, id: &str, msg: &str) -> R<()> {
        self.save_campaign(company, id, |c| {
            if c["linkedin"].is_object() {
                c["linkedin"]["error"] = json!(msg);
            }
        })
        .await
    }
    async fn account(&self, company: &str) -> R<(LiRow, String)> {
        let li = self.li.row(company).await?;
        let Some(li) = li.filter(|l| l.status == "active" && l.ad_account_id.is_some()) else {
            return Err(Fail::code(
                409,
                "Connect LinkedIn Ads first · Setup",
                "not_connected",
            ));
        };
        let a = li.ad_account_id.clone().unwrap_or_default();
        if self.li.read_only(&a) {
            return Err(Fail::abm(403, "That ad account is read-only for ABM"));
        }
        Ok((li, a))
    }
    async fn pushed(&self, company: &str, id: &str) -> R<Value> {
        let (doc, _) = load(self.db(), company).await?;
        let i = campaign_ix(&doc, id)?;
        Ok(doc["campaigns"][i]["linkedin"].clone())
    }

    async fn orgs_for(
        &self,
        company: &str,
        doc: &Value,
        c: &Value,
    ) -> R<(Vec<String>, Vec<String>)> {
        let mut found: Vec<String> = vec![];
        let mut not_found: Vec<String> = vec![];
        let mut writes: Vec<(Slot, Value)> = vec![];
        for t in targets_of(doc, c) {
            let o = match t.known {
                Some(o) => o,
                None => {
                    let hits = self
                        .li
                        .typeahead(company, "employers", &t.name)
                        .await
                        .unwrap_or_default();
                    let exact: Vec<_> = hits
                        .into_iter()
                        .filter(|h| {
                            crate::abm_linkedin::connection::is_org_urn(&h.0)
                                && norm(&h.1) == norm(&t.name)
                        })
                        .collect();
                    let o = if exact.len() == 1 {
                        json!({ "urn": exact[0].0, "name": exact[0].1 })
                    } else {
                        Value::Null
                    };
                    writes.push((t.slot, o.clone()));
                    o
                }
            };
            if o.is_object() && truthy(&o) {
                let u = js_str(&o["urn"]);
                if !found.contains(&u) {
                    found.push(u);
                }
            } else {
                not_found.push(t.name);
            }
        }
        if !writes.is_empty() {
            mutate(self.db(), company, |d| {
                for (slot, o) in &writes {
                    match slot {
                        Slot::Account(id) => {
                            if let Some(x) = d["accounts"]
                                .as_array_mut()
                                .and_then(|a| a.iter_mut().find(|y| y["id"] == id.as_str()))
                            {
                                x["liOrg"] = o.clone();
                            }
                        }
                        Slot::Lookalike(cid, name) => {
                            if let Some(x) = d["campaigns"]
                                .as_array_mut()
                                .and_then(|a| a.iter_mut().find(|y| y["id"] == cid.as_str()))
                                .and_then(|c| c["lookalikes"].as_array_mut())
                                .and_then(|a| a.iter_mut().find(|y| y["name"] == name.as_str()))
                            {
                                x["liOrg"] = o.clone();
                            }
                        }
                    }
                }
            })
            .await?;
        }
        Ok((found, not_found))
    }

    /// One company under 300: companies like it join the company list, a few at a time, until LinkedIn counts 300+
    ///, from the countries of the campaign's ICPs. The screen keeps showing only the account.
    #[allow(clippy::too_many_arguments)]
    async fn pad(
        &self,
        company: &str,
        id: &str,
        doc: &Value,
        c: &Value,
        li: &Value,
        mut urns: Vec<String>,
        mut not_found: Vec<String>,
        mut t: Value,
        mut audience: f64,
    ) -> R<(Vec<String>, Vec<String>, Value, f64)> {
        if !(truthy(&c["accountId"]) && audience < MIN_AUDIENCE as f64) {
            return Ok((urns, not_found, t, audience));
        }
        let icp =
            super::icps::merged(&super::icps::campaign_icps(self.db(), company, doc, c).await);
        let countries: Vec<String> = icp["countries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect();
        let skip = crate::outbound::settings::excluded_domains(self.db(), company)
            .await
            .unwrap_or_default();
        let data = crate::outbound::providers_from_env();
        let pool: Vec<Value> = super::lookalikes::find_lookalikes(
            self.db(),
            data.as_ref(),
            company,
            doc,
            c,
            &countries,
            25,
        )
        .await
        .into_iter()
        .filter(|l| !skip.contains(l["domain"].as_str().unwrap_or("")))
        .collect();
        let mut i = 0;
        while i < pool.len() && audience < MIN_AUDIENCE as f64 && urns.len() < MAX_COMPANIES {
            let add: Vec<Value> = pool[i..(i + 3).min(pool.len())].to_vec();
            self.save_campaign(company, id, |x| {
                let mut have = x["lookalikes"].as_array().cloned().unwrap_or_default();
                for l in &add {
                    if !have.iter().any(|y| y["domain"] == l["domain"]) {
                        have.push(l.clone());
                    }
                }
                x["lookalikes"] = Value::Array(have);
            })
            .await?;
            let (doc2, _) = load(self.db(), company).await?;
            let c2 = doc2["campaigns"][campaign_ix(&doc2, id)?].clone();
            (urns, not_found) = self.orgs_for(company, &doc2, &c2).await?;
            t = self.targeting(company, li, &urns).await?;
            audience = self.audience_of(company, &t).await?;
            i += 3;
        }
        Ok((urns, not_found, t, audience))
    }

    async fn pick(&self, company: &str, facet: &str, names: &Value, max: usize) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for n in names
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .take(max)
        {
            let n = js_str(n);
            let hits = self
                .li
                .typeahead(company, facet, &n)
                .await
                .unwrap_or_default();
            let hit = hits
                .iter()
                .find(|h| norm(&h.1) == norm(&n))
                .or(hits.first());
            if let Some(h) = hit
                && !out.contains(&h.0)
            {
                out.push(h.0.clone());
            }
        }
        out
    }

    async fn targeting(&self, company: &str, li: &Value, orgs: &[String]) -> R<Value> {
        let aud = &li["audience"];
        let mut and: Vec<Value> = vec![json!({ "urn:li:adTargetingFacet:employers": orgs })];
        let titles = self.pick(company, "titles", &aud["titles"], 50).await;
        let fns: Vec<String> = aud["functions"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|n| {
                LI_FUNCTIONS
                    .iter()
                    .position(|x| *x == js_str(n))
                    .map(|i| format!("urn:li:function:{}", i + 1))
            })
            .collect();
        let sen: Vec<String> = aud["seniority"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|n| {
                let n = js_str(n).to_lowercase();
                SENIORITIES
                    .iter()
                    .find(|s| s.1.to_lowercase() == n)
                    .map(|s| s.0.to_owned())
            })
            .collect();
        let locs = self.pick(company, "locations", &aud["locations"], 25).await;
        if !titles.is_empty() {
            and.push(json!({ "urn:li:adTargetingFacet:titles": titles }));
        }
        if !fns.is_empty() {
            and.push(json!({ "urn:li:adTargetingFacet:jobFunctions": fns }));
        }
        if !sen.is_empty() {
            and.push(json!({ "urn:li:adTargetingFacet:seniorities": sen }));
        }
        if locs.is_empty() {
            return Err(Fail::abm(
                422,
                "LinkedIn didn't recognize the locations · pick them again",
            ));
        }
        and.push(json!({ "urn:li:adTargetingFacet:locations": locs }));
        let lang = if truthy(&aud["language"]) {
            js_str(&aud["language"])
        } else {
            "English".into()
        };
        if let Some(l) = look(LOCALE, &lang) {
            and.push(json!({ "urn:li:adTargetingFacet:interfaceLocales": [format!("urn:li:locale:{l}")] }));
        }
        Ok(
            json!({ "include": { "and": and.into_iter().map(|or| json!({ "or": or })).collect::<Vec<_>>() } }),
        )
    }

    async fn audience_of(&self, company: &str, t: &Value) -> R<f64> {
        let r = self
            .li
            .get(
                company,
                "/audienceCounts",
                &format!("q=targetingCriteriaV2&targetingCriteria={}", rli(t)),
            )
            .await?;
        let n = num0(&r.body["elements"][0]["total"]);
        Ok(n)
    }

    async fn picture_bytes(&self, company: &str, src: &str) -> Option<Vec<u8>> {
        use base64::Engine;
        if src.starts_with("data:image/") {
            let b = src.split(',').nth(1).unwrap_or("");
            return base64::engine::general_purpose::STANDARD.decode(b).ok();
        }
        let k = if let Some(q) = src.strip_prefix("/api/ads/file?") {
            url::form_urlencoded::parse(q.as_bytes())
                .find(|(k, _)| k == "k")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default()
        } else {
            String::new()
        };
        if k.is_empty() || !k.starts_with(&crate::ads::make::ad_prefix(company)) {
            return None;
        }
        self.store.read(&k).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn make_creative(
        &self,
        company: &str,
        doc: &Value,
        c: &Value,
        li: &Value,
        acct: &LiRow,
        a: &str,
        campaign_urn: &str,
        (base, ad_hash): (&Value, &str),
    ) -> R<Map<String, Value>> {
        let mut out = Map::new();
        let target = format!("{a}:{}", js_str(&c["id"]));
        let what = format!("LinkedIn ad for “{}”", js_str(&c["name"]));
        // A new ad after an old one was taken off is a new one, even with the same words.
        let rev = Key::content_revision(&json!([ad_hash, base["creativeUrn"]]));
        if li["format"] == "thought" {
            let reference = post_urn_from(&js_str(&li["ad"]["post"]))?.unwrap_or_default();
            let r = self
                .li
                .make_once(
                    company,
                    "liads.creative",
                    &target,
                    &rev,
                    &what,
                    &format!("/adAccounts/{a}/creatives"),
                    &json!({ "campaign": campaign_urn, "content": { "reference": reference }, "intendedStatus": "DRAFT", "name": cut(&js_str(&c["name"]), 100) }),
                )
                .await;
            match r {
                Ok(r) => {
                    out.insert(
                        "creativeUrn".into(),
                        json!(urn_or(r.id.as_deref(), "urn:li:sponsoredCreative:")),
                    );
                    out.insert("postUrn".into(), json!(reference));
                    out.insert("tla".into(), json!("ok"));
                }
                Err(Fail::LinkedIn { status, .. }) if [400, 403, 422].contains(&status) => {
                    out.insert("postUrn".into(), json!(reference));
                    out.insert("tla".into(), json!("needs_approval"));
                }
                Err(e) => return Err(e),
            }
            return Ok(out);
        }
        let Some(org) = acct.org_urn.clone() else {
            return Err(Fail::abm(
                409,
                "Your ad account isn't linked to a Company Page on LinkedIn",
            ));
        };
        let preview = &li["ad"]["image"]["preview"];
        let src = if !preview.is_null() {
            js_str(preview)
        } else {
            doc["campaigns"]
                .as_array()
                .and_then(|_| doc["creatives"].as_array())
                .and_then(|cr| cr.iter().find(|x| x["id"] == c["creativeId"]))
                .map(|x| js_str(&x["img"]))
                .filter(|s| s != "undefined" && s != "null")
                .unwrap_or_default()
        };
        let bytes = if src.is_empty() {
            None
        } else {
            self.picture_bytes(company, &src).await
        };
        let kind = bytes.as_deref().and_then(gtm_files::sniff_image);
        let (Some(bytes), Some(kind)) = (bytes.clone(), kind) else {
            return Err(Fail::abm(422, "Upload the ad picture again (PNG or JPG)"));
        };
        if bytes.len() > 5 * 1024 * 1024 {
            return Err(Fail::abm(422, "Keep the picture under 5 MB"));
        }
        let init = self
            .li
            .call(
                company,
                "POST",
                "/images",
                Some("action=initializeUpload"),
                Some(&json!({ "initializeUploadRequest": { "owner": org } })),
                None,
            )
            .await?;
        let (up, image) = (
            init.body["value"]["uploadUrl"].clone(),
            init.body["value"]["image"].clone(),
        );
        if !truthy(&up) || !truthy(&image) {
            return Err(Fail::li(502, "LinkedIn didn't take the picture"));
        }
        let token = self.li.access_token(company).await?;
        let put = self
            .li
            .http
            .put(js_str(&up))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", kind.1)
            .body(bytes)
            .send()
            .await
            .map_err(|e| Fail::Other(format!("picture upload: {}", e.without_url())))?;
        if !put.status().is_success() {
            return Err(Fail::li(
                put.status().as_u16(),
                "LinkedIn didn't take the picture",
            ));
        }
        let ad = &li["ad"];
        let title = if ad["headline"].is_null() {
            js_str(&c["name"])
        } else {
            js_str(&ad["headline"])
        };
        let post = self
            .li
            .make_once(
                company,
                "liads.post",
                &target,
                ad_hash,
                &what,
                "/posts",
                &json!({
                    "author": org, "commentary": if ad["intro"].is_null() { String::new() } else { js_str(&ad["intro"]) }, "visibility": "PUBLIC",
                    "distribution": { "feedDistribution": "NONE", "targetEntities": [], "thirdPartyDistributionChannels": [] },
                    "content": { "media": { "title": cut(&title, 200), "id": image } },
                    "contentLandingPage": with_utm(&if ad["url"].is_null() { String::new() } else { js_str(&ad["url"]) }, c),
                    "contentCallToActionLabel": look(CTA, &if ad["cta"].is_null() { String::new() } else { js_str(&ad["cta"]) }).unwrap_or("LEARN_MORE"),
                    "lifecycleState": "PUBLISHED", "isReshareDisabledByAuthor": true,
                    "adContext": { "dscAdAccount": format!("urn:li:sponsoredAccount:{a}"), "dscStatus": "ACTIVE" },
                }),
            )
            .await?;
        let post_urn = post.id.clone().unwrap_or_default();
        let r = self
            .li
            .make_once(
                company,
                "liads.creative",
                &target,
                &rev,
                &what,
                &format!("/adAccounts/{a}/creatives"),
                &json!({ "campaign": campaign_urn, "content": { "reference": post_urn }, "intendedStatus": "DRAFT", "name": cut(&js_str(&c["name"]), 100) }),
            )
            .await?;
        out.insert(
            "creativeUrn".into(),
            json!(urn_or(r.id.as_deref(), "urn:li:sponsoredCreative:")),
        );
        out.insert("postUrn".into(), json!(post_urn));
        Ok(out)
    }

    /// Create (or update) the campaign on LinkedIn as a draft. Nothing runs or spends.
    pub async fn push_draft(&self, company: &str, id: &str) -> R<Value> {
        let (acct, a) = self.account(company).await?;
        let (doc, _) = load(self.db(), company).await?;
        let c = doc["campaigns"][campaign_ix(&doc, id)?].clone();
        let li = c["li"].clone();
        if !truthy(&li) {
            return Err(Fail::abm(422, "Set the campaign up first"));
        }
        if is_running(&c) {
            return Err(Fail::abm(
                409,
                "It's running on LinkedIn · pause it there, or make a new campaign for changes",
            ));
        }
        if c["linkedin"].is_object() && c["linkedin"]["account"] != a.as_str() {
            return Err(Fail::abm(
                409,
                "This campaign was made in another ad account",
            ));
        }
        let no = not_yet(&li);
        if !no.is_empty() {
            return Err(Fail::abm(422, no.join(" · ")));
        }
        let at = now_iso();
        let base = if c["linkedin"].is_object() {
            c["linkedin"].clone()
        } else {
            json!({ "state": "draft", "account": a, "currency": acct.currency.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| "USD".into()), "at": at })
        };
        let run = async {
            let (urns, not_found) = self.orgs_for(company, &doc, &c).await?;
            if urns.is_empty() {
                return Err(Fail::abm(
                    422,
                    "None of these companies were found on LinkedIn by name",
                ));
            }
            if urns.len() > MAX_COMPANIES {
                return Err(too_many(urns.len()));
            }
            let t = self.targeting(company, &li, &urns).await?;
            let audience = self.audience_of(company, &t).await?;
            let (_, mut not_found, t, audience) = self
                .pad(company, id, &doc, &c, &li, urns, not_found, t, audience)
                .await?;
            if truthy(&c["accountId"]) && audience < MIN_AUDIENCE as f64 {
                let own = doc["accounts"]
                    .as_array()
                    .and_then(|x| x.iter().find(|y| y["id"] == c["accountId"]))
                    .map(|y| js_str(&y["name"]));
                not_found.retain(|n| Some(n) == own.as_ref());
            }
            if audience < MIN_AUDIENCE as f64 {
                let mut l = base.clone();
                l["state"] = json!("on_hold");
                l["audience"] = crate::abm_linkedin::util::num(audience);
                l["notFound"] = json!(not_found);
                l["at"] = json!(at);
                if let Some(o) = l.as_object_mut() {
                    o.shift_remove("error");
                }
                self.save_campaign(company, id, |x| x["linkedin"] = l.clone())
                    .await?;
                return Ok(());
            }
            let mut group = base["groupUrn"].as_str().map(str::to_owned);
            if group.is_none() {
                let g = self
                    .li
                    .make_once(
                        company,
                        "liads.group",
                        &format!("{a}:{id}"),
                        "1",
                        &format!("LinkedIn campaign group for “{}”", js_str(&c["name"])),
                        &format!("/adAccounts/{a}/adCampaignGroups"),
                        &json!({ "account": format!("urn:li:sponsoredAccount:{a}"), "name": cut(&format!("ABM · {}", js_str(&c["name"])), 100), "runSchedule": { "start": now_ms() }, "status": "DRAFT" }),
                    )
                    .await?;
                let urn = urn_or(g.id.as_deref(), "urn:li:sponsoredCampaignGroup:");
                let mut l = base.clone();
                l["groupUrn"] = json!(urn);
                self.save_campaign(company, id, |x| x["linkedin"] = l.clone())
                    .await?;
                group = Some(urn);
            }
            let group = group.unwrap_or_default();
            let body = campaign_body(&c, &li, &acct, &a, &group, &t);
            let mut campaign_urn = base["campaignUrn"].as_str().map(str::to_owned);
            if let Some(u) = &campaign_urn {
                let mut patch = body.as_object().cloned().unwrap_or_default();
                for k in [
                    "account",
                    "campaignGroup",
                    "type",
                    "objectiveType",
                    "status",
                ] {
                    patch.shift_remove(k);
                }
                self.li
                    .patch(
                        company,
                        &format!("/adAccounts/{a}/adCampaigns/{}", id_of(u)),
                        Value::Object(patch),
                    )
                    .await?;
            } else {
                let r = self
                    .li
                    .make_once(
                        company,
                        "liads.campaign",
                        &format!("{a}:{id}"),
                        "1",
                        &format!("LinkedIn campaign “{}”", js_str(&c["name"])),
                        &format!("/adAccounts/{a}/adCampaigns"),
                        &body,
                    )
                    .await?;
                let u = urn_or(r.id.as_deref(), "urn:li:sponsoredCampaign:");
                let mut l = base.clone();
                l["groupUrn"] = json!(group);
                l["campaignUrn"] = json!(u);
                self.save_campaign(company, id, |x| x["linkedin"] = l.clone())
                    .await?;
                campaign_urn = Some(u);
            }
            let campaign_urn = campaign_urn.unwrap_or_default();
            let ad_hash = sha_hex(
                &json!({ "f": li["format"], "ad": li["ad"], "img": c["creativeId"] }).to_string(),
            )[..16]
                .to_owned();
            let mut cr = Map::new();
            for k in ["creativeUrn", "postUrn", "tla"] {
                if !base[k].is_null() {
                    cr.insert(k.into(), base[k].clone());
                }
            }
            if !truthy(&base["creativeUrn"])
                || base["adHash"] != ad_hash.as_str()
                || base["tla"] == "needs_approval"
            {
                if let Some(old) = base["creativeUrn"].as_str() {
                    let _ = self
                        .li
                        .call(
                            company,
                            "DELETE",
                            &format!("/adAccounts/{a}/creatives/{}", encode_uri_component(old)),
                            None,
                            None,
                            None,
                        )
                        .await;
                }
                cr = self
                    .make_creative(
                        company,
                        &doc,
                        &c,
                        &li,
                        &acct,
                        &a,
                        &campaign_urn,
                        (&base, &ad_hash),
                    )
                    .await?;
            }
            let names: Vec<String> = targets_of(&doc, &c).into_iter().map(|t| t.name).collect();
            let mut l = base.as_object().cloned().unwrap_or_default();
            l.insert("state".into(), json!("draft"));
            l.insert("groupUrn".into(), json!(group));
            l.insert("campaignUrn".into(), json!(campaign_urn));
            // Node: `{ ...base, ...cr }`: keys the new ad left out keep the old values.
            for (k, v) in &cr {
                l.insert(k.clone(), v.clone());
            }
            l.insert("adHash".into(), json!(ad_hash));
            l.insert("audience".into(), crate::abm_linkedin::util::num(audience));
            l.insert("notFound".into(), json!(not_found));
            l.insert("companies".into(), json!(names));
            l.insert("at".into(), json!(at));
            if cr.get("tla") == Some(&json!("needs_approval")) {
                l.insert("error".into(), json!("The post's author has to allow sponsoring it on LinkedIn, then press Create on LinkedIn again"));
            } else {
                l.shift_remove("error");
            }
            let l = Value::Object(l);
            self.save_campaign(company, id, |x| {
                x["linkedin"] = l.clone();
                x["status"] = json!("ready");
            })
            .await?;
            Ok(())
        };
        if let Err(e) = run.await {
            let msg = match &e {
                Fail::LinkedIn { message, .. } => format!("LinkedIn said: {message}"),
                Fail::Abm { message, .. } => message.clone(),
                Fail::Other(_) => "Something went wrong".into(),
            };
            if !(e.is_abm() && e.status() == 409) {
                let b = base.clone();
                let at2 = at.clone();
                self.save_campaign(company, id, |x| {
                    let mut l = if x["linkedin"].is_object() {
                        x["linkedin"].clone()
                    } else {
                        b.clone()
                    };
                    l["error"] = json!(msg);
                    l["at"] = json!(at2);
                    x["linkedin"] = l;
                })
                .await?;
            }
            return Err(e);
        }
        self.pushed(company, id).await
    }

    /// Start it on LinkedIn (approvers only): group, campaign and ad → ACTIVE.
    pub async fn start(&self, company: &str, id: &str) -> R<Value> {
        let (_, a) = self.account(company).await?;
        let (doc, _) = load(self.db(), company).await?;
        let c = doc["campaigns"][campaign_ix(&doc, id)?].clone();
        let p = c["linkedin"].clone();
        let Some(curn) = p["campaignUrn"]
            .as_str()
            .filter(|_| p["state"] != "on_hold")
            .map(str::to_owned)
        else {
            return Err(Fail::abm(409, "Create it on LinkedIn first"));
        };
        if p["state"] == "active" {
            return Ok(p);
        }
        let Some(cr) = p["creativeUrn"].as_str().map(str::to_owned) else {
            return Err(Fail::abm(
                409,
                if p["tla"] == "needs_approval" {
                    "Waiting for the post's author to allow it on LinkedIn"
                } else {
                    "The ad isn't on LinkedIn yet"
                },
            ));
        };
        if !truthy(&c["li"]["notPolitical"]) {
            return Err(Fail::abm(
                422,
                "Tick LinkedIn's political advertising confirmation first",
            ));
        }
        let run = async {
            if p["state"] == "draft" {
                if let Some(g) = p["groupUrn"].as_str() {
                    self.li
                        .patch(
                            company,
                            &format!("/adAccounts/{a}/adCampaignGroups/{}", id_of(g)),
                            json!({ "status": "ACTIVE" }),
                        )
                        .await?;
                }
                self.li
                    .patch(
                        company,
                        &format!("/adAccounts/{a}/creatives/{}", encode_uri_component(&cr)),
                        json!({ "intendedStatus": "ACTIVE" }),
                    )
                    .await?;
            }
            self.li
                .patch(
                    company,
                    &format!("/adAccounts/{a}/adCampaigns/{}", id_of(&curn)),
                    json!({ "status": "ACTIVE", "politicalIntent": "NOT_POLITICAL" }),
                )
                .await?;
            Ok::<_, Fail>(())
        };
        if let Err(e) = run.await {
            if let Fail::LinkedIn { message, .. } = &e {
                self.fail(company, id, &format!("LinkedIn said: {message}"))
                    .await?;
            }
            return Err(e);
        }
        let at = now_iso();
        self.save_campaign(company, id, |x| {
            x["linkedin"]["state"] = json!("active");
            if x["linkedin"]["startedAt"].is_null() {
                x["linkedin"]["startedAt"] = json!(at);
            }
            if let Some(o) = x["linkedin"].as_object_mut() {
                o.shift_remove("error");
            }
            x["status"] = json!("live");
            if x["since"].is_null() {
                x["since"] = json!(at);
            }
        })
        .await?;
        self.pushed(company, id).await
    }

    /// A running campaign's companies again (approvers only). Only the targeting changes.
    pub async fn update_companies(&self, company: &str, id: &str) -> R<Value> {
        let (_, a) = self.account(company).await?;
        let (doc, _) = load(self.db(), company).await?;
        let c = doc["campaigns"][campaign_ix(&doc, id)?].clone();
        let (p, li) = (c["linkedin"].clone(), c["li"].clone());
        let Some(curn) = p["campaignUrn"]
            .as_str()
            .filter(|_| truthy(&li) && is_running(&c))
            .map(str::to_owned)
        else {
            return Err(Fail::abm(
                409,
                "It isn't running on LinkedIn · use Create on LinkedIn",
            ));
        };
        let run = async {
            let (urns, not_found) = self.orgs_for(company, &doc, &c).await?;
            if urns.is_empty() {
                return Err(Fail::abm(
                    422,
                    "None of these companies were found on LinkedIn by name",
                ));
            }
            if urns.len() > MAX_COMPANIES {
                return Err(too_many(urns.len()));
            }
            let t = self.targeting(company, &li, &urns).await?;
            let audience = self.audience_of(company, &t).await?;
            let (_, mut not_found, t, audience) = self
                .pad(company, id, &doc, &c, &li, urns, not_found, t, audience)
                .await?;
            if truthy(&c["accountId"]) && audience < MIN_AUDIENCE as f64 {
                let own = doc["accounts"]
                    .as_array()
                    .and_then(|x| x.iter().find(|y| y["id"] == c["accountId"]))
                    .map(|y| js_str(&y["name"]));
                not_found.retain(|n| Some(n) == own.as_ref());
            }
            if audience < MIN_AUDIENCE as f64 {
                return Err(Fail::abm(
                    422,
                    format!(
                        "That leaves about {} members · LinkedIn needs {MIN_AUDIENCE}+",
                        crate::abm_linkedin::util::num_str(audience)
                    ),
                ));
            }
            self.li
                .patch(
                    company,
                    &format!("/adAccounts/{a}/adCampaigns/{}", id_of(&curn)),
                    json!({ "targetingCriteria": t }),
                )
                .await?;
            let names: Vec<String> = targets_of(&doc, &c).into_iter().map(|t| t.name).collect();
            let at = now_iso();
            self.save_campaign(company, id, |x| {
                x["linkedin"]["audience"] = crate::abm_linkedin::util::num(audience);
                x["linkedin"]["notFound"] = json!(not_found);
                x["linkedin"]["companies"] = json!(names);
                x["linkedin"]["at"] = json!(at);
                if let Some(o) = x["linkedin"].as_object_mut() {
                    o.shift_remove("error");
                }
            })
            .await?;
            Ok(())
        };
        if let Err(e) = run.await {
            if let Fail::LinkedIn { message, .. } = &e {
                self.fail(company, id, &format!("LinkedIn said: {message}"))
                    .await?;
            }
            return Err(e);
        }
        self.pushed(company, id).await
    }

    /// Pause or resume a running campaign.
    pub async fn set_paused(&self, company: &str, id: &str, paused: bool) -> R<Value> {
        let (_, a) = self.account(company).await?;
        let (doc, _) = load(self.db(), company).await?;
        let c = doc["campaigns"][campaign_ix(&doc, id)?].clone();
        let Some(curn) = c["linkedin"]["campaignUrn"]
            .as_str()
            .filter(|_| is_running(&c))
            .map(str::to_owned)
        else {
            return Err(Fail::abm(409, "It isn't running on LinkedIn"));
        };
        if let Err(e) = self
            .li
            .patch(
                company,
                &format!("/adAccounts/{a}/adCampaigns/{}", id_of(&curn)),
                json!({ "status": if paused { "PAUSED" } else { "ACTIVE" } }),
            )
            .await
        {
            if let Fail::LinkedIn { message, .. } = &e {
                self.fail(company, id, &format!("LinkedIn said: {message}"))
                    .await?;
            }
            return Err(e);
        }
        self.save_campaign(company, id, |x| {
            x["linkedin"]["state"] = json!(if paused { "paused" } else { "active" });
            if let Some(o) = x["linkedin"].as_object_mut() {
                o.shift_remove("error");
            }
            x["status"] = json!(if paused { "off" } else { "live" });
        })
        .await?;
        self.pushed(company, id).await
    }

    /// Impressions, clicks and spend for running campaigns, at most hourly.
    pub async fn sync_results(&self, company: &str, force: bool) -> R<usize> {
        let li = self.li.row(company).await.ok().flatten();
        let Some(acct) = li
            .filter(|l| l.status == "active")
            .and_then(|l| l.ad_account_id)
        else {
            return Ok(0);
        };
        let (doc, _) = load(self.db(), company).await?;
        let now = now_ms();
        let due: Vec<Value> = doc["campaigns"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|c| {
                let l = &c["linkedin"];
                truthy(&l["campaignUrn"])
                    && truthy(&l["startedAt"])
                    && l["account"] == acct.as_str()
                    && (force
                        || !truthy(&l["syncAt"])
                        || l["syncAt"]
                            .as_str()
                            .and_then(parse_ms)
                            .is_none_or(|t| now - t >= 3_600_000))
            })
            .collect();
        if due.is_empty() {
            return Ok(0);
        }
        let mut got: Vec<(String, i64, i64, f64)> = vec![];
        for c in &due {
            let started = c["linkedin"]["startedAt"]
                .as_str()
                .and_then(parse_ms)
                .unwrap_or(now);
            let d = chrono::DateTime::from_timestamp_millis(started - DAY).unwrap_or_default();
            use chrono::Datelike;
            let q = format!(
                "q=analytics&pivot=CAMPAIGN&timeGranularity=ALL&dateRange={}&campaigns={}&fields=impressions,clicks,costInLocalCurrency",
                rli(&json!({ "start": { "year": d.year(), "month": d.month(), "day": d.day() } })),
                urn_list(&[js_str(&c["linkedin"]["campaignUrn"])])
            );
            let r = self.li.get(company, "/adAnalytics", &q).await?;
            let t = &r.body["elements"][0];
            let n = |v: &Value| {
                let x = num0(v).round();
                if x.is_nan() { 0 } else { x as i64 }
            };
            let spend = num0(&t["costInLocalCurrency"]);
            got.push((
                js_str(&c["id"]),
                n(&t["impressions"]),
                n(&t["clicks"]),
                if spend.is_nan() { 0.0 } else { spend },
            ));
        }
        let at = now_iso();
        mutate(self.db(), company, |d| {
            for c in d["campaigns"].as_array_mut().into_iter().flatten() {
                if let Some(g) = got.iter().find(|g| c["id"] == g.0.as_str())
                    && c["linkedin"].is_object()
                {
                    c["impressions"] = json!(g.1);
                    c["clicks"] = json!(g.2);
                    c["spend"] = crate::abm_linkedin::util::num(g.3);
                    c["linkedin"]["syncAt"] = json!(at);
                }
            }
        })
        .await?;
        Ok(due.len())
    }

    /// Makes or updates the LinkedIn draft for campaigns a play asked to update (Node `plays.ts` pushDrafts).
    pub async fn push_asked(&self, company: &str) -> R<usize> {
        let (doc, _) = load(self.db(), company).await?;
        let ids: Vec<String> = doc["campaigns"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter(|c| truthy(&c["pushAsked"]) && truthy(&c["li"]) && !is_running(c))
            .map(|c| js_str(&c["id"]))
            .collect();
        if ids.is_empty() {
            return Ok(0);
        }
        for id in &ids {
            if let Err(e) = self.push_draft(company, id).await {
                eprintln!("abm play linkedin {company} {}", e.message());
            }
        }
        mutate(self.db(), company, |d| {
            for c in d["campaigns"].as_array_mut().into_iter().flatten() {
                if ids.iter().any(|i| c["id"] == i.as_str())
                    && let Some(o) = c.as_object_mut()
                {
                    o.shift_remove("pushAsked");
                }
            }
        })
        .await?;
        Ok(ids.len())
    }
}

fn with_utm(url: &str, c: &Value) -> String {
    let Ok(mut u) = url::Url::parse(url) else {
        return url.to_owned();
    };
    if !u.query_pairs().any(|(k, _)| k == "utm_source") {
        let slug = {
            let lower = js_str(&c["name"]).to_lowercase();
            let mut s = String::new();
            let mut dash = false;
            for ch in lower.chars() {
                if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
                    s.push(ch);
                    dash = false;
                } else if !dash {
                    s.push('-');
                    dash = true;
                }
            }
            let s = s.trim_matches('-').to_owned();
            let s: String = s.chars().take(60).collect();
            if s.is_empty() { js_str(&c["id"]) } else { s }
        };
        let mut set = |k: &str, v: &str| {
            let rest: Vec<(String, String)> = u
                .query_pairs()
                .filter(|(x, _)| x != k)
                .map(|(a, b)| (a.into_owned(), b.into_owned()))
                .collect();
            u.query_pairs_mut()
                .clear()
                .extend_pairs(rest)
                .append_pair(k, v);
        };
        set("utm_source", "linkedin");
        set("utm_medium", "paid_social");
        set("utm_campaign", &slug);
    }
    u.to_string()
}

fn campaign_body(c: &Value, li: &Value, acct: &LiRow, a: &str, group: &str, t: &Value) -> Value {
    let cur = acct
        .currency
        .clone()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "USD".into());
    let objective = js_str(&li["objective"]);
    let (otype, opt) = match objective.as_str() {
        "awareness" => ("BRAND_AWARENESS", "MAX_IMPRESSION"),
        "visits" => ("WEBSITE_VISIT", "MAX_CLICK"),
        _ => ("ENGAGEMENT", "MAX_IMPRESSION"),
    };
    let bid = js_num(&li["bid"]["amount"]);
    let auto = li["bid"]["kind"] == "max" || !(bid > 0.0);
    let day = |d: &str| parse_ms(&format!("{d}T00:00:00Z"));
    let now = now_ms();
    let start_day = if truthy(&li["budget"]["start"]) {
        day(&js_str(&li["budget"]["start"]))
    } else {
        Some(now + DAY)
    };
    let mut run = Map::new();
    // NaN start (bad date) → Math.max gives NaN → JSON null.
    run.insert(
        "start".into(),
        start_day.map_or(Value::Null, |s| json!(s.max(now + 60_000))),
    );
    if truthy(&li["budget"]["end"]) {
        run.insert(
            "end".into(),
            day(&js_str(&li["budget"]["end"])).map_or(Value::Null, |e| json!(e + 86_399_000)),
        );
    }
    let numstr = |v: &Value| crate::abm_linkedin::util::num_str(num0(v));
    let mut o = Map::new();
    o.insert(
        "account".into(),
        json!(format!("urn:li:sponsoredAccount:{a}")),
    );
    o.insert("campaignGroup".into(), json!(group));
    o.insert("name".into(), json!(cut(&js_str(&c["name"]), 100)));
    o.insert("type".into(), json!("SPONSORED_UPDATES"));
    o.insert("objectiveType".into(), json!(otype));
    o.insert(
        "costType".into(),
        json!(if objective == "visits" && !auto {
            "CPC"
        } else {
            "CPM"
        }),
    );
    o.insert(
        "optimizationTargetType".into(),
        json!(if auto { opt } else { "NONE" }),
    );
    o.insert(
        "unitCost".into(),
        json!({ "amount": if auto { "0".to_owned() } else { crate::abm_linkedin::util::num_str(bid) }, "currencyCode": cur }),
    );
    o.insert("creativeSelection".into(), json!("OPTIMIZED"));
    o.insert(
        "locale".into(),
        json!({ "country": "US", "language": "en" }),
    );
    o.insert(
        "audienceExpansionEnabled".into(),
        json!(truthy(&li["audience"]["expansion"])),
    );
    o.insert(
        "offsiteDeliveryEnabled".into(),
        json!(li["format"] == "image" && truthy(&li["audience"]["network"])),
    );
    o.insert(
        "politicalIntent".into(),
        json!(if truthy(&li["notPolitical"]) {
            "NOT_POLITICAL"
        } else {
            "NOT_DECLARED"
        }),
    );
    if li["budget"]["kind"] == "daily" {
        o.insert(
            "dailyBudget".into(),
            json!({ "amount": numstr(&li["budget"]["daily"]), "currencyCode": cur }),
        );
    }
    if li["budget"]["kind"] == "total" || truthy(&li["budget"]["total"]) {
        o.insert(
            "totalBudget".into(),
            json!({ "amount": numstr(&li["budget"]["total"]), "currencyCode": cur }),
        );
    }
    o.insert("runSchedule".into(), Value::Object(run));
    o.insert("targetingCriteria".into(), t.clone());
    if let Some(org) = &acct.org_urn {
        o.insert("associatedEntity".into(), json!(org));
    }
    o.insert("status".into(), json!("DRAFT"));
    Value::Object(o)
}
