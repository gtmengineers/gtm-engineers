//! Instantly adapter (Node `sender/instantly.ts`), from Instantly's API v2 reference. Auth: a Bearer API key the
//! customer makes in Instantly. 429s wait and retry a few times; 401/403 and other failures say so in the customer's
//! words.

use super::{
    CampaignSpec, FoundLead, Mailbox, Out, PushResult, ReceivedEmail, Reply, SenderEvent,
    SenderLead, enc,
};
use crate::outbound::{Error, Result, say};
use crate::toolkit::js;
use serde_json::{Map, Value, json};

/// Campaign status (their enum) → our words.
fn status_word(s: &str) -> Option<&'static str> {
    Some(match s {
        "0" => "Draft",
        "1" | "4" => "Active",
        "2" => "Paused",
        "3" => "Completed",
        "-1" => "Mailboxes need attention",
        "-2" => "Paused by bounce protection",
        "-99" => "Suspended",
        _ => return None,
    })
}

/// Instantly accepts 102 named zones; common ones map to their nearest listed twin.
pub fn instantly_timezone(tz: &str) -> String {
    match tz {
        "America/New_York" | "America/Toronto" | "US/Eastern" => "America/Detroit",
        "America/Denver" => "America/Boise",
        "America/Phoenix" => "America/Creston",
        "America/Los_Angeles" | "America/Vancouver" => "America/Dawson",
        "Europe/London" | "Europe/Dublin" | "Europe/Lisbon" => "Europe/Isle_of_Man",
        "Europe/Berlin" | "Europe/Paris" | "Europe/Amsterdam" | "Europe/Madrid" | "Europe/Rome"
        | "Europe/Stockholm" => "Europe/Belgrade",
        "Asia/Calcutta" => "Asia/Kolkata",
        "Asia/Singapore" => "Asia/Brunei",
        "Asia/Shanghai" => "Asia/Hong_Kong",
        "Australia/Sydney" => "Australia/Melbourne",
        other => other,
    }
    .to_owned()
}

/// The zones Instantly takes, from its API reference.
const ZONES: [&str; 102] = [
    "Etc/GMT+12",
    "Etc/GMT+11",
    "Etc/GMT+10",
    "America/Anchorage",
    "America/Dawson",
    "America/Creston",
    "America/Chihuahua",
    "America/Boise",
    "America/Belize",
    "America/Chicago",
    "America/Bahia_Banderas",
    "America/Regina",
    "America/Bogota",
    "America/Detroit",
    "America/Indiana/Marengo",
    "America/Caracas",
    "America/Asuncion",
    "America/Glace_Bay",
    "America/Campo_Grande",
    "America/Anguilla",
    "America/Santiago",
    "America/St_Johns",
    "America/Sao_Paulo",
    "America/Argentina/La_Rioja",
    "America/Araguaina",
    "America/Godthab",
    "America/Montevideo",
    "America/Bahia",
    "America/Noronha",
    "America/Scoresbysund",
    "Atlantic/Cape_Verde",
    "Africa/Casablanca",
    "America/Danmarkshavn",
    "Europe/Isle_of_Man",
    "Atlantic/Canary",
    "Africa/Abidjan",
    "Arctic/Longyearbyen",
    "Europe/Belgrade",
    "Africa/Ceuta",
    "Europe/Sarajevo",
    "Africa/Algiers",
    "Africa/Windhoek",
    "Asia/Nicosia",
    "Asia/Beirut",
    "Africa/Cairo",
    "Asia/Damascus",
    "Europe/Bucharest",
    "Africa/Blantyre",
    "Europe/Helsinki",
    "Europe/Istanbul",
    "Asia/Jerusalem",
    "Africa/Tripoli",
    "Asia/Amman",
    "Asia/Baghdad",
    "Europe/Kaliningrad",
    "Asia/Aden",
    "Africa/Addis_Ababa",
    "Europe/Kirov",
    "Europe/Astrakhan",
    "Asia/Tehran",
    "Asia/Dubai",
    "Asia/Baku",
    "Indian/Mahe",
    "Asia/Tbilisi",
    "Asia/Yerevan",
    "Asia/Kabul",
    "Antarctica/Mawson",
    "Asia/Yekaterinburg",
    "Asia/Karachi",
    "Asia/Kolkata",
    "Asia/Colombo",
    "Asia/Kathmandu",
    "Antarctica/Vostok",
    "Asia/Dhaka",
    "Asia/Rangoon",
    "Antarctica/Davis",
    "Asia/Novokuznetsk",
    "Asia/Hong_Kong",
    "Asia/Krasnoyarsk",
    "Asia/Brunei",
    "Australia/Perth",
    "Asia/Taipei",
    "Asia/Choibalsan",
    "Asia/Irkutsk",
    "Asia/Dili",
    "Asia/Pyongyang",
    "Australia/Adelaide",
    "Australia/Darwin",
    "Australia/Brisbane",
    "Australia/Melbourne",
    "Antarctica/DumontDUrville",
    "Australia/Currie",
    "Asia/Chita",
    "Antarctica/Macquarie",
    "Asia/Sakhalin",
    "Pacific/Auckland",
    "Etc/GMT-12",
    "Pacific/Fiji",
    "Asia/Anadyr",
    "Asia/Kamchatka",
    "Etc/GMT-13",
    "Pacific/Apia",
];

/// A zone's offset from UTC in seconds, now and through the coming year.
fn offsets(tz: &str, now: i64) -> Option<Vec<i32>> {
    let z = jiff::tz::TimeZone::get(tz).ok()?;
    (0..52)
        .map(|w| {
            jiff::Timestamp::from_second(now + w * 7 * 86_400)
                .ok()
                .map(|t| z.to_offset(t).seconds())
        })
        .collect()
}
/// `09:00` moved by whole or part hours; None past either end of the day.
fn shift(t: &str, secs: i32) -> Option<String> {
    let (h, m) = t.split_once(':')?;
    let at = h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()? + secs / 60;
    (0..24 * 60)
        .contains(&at)
        .then(|| format!("{:02}:{:02}", at / 60, at % 60))
}
/// The company's zone and hours in the zones Instantly takes: the same zone, its twin, or (US Pacific in winter has
/// none) the nearest one with the hours moved so emails still go at the company's own time today.
pub fn instantly_hours(tz: &str, from: &str, to: &str, now: i64) -> (String, String, String) {
    let named = instantly_timezone(tz);
    let Some(mine) = offsets(tz, now) else {
        return (named, from.into(), to.into());
    };
    let twin = |z: &str| offsets(z, now).is_some_and(|o| o == mine);
    let same = ZONES.contains(&named.as_str()) && twin(&named);
    let zone = if same {
        Some(named.as_str())
    } else {
        ZONES.iter().copied().find(|z| twin(z))
    };
    if let Some(z) = zone {
        return (z.to_owned(), from.into(), to.into());
    }
    let mut near: Vec<(i32, &str)> = ZONES
        .iter()
        .filter_map(|z| offsets(z, now).map(|o| (o[0] - mine[0], *z)))
        .collect();
    // The smallest move, and Instantly's usual stand-in when it ties.
    near.sort_by_key(|(d, z)| (d.abs(), *z != named));
    for (d, z) in near {
        if let (Some(f), Some(t)) = (shift(from, d), shift(to, d)) {
            return (z.to_owned(), f, t);
        }
    }
    (named, from.into(), to.into())
}

/// The campaign body we send: our default settings, each visible and changeable.
pub fn campaign_body(spec: &CampaignSpec) -> Value {
    let days = spec.days.clone().unwrap_or_else(|| vec![1, 2, 3, 4, 5]);
    let steps = spec.steps.clone().unwrap_or_else(|| {
        vec![
            ("{{subject}}".into(), "{{body}}".into(), 3),
            (String::new(), "{{followup}}".into(), 0),
        ]
    });
    let mut sched = Map::new();
    if let Some(d) = &spec.start_date {
        sched.insert("start_date".into(), json!(d));
    }
    let (from, to) = spec
        .hours
        .clone()
        .unwrap_or_else(|| ("08:00".into(), "17:00".into()));
    let (zone, from, to) =
        instantly_hours(&spec.timezone, &from, &to, chrono::Utc::now().timestamp());
    let day_map: Map<String, Value> = (0..7)
        .map(|d| (d.to_string(), json!(days.contains(&d))))
        .collect();
    sched.insert(
        "schedules".into(),
        json!([{ "name": "Weekdays", "timing": { "from": from, "to": to }, "days": day_map, "timezone": zone }]),
    );
    let mut o = Map::new();
    o.insert("name".into(), json!(spec.name));
    o.insert("campaign_schedule".into(), Value::Object(sched));
    o.insert(
        "sequences".into(),
        json!([{ "steps": steps.iter().map(|(s, b, d)| json!({ "type": "email", "delay": d, "delay_unit": "days", "variants": [{ "subject": s, "body": b }] })).collect::<Vec<_>>() }]),
    );
    o.insert("email_list".into(), json!(spec.mailboxes));
    if let Some(l) = spec.daily_limit.filter(|l| *l != 0) {
        o.insert("daily_limit".into(), json!(l));
    }
    for (k, v) in [
        ("text_only", json!(true)),
        ("first_email_text_only", json!(true)),
        ("open_tracking", json!(false)),
        ("link_tracking", json!(false)),
        ("stop_on_reply", json!(true)),
        ("stop_for_company", json!(true)),
        ("stop_on_auto_reply", json!(false)),
        ("prioritize_new_leads", json!(true)),
        ("allow_risky_contacts", json!(false)),
        ("disable_bounce_protect", json!(false)),
        ("insert_unsubscribe_header", json!(spec.unsubscribe_header)),
        ("email_gap", json!(9)),
        ("random_wait_max", json!(7)),
    ] {
        o.insert(k.into(), v);
    }
    Value::Object(o)
}

/// Webhook event types → our words.
fn kind_of(t: &str) -> &'static str {
    match t {
        "email_sent" => "sent",
        "reply_received" => "reply",
        "email_bounced" => "bounce",
        "lead_unsubscribed" => "opt_out",
        "lead_out_of_office" => "auto_reply",
        "account_error" => "account_error",
        "campaign_completed" => "campaign_done",
        "lead_interested"
        | "lead_not_interested"
        | "lead_neutral"
        | "lead_meeting_booked"
        | "lead_meeting_completed"
        | "lead_closed"
        | "lead_wrong_person"
        | "lead_no_show" => "interest",
        _ => "other",
    }
}

/// `String(x ?? "")`.
fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}

/// Same id for the same event whether it came by webhook or by the backup poll (both carry the same payload).
pub fn event_key(b: &Value) -> String {
    use sha1::Digest;
    let lead = if b["lead_email"].is_null() {
        &b["email"]
    } else {
        &b["lead_email"]
    };
    let raw = [
        &b["event_type"],
        &b["timestamp"],
        &b["campaign_id"],
        lead,
        &b["email_id"],
        &b["step"],
    ]
    .iter()
    .map(|x| sv(x))
    .collect::<Vec<_>>()
    .join("|");
    let h = sha1::Sha1::digest(raw.as_bytes());
    hex::encode(h)[..24].to_owned()
}

/// Node `num`: undefined, null, "" or not a number → null.
fn num(x: &Value) -> Option<f64> {
    if x.is_null() || x.as_str() == Some("") {
        return None;
    }
    let n = js::to_number(x);
    (!n.is_nan()).then_some(n)
}

pub fn parse_event(b: &Value) -> SenderEvent {
    let lead = if b["lead_email"].is_null() {
        &b["email"]
    } else {
        &b["lead_email"]
    };
    let mailbox = if b["email_account"].is_null() {
        &b["eaccount"]
    } else {
        &b["email_account"]
    };
    SenderEvent {
        external_id: Some(event_key(b)),
        kind: kind_of(&sv(&b["event_type"])).into(),
        campaign_id: js::truthy(&b["campaign_id"]).then(|| js::string(&b["campaign_id"])),
        email: js::truthy(lead).then(|| js::string(lead).to_lowercase()),
        mailbox: (!mailbox.is_null()).then(|| js::string(mailbox)),
        step: num(&b["step"]),
        variant: num(&b["variant"]),
        at: if b["timestamp"].is_null() {
            chrono::Utc::now()
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string()
        } else {
            js::string(&b["timestamp"])
        },
        payload: if b.is_null() { json!({}) } else { b.clone() },
    }
}

fn esc_html(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
/// Plain text → the html Instantly delivers: line breaks as <br/>.
pub fn to_html(t: &str) -> String {
    esc_html(t).replace("\r\n", "<br/>").replace('\n', "<br/>")
}

#[derive(Clone)]
pub struct Instantly {
    key: String,
    base: String,
    retry_ms: u64,
    http: reqwest::Client,
}

impl Instantly {
    pub fn new(key: &str, o: &Out) -> Self {
        Self {
            key: key.to_owned(),
            base: o.instantly_base.trim_end_matches('/').to_owned(),
            retry_ms: o.retry_ms,
            http: gtm_providers::http(),
        }
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        query: &[(&str, String)],
    ) -> Result<Value> {
        let qs: Vec<(&str, &String)> = query
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (*k, v))
            .collect();
        let mut url = format!("{}{path}", self.base);
        if !qs.is_empty() {
            url.push('?');
            url.push_str(
                &url::form_urlencoded::Serializer::new(String::new())
                    .extend_pairs(qs)
                    .finish(),
            );
        }
        let mut attempt = 0u32;
        loop {
            let mut rq = self
                .http
                .request(method.clone(), &url)
                .header("authorization", format!("Bearer {}", self.key))
                .timeout(std::time::Duration::from_secs(60));
            if let Some(b) = body {
                rq = rq.json(b);
            }
            // A change whose answer is lost may have gone through; one that never connected did not.
            let reads = method == reqwest::Method::GET || path == "/leads/list";
            let res = rq.send().await.map_err(|e| {
                Error::Say(if reads || e.is_connect() {
                    "fetch failed".into()
                } else {
                    super::super::goes::no_answer("Instantly", "")
                })
            })?;
            let st = res.status().as_u16();
            // 429 = slow down: wait and try again, a few times.
            if st == 429 && attempt < 4 {
                let after = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0)
                    * 1000;
                let wait = if after > 0 {
                    after
                } else {
                    self.retry_ms * 2u64.pow(attempt)
                };
                tokio::time::sleep(std::time::Duration::from_millis(wait.min(30_000))).await;
                attempt += 1;
                continue;
            }
            let text = match res.text().await {
                Ok(t) => t,
                Err(_) if !reads => {
                    return say(super::super::goes::no_answer("Instantly", ""));
                }
                Err(_) => String::new(),
            };
            let j: Value = if text.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&text).unwrap_or_else(|_| json!({ "message": text }))
            };
            if st == 401 || st == 403 {
                return say(
                    "Instantly didn't accept this API key. Make a new key in Instantly › Settings › Integrations › API, with all scopes, and paste it again.",
                );
            }
            if !(200..300).contains(&st) {
                let m = if !j["message"].is_null() {
                    sv(&j["message"])
                } else if !j["error"].is_null() {
                    sv(&j["error"])
                } else {
                    st.to_string()
                };
                let m = js::slice(&m, 200);
                if !reads && (st >= 500 || st == 408) {
                    return say(super::super::goes::no_answer("Instantly", &m));
                }
                return say(format!("Instantly said: {m}"));
            }
            return Ok(j);
        }
    }

    /// Their lists page with next_starting_after; we stop at `max` items.
    async fn all(&self, path: &str, query: &[(&str, String)], max: usize) -> Result<Vec<Value>> {
        let mut out = vec![];
        let mut after: Option<String> = None;
        loop {
            let mut q: Vec<(&str, String)> = query.to_vec();
            q.push(("limit", "100".into()));
            if let Some(a) = &after {
                q.push(("starting_after", a.clone()));
            }
            let j = self.call(reqwest::Method::GET, path, None, &q).await?;
            out.extend(j["items"].as_array().cloned().unwrap_or_default());
            after = j["next_starting_after"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            if after.is_none() || out.len() >= max {
                break;
            }
        }
        out.truncate(max);
        Ok(out)
    }

    pub async fn post_empty(&self, path: &str) -> Result<()> {
        self.call(reqwest::Method::POST, path, Some(&json!({})), &[])
            .await?;
        Ok(())
    }

    pub async fn check(&self) -> Result<(String, usize, usize)> {
        let ws = self
            .call(reqwest::Method::GET, "/workspaces/current", None, &[])
            .await?;
        let boxes = self.all("/accounts", &[], 5000).await?;
        let camps = self.all("/campaigns", &[], 1000).await?;
        let name = if ws["name"].is_null() {
            "Instantly".into()
        } else {
            sv(&ws["name"])
        };
        Ok((name, boxes.len(), camps.len()))
    }

    pub async fn mailboxes(&self) -> Result<Vec<Mailbox>> {
        Ok(self
            .all("/accounts", &[], 5000)
            .await?
            .iter()
            .map(|a| {
                let st = &a["status"];
                let w = &a["warmup_status"];
                let n = |v: &Value| v.as_f64();
                Mailbox {
                    email: sv(&a["email"]),
                    status: match n(st) {
                        Some(1.) => "Active".into(),
                        Some(2.) => "Paused".into(),
                        Some(x) if x < 0. => "Needs attention".into(),
                        _ => sv(st),
                    },
                    warmup: match n(w) {
                        Some(1.) => "On".into(),
                        Some(0.) => "Off".into(),
                        Some(x) if x < 0. => "Problem".into(),
                        _ => sv(w),
                    },
                    daily_limit: num(&a["daily_limit"]),
                }
            })
            .collect())
    }

    pub async fn find_lead(&self, email: &str) -> Result<Option<FoundLead>> {
        let j = self
            .call(
                reqwest::Method::POST,
                "/leads/list",
                Some(&json!({ "contacts": [email], "limit": 1 })),
                &[],
            )
            .await?;
        let Some(l) = j["items"].as_array().and_then(|a| a.first()) else {
            return Ok(None);
        };
        Ok(Some(FoundLead {
            id: sv(&l["id"]),
            status: (!l["status"].is_null()).then(|| js::string(&l["status"])),
            campaign: l["campaign"].as_str().map(str::to_owned),
        }))
    }

    pub async fn update_lead(&self, id: &str, fields: &Value) -> Result<()> {
        self.call(
            reqwest::Method::PATCH,
            &format!("/leads/{}", enc(id)),
            Some(fields),
            &[],
        )
        .await?;
        Ok(())
    }

    pub async fn campaigns(&self) -> Result<Vec<Value>> {
        Ok(self
            .all("/campaigns", &[], 1000)
            .await?
            .iter()
            .map(|c| {
                let st = sv(&c["status"]);
                let active = c["status"].as_f64().is_some_and(|x| x == 1. || x == 4.);
                json!({
                    "id": sv(&c["id"]),
                    "name": if c["name"].is_null() { sv(&c["id"]) } else { sv(&c["name"]) },
                    "status": status_word(&st).map(str::to_owned).unwrap_or(st),
                    "active": active,
                })
            })
            .collect())
    }

    pub async fn create_campaign(&self, spec: &CampaignSpec) -> Result<(String, String)> {
        let body = campaign_body(spec);
        let c = self
            .call(reqwest::Method::POST, "/campaigns", Some(&body), &[])
            .await?;
        Ok((
            sv(&c["id"]),
            if c["name"].is_null() {
                spec.name.clone()
            } else {
                sv(&c["name"])
            },
        ))
    }

    pub async fn add_leads(&self, campaign: &str, leads: &[SenderLead]) -> Result<PushResult> {
        let mut out = PushResult::default();
        for (i, batch) in leads.chunks(1000).enumerate() {
            let list: Vec<Value> = batch
                .iter()
                .map(|l| {
                    let mut o = Map::new();
                    o.insert("email".into(), json!(l.email));
                    for (k, v) in [
                        ("first_name", &l.first_name),
                        ("last_name", &l.last_name),
                        ("company_name", &l.company_name),
                        ("website", &l.website),
                        ("job_title", &l.job_title),
                        ("personalization", &l.personalization),
                    ] {
                        if let Some(v) = v {
                            o.insert(k.into(), json!(v));
                        }
                    }
                    if !l.custom.is_empty() {
                        // Custom variables that hold a whole email keep their line breaks as <br/>.
                        let c: Map<String, Value> = l
                            .custom
                            .iter()
                            .map(|(k, v)| {
                                (
                                    k.clone(),
                                    json!(if v.contains('\n') {
                                        to_html(v)
                                    } else {
                                        v.clone()
                                    }),
                                )
                            })
                            .collect();
                        o.insert("custom_variables".into(), Value::Object(c));
                    }
                    Value::Object(o)
                })
                .collect();
            let j = self
                .call(
                    reqwest::Method::POST,
                    "/leads/add",
                    Some(&json!({ "campaign_id": campaign, "skip_if_in_workspace": true, "verify_leads_on_import": false, "leads": list })),
                    &[],
                )
                .await
                // Some of them went already: not a plain no.
                .map_err(|e| {
                    if i == 0 {
                        e
                    } else {
                        Error::Say(super::super::goes::no_answer("Instantly", &format!("some people were added, then: {e}")))
                    }
                })?;
            let n = |k: &str| js::to_number(&j[k]).max(0.) as usize;
            let n = |k: &str| if j[k].is_null() { 0 } else { n(k) };
            out.added += n("leads_uploaded");
            out.skipped[0] += n("in_blocklist");
            out.skipped[1] += n("skipped_count") + n("duplicated_leads");
            out.skipped[2] += n("invalid_email_count");
            out.skipped[3] += n("duplicate_email_count");
            for c in j["created_leads"].as_array().into_iter().flatten() {
                let em = if c["email"].is_null() {
                    c["index"]
                        .as_u64()
                        .and_then(|i| batch.get(i as usize))
                        .map(|l| l.email.clone())
                        .unwrap_or_default()
                } else {
                    sv(&c["email"])
                }
                .to_lowercase();
                if !em.is_empty() && js::truthy(&c["id"]) {
                    out.ids.insert(em, sv(&c["id"]));
                }
            }
        }
        Ok(out)
    }

    pub async fn block(&self, values: &[String]) -> Result<usize> {
        let mut clean: Vec<String> = vec![];
        for v in values {
            let v = js::trim(v).to_lowercase();
            if !v.is_empty() && !clean.contains(&v) {
                clean.push(v);
            }
        }
        for c in clean.chunks(1000) {
            self.call(
                reqwest::Method::POST,
                "/block-lists-entries/bulk-create",
                Some(&json!({ "bl_values": c })),
                &[],
            )
            .await?;
        }
        Ok(clean.len())
    }

    pub async fn ensure_webhook(&self, url: &str, secret: &str) -> Result<&'static str> {
        let hooks = self.all("/webhooks", &[], 200).await?;
        if hooks.iter().any(|h| h["target_hook_url"] == url) {
            return Ok("exists");
        }
        self.call(
            reqwest::Method::POST,
            "/webhooks",
            Some(&json!({ "name": "GTM Engineers", "target_hook_url": url, "event_type": "all_events", "headers": { "x-gtm-secret": secret } })),
            &[],
        )
        .await?;
        Ok("created")
    }

    pub async fn recent_events(&self, since: &str) -> Result<Vec<SenderEvent>> {
        Ok(self
            .all("/webhook-events", &[("from", since.to_owned())], 5000)
            .await?
            .iter()
            .map(|it| {
                parse_event(if it["payload"].is_null() {
                    &Value::Null
                } else {
                    &it["payload"]
                })
            })
            .collect())
    }

    pub async fn received(
        &self,
        since: Option<&str>,
        lead: Option<&str>,
    ) -> Result<Vec<ReceivedEmail>> {
        let mut q = vec![
            ("email_type", "received".to_owned()),
            ("latest_of_thread", "true".to_owned()),
        ];
        if let Some(s) = since.filter(|s| !s.is_empty()) {
            q.push(("min_timestamp_created", s.to_owned()));
        }
        if let Some(l) = lead.filter(|s| !s.is_empty()) {
            q.push(("lead", l.to_owned()));
        }
        let items = self.all("/emails", &q, 2000).await?;
        let or = |a: &Value, b: &Value| if a.is_null() { sv(b) } else { sv(a) };
        Ok(items
            .iter()
            .map(|e| ReceivedEmail {
                id: sv(&e["id"]),
                thread_id: e["thread_id"].as_str().map(str::to_owned),
                mailbox: sv(&e["eaccount"]),
                from: or(&e["lead"], &e["from_address_email"]).to_lowercase(),
                subject: sv(&e["subject"]),
                text: or(&e["body"]["text"], &e["content_preview"]),
                campaign_id: e["campaign_id"].as_str().map(str::to_owned),
                at: if e["timestamp_email"].is_null() && e["timestamp_created"].is_null() {
                    chrono::Utc::now()
                        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                        .to_string()
                } else {
                    or(&e["timestamp_email"], &e["timestamp_created"])
                },
                auto_reply: js::to_number(&e["is_auto_reply"]) == 1.,
                interest: (!e["ai_interest_value"].is_null())
                    .then(|| e["ai_interest_value"].clone()),
            })
            .collect())
    }

    pub async fn reply(&self, r: &Reply) -> Result<Option<String>> {
        let mut b = Map::new();
        b.insert("reply_to_uuid".into(), json!(r.reply_to));
        b.insert("eaccount".into(), json!(r.mailbox));
        b.insert("subject".into(), json!(r.subject));
        b.insert(
            "body".into(),
            json!({ "text": r.text, "html": to_html(&r.text) }),
        );
        if !r.cc.is_empty() {
            b.insert("cc_address_email_list".into(), json!(r.cc.join(",")));
        }
        if !r.to.is_empty() {
            b.insert("additional_recipients".into(), json!(r.to));
        }
        let j = self
            .call(
                reqwest::Method::POST,
                "/emails/reply",
                Some(&Value::Object(b)),
                &[],
            )
            .await?;
        Ok(js::truthy(&j["id"]).then(|| sv(&j["id"])))
    }

    /// Sent mail (`ue_type` 3: sent by hand or through the API, not a campaign step) since `since`, in `thread` or
    /// from `mailbox` to one of `leads`.
    pub async fn sent_in_thread(
        &self,
        thread: Option<&str>,
        mailbox: &str,
        leads: &[String],
        since: &str,
    ) -> Result<bool> {
        for lead in leads.iter().filter(|l| !l.is_empty()) {
            let q = vec![
                ("min_timestamp_created", since.to_owned()),
                ("lead", lead.clone()),
            ];
            let items = self.all("/emails", &q, 500).await?;
            if items.iter().any(|e| {
                let ours = js::to_number(&e["ue_type"]) == 3.;
                let same_thread = thread.is_some_and(|t| e["thread_id"].as_str() == Some(t));
                let same_people = sv(&e["eaccount"]).eq_ignore_ascii_case(mailbox)
                    && leads.iter().any(|l| sv(&e["lead"]).eq_ignore_ascii_case(l));
                ours && (same_thread || same_people)
            }) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub async fn set_daily_limit(&self, email: &str, limit: f64) -> Result<()> {
        self.call(
            reqwest::Method::PATCH,
            &format!("/accounts/{}", enc(email)),
            Some(&json!({ "daily_limit": js::round(limit).max(1.) as i64 })),
            &[],
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod hour_tests {
    use super::*;
    #[test]
    fn a_companys_hours_land_at_its_own_time() {
        // Jan 4 and Jul 5, 2027.
        let (winter, summer) = (1_799_020_800, 1_814_745_600);
        let h = |z: &str, now| instantly_hours(z, "09:00", "17:00", now);
        let same = |z: &str| (z.to_owned(), "09:00".to_owned(), "17:00".to_owned());
        assert_eq!(h("America/New_York", winter), same("America/Detroit"));
        assert_eq!(h("America/Chicago", winter), same("America/Chicago"));
        assert_eq!(h("America/Halifax", winter), same("America/Glace_Bay"));
        assert_eq!(h("Europe/London", winter), same("Europe/Isle_of_Man"));
        // Pacific has no twin there: Dawson is an hour ahead in winter and the same in summer.
        assert_eq!(
            h("America/Los_Angeles", winter),
            (
                "America/Dawson".to_owned(),
                "10:00".to_owned(),
                "18:00".to_owned()
            )
        );
        assert_eq!(h("America/Los_Angeles", summer), same("America/Dawson"));
        // Every zone a person can pick lands on one Instantly takes.
        for z in [
            "Asia/Tokyo",
            "Pacific/Honolulu",
            "Africa/Lagos",
            "UTC",
            "Asia/Kolkata",
            "Pacific/Chatham",
        ] {
            assert!(ZONES.contains(&h(z, winter).0.as_str()), "{z}");
        }
    }
}
