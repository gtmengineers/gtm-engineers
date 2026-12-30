//! Saving a company's set-up (the app's `pipeline/actions/setup.ts`): company facts, brand, products, styles, ICPs,
//! competitors, connections, API keys, the plan board, added agents and each agent's set-up parts, as the company's
//! records (area "frame"). A part an agent's own views read is written to that agent's records too. Keys are sealed in
//! client_secrets and never sent back: the record keeps who saved it and the last 4 characters.
use super::{AR, Cx, arr, bad, g, size, spread, str_, sv};
use gtm_areas::b::records::{self, Rec};
use gtm_areas::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// Set-up parts each agent saves, and where an agent's own views read them.
fn setup_part(id: &str) -> Option<Option<(&'static str, &'static str)>> {
    Some(match id {
        "outbound.icps" => Some(("outbound", "outbound.ICPS")),
        "abm.icp" => Some(("abm", "abm.ICPS")),
        "outbound.never" | "outbound.offers" | "outbound.sending" | "abm.scoring"
        | "abm.visits" | "abm.goal" | "linkedin.voice" | "linkedin.week" | "newsletter.setup"
        | "creatives.styles" | "pr.topics" | "pr.spokes" | "ads.setup" | "search.voice"
        | "chief.company" | "chief.welcome" | "chief.firstRun" => None,
        _ => return None,
    })
}

static SCHEME_WWW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^https?://(www\.)?").expect("re"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*").expect("re"));
/// `.replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, "").toLowerCase()`.
fn host(d: &str) -> String {
    let a = SCHEME_WWW.replace(d, "");
    PATH.replace(&a, "").to_lowercase()
}

async fn put_one(cx: &Cx<'_>, area: &str, kind: &str, v: Value) -> Result<(), sqlx::Error> {
    records::put_one(cx.db(), cx.co(), area, kind, v).await
}
async fn prev_value(cx: &Cx<'_>, kind: &str) -> Result<Map<String, Value>, sqlx::Error> {
    let r = records::of_kind(cx.db(), cx.co(), kind).await?;
    Ok(r.first()
        .and_then(|r| r.doc.get("value"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default())
}
async fn delete_rec(cx: &Cx<'_>, kind: &str, key: &str) -> Result<(), sqlx::Error> {
    records::remove(cx.db(), cx.co(), kind, key).await
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "frame.saveCompany" => save_company(cx, b).await,
        "frame.saveCompetitors" => save_competitors(cx, b).await,
        "frame.saveConnection" => {
            let c = conn(b)?;
            let key = js::string(&c["id"]);
            records::put(
                cx.db(),
                cx.co(),
                "frame",
                "frame.CONNECTIONS",
                &[Rec {
                    key,
                    doc: json!({ "value": c }),
                    sort: 0,
                }],
                false,
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "frame.removeConnection" => remove_connection(cx, b).await,
        "frame.saveKey" => save_key(cx, b).await,
        "frame.saveAdApp" => save_ad_app(cx, b).await,
        "frame.removeKey" => remove_key(cx, b).await,
        "frame.saveSetup" => {
            let id = format!("{}.{}", str_(g(b, "agent"), 40), str_(g(b, "part"), 40));
            let Some(feeds) = setup_part(&id) else {
                return Err(bad(format!("No set-up called {id}")));
            };
            let v = g(b, "value");
            if size(v) > 200_000 {
                return Err(bad("That's too much to save at once"));
            }
            put_one(cx, "frame", &format!("setup.{id}"), v.clone()).await?;
            // The company's time zone from the browser that set it up, once: its schedules run in it.
            let tz = str_(g(v, "tz"), 60);
            if id == "chief.welcome"
                && !tz.is_empty()
                && gtm_areas::competitors::sched::valid_tz(Some(&tz)) == tz
            {
                sqlx::query(
                    "update workspaces set tz = $2 where id::text = $1 and coalesce(tz, '') = ''",
                )
                .bind(cx.co())
                .bind(&tz)
                .execute(cx.db())
                .await?;
            }
            if let Some((area, kind)) = feeds {
                match arr(v) {
                    Some(rows) => records::put_list(cx.db(), cx.co(), area, kind, rows).await?,
                    None => put_one(cx, area, kind, v.clone()).await?,
                }
            }
            Ok(json!({ "ok": true }))
        }
        "frame.saveBoard" => {
            let cards: Vec<Value> = arr(g(b, "cards"))
                .map(|a| {
                    a.iter()
                        .enumerate()
                        .map(|(i, c)| {
                            let mut m = Map::new();
                            spread(&mut m, c);
                            let id = str_(g(c, "id"), 60);
                            m.insert(
                                "id".into(),
                                json!(if id.is_empty() {
                                    format!("card-{i}")
                                } else {
                                    id
                                }),
                            );
                            Value::Object(m)
                        })
                        .collect()
                })
                .unwrap_or_default();
            records::put_list(cx.db(), cx.co(), "frame", "frame.BOARD", &cards).await?;
            Ok(json!({ "ok": true }))
        }
        "frame.addCustomAgent" => {
            let mut a = Map::new();
            spread(&mut a, b);
            let ms = chrono::Utc::now().timestamp_millis();
            a.insert("id".into(), json!(format!("ca-{}", base36(ms as u64))));
            a.insert(
                "added".into(),
                json!(chrono::Utc::now().format("%Y-%m-%d").to_string()),
            );
            let a = Value::Object(a);
            if str_(&a["name"], 80).is_empty() {
                return Err(bad("Name the agent"));
            }
            // Undo after Remove brings its skill back with it.
            gtm_tools::skills::keep(cx.db(), cx.co(), &str_(&a["skill"]["slug"], 60), true).await?;
            let key = js::string(&a["id"]);
            records::put(
                cx.db(),
                cx.co(),
                "frame",
                "frame.CUSTOM_AGENTS",
                &[Rec {
                    key,
                    doc: json!({ "value": a }),
                    sort: 0,
                }],
                false,
            )
            .await?;
            Ok(a)
        }
        "frame.updateCustomAgent" => {
            let id = str_(g(b, "id"), 60);
            let all = records::of_kind(cx.db(), cx.co(), "frame.CUSTOM_AGENTS").await?;
            let Some(prev) = all
                .iter()
                .find(|r| r.key == id)
                .map(|r| r.doc.get("value").cloned().unwrap_or(Value::Null))
            else {
                return Err(bad("No added agent with that id"));
            };
            let mut m = Map::new();
            spread(&mut m, &prev);
            spread(&mut m, g(b, "patch"));
            m.insert("id".into(), json!(id));
            records::put(
                cx.db(),
                cx.co(),
                "frame",
                "frame.CUSTOM_AGENTS",
                &[Rec {
                    key: id,
                    doc: json!({ "value": m }),
                    sort: 0,
                }],
                false,
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "frame.removeCustomAgent" => {
            let id = str_(g(b, "id"), 60);
            let all = records::of_kind(cx.db(), cx.co(), "frame.CUSTOM_AGENTS").await?;
            let slug = |r: &Rec| str_(&r.doc["value"]["skill"]["slug"], 60);
            let its = all
                .iter()
                .find(|r| r.key == id)
                .map(slug)
                .unwrap_or_default();
            delete_rec(cx, "frame.CUSTOM_AGENTS", &id).await?;
            // Its skill goes with it, unless another agent works from the same one.
            if !its.is_empty() && !all.iter().any(|r| r.key != id && slug(r) == its) {
                gtm_tools::skills::keep(cx.db(), cx.co(), &its, false).await?;
            }
            Ok(json!({ "ok": true }))
        }
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

pub fn base36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

async fn save_company(cx: &Cx<'_>, b: &Value) -> AR {
    if size(b) > 200_000 {
        return Err(bad("That's too much to save at once"));
    }
    let company = g(b, "company");
    if js::truthy(company) {
        let Some(cm) = company
            .as_object()
            .cloned()
            .or_else(|| company.as_array().map(|_| Map::new()))
        else {
            // `"name" in "a string"` throws in the app.
            return Err(super::AErr::Other("company isn't an object".into()));
        };
        let mut c = prev_value(cx, "frame.COMPANY").await?;
        for k in ["name", "site", "pitch", "market", "audience"] {
            if let Some(v) = cm.get(k) {
                c.insert(k.into(), json!(str_(v, 400)));
            }
        }
        let c = Value::Object(c);
        put_one(cx, "frame", "frame.COMPANY", c.clone()).await?;
        // "Where you sell" is the country every check uses: Search's copy follows it (a region names no country, so
        // Search keeps its own).
        if let Some(p) = cm
            .get("market")
            .and_then(|m| gtm_areas::market::country(&js::string(m)))
        {
            let lang = gtm_areas::market::main_language(p.name);
            super::search_act::with_state(cx.api, cx.co(), None, false, move |e, s| {
                let now = &s["context"];
                if now["country"] == p.name && now["countryGuessed"].is_null() {
                    return Ok(Value::Null);
                }
                let mut args = vec![json!(p.name)];
                args.extend((now["country"] != p.name).then(|| json!(lang)));
                gtm_areas::b::search_act::act(e, s, "setMarket", &args)
            })
            .await?;
        }
        if js::truthy(&c["name"]) {
            sqlx::query("update workspaces set name = $2 where id = $1::uuid")
                .bind(cx.co())
                .bind(js::string(&c["name"]))
                .execute(cx.db())
                .await?;
        }
        if cm.contains_key("site") {
            let site = sv(&c["site"]);
            let d = PATH.replace(&SCHEME.replace(&site, ""), "").into_owned();
            sqlx::query("update workspaces set domain = nullif($2, '') where id = $1::uuid")
                .bind(cx.co())
                .bind(d)
                .execute(cx.db())
                .await?;
        }
    }
    // "Write in" (the language agents write the company's content in): a code, or null for the market's.
    if let Some(w) = b.as_object().and_then(|m| m.get("writeIn")) {
        gtm_areas::b::write_in::save(cx.db(), cx.co(), w.as_str()).await?;
        // Noted on the company record too, so the company view's version moves and open screens see the change.
        let mut c = prev_value(cx, "frame.COMPANY").await?;
        c.insert("writeIn".into(), w.clone());
        put_one(cx, "frame", "frame.COMPANY", Value::Object(c)).await?;
    }
    let brand = g(b, "brand");
    if js::truthy(brand) {
        let mut m = prev_value(cx, "frame.BRAND").await?;
        spread(&mut m, brand);
        put_one(cx, "frame", "frame.BRAND", Value::Object(m)).await?;
    }
    for (k, name) in [
        ("products", "PRODUCTS"),
        ("styles", "STYLES"),
        ("icps", "ICPS"),
        ("facts", "FACTS"),
    ] {
        let Some(v) = b.as_object().and_then(|m| m.get(k)) else {
            continue;
        };
        let Some(rows) = arr(v) else {
            return Err(bad(format!("{k} must be a list")));
        };
        records::put_list(cx.db(), cx.co(), "frame", &format!("frame.{name}"), rows).await?;
    }
    Ok(json!({ "ok": true }))
}

async fn save_competitors(cx: &Cx<'_>, b: &Value) -> AR {
    let rows: Vec<(String, String)> = arr(g(b, "competitors"))
        .map(|a| {
            a.iter()
                .map(|c| (str_(g(c, "name"), 120), host(&str_(g(c, "domain"), 120))))
                .filter(|(_, d)| !d.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let list: Vec<Value> = rows
        .iter()
        .map(|(n, d)| {
            json!({ "id": d, "slug": d.split('.').next().unwrap_or(""), "name": if n.is_empty() { d } else { n }, "domain": d, "shared": 0, "beats": 0, "ai": "" })
        })
        .collect();
    records::put_list(cx.db(), cx.co(), "frame", "frame.COMPETITORS", &list).await?;
    // One list: the Competitors page, Search and Claude Code read the Search workspace's list, so it gets the same
    // adds and removes. Paused ones aren't on Company profile: kept.
    let who = cx.who();
    let mut tx = cx.db().begin().await?;
    gtm_areas::b::runs::owned_in(&mut tx).await?;
    let cur: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search' for update",
    )
    .bind(cx.co())
    .fetch_optional(&mut *tx)
    .await?;
    let had = cur.is_some();
    let mut doc =
        cur.unwrap_or_else(|| json!({ "setup": "website", "competitors": [], "context": null }));
    let hostv = |d: &Value| host(&sv(d));
    let want: Vec<&str> = rows.iter().map(|(_, d)| d.as_str()).collect();
    let old = match doc.get("competitors") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => return Err(super::AErr::Other("competitors isn't a list".into())),
    };
    let mut keep: Vec<Value> = old
        .into_iter()
        .filter(|x| {
            g(x, "on") == &Value::Bool(false) || want.contains(&hostv(g(x, "domain")).as_str())
        })
        .collect();
    for (n, d) in &rows {
        if let Some(have) = keep.iter_mut().find(|x| &hostv(g(x, "domain")) == d) {
            if let Some(m) = have.as_object_mut() {
                m.insert("on".into(), json!(true));
            }
        } else {
            keep.push(
                json!({ "domain": d, "name": n, "why": "Added in Company profile", "on": true }),
            );
        }
    }
    if let Some(m) = doc.as_object_mut() {
        m.insert("competitors".into(), Value::Array(keep));
    }
    let text = gtm_areas::wh::store::stringify(&doc);
    if had {
        sqlx::query("update company_state set doc = $2::jsonb, version = version + 1, updated_at = now(), updated_by = $3 where company_id = $1 and key = 'search'")
            .bind(cx.co()).bind(&text).bind(&who).execute(&mut *tx).await?;
    } else {
        sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, $3)")
            .bind(cx.co()).bind(&text).bind(&who).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(json!({ "ok": true, "total": rows.len() }))
}

fn conn(b: &Value) -> Result<Value, super::AErr> {
    let state = g(b, "state")
        .as_str()
        .filter(|s| ["on", "off", "failing", "soon", "signedout"].contains(s));
    let (Some(state), false, false) = (
        state,
        str_(g(b, "id"), 60).is_empty(),
        str_(g(b, "tool"), 80).is_empty(),
    ) else {
        return Err(bad("A connection needs its id, tool and state"));
    };
    let mut m = Map::new();
    m.insert("id".into(), json!(str_(g(b, "id"), 60)));
    m.insert("tool".into(), json!(str_(g(b, "tool"), 80)));
    m.insert("domain".into(), json!(str_(g(b, "domain"), 120)));
    m.insert("state".into(), json!(state));
    m.insert("used".into(), json!(str_(g(b, "used"), 200)));
    if let Some(h) = g(b, "how")
        .as_str()
        .filter(|h| *h == "signin" || *h == "key")
    {
        m.insert("how".into(), json!(h));
    }
    if js::truthy(g(b, "who")) {
        m.insert("who".into(), json!(str_(g(b, "who"), 200)));
    }
    if js::truthy(g(b, "sync")) {
        m.insert("sync".into(), json!(str_(g(b, "sync"), 200)));
    }
    Ok(Value::Object(m))
}

/// Disconnect: the sign-in itself is removed where it's held (Google Ads, LinkedIn Ads, the company's own Composio,
/// a CRM's warehouse sync), then the card.
async fn remove_connection(cx: &Cx<'_>, b: &Value) -> AR {
    let id = str_(g(b, "id"), 60);
    let mut revoked: Vec<String> = Vec::new();
    let other = |e: String| super::AErr::Other(e);
    let mut google_one_click = false;
    if id == "gads" {
        google_one_click = cx.api.gads.conn.signed_in(cx.co()).await.unwrap_or(false);
    }
    if id == "gads" && !google_one_click {
        cx.api
            .gads
            .conn
            .disconnect(cx.co())
            .await
            .map_err(|e| other(e.to_string()))?;
        revoked.push("Google Ads sign-in".into());
    }
    if id == "lads" {
        cx.api
            .abm_li
            .disconnect(cx.co())
            .await
            .map_err(|e| other(e.to_string()))?;
        revoked.push("LinkedIn Ads sign-in".into());
    }
    let composio_tool = match id.as_str() {
        "gsc" => Some("search-console"),
        "gads" if google_one_click => Some("google-ads"),
        "meta-ads" => Some("meta-ads"),
        "linkedin" | "github" | "slack" | "mailchimp" | "hubspot" | "salesforce"
        | "instagram-business" | "analytics" | "calendly" | "cal-com" | "webflow" | "kit" => {
            Some(id.as_str())
        }
        _ => None,
    };
    // Revoke the account itself, on the company's own key or the shared one it was connected with: removing only the
    // badge left a usable sign-in behind. The account is looked up first, so one made from the
    // Connect button (which doesn't keep its id) is found too.
    if let Some(tool) = composio_tool {
        let svc = super::super::connections::service(cx.api);
        let _ = svc.refresh(cx.co()).await;
        let known: Option<String> = sqlx::query_scalar(
            "select status from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(cx.co())
        .bind(tool)
        .fetch_optional(cx.db())
        .await?;
        if known.is_some() {
            svc.disconnect(cx.co(), tool)
                .await
                .map_err(|e| other(e.to_string()))?;
            revoked.push(format!("{id} sign-in"));
        }
    }
    if google_one_click {
        // The ad accounts picked go with it.
        cx.api
            .gads
            .conn
            .disconnect(cx.co())
            .await
            .map_err(|e| other(e.to_string()))?;
    }
    if id == "meta-ads" {
        cx.api
            .meta
            .disconnect(cx.co())
            .await
            .map_err(|e| other(e.to_string()))?;
    }
    if let Some(source) = match id.as_str() {
        "hubspot" => Some("hubspot"),
        "zoho" => Some("zoho_crm"),
        "salesforce" => Some("salesforce"),
        _ => None,
    } {
        let _ = gtm_areas::wh::sync::disable_source(cx.db(), cx.co(), source).await;
        revoked.push(format!("{id} sign-in"));
    }
    delete_rec(cx, "frame.CONNECTIONS", &id).await?;
    Ok(json!({ "ok": true, "revoked": revoked }))
}

/// The app's client secrets: sealed with the ABM key (its `seal`, JSON), under `name`.
pub async fn put_secret(cx: &Cx<'_>, name: &str, value: Option<&str>) -> Result<(), super::AErr> {
    match value {
        None => {
            sqlx::query("delete from client_secrets where workspace_id::text = $1 and name = $2")
                .bind(cx.co())
                .bind(name)
                .execute(cx.db())
                .await?;
        }
        Some(v) => {
            gtm_connections::keys::secrets::put(cx.db(), cx.co(), name, Some(v)).await?;
        }
    }
    // The company's own data key counts at once for "is live data on" (the data client also reads it per call).
    // A key Rust kept under its old name goes too, so it can't come back.
    if name == gtm_connections::keys::data::NAME {
        gtm_connections::keys::secrets::put(
            cx.db(),
            cx.co(),
            gtm_connections::keys::data::OLD_NAME,
            None,
        )
        .await?;
        gtm_providers::set_saved_key(cx.co(), value.map(str::to_owned));
    }
    if name.starts_with("key:") || name.starts_with("source:") {
        crate::api::data_source::refresh_sources(cx.db(), cx.co()).await;
    }
    Ok(())
}

async fn save_key(cx: &Cx<'_>, b: &Value) -> AR {
    let tool = str_(g(b, "tool"), 80);
    let key = g(b, "key").as_str().map(js::trim).unwrap_or("").to_owned();
    let n = super::len16(&key);
    if tool.is_empty() || !(8..=4000).contains(&n) {
        return Err(bad("Paste the whole key"));
    }
    let lower = tool.to_lowercase();
    // A key nothing reads would look saved and do nothing: these connect by signing in.
    if let Some(name) = match lower.as_str() {
        "mailchimp" => Some("Mailchimp"),
        "beehiiv" => Some("beehiiv"),
        _ => None,
    } {
        return Err(bad(if name == "beehiiv" {
            "beehiiv can't be connected in this version yet".to_owned()
        } else {
            format!("{name} connects by signing in: Settings › Connections › Connect {name}")
        }));
    }
    // The keys the app reads (`gtm_providers::sources`, `video::HEAR`); any other tool is signed in to.
    if ![
        "treg",
        "firecrawl",
        "composio",
        "hubspot",
        "cloudflare",
        "dataforseo",
        "elevenlabs",
        "openai",
    ]
    .contains(&lower.as_str())
    {
        return Err(bad(cx.tr("Nothing here uses a {tool} key. Connect {tool} by signing in: Settings › Connections › All tools", &[("tool", &tool)])));
    }
    if lower == "composio" {
        // One free call: a mistyped key looked saved, and every Connect then failed.
        let c = gtm_connections::composio::Client::new(
            &gtm_connections::composio::Client::base_from_env(),
            &key,
        );
        if let Err(e) = c
            .api("GET", "v3", "/connected_accounts?limit=1", None)
            .await
        {
            eprintln!("[keys] sign-ins key: {e:?}");
            let refused =
                matches!(&e, gtm_connections::ConnectError::Refused(m) if m.contains(" 40"));
            return Err(bad(if refused {
                "That key didn't work. Check it and paste it again"
            } else {
                super::abm::NO_REACH
            }));
        }
    }
    if lower == "hubspot" {
        use gtm_connections::hubspot_key as hk;
        hk::check(&hk::base_from_env(), &key)
            .await
            .map_err(|e| bad(e.as_str()))?;
    }
    put_secret(cx, &format!("key:{lower}"), Some(&key)).await?;
    if lower == "hubspot" {
        // All of it comes in now, whatever was chosen for the copy through Composio.
        sqlx::query(
            "update wh.sources set older = null where company_id::text = $1 and source = 'hubspot'",
        )
        .bind(cx.co())
        .execute(cx.db())
        .await?;
        hubspot_changed(cx).await;
    }
    let units: Vec<u16> = key.encode_utf16().collect();
    let masked = format!(
        "••••{}",
        String::from_utf16_lossy(&units[units.len().saturating_sub(4)..])
    );
    let value = json!({ "tool": tool, "key": masked, "by": cx.who(), "used": "Not used yet", "for": str_(g(b, "for"), 200) });
    records::put(
        cx.db(),
        cx.co(),
        "frame",
        "frame.KEYS",
        &[Rec {
            key: lower,
            doc: json!({ "value": value }),
            sort: 0,
        }],
        false,
    )
    .await?;
    Ok(json!({ "ok": true, "masked": masked }))
}

const AD_APPS: &[(&str, &[&str])] = &[
    (
        "google-ads",
        &["client_id", "client_secret", "developer_token"],
    ),
    ("linkedin", &["client_id", "client_secret"]),
];
async fn save_ad_app(cx: &Cx<'_>, b: &Value) -> AR {
    let platform = str_(g(b, "platform"), 20);
    let Some((p, fields)) = AD_APPS.iter().find(|(p, _)| *p == platform) else {
        return Err(bad("Pick Google Ads or LinkedIn"));
    };
    let values = g(b, "values");
    let v: Vec<(&str, String)> = fields
        .iter()
        .map(|f| (*f, js::trim(&sv(g(values, f))).to_owned()))
        .collect();
    let missing: Vec<String> = v
        .iter()
        .filter(|(f, x)| *f != "developer_token" && super::len16(x) < 4)
        .map(|(f, _)| f.replace('_', " "))
        .collect();
    if !missing.is_empty() {
        return Err(bad(format!("Paste the {}", missing.join(" and "))));
    }
    for (f, x) in &v {
        if !x.is_empty() {
            put_secret(cx, &format!("app.{p}.{f}"), Some(x)).await?;
        }
    }
    let tool = if *p == "google-ads" {
        "Google Ads app"
    } else {
        "LinkedIn app"
    };
    let value = json!({ "tool": tool, "key": "Saved", "by": cx.who(), "used": "Not used yet", "for": "Ad accounts on your own app" });
    records::put(
        cx.db(),
        cx.co(),
        "frame",
        "frame.KEYS",
        &[Rec {
            key: format!("app:{p}"),
            doc: json!({ "value": value }),
            sort: 0,
        }],
        false,
    )
    .await?;
    Ok(json!({ "ok": true }))
}

async fn remove_key(cx: &Cx<'_>, b: &Value) -> AR {
    let tool = str_(g(b, "tool"), 80).to_lowercase();
    let app = match tool.as_str() {
        "google ads app" => Some("google-ads"),
        "linkedin app" => Some("linkedin"),
        _ => None,
    };
    if let Some(p) = app {
        let fields = AD_APPS
            .iter()
            .find(|(x, _)| *x == p)
            .map(|(_, f)| *f)
            .unwrap_or(&[]);
        for f in fields {
            put_secret(cx, &format!("app.{p}.{f}"), None).await?;
        }
        delete_rec(cx, "frame.KEYS", &format!("app:{p}")).await?;
        return Ok(json!({ "ok": true }));
    }
    put_secret(cx, &format!("key:{tool}"), None).await?;
    delete_rec(cx, "frame.KEYS", &tool).await?;
    if tool == "hubspot" {
        hubspot_changed(cx).await;
    }
    Ok(json!({ "ok": true }))
}
/// Its key came or went: the warehouse starts, goes on through the sign-in, or stops.
async fn hubspot_changed(cx: &Cx<'_>) {
    let (db, co) = (cx.db(), cx.co());
    if let Err(e) = gtm_areas::wh::link::sync_warehouse(db, co).await {
        eprintln!("[hubspot key] {co}: {e}");
    }
    let on: Result<Option<i32>, _> = sqlx::query_scalar(
        "select 1 from wh.sources where company_id::text = $1 and source = 'hubspot' and enabled",
    )
    .bind(co)
    .fetch_optional(db)
    .await;
    if matches!(on, Ok(Some(_)))
        && let Err(e) = gtm_areas::wh::sync::book(db, co, "hubspot", chrono::Utc::now()).await
    {
        eprintln!("[hubspot key] {co}: {e}");
    }
}
