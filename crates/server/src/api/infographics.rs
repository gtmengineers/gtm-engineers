//! Infographics (Node `app/api/infographics/make`, `illustrate`, `file`). POST starts a job, GET ?job= says where it
//! is. Members with Social access, from the app only; 30 jobs an hour per company each.

use super::social::{ILLUSTRATE_HITS, MAKE_HITS, allowed_origin, member_on, refuse};
use super::swipe::serve;
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine;
use gtm_areas::infographics::{
    Brand, company_prefix,
    engine::{self, EngineIn, LookIn, Who, look_of},
    illustrate::{self, IllustrateIn, Slide, Style},
    maker::{Own, own_key},
    read_company_image,
};
use gtm_areas::toolkit::js;
use gtm_areas::write::t;
use gtm_engine::ledger;
use serde_json::{Value, json};
use std::collections::HashMap;

const PER_HOUR: usize = 30;

/// Node's `str`: control characters to spaces (`keep_nl`: newlines stay), trimmed, cut.
fn str_of(v: &Value, max: usize, keep_nl: bool) -> String {
    let s: String = t(v)
        .chars()
        .map(|c| {
            if ((c as u32) < 0x20 && !(keep_nl && c == '\n')) || c == '\u{7f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    js::slice(js::trim(&s), max)
}
fn list(v: &Value, n: usize, max: usize, keep_nl: bool) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .take(n)
        .map(|x| str_of(x, max, keep_nl))
        .filter(|x| !x.is_empty())
        .collect()
}
fn hexes(v: &Value, keep_nl: bool) -> Vec<String> {
    let re = regex::Regex::new("^#[0-9a-fA-F]{6}$").expect("re");
    list(v, 16, 7, keep_nl)
        .into_iter()
        .filter(|p| re.is_match(p))
        .collect()
}
fn brand_of(v: &Value, keep_nl: bool) -> Brand {
    let name = str_of(&v["name"], 60, keep_nl);
    Brand {
        name: if name.is_empty() {
            "the brand".into()
        } else {
            name
        },
        colors: hexes(&v["colors"], keep_nl),
        head: str_of(&v["fonts"]["head"], 60, keep_nl),
        body: str_of(&v["fonts"]["body"], 60, keep_nl),
        style: str_of(&v["style"], 300, keep_nl),
        tone: str_of(&v["tone"], 300, keep_nl),
        dos: list(&v["dos"], 8, 200, keep_nl),
        donts: list(&v["donts"], 8, 200, keep_nl),
    }
}
fn ig_id(v: &Value) -> String {
    let s: String = str_of(v, 40, true)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if s.is_empty() { "ig".into() } else { s }
}
fn data_url(v: &Value, prefixes: &[&str], max: usize) -> Option<Vec<u8>> {
    let s = v.as_str()?;
    let p = prefixes.iter().find(|p| s.starts_with(**p))?;
    let b = base64::engine::general_purpose::STANDARD
        .decode(s[p.len()..].trim_end_matches(['\r', '\n']))
        .ok()?;
    (b.len() < max && gtm_files::sniff_image(&b).is_some()).then_some(b)
}
fn seconds(started: Option<std::time::Instant>, done: Option<std::time::Instant>) -> i64 {
    let s = started.unwrap_or_else(std::time::Instant::now);
    let d = done.unwrap_or_else(std::time::Instant::now);
    d.duration_since(s).as_secs_f64().round() as i64
}
fn opt(v: &Option<Value>) -> Value {
    v.clone().unwrap_or(Value::Null)
}
/// `{ok, note}` of a check (Node `s.text && { ok, note }`), or nothing.
fn ok_note(v: &Value) -> Value {
    if v.is_null() {
        Value::Null
    } else {
        json!({ "ok": v["ok"], "note": v["note"] })
    }
}
/// Drop null keys: Node leaves undefined ones out of the JSON.
fn compact(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.retain(|_, x| !x.is_null());
    }
    v
}

// ---- /api/infographics/make ----------------------------------------------------------------------------------------
pub async fn make_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if MAKE_HITS.limited(&m.company_id, PER_HOUR) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "That's a lot of infographics in an hour. Try again a little later.",
        );
    }
    let Ok(b) = serde_json::from_slice::<Value>(&body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    if b.is_null() {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let s = |v: &Value, n: usize| str_of(v, n, true);
    let action = b["action"]
        .as_str()
        .filter(|a| ["make", "edit", "look"].contains(a))
        .unwrap_or("make")
        .to_owned();
    let kind = if b["kind"] == "carousel" {
        "carousel"
    } else {
        "single"
    };
    let lk = &b["look"];
    let co = m.company_id.as_str();
    let example = s(&lk["exampleKey"], 200);
    let brand_key =
        (!example.is_empty() && example.starts_with(&company_prefix(co))).then_some(example);
    let look = match look_of(&s(&lk["id"], 40)) {
        Some((id, name, finish)) => LookIn {
            id: Some(id.into()),
            name: name.into(),
            layout: String::new(),
            finish: finish.into(),
            kind: kind.into(),
            example_key: None,
        },
        None => {
            let name = s(&lk["name"], 60);
            LookIn {
                id: None,
                name: if name.is_empty() {
                    "Your look".into()
                } else {
                    name
                },
                layout: s(&lk["layout"], 600),
                finish: s(&lk["finish"], 400),
                kind: kind.into(),
                example_key: brand_key.clone(),
            }
        }
    };
    let ours = look.id.is_some();
    let look_picture = data_url(
        &b["lookPicture"],
        &[
            "data:image/png;base64,",
            "data:image/jpeg;base64,",
            "data:image/webp;base64,",
        ],
        8_000_000,
    );
    if !ours && look.layout.is_empty() && look_picture.is_none() && brand_key.is_none() {
        return error(
            StatusCode::BAD_REQUEST,
            "Describe the look or add an example picture",
        );
    }
    let src = &b["source"];
    let text = s(&src["text"], usize::MAX);
    let source = (src.is_object() && !text.is_empty()).then(|| {
        let k = t(&src["kind"]);
        (
            if ["post", "text", "idea"].contains(&k.as_str()) {
                k
            } else {
                "text".into()
            },
            text,
        )
    });
    let plan = plan_of(&b["plan"]);
    let planned = plan
        .as_ref()
        .and_then(|p| p["slides"].as_array())
        .map_or(0, Vec::len);
    if planned > engine::MAX_SLIDES {
        return error(StatusCode::BAD_REQUEST, &engine::too_many(planned));
    }
    if action == "make" && source.is_none() && plan.is_none() {
        return error(StatusCode::BAD_REQUEST, "Say what it's about");
    }
    let instruction = s(&b["instruction"], usize::MAX);
    if action == "edit" && (plan.is_none() || instruction.is_empty()) {
        return error(StatusCode::BAD_REQUEST, "Say what to change");
    }
    let who = &b["who"];
    let pay = b["pay"]
        .as_str()
        .filter(|p| *p == "fal" || *p == "higgsfield");
    let own = match pay {
        Some(p) => match own_key(&api.db, co, p).await {
            Some(key) => Some(Own {
                provider: p.into(),
                key,
            }),
            None => {
                let name = if p == "fal" { "fal" } else { "Higgsfield" };
                return error(
                    StatusCode::BAD_REQUEST,
                    &format!("Connect your {name} key in Settings › Pictures first"),
                );
            }
        },
        None => None,
    };
    let mut reservation = None;
    if own.is_none() {
        // The whole bounded run is held before anything is made: every slide
        // and its one repair try. A refused hold stops it (a paused plan, a limit reached); it never runs unheld.
        // The slides are the plan's when it's already written, else a usual carousel's.
        let units = 2.
            * match (planned, kind) {
                (n, "carousel") if n > 0 => n as f64,
                (_, "carousel") => 8.,
                _ => 1.,
            };
        let r = ledger::reserve(
            &api.db,
            ledger::Reserve {
                company: co,
                user: &m.user.id,
                agent: "social",
                action_key: "social.infographic_image",
                units,
                reference: &s(&b["igId"], 40),
                credits: None,
                why: "",
            },
            api.ig.credits,
        )
        .await;
        match r {
            Ok(r) => reservation = Some(r.id.to_string()),
            Err(e) => return error(StatusCode::BAD_REQUEST, &e.to_string()),
        }
    }
    let name = s(&who["name"], 60);
    let site = s(&who["site"], 80);
    let job = match engine::start_engine(
        api.ig.clone(),
        EngineIn {
            action,
            company: co.into(),
            user: m.user.id.clone(),
            ig_id: ig_id(&b["igId"]),
            who: Who {
                name: if name.is_empty() {
                    "the author".into()
                } else {
                    name
                },
                site: (!site.is_empty()).then_some(site),
            },
            brand: Brand {
                style: String::new(),
                tone: String::new(),
                ..brand_of(&b["brand"], true)
            },
            look,
            source,
            plan,
            instruction: (!instruction.is_empty()).then_some(instruction),
            current: list(&b["current"], engine::MAX_SLIDES, 200, true)
                .into_iter()
                .filter(|k| k.starts_with(&company_prefix(co)))
                .collect(),
            look_picture,
            own,
            reservation: reservation.clone(),
        },
    )
    .await
    {
        Ok(j) => j,
        Err(e) => {
            eprintln!("infographic job: {e}");
            if let Some(r) = &reservation {
                let _ = ledger::refund(&api.db, r).await;
            }
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't start it. Try again.",
            );
        }
    };
    Json(json!({ "job": job.id, "state": job.state, "step": job.step })).into_response()
}
/// The slides and words the screen sent, all of them (`MAX_SLIDES` is checked before anything is made).
fn plan_of(v: &Value) -> Option<Value> {
    let slides = v["slides"].as_array()?;
    let slides: Vec<Value> = slides
        .iter()
        .map(|s| {
            let role = t(&s["role"]);
            let role = if ["single", "cover", "point", "closing"].contains(&role.as_str()) { role } else { "point".into() };
            json!({ "role": role, "texts": list(&s["texts"], usize::MAX, usize::MAX, true), "arrangement": str_of(&s["arrangement"], 600, true) })
        })
        .collect();
    (!slides.is_empty()
        && slides
            .iter()
            .all(|s| s["texts"].as_array().is_some_and(|a| !a.is_empty())))
    .then(|| json!({ "title": str_of(&v["title"], 160, true), "slides": slides }))
}
pub async fn make_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "social", &Method::GET).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Some(j) = engine::find_engine_job(
        &api.db,
        q.get("job").map_or("", String::as_str),
        &m.company_id,
    )
    .await
    else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let slides: Vec<Value> = j
        .slides
        .iter()
        .map(|s| {
            let by = if s["text"]["by"].is_null() { s["look"]["by"].clone() } else { s["text"]["by"].clone() };
            compact(json!({ "state": s["state"], "attempts": s["attempts"], "text": ok_note(&s["text"]), "colour": s["colour"],
                "look": ok_note(&s["look"]), "error": s["error"], "by": by }))
        })
        .collect();
    let out = compact(json!({
        "state": j.state, "step": j.step, "error": j.error, "plan": opt(&j.plan), "keys": j.keys, "pdfKey": j.pdf_key, "look": j.look,
    }));
    let mut out = out;
    out["slides"] = json!(slides);
    out["seconds"] = json!(seconds(j.started, j.done));
    Json(out).into_response()
}

// ---- /api/infographics/illustrate ----------------------------------------------------------------------------------
pub async fn illustrate_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if ILLUSTRATE_HITS.limited(&m.company_id, PER_HOUR) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "That's a lot of pictures in an hour. Try again a little later.",
        );
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let s = |v: &Value, n: usize| str_of(v, n, false);
    let png = |v: &Value| {
        data_url(v, &["data:image/png;base64,"], 6_000_000)
            .filter(|b| gtm_files::sniff_image(b).is_some_and(|k| k.0 == "png"))
    };
    let slides: Vec<Option<Slide>> = b["slides"]
        .as_array()
        .into_iter()
        .flatten()
        .take(10)
        .map(|o| {
            png(&o["blueprint"]).map(|bp| Slide {
                blueprint: bp,
                words: list(&o["words"], 60, 160, false),
                role: s(&o["role"], 20),
            })
        })
        .collect();
    if b.is_null() || slides.is_empty() || slides.iter().any(Option::is_none) {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let drawn: Vec<Vec<u8>> = b["refs"]
        .as_array()
        .into_iter()
        .flatten()
        .take(3)
        .filter_map(png)
        .collect();
    let mut approved = vec![];
    for k in list(&b["refKeys"], 3, 200, false) {
        if let Some(x) = read_company_image(&api.ig.files, &m.company_id, &k).await {
            approved.push(x);
        }
    }
    let st = &b["style"];
    let tp = &b["template"];
    let job = illustrate::start_illustration(
        api.ig.clone(),
        IllustrateIn {
            company: m.company_id.clone(),
            user: m.user.id.clone(),
            ig_id: ig_id(&b["igId"]),
            slides: slides.into_iter().flatten().collect(),
            refs: approved.into_iter().chain(drawn).take(3).collect(),
            palette: hexes(&b["palette"], false),
            style: Style {
                name: s(&st["name"], 40),
                hint: s(&st["hint"], 120),
                font: s(&st["font"], 200),
                hand: s(&st["hand"], 200),
            },
            brand: brand_of(&b["brand"], false),
            template: (s(&tp["name"], 40), s(&tp["hint"], 120)),
            mode: if b["mode"] == "polish" {
                "polish".into()
            } else {
                "create".into()
            },
        },
    );
    Json(json!({ "job": job.id, "state": job.state, "step": job.step })).into_response()
}
pub async fn illustrate_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "social", &Method::GET).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Some(j) = illustrate::get_job(q.get("job").map_or("", String::as_str))
        .filter(|j| j.company == m.company_id)
    else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let slides: Vec<Value> = j
        .slides
        .iter()
        .map(|s| {
            let by = if s["text"]["by"].is_null() { s["look"]["by"].clone() } else { s["text"]["by"].clone() };
            compact(json!({ "state": s["state"], "attempts": s["attempts"], "mode": s["mode"], "text": s["text"], "colour": s["colour"],
                "look": s["look"], "error": s["error"], "seconds": s["seconds"], "tries": s["tries"], "by": by }))
        })
        .collect();
    let mut out = compact(json!({
        "state": j.state, "step": j.step, "attempts": j.attempts, "key": j.key, "keys": j.keys, "pdfKey": j.pdf_key,
        "text": opt(&j.text), "colour": opt(&j.colour), "look": opt(&j.look), "error": j.error,
    }));
    out["slides"] = json!(slides);
    out["seconds"] = json!(seconds(j.started, j.done));
    Json(out).into_response()
}

// ---- /api/infographics/file ----------------------------------------------------------------------------------------
pub async fn file(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let k = q.get("k").map_or("", String::as_str);
    if !gtm_files::safe_key(k) || !k.starts_with(&company_prefix(&m.company_id)) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let pdf = k.ends_with(".pdf");
    serve(
        &api.ig.files,
        k,
        |_| {
            if pdf {
                "application/pdf".into()
            } else {
                "image/png".into()
            }
        },
        pdf.then_some("attachment; filename=\"carousel.pdf\""),
    )
    .await
}
