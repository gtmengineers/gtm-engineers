//! The agents served by their builders as a whole (the app's `pipeline/views/areas.ts` and the area parts of
//! `pipeline/views/index.ts`): ABM, Outbound, LinkedIn, Newsletter, Creatives, PR and Ads. Each area's views, item
//! pages, lists and data tools are the app's builder code (`lib/views/<area>.ts`, ported in the files here), fed with
//! the company's warehouse records instead of the demo's fixtures.
//!
//! A record kind is `<area>.<NAME>` for each data export of the area's fixtures module: a list is one row per item,
//! anything else one row (key "="). What a company hasn't got comes from `<area>.json` (written by
//! `contracts/parity/areas/gen.mts` from the app's own modules): every export emptied to its shape, the product's
//! catalogs, and a new company's agent profile. The version is the company's area version: "same" is one row.
//!
//! ABM has two more parts: a company with its own ABM (every company but the demo) gets most of ABM's views, its two
//! item pages and its Library tables from its ABM document ([`own`]), and its data tools refuse ("do this in ABM").
pub mod abm;
pub mod ads;
pub mod creatives;
pub mod kit;
pub mod linkedin;
pub mod newsletter;
pub mod outbound;
pub mod own;
pub mod pr;

use super::records::{Rec, area_records, area_version};
use super::{CompanySession, Error, R, ViewQuery, js_hash, same};
use kit::{Crash, Fail, Fx, Kind, Out, Tk};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// A builder: answers one id of one kind (None when it has no such id).
type Build = fn(&Fx, &Tk, Kind, &str, &Value) -> Option<Out>;

/// An area: its name, its ids (views, item pages, lists, data tools) and its builder.
pub struct Spec {
    pub area: &'static str,
    pub views: &'static [&'static str],
    pub things: &'static [&'static str],
    pub lists: &'static [&'static str],
    pub tools: &'static [&'static str],
    json: &'static str,
    build: Build,
}

/// Every area served by its builder, in the app's order.
pub static SPECS: [Spec; 7] = [
    Spec {
        area: "abm",
        views: abm::VIEWS,
        things: abm::THINGS,
        lists: abm::LISTS,
        tools: abm::TOOLS,
        json: include_str!("abm.json"),
        build: abm::build,
    },
    Spec {
        area: "outbound",
        views: outbound::VIEWS,
        things: outbound::THINGS,
        lists: outbound::LISTS,
        tools: outbound::TOOLS,
        json: include_str!("outbound.json"),
        build: outbound::build,
    },
    Spec {
        area: "linkedin",
        views: linkedin::VIEWS,
        things: linkedin::THINGS,
        lists: linkedin::LISTS,
        tools: linkedin::TOOLS,
        json: include_str!("linkedin.json"),
        build: linkedin::build,
    },
    Spec {
        area: "newsletter",
        views: newsletter::VIEWS,
        things: &[],
        lists: newsletter::LISTS,
        tools: &[],
        json: include_str!("newsletter.json"),
        build: newsletter::build,
    },
    Spec {
        area: "creatives",
        views: creatives::VIEWS,
        things: &[],
        lists: creatives::LISTS,
        tools: creatives::TOOLS,
        json: include_str!("creatives.json"),
        build: creatives::build,
    },
    Spec {
        area: "pr",
        views: pr::VIEWS,
        things: pr::THINGS,
        lists: pr::LISTS,
        tools: pr::TOOLS,
        json: include_str!("pr.json"),
        build: pr::build,
    },
    Spec {
        area: "ads",
        views: ads::VIEWS,
        things: ads::THINGS,
        lists: ads::LISTS,
        tools: ads::TOOLS,
        json: include_str!("ads.json"),
        build: ads::build,
    },
];

/// An area's starting fixtures: the record kinds it reads (`names`) and what a company starts from (`base`).
struct Base {
    names: Vec<String>,
    base: Map<String, Value>,
}
static BASES: LazyLock<Vec<Base>> = LazyLock::new(|| {
    SPECS
        .iter()
        .map(|s| {
            let v: Value = serde_json::from_str(s.json).expect("area fixtures");
            Base {
                names: v["names"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
                base: v["base"].as_object().cloned().unwrap_or_default(),
            }
        })
        .collect()
});

fn spec_of(pick: impl Fn(&Spec) -> bool) -> Option<usize> {
    SPECS.iter().position(pick)
}
fn view_area(id: &str) -> Option<usize> {
    spec_of(|s| s.views.contains(&id))
}
fn thing_area(kind: &str) -> Option<usize> {
    spec_of(|s| s.things.contains(&kind))
}
fn list_area(id: &str) -> Option<usize> {
    spec_of(|s| s.lists.contains(&id))
}
fn tool_area(name: &str) -> Option<usize> {
    spec_of(|s| s.tools.contains(&name))
}
/// Whether `/api/v/<id>` is an area builder's view.
pub fn serves_view(id: &str) -> bool {
    view_area(id).is_some()
}
/// Whether `/api/t/<kind>/…` is an area builder's item page.
pub fn serves_thing(kind: &str) -> bool {
    thing_area(kind).is_some()
}
/// Whether `/api/l/<id>` is an area builder's table.
pub fn serves_list(id: &str) -> bool {
    list_area(id).is_some()
}
/// Whether `/api/a/<name>` is an area's data tool (Flows › Tools; editors and owners).
pub fn is_tool(name: &str) -> bool {
    tool_area(name).is_some()
}

/// The fixtures for an area: its starting fixtures with the company's records of each kind laid on top (a single "="
/// record is the value itself, anything else the list of its records' values).
pub fn fixtures_for(i: usize, recs: &[(String, Vec<Rec>)]) -> Fx {
    let b = &BASES[i];
    let mut f = b.base.clone();
    for name in &b.names {
        let kind = format!("{}.{name}", SPECS[i].area);
        let Some((_, rs)) = recs.iter().find(|(k, _)| *k == kind) else {
            continue;
        };
        let v = if rs.len() == 1 && rs[0].key == "=" {
            rs[0].doc["value"].clone()
        } else {
            Value::Array(rs.iter().map(|r| r.doc["value"].clone()).collect())
        };
        if v.is_null() {
            f.shift_remove(name);
        } else {
            f.insert(name.clone(), v);
        }
    }
    Fx(f)
}

/// A table's saved edits (`table:<id>`, written by table.save) on top of the builder's rows: added rows first, edited
/// rows replaced, removed ones left out, Keep/Skip marked, and the saved columns.
pub fn apply_edits(p: Value, o: &Value) -> Result<Value, Crash> {
    use kit::{a, g};
    let rows = a(g(&p, "rows")).to_vec();
    let edits: Vec<Value> = match g(o, "rows") {
        Value::Object(m) => m.values().cloned().collect(),
        Value::Array(xs) => xs.clone(),
        Value::Null => return Err(Crash("Cannot convert undefined or null to object".into())),
        _ => vec![],
    };
    let removed = g(o, "removed");
    if removed.is_null() {
        return Err(Crash(
            "Cannot read properties of undefined (reading 'includes')".into(),
        ));
    }
    let kept = g(o, "kept");
    if kept.is_null() {
        return Err(Crash("Cannot read properties of undefined".into()));
    }
    let is_removed = |id: &Value| match removed {
        Value::Array(xs) => kit::includes(xs, id),
        Value::String(s) => s.contains(&kit::t(id)),
        _ => false,
    };
    let seen: Vec<&Value> = rows.iter().map(|r| g(r, "id")).collect();
    let added = edits.iter().filter(|r| {
        !seen
            .iter()
            .any(|s| crate::toolkit::js::strict_eq(s, g(r, "id")))
    });
    let edited = rows.iter().map(|r| {
        let e = g(g(o, "rows"), &kit::t(g(r, "id")));
        if e.is_null() { r } else { e }
    });
    let out: Vec<Value> = added
        .chain(edited)
        .filter(|r| !is_removed(g(r, "id")))
        .map(|r| {
            let k = g(kept, &kit::t(g(r, "id")));
            if kit::truthy(k) {
                kit::with(r, vec![("kept", k.clone())])
            } else {
                r.clone()
            }
        })
        .collect();
    let mut m = p.as_object().cloned().unwrap_or_default();
    let mut summary = g(&p, "summary").as_object().cloned().unwrap_or_default();
    if kit::truthy(g(o, "cols")) {
        summary.insert("columns".into(), g(o, "cols").clone());
    }
    m.insert("summary".into(), Value::Object(summary));
    m.insert("rows".into(), Value::Array(out));
    Ok(Value::Object(m))
}

fn now_ms() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}

/// An answer, or the words for an item the company doesn't have (404).
pub type Found = Result<Value, String>;
/// A view, table or tool always answers: an item "not found" there is a fault.
fn found(r: Found) -> R<Value> {
    r.map_err(Error::Other)
}

/// The app's `answer`: behind the company wall, "same" when the screen has the area's version, else the builder's
/// answer on the company's fixtures (a table with its saved edits).
async fn answer(
    db: &PgPool,
    i: usize,
    company: &str,
    since: Option<i64>,
    kind: Kind,
    id: &str,
    arg: &Value,
) -> R<Found> {
    let spec = &SPECS[i];
    let mut c = crate::wh::store::wall(db, company).await?;
    let (version, updated_at) = area_version(&mut c, spec.area).await?;
    if since == Some(version) {
        return Ok(Ok(same(version)));
    }
    let recs = area_records(&mut c, spec.area).await?;
    let fx = fixtures_for(i, &recs);
    let tk = Tk {
        version,
        updated_at,
        now_ms: now_ms(),
    };
    let mut out = match (spec.build)(&fx, &tk, kind, id, arg) {
        None => return Err(Error::Other(format!("No {kind:?} {id}"))),
        Some(Ok(v)) => v,
        Some(Err(Fail::Crash(m))) => return Err(Error::Other(m)),
        Some(Err(Fail::Bad(m))) => return Err(Error::Bad(m)),
        Some(Err(Fail::NotFound(m))) => return Ok(Err(m)),
    };
    if kind == Kind::Lists {
        let o: Option<Value> =
            sqlx::query_scalar("select doc from wh_mart.records where kind = $1 and key = '='")
                .bind(format!("table:{id}"))
                .fetch_optional(&mut *c)
                .await?;
        if let Some(o) = o {
            out = apply_edits(out, &o["value"]).map_err(|Crash(m)| Error::Other(m))?;
        }
    }
    kit::normalize(&mut out);
    Ok(Ok(out))
}

/// `Object.fromEntries` of the query's pairs: each key once, its last value.
fn params_obj(params: &[(String, String)], skip: &[&str]) -> Value {
    let mut m = Map::new();
    for (k, v) in params {
        if !skip.contains(&k.as_str()) {
            m.insert(k.clone(), Value::String(v.clone()));
        }
    }
    Value::Object(m)
}

/// ABM's "me": the person looking (never the demo company's owner).
fn me_of(s: &CompanySession) -> Value {
    let name = crate::toolkit::js::trim(&s.user.name).to_owned();
    let first = name
        .split(crate::toolkit::js::is_ws)
        .find(|x| !x.is_empty())
        .unwrap_or("")
        .to_owned();
    let role = match s.role {
        super::Role::Owner => "Owner",
        super::Role::Editor => "Editor",
        super::Role::Viewer => "Viewer",
    };
    json!({ "name": name, "first": first, "email": s.user.email, "role": role })
}

/// GET /api/v/<id> for an area builder's view (with ABM's two special cases).
pub async fn view(db: &PgPool, s: &CompanySession, id: &str, q: &ViewQuery) -> R<Value> {
    let co = s.company_id.as_str();
    let params = params_obj(&q.params, &[]);
    let Some(i) = view_area(id) else {
        return Err(Error::Other(format!("No view {id}")));
    };
    if id == "abm.home" {
        if super::frame_company::own_abm(db, co).await? {
            // A company's own ABM: the header count and agent row from what needs them there.
            let r = found(answer(db, i, co, None, Kind::Views, id, &params).await?)?;
            let (doc, version) = own::doc(db, co).await?;
            let (needs, running, line) = super::chief::abm_row(doc.as_ref());
            let row =
                json!({ "needs": needs, "running": running, "line": line, "version": version });
            let mut out = r.as_object().cloned().unwrap_or_default();
            let mut summary = r["summary"].as_object().cloned().unwrap_or_default();
            summary.insert("me".into(), me_of(s));
            summary.insert("needs".into(), json!(needs));
            summary.insert("running".into(), json!(running));
            out.insert("summary".into(), Value::Object(summary));
            let version = i64::from(js_hash(&crate::wh::store::stringify(&json!([
                r["version"],
                row
            ]))));
            if q.since == Some(version) {
                return Ok(same(version));
            }
            out.insert("version".into(), json!(version));
            return Ok(Value::Object(out));
        }
        let mut r = found(answer(db, i, co, q.since, Kind::Views, id, &params).await?)?;
        if let Some(summary) = r.get_mut("summary").and_then(Value::as_object_mut) {
            summary.insert("me".into(), me_of(s));
        }
        return Ok(r);
    }
    if own::VIEWS.contains(&id) && super::frame_company::own_abm(db, co).await? {
        return own::view(db, co, id, &params, q.since).await;
    }
    found(answer(db, i, co, q.since, Kind::Views, id, &params).await?)
}

/// GET /api/t/<kind>/<id> for an area builder's item page (`Err` words: the company has no such item, a 404).
pub async fn thing(
    db: &PgPool,
    s: &CompanySession,
    kind: &str,
    id: &str,
    since: Option<i64>,
) -> R<Found> {
    let co = s.company_id.as_str();
    let Some(i) = thing_area(kind) else {
        return Err(Error::Other(format!("No item kind {kind}")));
    };
    if own::THINGS.contains(&kind) && super::frame_company::own_abm(db, co).await? {
        return own::thing(db, co, kind, id, since).await;
    }
    answer(
        db,
        i,
        co,
        since,
        Kind::Things,
        kind,
        &Value::String(id.to_owned()),
    )
    .await
}

/// GET /api/l/<id> for an area builder's table: `pairs` are the query's, in order (cursor, filter, sort and the
/// table's own params).
pub async fn list(
    db: &PgPool,
    s: &CompanySession,
    id: &str,
    pairs: &[(String, String)],
    since: Option<i64>,
) -> R<Value> {
    let co = s.company_id.as_str();
    let Some(i) = list_area(id) else {
        return Err(Error::Other(format!("No list {id}")));
    };
    let get = |k: &str| {
        pairs
            .iter()
            .find(|(x, _)| x == k)
            .map(|(_, v)| Value::String(v.clone()))
    };
    let mut q = Map::new();
    q.insert("cursor".into(), get("cursor").unwrap_or(Value::Null));
    if let Some(f) = get("filter") {
        q.insert("filter".into(), f);
    }
    if let Some(x) = get("sort") {
        q.insert("sort".into(), x);
    }
    q.insert(
        "params".into(),
        params_obj(pairs, &["since", "cursor", "filter", "sort"]),
    );
    let q = Value::Object(q);
    if own::LISTS.contains(&id) && super::frame_company::own_abm(db, co).await? {
        return own::list(db, co, id, &q, since).await;
    }
    found(answer(db, i, co, since, Kind::Lists, id, &q).await?)
}

/// POST /api/a/<tool>: an area's data tool. ABM's, for a company with its own ABM, are done in ABM's panels (they show
/// the price first).
pub async fn tool(db: &PgPool, company: &str, name: &str, body: &Value) -> R<Value> {
    let Some(i) = tool_area(name) else {
        return Err(Error::Other(format!("No action {name}")));
    };
    if let Some(panel) = own::tool_panel(name)
        && super::frame_company::own_abm(db, company).await?
    {
        return Err(Error::Bad(format!(
            "Do this in ABM › {panel}: it shows the price and asks first"
        )));
    }
    // These answers are recorded ones (made-up people, "Verified" emails, search volumes): only the demo company gets them.
    if made_up(name) && !super::frame_company::stand_in_ok(company, crate::outbound::wf::app_live())
    {
        return Err(Error::Bad(
            "Ask for this in the chat: it does the real search and shows the price first".into(),
        ));
    }
    found(answer(db, i, company, None, Kind::Actions, name, body).await?)
}
fn made_up(name: &str) -> bool {
    [
        "outbound.tool.",
        "ads.tool.",
        "creatives.tool.",
        "linkedin.tool.",
        "pr.tool.",
        "newsletter.tool.",
        "abm.tool.",
    ]
    .iter()
    .any(|p| name.starts_with(p))
}

#[cfg(test)]
mod golden;
