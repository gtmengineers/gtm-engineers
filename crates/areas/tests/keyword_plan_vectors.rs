//! The keyword plan's pure logic against Node's own output (vectors/gen-keyword-plan.mts → keyword-plan.json).

use gtm_areas::ads::engine::BoxFut;
use gtm_areas::gads::plan::{self, Inputs, Kw, Plan};
use gtm_areas::gads::{Got, PlanIo, WriteOut, google, push, write};
use gtm_connections::google_ads::{GadsError, plain_google};
use serde_json::{Value, json};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/keyword-plan.json")).expect("vectors")
}

/// The same fixed judge as the generator's.
struct Judge(String);
impl PlanIo for Judge {
    fn competitor_bids<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async { Ok(Got::default()) })
    }
    fn planner_site<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async { Ok(Got::default()) })
    }
    fn planner_seeds<'a>(
        &'a self,
        _: &'a str,
        _: &'a [String],
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Option<Got>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn autocomplete<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async { Ok(Got::default()) })
    }
    fn volumes<'a>(
        &'a self,
        _: &'a str,
        _: &'a [String],
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async { Ok(Got::default()) })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        state: &'a str,
        qs: &'a Value,
    ) -> BoxFut<'a, Result<(Value, f64, String), String>> {
        Box::pin(async move {
            let kw = state.matches("<keyword id=").count();
            if self.0 == "throw" && kw > 10 {
                return Err("judge down".into());
            }
            let len = state.encode_utf16().count();
            let mut answers = serde_json::Map::new();
            for (n, (q, v)) in qs.as_object().expect("questions").iter().enumerate() {
                let keys: Vec<&String> = v["criteria"]
                    .as_object()
                    .map(|o| o.keys().collect())
                    .unwrap_or_default();
                if self.0 == "odd" && n % 3 == 2 {
                    answers.insert(q.clone(), json!({ "choice": "g999" }));
                } else if !keys.is_empty() {
                    answers.insert(q.clone(), json!({ "choice": keys[(len + n) % keys.len()] }));
                }
            }
            Ok((Value::Object(answers), 0.001, "test".into()))
        })
    }
    fn name<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<Option<WriteOut>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn pages<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Vec<String>> {
        Box::pin(async { vec![] })
    }
}

#[test]
fn norm_junk_estimate() {
    let v = vectors();
    for c in v["norms"].as_array().expect("test") {
        let t = c["t"].as_str().expect("test");
        assert_eq!(plan::norm(t), c["n"].as_str().expect("test"), "norm {t:?}");
        assert_eq!(
            plan::JUNK.is_match(&plan::norm(t)),
            c["junk"].as_bool().expect("test"),
            "junk {t:?}"
        );
    }
    for c in v["estimates"].as_array().expect("test") {
        let got = plan::estimate_usd(
            c["competitors"].as_u64().expect("test") as usize,
            c["google"].as_bool().expect("test"),
        );
        assert_eq!(got, c["usd"].as_f64().expect("test"), "{c}");
    }
}

#[tokio::test]
async fn grouping_matches_node() {
    let v = vectors();
    for c in v["groupCases"].as_array().expect("test") {
        let i: Inputs = serde_json::from_value(c["inputs"].clone()).expect("test");
        let kept: Vec<Kw> = serde_json::from_value(c["kept"].clone()).expect("test");
        let io = Judge(c["mode"].as_str().expect("test").into());
        let (campaigns, usd) = plan::draft_groups(&io, "co", &i, &kept).await;
        let want = &c["out"];
        assert_eq!(
            serde_json::to_value(&campaigns).expect("test"),
            want["campaigns"],
            "{} keywords, mode {}",
            kept.len(),
            c["mode"]
        );
        assert_eq!(
            usd,
            want["usd"].as_f64().expect("test"),
            "usd for {} keywords",
            kept.len()
        );
    }
}

#[test]
fn editor_file_and_push_operations() {
    let v = vectors();
    let p = Plan::from_json(&v["plan"]).expect("test");
    let i: Inputs = serde_json::from_value(v["inputs"].clone()).expect("test");
    assert_eq!(plan::editor_csv(&p, &i), v["csv"].as_str().expect("test"));
    let (ops, counts) =
        push::operations("1234567890", &p, &i, 25.5, "GTM Engineers 2026-12-18 10:00");
    assert_eq!(json!({ "ops": ops, "counts": counts }), v["ops"]);
}

#[test]
fn ad_checks_and_tells() {
    let v = vectors();
    for c in v["checks"].as_array().expect("test") {
        let got = write::check(
            c["format"].as_str().expect("test"),
            &c["o"],
            c["src"].as_str().expect("test"),
        );
        assert_eq!(json!(got), c["out"], "{}", c["o"]);
    }
    for c in v["tells"].as_array().expect("test") {
        assert_eq!(
            json!(write::tells(c["t"].as_str().expect("test"))),
            c["out"],
            "{}",
            c["t"]
        );
    }
    assert_eq!(write::SKILL_RSA, v["skills"]["rsa"].as_str().expect("test"));
    assert_eq!(
        write::SKILL_AD_GROUP_NAMES,
        v["skills"]["names"].as_str().expect("test")
    );
}

#[test]
fn trend_and_google_errors() {
    let v = vectors();
    let n = |x: &Value| gtm_areas::toolkit::js::to_number(x);
    for c in v["trends"].as_array().expect("test") {
        let got = google::trend12(&c["ms"], |m| {
            (n(&m["year"]), n(&m["month"]), m["search_volume"].clone())
        });
        assert_eq!(
            got.map_or(Value::Null, |t| json!(
                t.iter()
                    .map(|x| gtm_areas::toolkit::js::jnum(*x))
                    .collect::<Vec<_>>()
            )),
            c["out"],
            "{}",
            c["ms"]
        );
    }
    const MONTHS: [&str; 12] = [
        "JANUARY",
        "FEBRUARY",
        "MARCH",
        "APRIL",
        "MAY",
        "JUNE",
        "JULY",
        "AUGUST",
        "SEPTEMBER",
        "OCTOBER",
        "NOVEMBER",
        "DECEMBER",
    ];
    for c in v["gTrends"].as_array().expect("test") {
        let got = google::trend12(&c["ms"], |m| {
            let mo = MONTHS
                .iter()
                .position(|x| Some(*x) == m["month"].as_str())
                .map_or(0., |p| p as f64 + 1.);
            (n(&m["year"]), mo, m["monthlySearches"].clone())
        });
        assert_eq!(
            got.map_or(Value::Null, |t| json!(
                t.iter()
                    .map(|x| gtm_areas::toolkit::js::jnum(*x))
                    .collect::<Vec<_>>()
            )),
            c["out"]
        );
    }
    for c in v["plain"].as_array().expect("test") {
        let e = GadsError::new(
            c["status"].as_u64().expect("test") as u16,
            c["message"].as_str().expect("test"),
            c["code"].as_str().expect("test"),
            c["reconnect"].as_bool().expect("test"),
        );
        assert_eq!(plain_google(&e), c["out"].as_str().expect("test"));
    }
}
