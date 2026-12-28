//! ABM's and Ads' background jobs (the app's `pipeline/b/air-cover-jobs.ts`, `outbound-jobs.ts` abm.findBuyingGroup
//! and `chief-jobs.ts` ads.brandCheck). Paid and outward calls stay off: LinkedIn launches are a dry run, people search
//! answers in the provider's shape from a stand-in, and the AI writes with the company's own key (recorded answers
//! while AI calls are off).
//!   abm.airCover        LinkedIn ad drafts for accounts: tier 1 its own campaign (awareness, then engagement), $20 a
//!                       day; tier 2 the ICP's cluster; tier 3 one shared retargeting list. Each lands on ABM's ads
//!                       list as a draft and on Work as "Approve and launch".
//!   abm.launchAirCover  launches one draft on the company's LinkedIn ad account (dry run while LinkedIn calls are off).
//!   abm.draftRepEmail   the rep's email to one person, written by the company's AI, into Outbound's drafts.
//!   abm.findBuyingGroup the missing roles of each target account's buying group, $0.40 a person.
//!   ads.brandCheck      a Google search for the company's name: whose ads show above it (weekly once asked for).
use super::abm::{client_secret, in_abm};
use super::runner::{Done, JobCtx};
use gtm_areas::b::ai::{self, Ask};
use gtm_areas::b::frame_company::own_abm;
use gtm_areas::b::records::{self, Rec};
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

type E = String;
fn e<T: std::fmt::Display>(x: T) -> E {
    let m = x.to_string();
    m.strip_prefix("error returned from database: ")
        .map_or(m.clone(), str::to_owned)
}

/// Run one of this group's kinds; None when the kind isn't one of them.
pub async fn run(ctx: &JobCtx<'_>, kind: &str) -> Option<Result<Done, E>> {
    Some(match kind {
        "abm.airCover" => air_cover(ctx).await,
        "abm.launchAirCover" => launch_air_cover(ctx).await,
        "abm.draftRepEmail" => draft_rep_email(ctx).await,
        "abm.findBuyingGroup" => find_buying_group(ctx).await,
        "ads.brandCheck" => brand_check(ctx).await,
        _ => return None,
    })
}

fn done(note: String, provider: Option<&str>) -> Done {
    Done {
        note,
        cost_usd: 0.0,
        provider: provider.map(str::to_owned),
        progress: json!({}),
    }
}

async fn is_own(ctx: &JobCtx<'_>) -> Result<bool, E> {
    own_abm(&ctx.api.db, &ctx.company).await.map_err(e)
}
async fn vals(ctx: &JobCtx<'_>, kind: &str) -> Result<Vec<Value>, E> {
    Ok(records::of_kind(&ctx.api.db, &ctx.company, kind)
        .await
        .map_err(e)?
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .collect())
}
async fn put(ctx: &JobCtx<'_>, area: &str, kind: &str, recs: &[Rec]) -> Result<(), E> {
    records::put(&ctx.api.db, &ctx.company, area, kind, recs, false)
        .await
        .map_err(e)
}
async fn need(ctx: &JobCtx<'_>, n: &Value) -> Result<(), E> {
    super::work::put_need_db(&ctx.api.db, &ctx.company, n)
        .await
        .map_err(e)
}
/// `${a.k}`: a missing field reads "undefined", null "null".
fn tv(a: &Value, k: &str) -> String {
    match a.get(k) {
        None => "undefined".into(),
        Some(v) => js::string(v),
    }
}
/// `${a.k ?? b}`.
fn tv_or(a: &Value, k: &str, b: &str) -> String {
    match &a[k] {
        Value::Null => b.to_owned(),
        v => js::string(v),
    }
}
/// `x.find((v) => v.id === id)`.
fn by_id<'a>(list: &'a [Value], id: &Value) -> Option<&'a Value> {
    list.iter().find(|v| js::strict_eq(&v["id"], id))
}
fn s_if(n: usize, one: &str, many: &str) -> String {
    if n == 1 { one } else { many }.to_owned()
}

async fn company_name(ctx: &JobCtx<'_>) -> Result<String, E> {
    let r = records::get(&ctx.api.db, &ctx.company, "frame.COMPANY", "=")
        .await
        .map_err(e)?;
    Ok(match r.as_ref().map(|d| &d["value"]["name"]) {
        Some(v) if !v.is_null() => js::string(v),
        _ => "us".into(),
    })
}

async fn ask(ctx: &JobCtx<'_>, o: Ask<'_>) -> Result<ai::Answer, E> {
    ai::ask(&ctx.api.db, &ctx.company, ctx.user.as_deref(), o)
        .await
        .map_err(|x| match x {
            gtm_areas::b::Error::Bad(m) | gtm_areas::b::Error::Other(m) => m,
            x => x.to_string(),
        })
}

/// `JSON.parse(text.slice(text.indexOf("{"), text.lastIndexOf("}") + 1))`.
fn json_in(text: &str) -> Result<Value, E> {
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else {
        return Err("Unexpected end of JSON input".into());
    };
    if b < a {
        return Err("Unexpected end of JSON input".into());
    }
    serde_json::from_str(&text[a..=b]).map_err(|x| format!("Unexpected token in JSON: {x}"))
}
/// `String(j.k ?? "").slice(0, n)`.
fn field(j: &Value, k: &str, n: usize) -> String {
    js::slice(&tv_or(j, k, ""), n)
}

const PHASES: &[(&str, &str)] = &[
    ("awareness", "Awareness"),
    ("engagement", "Engagement"),
    ("cluster", "Cluster"),
    ("retarget", "Retargeting"),
];
fn phase_word(p: &str) -> String {
    PHASES
        .iter()
        .find(|(k, _)| *k == p)
        .map_or_else(|| p.to_owned(), |(_, v)| (*v).to_owned())
}

/// The ad's words from the company's AI (our AI never writes): `{headline, intro}`.
async fn ad_copy(ctx: &JobCtx<'_>, who: &str, facts: &str) -> Result<(String, String), E> {
    let prompt = format!(
        "Company: {}\nAudience: {who}\nFacts: {facts}",
        company_name(ctx).await?
    );
    // In the company's "Write in" language.
    let system = gtm_areas::b::write_in::with_line(
        &ctx.api.db,
        &ctx.company,
        "Write one LinkedIn single-image ad for a B2B company. Headline under 70 characters, intro under 150. Plain words, no hype, no person's name. Answer JSON {\"headline\":\"…\",\"intro\":\"…\"}.",
    )
    .await;
    let r = ask(
        ctx,
        Ask {
            system: Some(&system),
            prompt: &prompt,
            effort: Some("medium"),
            max_tokens: Some(300),
            fixture: Some(("air_cover_ad", vec![("who", who.to_owned())])),
            ..Default::default()
        },
    )
    .await?;
    let j = json_in(&r.text)?;
    Ok((field(&j, "headline", 120), field(&j, "intro", 300)))
}

async fn air_cover(ctx: &JobCtx<'_>) -> Result<Done, E> {
    // A company's own ABM drafts its ads in its plays and ad maker: not this older store.
    if is_own(ctx).await? {
        return Err(in_abm("Ads"));
    }
    let ids: Vec<String> = ctx.input["accounts"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default();
    let phase = tv_or(&ctx.input, "phase", "awareness");
    let accounts: Vec<Value> = vals(ctx, "abm.ACCOUNTS")
        .await?
        .into_iter()
        .filter(|a| a["id"].as_str().is_some_and(|i| ids.iter().any(|x| x == i)))
        .collect();
    if accounts.is_empty() {
        return Err("Those accounts aren't on the list any more".into());
    }
    let mut icps = vals(ctx, "frame.ICPS").await?;
    icps.extend(vals(ctx, "abm.ICPS").await?);
    let titles_for = |icp: &Value| -> String {
        let want = js::string(icp).to_lowercase();
        icps.iter()
            .find(|i| i["name"].as_str().is_some_and(|n| n.to_lowercase() == want))
            .map(|i| &i["titles"])
            .filter(|t| js::truthy(t))
            .map_or_else(|| "Director, VP, CXO".to_owned(), js::string)
    };
    let word = phase_word(&phase);
    // One draft per account for 1:1; one for the whole group otherwise.
    struct Group<'a> {
        key: String,
        who: String,
        list: Vec<&'a Value>,
        budget: &'static str,
    }
    let groups: Vec<Group> = if phase == "awareness" || phase == "engagement" {
        accounts
            .iter()
            .map(|a| Group {
                key: format!("air-{phase}-{}", tv(a, "id")),
                who: tv(a, "name"),
                list: vec![a],
                budget: "$20 a day",
            })
            .collect()
    } else {
        let first = &accounts[0];
        let tail = if accounts.len() == 1 {
            tv(first, "id")
        } else {
            static NON: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| regex::Regex::new("[^a-z0-9]+").expect("re"));
            NON.replace_all(&tv(first, "icp").to_lowercase(), "-")
                .into_owned()
        };
        vec![Group {
            key: format!("air-{phase}-{tail}"),
            who: if phase == "retarget" {
                "Tier 3 retargeting".into()
            } else {
                format!("Tier 2 · {}", tv(first, "icp"))
            },
            list: accounts.iter().collect(),
            budget: if phase == "retarget" {
                "$10 a day"
            } else {
                "$15 a day"
            },
        }]
    };
    let mut drafts: Vec<(String, Value)> = vec![];
    for g in &groups {
        let a = g.list[0];
        let n = g.list.len();
        let facts = if n == 1 {
            format!(
                "{}, {}, {}. {}. Stage: {}. {}",
                tv(a, "name"),
                tv(a, "size"),
                tv(a, "city"),
                tv_or(a, "why", ""),
                tv(a, "stage"),
                if phase == "engagement" {
                    "They know us already: invite a next step."
                } else {
                    "First touch: show the problem we solve."
                }
            )
        } else {
            format!(
                "{n} companies in {}. {}",
                tv(a, "icp"),
                if phase == "retarget" {
                    "They visited our site."
                } else {
                    ""
                }
            )
        };
        let (headline, intro) = ad_copy(ctx, &g.who, &facts).await?;
        let audience = format!(
            "{} · {}",
            if n == 1 {
                tv(a, "name")
            } else {
                format!("{n} companies")
            },
            titles_for(&a["icp"])
        );
        let ids: Vec<Value> = g.list.iter().map(|x| x["id"].clone()).collect();
        drafts.push((
            g.key.clone(),
            json!({ "id": g.key, "who": format!("{} · {word}", g.who), "headline": headline, "intro": intro,
                "pic": "From the ad library", "accounts": n, "phase": phase, "status": "Draft", "budget": g.budget,
                "audience": audience, "ids": ids }),
        ));
    }
    let recs: Vec<Rec> = drafts
        .iter()
        .enumerate()
        .map(|(i, (k, v))| Rec {
            key: k.clone(),
            doc: json!({ "value": v }),
            sort: i as i32,
        })
        .collect();
    put(ctx, "abm", "abm.FERNWAY_ADS", &recs).await?;
    for (k, v) in &drafts {
        let (who, audience, budget) = (
            js::string(&v["who"]),
            js::string(&v["audience"]),
            js::string(&v["budget"]),
        );
        need(
            ctx,
            &json!({ "id": format!("launch:{k}"), "agent": "ads", "grp": "needs", "urgent": "money",
                "title": format!("Approve and launch: {who}"), "sub": format!("{audience} · {budget}"),
                "primary": { "label": "Approve and launch", "price": budget }, "secondary": { "label": "Not now" },
                "source": format!("job:{}", ctx.id),
                "action": { "kind": "job", "job": "abm.launchAirCover", "input": { "key": k } },
                "alt": { "kind": "done", "say": "Not launched" } }),
        )
        .await?;
    }
    let n = accounts.len();
    Ok(done(
        format!(
            "{} LinkedIn {} for {n} {} ({word})",
            drafts.len(),
            s_if(drafts.len(), "draft", "drafts"),
            s_if(n, "account", "accounts")
        ),
        Some("Your AI"),
    ))
}

async fn launch_air_cover(ctx: &JobCtx<'_>) -> Result<Done, E> {
    if is_own(ctx).await? {
        return Err(in_abm("Ads"));
    }
    let key = tv_or(&ctx.input, "key", "");
    let ad = records::get(&ctx.api.db, &ctx.company, "abm.FERNWAY_ADS", &key)
        .await
        .map_err(e)?
        .map(|d| d["value"].clone())
        .filter(|v| !v.is_null());
    let Some(ad) = ad else {
        return Err("That draft is gone".into());
    };
    let live = ai::live_for("sending");
    // Live launches go through the LinkedIn connection once the owner says yes; until then nothing is sent or spent.
    let status = if live {
        "Waiting for LinkedIn"
    } else {
        "Launched (dry run: LinkedIn calls are off, nothing spent)"
    };
    let mut v = ad.as_object().cloned().unwrap_or_default();
    v.insert("status".into(), json!(status));
    put(
        ctx,
        "abm",
        "abm.FERNWAY_ADS",
        &[Rec {
            key,
            doc: json!({ "value": Value::Object(v) }),
            sort: 0,
        }],
    )
    .await?;
    Ok(done(
        format!("{}: {status}", tv(&ad, "who")),
        Some(if live { "LinkedIn Ads" } else { "Dry run" }),
    ))
}

/// The first word of a name (`name.split(/\s+/)[0]`).
fn first_word(s: &str) -> String {
    s.split(js::is_ws).next().unwrap_or("").to_owned()
}

/// An email to one person in a company's own ABM, waiting in ABM › Drafts for review (the app's `askEmail`): the ABM
/// worker runs its checks, then the company's AI writes it.
async fn ask_email(
    ctx: &JobCtx<'_>,
    account: &str,
    person: &str,
    by: &str,
) -> Result<Result<String, String>, E> {
    let now = gtm_areas::b::now_iso();
    let stamp = super::setup::base36(chrono::Utc::now().timestamp_millis() as u64);
    let out = gtm_areas::abm_flow::store::mutate(&ctx.api.db, &ctx.company, |d| {
        let accounts = d["accounts"].as_array().cloned().unwrap_or_default();
        let Some(a) = accounts.iter().find(|a| a["id"] == account) else {
            return Err("That person or account isn't in ABM any more".to_owned());
        };
        let Some(p) = a["people"]
            .as_array()
            .and_then(|ps| ps.iter().find(|p| p["id"] == person))
        else {
            return Err("That person or account isn't in ABM any more".to_owned());
        };
        let name = tv(p, "name");
        if !js::truthy(&p["email"]) {
            return Err(format!(
                "No work email for {name} yet: add it on their page in ABM"
            ));
        }
        if d["asks"].is_null() {
            d["asks"] = json!([]);
        }
        let waiting = d["asks"].as_array().is_some_and(|asks| {
            asks.iter().any(|k| {
                k["kind"] == "email"
                    && js::strict_eq(&k["to"]["personId"], &p["id"])
                    && k["status"] != "skipped"
                    && !js::truthy(&k["sentAt"])
            })
        });
        if waiting {
            return Ok(name);
        }
        let mut to = serde_json::Map::new();
        to.insert("personId".into(), p["id"].clone());
        to.insert("name".into(), p["name"].clone());
        to.insert("email".into(), p["email"].clone());
        if js::truthy(&p["title"]) {
            to.insert("title".into(), p["title"].clone());
        }
        if js::truthy(&p["role"]) {
            to.insert("role".into(), p["role"].clone());
        }
        let ask = json!({ "id": format!("ask-{}-{}-{stamp}", tv(a, "id"), tv(p, "id")), "playId": "playbook", "nodeId": "",
            "accountId": a["id"], "stepKey": "email", "kind": "email", "to": Value::Object(to), "status": "writing",
            "at": now, "by": by });
        if let Some(list) = d["asks"].as_array_mut() {
            list.push(ask);
        }
        Ok(name)
    })
    .await
    .map_err(|x| x.to_string())?;
    Ok(out.unwrap_or_else(|| Err("ABM isn't set up yet".into())))
}

async fn draft_rep_email(ctx: &JobCtx<'_>) -> Result<Done, E> {
    // A company's own ABM: the email waits in ABM › Drafts for review, written on its AI after ABM's checks.
    if is_own(ctx).await? {
        let r = ask_email(
            ctx,
            &tv_or(&ctx.input, "account", ""),
            &tv_or(&ctx.input, "person", ""),
            "Playbook",
        )
        .await?;
        return Ok(match r {
            Err(why) => done(why, None),
            Ok(name) => done(
                format!(
                    "Email to {name}: your AI writes it, then it waits in ABM › Drafts for review"
                ),
                Some("Your AI"),
            ),
        });
    }
    let accounts = vals(ctx, "abm.ACCOUNTS").await?;
    let people = vals(ctx, "abm.PEOPLE").await?;
    let (Some(a), Some(p)) = (
        by_id(&accounts, &ctx.input["account"]),
        by_id(&people, &ctx.input["person"]),
    ) else {
        return Err("That person or account isn't on the list any more".into());
    };
    let pname = tv(p, "name");
    let first = first_word(&pname);
    let why = match &a["why"] {
        Value::Null => tv(a, "lastTouch"),
        v => js::string(v),
    };
    let prompt = format!(
        "From: {} at {}\nTo: {pname}, {}, {}\nWhy now: {why}\nStage: {}",
        tv(a, "owner"),
        company_name(ctx).await?,
        tv(p, "title"),
        tv(a, "name"),
        tv(a, "stage")
    );
    let system = gtm_areas::b::write_in::with_line(
        &ctx.api.db,
        &ctx.company,
        "Write a short first email from a sales rep to one person at a target account. Under 90 words, one reason for writing now, one easy question. No hype. Answer JSON {\"subject\":\"…\",\"body\":\"…\"}.",
    )
    .await;
    let r = ask(
        ctx,
        Ask {
            system: Some(&system),
            prompt: &prompt,
            effort: Some("medium"),
            max_tokens: Some(400),
            fixture: Some((
                "rep_email",
                vec![("first", first.clone()), ("company", tv(a, "name"))],
            )),
            ..Default::default()
        },
    )
    .await?;
    let j = json_in(&r.text)?;
    let id = format!("rep-{}-{}", tv(a, "id"), tv(p, "id"));
    let subject = field(&j, "subject", 120);
    let d = json!({ "id": id, "to": p["name"], "company": a["name"], "subject": subject, "first": first,
        "body": field(&j, "body", 2000), "checks": ["From the account owner's mailbox", "Opt-out line added on send"], "state": "ready" });
    put(
        ctx,
        "outbound",
        "outbound.DRAFTS",
        &[Rec {
            key: id.clone(),
            doc: json!({ "value": d }),
            sort: 0,
        }],
    )
    .await?;
    let owner = tv(a, "owner");
    need(
        ctx,
        &json!({ "id": format!("approve:{id}"), "agent": "outbound", "grp": "needs", "who": a["owner"],
            "title": format!("{owner}: approve the email to {pname}"), "sub": format!("“{subject}” · {}", tv(a, "name")),
            "primary": { "label": "Approve" }, "secondary": { "label": "Not now" }, "source": format!("job:{}", ctx.id),
            "action": { "kind": "approveDraft", "id": id },
            "alt": { "kind": "notNow", "account": a["id"], "rep": a["owner"], "what": format!("email {pname}") } }),
    )
    .await?;
    Ok(done(
        format!("Email to {pname} drafted for {owner}"),
        Some("Your AI"),
    ))
}

/* ------------------------------------------------------------------ buying groups */

const ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical evaluator",
    "User",
    "Procurement",
];
/// A buying-group role as the job title people search looks for.
fn role_title(role: &str) -> &str {
    match role {
        "Champion" => "Head of Legal Operations",
        "Economic buyer" => "Chief Financial Officer",
        "Technical evaluator" => "IT Director",
        "User" => "Contracts Manager",
        "Procurement" => "Director of Procurement",
        r => r,
    }
}
/// The app's small string hash: `[...s].reduce((n, c) => (n * 33 + c.charCodeAt(0)) >>> 0, 5381)`.
fn h33(s: &str) -> u32 {
    let mut n: u64 = 5381;
    let mut buf = [0u16; 2];
    for c in s.chars() {
        n = (n * 33 + u64::from(c.encode_utf16(&mut buf)[0])) & 0xffff_ffff;
    }
    n as u32
}
const FIRST: [&str; 8] = [
    "Avery", "Jordan", "Riley", "Morgan", "Casey", "Quinn", "Taylor", "Reese",
];
const LAST: [&str; 8] = [
    "Nguyen", "Patel", "Brooks", "Kim", "Garcia", "Owens", "Shah", "Lopez",
];
/// What people search answers while data calls are off: one person per role, made up from the domain.
fn people_fixture(domain: &str, role: &str) -> Value {
    let k = h33(&format!("{domain}{role}"));
    // `k >> 3` is a signed 32-bit shift in JavaScript: a large hash gives a negative place, read as undefined.
    let at = ((k as i32) >> 3) % 8;
    let last = usize::try_from(at)
        .ok()
        .and_then(|i| LAST.get(i))
        .copied()
        .unwrap_or("undefined");
    json!({ "output": { "count": 1, "people": [{ "name": format!("{} {last}", FIRST[(k % 8) as usize]),
        "title": role_title(role), "linkedin_url": format!("https://www.linkedin.com/in/{}-{}", domain.split('.').next().unwrap_or(""), k % 997) }] } })
}
/// People search's answer as people (`parsePeople`).
fn parse_people(b: &Value) -> Vec<(String, String)> {
    b["output"]["people"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let name = match (&p["name"], &p["full_name"]) {
                (Value::Null, Value::Null) => [&p["first_name"], &p["last_name"]]
                    .iter()
                    .filter(|x| js::truthy(x))
                    .map(|x| js::string(x))
                    .collect::<Vec<_>>()
                    .join(" "),
                (Value::Null, v) | (v, _) => js::string(v),
            };
            let title = match (&p["title"], &p["job_title"]) {
                (Value::Null, Value::Null) => String::new(),
                (Value::Null, v) | (v, _) => js::string(v),
            };
            (name, title)
        })
        .filter(|(n, _)| !n.is_empty())
        .collect()
}
/// People search for one role at one company: (people, usd). The stand-in while data calls are off.
async fn find_people(
    ctx: &JobCtx<'_>,
    domain: &str,
    role: &str,
) -> Result<(Vec<(String, String)>, f64), E> {
    if !ai::live_for("data") {
        // The made-up person is the demo company's alone, and never in a live app.
        if !gtm_areas::b::frame_company::stand_in_ok(
            &ctx.company,
            gtm_areas::outbound::wf::app_live(),
        ) {
            return Err(in_abm("Buying groups › Find the missing roles"));
        }
        return Ok((parse_people(&people_fixture(domain, role)), 0.0));
    }
    let p = ctx
        .api
        .abm
        .providers
        .as_ref()
        .ok_or("data calls are off on this server (PROVIDERS_LIVE + the owner's yes)")?;
    let mut o = gtm_providers::CallOptions::new(&ctx.company, format!("pp:{domain}:{role}"));
    o.max_cost_usd = Some(0.5);
    let mut attempts = gtm_providers::Attempts::default();
    let r = p
        .call(
            "treg.people.search",
            &json!({ "company_domain": domain, "title": role_title(role), "limit": 3 }),
            &o,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .map_err(|x| x.0)?;
    Ok((parse_people(&r.body), r.cost_usd))
}

async fn find_buying_group(ctx: &JobCtx<'_>) -> Result<Done, E> {
    // A company's own ABM finds missing roles from its Buying groups panel (price first): not this older store.
    if is_own(ctx).await? {
        return Err(in_abm("Buying groups › Find the missing roles"));
    }
    let want: Option<Vec<String>> = ctx.input["accounts"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect());
    let accounts: Vec<Value> = vals(ctx, "abm.ACCOUNTS")
        .await?
        .into_iter()
        .filter(|a| {
            want.as_ref()
                .is_none_or(|w| a["id"].as_str().is_some_and(|i| w.iter().any(|x| x == i)))
        })
        .collect();
    let people = vals(ctx, "abm.PEOPLE").await?;
    let mut usd = 0.0;
    let mut add: Vec<Rec> = vec![];
    for a in &accounts {
        for role in ROLES.iter().filter(|r| {
            !people
                .iter()
                .any(|p| js::strict_eq(&p["account"], &a["id"]) && p["role"] == **r)
        }) {
            let (found, cost) = find_people(ctx, &tv(a, "domain"), role).await?;
            usd += cost;
            if let Some((name, title)) = found.into_iter().next() {
                let id = format!(
                    "f-{}-{}",
                    tv(a, "id"),
                    role.split_whitespace()
                        .collect::<Vec<_>>()
                        .join("-")
                        .to_lowercase()
                );
                add.push(Rec {
                    key: id.clone(),
                    doc: json!({ "value": { "id": id, "name": name, "title": title, "role": role, "account": a["id"],
                        "touch": "Not touched yet", "source": "Found by ABM", "email": "none" } }),
                    sort: (people.len() + add.len()) as i32,
                });
            }
        }
    }
    put(ctx, "abm", "abm.PEOPLE", &add).await?;
    Ok(Done {
        note: format!(
            "Buying groups: {} people found across {} accounts",
            add.len(),
            accounts.len()
        ),
        cost_usd: usd,
        provider: Some(
            if usd != 0.0 {
                "People search"
            } else {
                "Recorded answers"
            }
            .into(),
        ),
        progress: json!({ "found": add.len(), "price": format!("${} when live", js::to_fixed(add.len() as f64 * 0.4, 2)) }),
    })
}

/* ------------------------------------------------------------------ Ads › Protect my brand name */

const NEED_DATA_KEY: &str = "Add your data key first: Settings › Where data comes from.";
/// Where a Google search's ads come from: the cheapest first, a backup when it fails or finds no ads block.
struct Source {
    endpoint: &'static str,
    name: &'static str,
    max: f64,
}
const SOURCES: [Source; 2] = [
    Source {
        endpoint: "litescrape.google.serp.ads",
        name: "Litescrape",
        max: 0.005,
    },
    Source {
        endpoint: "serpapi.x.google-ads",
        name: "SerpApi",
        max: 0.03,
    },
];
fn source_query(
    endpoint: &str,
    brand: &str,
    at: &gtm_areas::market::Place,
) -> Vec<(&'static str, String)> {
    if endpoint == "litescrape.google.serp.ads" {
        vec![
            ("q", brand.into()),
            ("location", at.name.into()),
            ("hl", at.lang.into()),
            ("device", "desktop".into()),
        ]
    } else {
        vec![
            ("engine", "google_ads".into()),
            ("q", brand.into()),
            ("location", at.name.into()),
            ("gl", at.code.into()),
            ("hl", at.lang.into()),
        ]
    }
}

/// The ads on a Google results page, from either source's shape (ads, top_ads, bottom_ads), without your own.
fn ads_of(body: &Value, own: &str) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for a in ["ads", "top_ads", "bottom_ads"]
        .iter()
        .flat_map(|k| body[*k].as_array().cloned().unwrap_or_default())
    {
        let pick = |ks: &[&str]| {
            ks.iter()
                .map(|k| &a[*k])
                .find(|v| !v.is_null())
                .map_or_else(String::new, js::string)
        };
        let link = pick(&["link", "tracking_link", "displayed_link"]);
        let shown = pick(&["displayed_link", "source"]);
        let shown = if shown.is_empty() {
            link.clone()
        } else {
            shown
        };
        let head = shown
            .split(|c: char| js::is_ws(c) || c == '›')
            .next()
            .unwrap_or("");
        let mut domain = gtm_areas::search::tracking::host_of(head);
        if domain.is_empty() {
            domain = gtm_areas::search::tracking::host_of(&link);
        }
        if domain.is_empty() || domain == own || out.iter().any(|x| x["domain"] == domain.as_str())
        {
            continue;
        }
        out.push(json!({ "domain": domain, "title": pick(&["title"]), "link": link }));
    }
    out
}

/// The company's data key (its own, else ours only when shared): the app's `tregTokenFor`.
async fn data_token(ctx: &JobCtx<'_>) -> Option<String> {
    if let Some(k) = client_secret(&ctx.api.db, &ctx.company, "key:treg").await {
        return Some(k);
    }
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    env("TREG_TOKEN").filter(|_| env("TREG_SHARED").as_deref() == Some("yes"))
}

/// One Google search for the company's name: whose ads show (the app's `checkNow`, for the weekly schedule).
async fn brand_check(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let co = &ctx.company;
    let (_, brand, site) = gtm_areas::competitors::research::domains_of(&ctx.api.comp, co)
        .await
        .map_err(e)?;
    if brand.is_empty() {
        return Err("Add your company name in Company first".into());
    }
    let place = gtm_areas::market::company(db, co).await?;
    let mut tried: Vec<Value> = vec![];
    let mut ads: Vec<Value> = vec![];
    let mut usd = 0.0;
    let day = js::slice(&gtm_areas::b::now_iso(), 10);
    let token = data_token(ctx).await;
    // Held before any paid search: the check's price is reserved for this job (refused
    // when its plan can't spend it); each search holds its own ceiling through the spending guard as part of it.
    let reference = format!("brand:{day}");
    let hold = gtm_engine::ledger::reserve(
        db,
        gtm_engine::ledger::Reserve {
            company: co,
            user: "schedule",
            agent: "ads",
            action_key: "ads.brand_check",
            units: 1.0,
            reference: &reference,
            credits: None,
            why: "schedule",
        },
        ctx.api.ads.credits,
    )
    .await
    .map_err(e)?;
    for s in &SOURCES {
        let r = match (&token, ctx.api.abm.providers.as_ref()) {
            (None, _) => Err(NEED_DATA_KEY.to_owned()),
            (Some(_), None) => Err("data calls are off on this server".to_owned()),
            (Some(_), Some(p)) => {
                let mut o = gtm_providers::CallOptions::new(
                    co.as_str(),
                    format!("brand:{}:{brand}:{day}", s.endpoint),
                );
                o.method = reqwest::Method::GET;
                o.query = source_query(s.endpoint, &brand, &place)
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v))
                    .collect();
                o.max_cost_usd = Some(s.max);
                o.timeout = std::time::Duration::from_millis(95_000);
                let mut attempts = gtm_providers::Attempts::default();
                p.call(
                    s.endpoint,
                    &json!({}),
                    &o,
                    &mut attempts,
                    chrono::Utc::now().timestamp_millis(),
                )
                .await
                .map_err(|x| x.0)
            }
        };
        match r {
            Err(m) => tried.push(
                json!({ "source": s.name, "ok": false, "usd": 0, "note": js::slice(&m, 80) }),
            ),
            Ok(r) => {
                usd += r.cost_usd;
                let ok = (200..300).contains(&r.status) && !r.treg_error;
                let has_block = ok
                    && ["ads", "top_ads", "organic_results"]
                        .iter()
                        .any(|k| r.body[*k].is_array());
                let mut t = json!({ "source": s.name, "ok": has_block, "usd": r.cost_usd });
                if !has_block {
                    t["note"] = json!(if ok {
                        "No results page came back"
                    } else {
                        "Didn't answer"
                    });
                }
                tried.push(t);
                if has_block {
                    ads = ads_of(&r.body, &gtm_areas::search::tracking::host_of(&site));
                    break;
                }
            }
        }
    }
    if !tried.iter().any(|t| t["ok"] == true) {
        // Only the check's own hold goes back: a search that was charged stays counted.
        let _ = gtm_engine::ledger::refund(db, &hold.id.to_string()).await;
        return Err("Google's results didn't come back from any source. Nothing was charged for the failed tries.".into());
    }
    let who: Vec<String> = ads.iter().map(|a| js::string(&a["domain"])).collect();
    let note = format!(
        "Who bids on “{brand}”: {}",
        if who.is_empty() {
            "no ads".to_owned()
        } else {
            who.join(", ")
        }
    );
    gtm_engine::ledger::settle(
        db,
        &hold.id.to_string(),
        usd,
        None,
        Some(&note),
        None,
        ctx.api.ads.credits,
    )
    .await
    .map_err(e)?;
    let at = gtm_areas::b::now_iso();
    let check = json!({ "at": at, "query": brand, "country": place.name, "ads": ads, "tried": tried, "usd": usd });
    let doc: Value = sqlx::query_scalar(
        "select doc from company_state where company_id = $1::uuid and key = 'ads_brand'",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .map_err(e)?
    .unwrap_or(json!({}));
    let mut d = doc.as_object().cloned().unwrap_or_default();
    let mut checks = vec![check];
    checks.extend(
        d.get("checks")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    );
    checks.truncate(12);
    d.insert("checks".into(), Value::Array(checks));
    sqlx::query("insert into company_state (company_id, key, doc) values ($1::uuid, 'ads_brand', $2::jsonb) on conflict (company_id, key) do update set doc = excluded.doc, updated_at = now()")
        .bind(co)
        .bind(gtm_areas::wh::store::stringify(&Value::Object(d)))
        .execute(db)
        .await
        .map_err(e)?;
    gtm_areas::ads::brand_watch::weekly_from_here(db, co, chrono::Utc::now().timestamp_millis())
        .await
        .map_err(e)?;
    if !who.is_empty() {
        let title = format!(
            "{} {} on “{brand}”",
            if who.len() == 1 {
                who[0].clone()
            } else {
                format!("{} companies", who.len())
            },
            if who.len() == 1 { "bids" } else { "bid" }
        );
        let _ = sqlx::query("insert into needs_attention (company_id, id, agent, grp, title, sub) values ($1::uuid, $2, 'ads', 'needs', $3, $4)
             on conflict (company_id, id) do update set title = excluded.title, sub = excluded.sub, grp = 'needs'")
            .bind(co)
            .bind(format!("ads.brand.{}", js::slice(&at, 10)))
            .bind(title)
            .bind(format!("Their ads show above you on a search for your name: {}", who.join(", ")))
            .execute(db)
            .await;
    }
    let ok: Vec<String> = tried
        .iter()
        .filter(|t| t["ok"] == true)
        .map(|t| js::string(&t["source"]))
        .collect();
    Ok(Done {
        note: format!(
            "Who bids on your name: {}",
            if who.is_empty() {
                "no ads".to_owned()
            } else {
                who.join(", ")
            }
        ),
        cost_usd: usd,
        provider: Some(if ok.is_empty() {
            "Google search".to_owned()
        } else {
            ok.join(", ")
        }),
        progress: json!({}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn people_stand_in_is_the_apps() {
        // node: [..."x"].reduce((n, c) => (n * 33 + c.charCodeAt(0)) >>> 0, 5381)
        assert_eq!(h33(""), 5381);
        assert_eq!(h33("a"), 5381 * 33 + 97);
        let p = parse_people(&people_fixture("acme.com", "Champion"));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].1, "Head of Legal Operations");
    }
    #[test]
    fn ads_skip_our_own_and_repeats() {
        let b = json!({ "ads": [{ "displayed_link": "www.rival.com › pricing", "title": "R" }, { "link": "https://rival.com/x" }, { "link": "https://own.com" }] });
        let a = ads_of(&b, "own.com");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0]["domain"], "rival.com");
    }
    #[test]
    fn the_brand_check_asks_google_in_the_companys_own_country() {
        let de = gtm_areas::market::place("Germany", "").expect("Germany");
        for s in &SOURCES {
            let q = source_query(s.endpoint, "Lark", &de);
            assert!(
                q.contains(&("location", "Germany".into())) && q.contains(&("hl", "de".into())),
                "{q:?}"
            );
        }
        assert!(
            gtm_areas::market::place("", "").is_err(),
            "no country: it asks, never the US"
        );
    }
}
