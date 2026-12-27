//! Chief › Dashboard (`chief.dashboard`) on the company's own numbers. Before, this view was
//! answered by the demo's fixtures on every company, so a brand-new company saw "Pipeline created $1.24M · HubSpot".
//! Now it reads the same warehouse the Results screen does (`crate::results`): pipeline, deals and won from the CRM,
//! ad spend when an ad account is linked, pipeline a week, and deals by where they came from. With no CRM it says so
//! (`empty: "crm"`) and the screen shows one step: connect the CRM. Never a made-up number.
use super::{R, ViewQuery, hash_of, same_or};
use serde_json::{Value, json};
use sqlx::PgPool;

/// "$1.2M", "$310K", "$4,200" (another currency: "EUR 4,200").
pub fn money(v: f64, currency: Option<&str>) -> String {
    let sym = match currency.unwrap_or("USD") {
        "USD" | "" => "$".to_owned(),
        c => format!("{c} "),
    };
    let a = v.abs();
    let sign = if v < 0. { "-" } else { "" };
    let body = if a >= 1_000_000. {
        format!("{:.2}M", a / 1_000_000.).replace(".00M", "M")
    } else if a >= 10_000. {
        format!("{}K", (a / 1000.).round())
    } else {
        let n = a.round() as i64;
        let s = n.to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(ch);
        }
        out
    };
    format!("{sign}{sym}{body}")
}

/// "2026-12-14" → "Dec 14" (as the chart's axis reads).
fn short_day(v: &Value) -> String {
    let s = v.as_str().unwrap_or("");
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_or_else(|_| s.to_owned(), |d| d.format("%b %-d").to_string())
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
/// % change now vs before, rounded; none when there was nothing before.
fn pct(p: &Value) -> Option<i64> {
    let (n, b) = (num(&p["now"]), num(&p["before"]));
    (b > 0.).then(|| (((n - b) / b) * 100.).round() as i64)
}

fn columns() -> Value {
    json!([
        { "id": "agent", "label": "Where it came from", "kind": "text", "width": 220 },
        { "id": "now", "label": "Pipeline", "kind": "number", "width": 130, "num": true },
        { "id": "before", "label": "Deals", "kind": "number", "width": 100, "num": true },
        { "id": "all", "label": "Won", "kind": "number", "width": 130, "num": true },
        { "id": "share", "label": "Deals won", "kind": "number", "width": 110, "num": true },
    ])
}

/// The view from the Results screen's numbers (`crate::results::build`), or the honest empty state.
pub fn from_results(r: &Value) -> Value {
    let crm_src = &r["sources"]["crm"];
    let crm = &r["crm"];
    let empty_table = json!({ "name": "Pipeline by source", "noun": ["source", "sources"], "total": 0, "columns": columns() });
    if crm.is_null() {
        let why = if crm_src["loading"] == true {
            "loading"
        } else if crm_src["failing"].is_string() {
            "failing"
        } else {
            "crm"
        };
        let summary = json!({
            "stats": [], "chart": { "value": "", "caption": "", "data": [] }, "table": empty_table, "empty": why,
            "crmName": crm_src["name"],
        });
        return json!({ "summary": summary, "rows": [] });
    }
    let cur = crm["currency"].as_str();
    let src_name = crm_src["name"].as_str().unwrap_or("CRM");
    let range = format!("{} – {}", short_day(&r["start"]), short_day(&r["end"]));
    let stat = |label: &str, p: &Value, value: String, vs: String| {
        let mut s = json!({ "label": label, "value": value, "vs": vs, "suffix": "%" });
        if let Some(c) = pct(p) {
            s["change"] = json!(c);
        }
        s
    };
    let mut stats = vec![
        stat(
            "Pipeline created",
            &crm["createdValue"],
            money(num(&crm["createdValue"]["now"]), cur),
            format!("{src_name} · {range}"),
        ),
        stat(
            "Deals created",
            &crm["created"],
            format!("{}", num(&crm["created"]["now"]) as i64),
            format!("{src_name} · {range}"),
        ),
        stat(
            "Won",
            &crm["wonValue"],
            money(num(&crm["wonValue"]["now"]), cur),
            format!("{src_name} · {} deals won", num(&crm["won"]["now"]) as i64),
        ),
    ];
    if let Some(sp) = r["spend"].as_object() {
        let total = &sp["total"];
        stats.push(stat(
            "Ad spend",
            total,
            money(num(&total["now"]), sp["currency"].as_str()),
            range.clone(),
        ));
    }
    let weeks = r["weeks"].as_array().cloned().unwrap_or_default();
    let data: Vec<Value> = weeks
        .iter()
        .map(|w| json!({ "label": short_day(&w["start"]), "all": num(&w["createdValue"]), "abm": 0, "search": 0 }))
        .collect();
    let last = weeks.last();
    let chart = json!({
        "value": last.map(|w| money(num(&w["createdValue"]), cur)).unwrap_or_default(),
        "caption": last.map(|w| format!("Week of {}", short_day(&w["start"]))).unwrap_or_default(),
        "data": data,
    });
    let rows: Vec<Value> = crm["bySource"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|s| {
            let name = s["source"].as_str().unwrap_or("");
            json!({ "id": name, "cells": {
                "agent": name, "now": money(num(&s["createdValue"]), cur), "before": num(&s["created"]) as i64,
                "all": money(num(&s["wonValue"]), cur), "share": num(&s["won"]) as i64,
            } })
        })
        .collect();
    let table = json!({ "name": "Pipeline by source", "noun": ["source", "sources"], "total": rows.len(), "columns": columns() });
    json!({ "summary": { "stats": stats, "chart": chart, "table": table, "empty": null, "crmName": src_name }, "rows": rows })
}

pub async fn view(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    // A warehouse that can't be read (not set up yet on this install) is the same as no CRM: never the demo's figures.
    let r = crate::results::results_for(db, company, "90d", chrono::Utc::now())
        .await
        .unwrap_or_else(|e| {
            eprintln!("[chief.dashboard] {e}");
            json!({ "crm": null, "sources": {} })
        });
    let v = from_results(&r);
    let body = json!({ "summary": v["summary"], "rows": v["rows"] });
    Ok(same_or(
        q.since,
        json!({ "version": hash_of(&body), "summary": v["summary"], "rows": v["rows"], "nextCursor": null, "updatedAt": super::EPOCH }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_crm_is_an_empty_state_never_numbers() {
        let r = json!({ "crm": null, "sources": { "crm": { "on": false, "loading": false, "failing": null, "name": "CRM" } }, "weeks": [] });
        let v = from_results(&r);
        assert_eq!(v["summary"]["empty"], "crm");
        assert_eq!(v["summary"]["stats"].as_array().expect("a list").len(), 0);
        assert_eq!(v["rows"].as_array().expect("a list").len(), 0);
        let s = v.to_string();
        for demo in ["1.24M", "310K", "HubSpot", "46", "412"] {
            assert!(!s.contains(demo), "demo figure {demo} in {s}");
        }
    }

    #[test]
    fn crm_loading_says_so() {
        let r = json!({ "crm": null, "sources": { "crm": { "on": true, "loading": true, "failing": null, "name": "HubSpot" } } });
        assert_eq!(from_results(&r)["summary"]["empty"], "loading");
    }

    #[test]
    fn real_crm_numbers_are_shown_as_they_are() {
        let r = json!({
            "start": "2026-09-26", "end": "2026-12-24",
            "sources": { "crm": { "on": true, "loading": false, "failing": null, "name": "Zoho CRM" } },
            "crm": { "currency": "USD", "created": { "now": 3, "before": 2 }, "createdValue": { "now": 45000, "before": 30000 },
                "won": { "now": 1, "before": 0 }, "wonValue": { "now": 12000, "before": 0 },
                "bySource": [{ "source": "Webinar", "created": 2, "createdValue": 40000, "won": 1, "wonValue": 12000 }] },
            "spend": null,
            "weeks": [{ "start": "2026-12-14", "createdValue": 5000 }, { "start": "2026-12-21", "createdValue": 40000 }],
        });
        let v = from_results(&r);
        let st = v["summary"]["stats"].as_array().expect("a list");
        assert_eq!(st[0]["value"], "$45K");
        assert_eq!(st[0]["change"], 50);
        assert_eq!(st[2]["value"], "$12K");
        assert!(
            st[2].get("change").is_none(),
            "no change shown when there was nothing before"
        );
        assert_eq!(v["summary"]["chart"]["value"], "$40K");
        assert_eq!(v["rows"][0]["cells"]["agent"], "Webinar");
        assert!(v["summary"]["empty"].is_null());
    }

    #[test]
    fn money_reads_plainly() {
        assert_eq!(money(1_240_000., None), "$1.24M");
        assert_eq!(money(2_000_000., Some("USD")), "$2M");
        assert_eq!(money(4200., None), "$4,200");
        assert_eq!(money(0., None), "$0");
        assert_eq!(money(4200., Some("EUR")), "EUR 4,200");
    }
}
