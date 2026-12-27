//! The company (the app's `pipeline/engine/company-tools.ts`): who you are, what you sell, who you sell to, your
//! competitors and which agents are on; Search's tracked keywords and AI prompts; the ideal customer profiles. Same
//! records the screens read: company_state "search" and Outbound's ICP rows.

use super::{
    Out, T, bad, db, edit_doc, fe, load_doc, opt_bool, opt_num, opt_str, opt_strs, req_str,
    req_strs,
};
use gtm_areas::b::records;
use gtm_areas::outbound::{icp_pick, icps, settings};
use gtm_areas::toolkit::js::truthy;
use serde_json::{Map, Value, json};

pub const NAMES: &[&str] = &[
    "company_get",
    "company_update",
    "competitors_add",
    "competitors_remove",
    "search_tracked_keywords",
    "search_track_keywords",
    "search_untrack_keywords",
    "search_ai_prompts",
    "search_add_ai_prompts",
    "search_remove_ai_prompts",
    "icp_save",
    "icp_archive",
];
const AGENTS: &[&str] = &[
    "search",
    "outbound",
    "abm",
    "social",
    "newsletter",
    "creatives",
    "competitors",
    "pr",
    "ads",
];

/// `domainOf`: "https://www.Acme.com/x" → "acme.com".
pub fn domain_of(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(&s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    s.split('/').next().unwrap_or("").to_owned()
}

fn or_null(v: &Value, k: &str) -> Value {
    match v.get(k) {
        None | Some(Value::Null) => Value::Null,
        Some(x) => x.clone(),
    }
}
fn or_list(v: &Value, k: &str) -> Value {
    match v.get(k) {
        None | Some(Value::Null) => json!([]),
        Some(x) => x.clone(),
    }
}
fn len(v: &Value) -> usize {
    v.as_array().map_or(0, Vec::len)
}

async fn view(t: &T<'_>) -> Out {
    let doc = load_doc(t, "search").await?.unwrap_or_else(|| json!({}));
    let c = match doc.get("context") {
        Some(c) if c.is_object() => c.clone(),
        _ => json!({}),
    };
    let st = settings::get_settings(t.db(), t.co).await.map_err(fe)?;
    let icp = match st.get("icp") {
        None | Some(Value::Null) => json!({}),
        Some(x) => x.clone(),
    };
    let icps: Vec<Value> = icps::list_icps(t.db(), t.co, false)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| json!({ "id": r["id"], "name": r["name"], "fields": r["fields"] }))
        .collect();
    let comps = or_list(&doc, "competitors");
    let competitors: Vec<Value> = comps
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|x| !truthy(&x["mine"]))
        .map(|x| json!({ "domain": x["domain"], "why": x["why"], "on": x["on"] != json!(false) }))
        .collect();
    let icp_empty = icp.as_object().is_none_or(Map::is_empty);
    let missing: Vec<&str> = [
        (!truthy(&c["company"]), "company"),
        (!truthy(&c["site"]), "website"),
        (len(&or_list(&c, "offerings")) == 0, "offerings"),
        (!truthy(&c["buyers"]), "buyers"),
        (len(&comps) == 0, "competitors"),
        (icp_empty && icps.is_empty(), "icp"),
    ]
    .into_iter()
    .filter(|(m, _)| *m)
    .map(|(_, k)| k)
    .collect();
    let agents_on = match doc.get("onboard").and_then(|o| o.get("agents")) {
        None | Some(Value::Null) => json!([]),
        Some(x) => x.clone(),
    };
    Ok(json!({
        "company": or_null(&c, "company"), "website": or_null(&c, "site"), "pitch": or_null(&c, "pitch"),
        "offerings": or_list(&c, "offerings"), "buyers": or_null(&c, "buyers"), "country": or_null(&c, "country"),
        "voice": or_null(&c, "voice"), "product_facts": or_list(&c, "productFacts"),
        "icp": icp, "icps": icps, "competitors": competitors, "agents_on": agents_on,
        "setup_done": doc["setup"] == "done", "missing": missing, "url": t.link("/company"),
    }))
}

fn start_doc() -> Value {
    json!({ "setup": "website", "competitors": [], "context": null })
}

async fn update(t: &T<'_>, a: &Value) -> Out {
    let s = |k: &str| opt_str(t, a, k);
    let (company, website, pitch, buyers, country, voice) = (
        s("company")?,
        s("website")?,
        s("pitch")?,
        s("buyers")?,
        s("country")?,
        s("voice")?,
    );
    let offerings = opt_strs(t, a, "offerings", 0, usize::MAX)?;
    let facts = opt_strs(t, a, "product_facts", 0, usize::MAX)?;
    let agents = opt_strs(t, a, "agents", 0, usize::MAX)?;
    if let Some(x) = agents
        .iter()
        .flatten()
        .find(|x| !AGENTS.contains(&x.as_str()))
    {
        return Err(bad(t, "agents", &format!("Invalid enum value '{x}'")));
    }
    let finish = opt_bool(t, a, "finish_setup")?.unwrap_or(false);
    let icp = match a.get("icp") {
        None | Some(Value::Null) => None,
        Some(x) if x.is_object() => Some(x.clone()),
        _ => return Err(bad(t, "icp", "Expected object")),
    };
    let icp_id = opt_str(t, a, "icp_id")?;
    let icp_name = opt_str(t, a, "icp_name")?;
    if icp.is_some() || icp_name.is_some() {
        icp_pick::save_icp_fields(
            t.db(),
            t.co,
            icp_id,
            &icp.clone().unwrap_or_else(|| json!({})),
            &icp_name.map_or(Value::Null, |n| json!(n)),
        )
        .await
        .map_err(fe)?;
    }
    edit_doc(t, "search", Some(start_doc()), |doc| {
        let mut c = match doc.get("context") {
            Some(c) if c.is_object() => c.clone(),
            _ => json!({ "site": "", "company": "", "offerings": [], "buyers": "", "country": gtm_areas::market::GUESS, "countryGuessed": true, "language": "English", "sellerType": "product", "voice": "", "productFacts": [] }),
        };
        if let Some(x) = company {
            c["company"] = json!(x);
        }
        if let Some(x) = website {
            c["site"] = json!(domain_of(x));
        }
        if let Some(x) = pitch {
            c["pitch"] = json!(x);
        }
        if let Some(x) = &offerings {
            c["offerings"] = json!(x);
        }
        if let Some(x) = buyers {
            c["buyers"] = json!(x);
        }
        if let Some(x) = country {
            c["country"] = json!(x);
            if let Some(c) = c.as_object_mut() {
                c.shift_remove("countryGuessed");
            }
        }
        if let Some(x) = voice {
            c["voice"] = json!(x);
        }
        if let Some(x) = &facts {
            c["productFacts"] = json!(x);
        }
        doc["context"] = c.clone();
        if let Some(x) = &agents {
            let mut ob = doc["onboard"].as_object().cloned().unwrap_or_default();
            ob.insert("agents".into(), json!(x));
            doc["onboard"] = Value::Object(ob);
        }
        if finish {
            let miss: Vec<&str> = [
                (!truthy(&c["company"]), "company"),
                (!truthy(&c["site"]), "website"),
                (len(&c["offerings"]) == 0, "offerings"),
                (!truthy(&c["buyers"]), "buyers"),
            ]
            .into_iter()
            .filter(|(m, _)| *m)
            .map(|(_, k)| k)
            .collect();
            if !miss.is_empty() {
                return Err(format!("Setup needs {} first", miss.join(", ")));
            }
            doc["setup"] = json!("done");
        }
        Ok(())
    })
    .await?;
    Ok(super::merge(json!({ "saved": true }), view(t).await?))
}

async fn competitors(t: &T<'_>, a: &Value, add: bool) -> Out {
    let domains = req_strs(t, a, "domains", 1, if add { 10 } else { usize::MAX })?;
    let why = opt_str(t, a, "why")?.filter(|_| add);
    let wanted: Vec<String> = domains.iter().map(|d| domain_of(d)).collect();
    let done = edit_doc(t, "search", Some(start_doc()), |doc| {
        let list = super::list_mut(doc, "competitors");
        let mut out: Vec<Value> = vec![];
        if add {
            for d in wanted.iter().filter(|d| !d.is_empty()) {
                if list.iter().any(|x| domain_of(&js(&x["domain"])) == *d) {
                    continue;
                }
                list.push(
                    json!({ "domain": d, "why": why.unwrap_or("Added by your AI"), "on": true }),
                );
                out.push(json!(d));
            }
        } else {
            let gone = |x: &Value| wanted.contains(&domain_of(&js(&x["domain"])));
            out = list
                .iter()
                .filter(|x| gone(x))
                .map(|x| x["domain"].clone())
                .collect();
            list.retain(|x| !gone(x));
        }
        Ok(out)
    })
    .await?;
    let k = if add { "added" } else { "removed" };
    Ok(json!({ k: done, "url": t.link("/competitors") }))
}

fn js(v: &Value) -> String {
    gtm_areas::toolkit::js::string(v)
}

/// Run one of Search's own actions as the customer's AI (an editor on the company), as the app's `act` does.
async fn act(t: &T<'_>, name: &str, body: Value) -> Out {
    use gtm_auth::own::{CompanySession, Role, SessionUser};
    let s = CompanySession {
        user: SessionUser {
            id: "ai".into(),
            email: String::new(),
            name: t.who(),
        },
        company_id: t.co.to_owned(),
        role: Role::Editor,
        session_id: None,
    };
    let mut h = axum::http::HeaderMap::new();
    h.insert(
        axum::http::header::HOST,
        axum::http::HeaderValue::from_static("local"),
    );
    let cx = crate::api::actions::Cx {
        api: t.api,
        s: &s,
        h: &h,
    };
    crate::api::actions::search::run(&cx, name, &body)
        .await
        .map_err(|e| match e {
            crate::api::actions::AErr::Bad(m) | crate::api::actions::AErr::Other(m) => m,
            crate::api::actions::AErr::Session(s) => s.message,
        })
}

async fn tracked(t: &T<'_>) -> Out {
    let rows: Vec<Value> = records::of_kind(t.db(), t.co, "tracked")
        .await
        .map_err(db)?
        .iter()
        .map(|r| {
            let d = &r.doc;
            json!({ "keyword": d["kw"], "position": or_null(d, "pos"), "change": d.get("change").filter(|v| !v.is_null()).cloned().unwrap_or(json!(0)),
                "best": or_null(d, "best"), "monthly_searches": or_null(d, "sv"),
                "country": d.get("country").filter(|v| !v.is_null()).cloned().unwrap_or(json!("United States")) })
        })
        .collect();
    Ok(json!({ "total": rows.len(), "keywords": rows, "url": t.link("/agent/search") }))
}

async fn prompts(t: &T<'_>) -> Out {
    let rows: Vec<Value> = records::of_kind(t.db(), t.co, "prompt")
        .await
        .map_err(db)?
        .iter()
        .map(|r| {
            let d = &r.doc;
            json!({ "prompt": d["p"], "topic": if truthy(&d["topic"]) { d["topic"].clone() } else { Value::Null },
                "chatgpt": d["chatgpt"], "gemini": d["gemini"], "ai_overview": d["overview"] })
        })
        .collect();
    Ok(json!({ "total": rows.len(), "prompts": rows, "url": t.link("/agent/search") }))
}

async fn icp_save(t: &T<'_>, a: &Value) -> Out {
    let id = opt_str(t, a, "id")?;
    let name = opt_str(t, a, "name")?;
    let mut rest = Map::new();
    for k in ["industries", "countries", "titles", "pains", "signals"] {
        if let Some(v) = opt_strs(t, a, k, 0, usize::MAX)? {
            rest.insert(k.into(), json!(v));
        }
    }
    for k in ["employees_min", "employees_max"] {
        if let Some(n) = opt_num(t, a, k)? {
            if n.fract() != 0.0 {
                return Err(bad(t, k, "Expected integer, received float"));
            }
            rest.insert(k.into(), json!(n as i64));
        }
    }
    let had = match id {
        Some(id) => {
            let all = icps::list_icps(t.db(), t.co, true).await.map_err(fe)?;
            match all.into_iter().find(|x| x["id"] == json!(id)) {
                Some(x) => Some(x),
                None => return Err(format!("No ICP with id \"{id}\" · company_get lists them")),
            }
        }
        None => None,
    };
    let mut fields = had
        .as_ref()
        .and_then(|h| h["fields"].as_object().cloned())
        .unwrap_or_default();
    fields.extend(rest);
    let name = name
        .map(str::to_owned)
        .or_else(|| had.as_ref().map(|h| js(&h["name"])))
        .unwrap_or_default();
    let name = if name.trim().is_empty() {
        "New ICP".to_owned()
    } else {
        name.trim().to_owned()
    };
    let mut row = json!({ "name": name, "fields": fields });
    if let Some(id) = id {
        row["id"] = json!(id);
    }
    let r = icps::save_icp_row(t.db(), t.co, &row).await.map_err(fe)?;
    Ok(json!({ "saved": true, "id": r["id"], "name": r["name"] }))
}

pub async fn run(t: &T<'_>, a: &Value) -> Out {
    match t.name {
        "company_get" => view(t).await,
        "company_update" => update(t, a).await,
        "competitors_add" => competitors(t, a, true).await,
        "competitors_remove" => competitors(t, a, false).await,
        "search_tracked_keywords" => tracked(t).await,
        "search_track_keywords" => {
            let k = req_strs(t, a, "keywords", 1, 500)?;
            let country = opt_str(t, a, "country")?;
            act(
                t,
                "search.track",
                json!({ "keywords": k, "country": country }),
            )
            .await
        }
        "search_untrack_keywords" => {
            let k = req_strs(t, a, "keywords", 1, usize::MAX)?;
            act(t, "search.untrack", json!({ "keywords": k })).await
        }
        "search_ai_prompts" => prompts(t).await,
        "search_add_ai_prompts" => {
            let p = req_strs(t, a, "prompts", 1, 200)?;
            act(t, "search.addPrompts", json!({ "prompts": p })).await
        }
        "search_remove_ai_prompts" => {
            let p = req_strs(t, a, "prompts", 1, usize::MAX)?;
            act(t, "search.removePrompts", json!({ "prompts": p })).await
        }
        "icp_save" => icp_save(t, a).await,
        "icp_archive" => {
            let id = req_str(t, a, "id")?;
            let archived = opt_bool(t, a, "archived")?.unwrap_or(true);
            icps::archive_icp(t.db(), t.co, id, archived)
                .await
                .map_err(fe)?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(format!("Unknown tool {}", t.name)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn domains() {
        assert_eq!(super::domain_of(" https://www.Acme.com/x/y "), "acme.com");
        assert_eq!(super::domain_of("rival.io"), "rival.io");
    }
}
