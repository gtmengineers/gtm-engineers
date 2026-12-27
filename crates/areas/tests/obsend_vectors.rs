//! Outbound's sending, inbox and meeting helpers give Node's answers (vectors/obsend.json from vectors/gen-obsend.mts).
use gtm_areas::outbound::sender::{CampaignSpec, instantly as I};
use gtm_areas::outbound::{
    bookings as B, campaign as C, r#loop as L, more as M, planner as P, ramp as Ra, replies as Rp,
    rules as Ru,
};
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/obsend.json")).expect("vectors")
}
fn at(s: &Value) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(s.as_str().expect("time"))
        .expect("rfc3339")
        .with_timezone(&chrono::Utc)
}
fn day(s: &Value) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s.as_str().expect("day"), "%Y-%m-%d").expect("day")
}
fn num(x: f64) -> Value {
    gtm_areas::toolkit::js::jnum(x)
}

#[test]
fn reply_rules() {
    let v = v();
    for c in v["intents"].as_array().expect("intents") {
        let (i, r) = Rp::rule_intent(c["in"].as_str().expect("in"), c["auto"] == true);
        assert_eq!(json!({ "intent": i, "reason": r }), c["out"], "{}", c["in"]);
    }
    for c in v["slots"].as_array().expect("slots") {
        assert_eq!(
            json!(Rp::propose_slots(&c["t"], at(&c["from"]))),
            c["out"],
            "{} {}",
            c["t"],
            c["from"]
        );
    }
    for c in v["snooze"].as_array().expect("snooze") {
        assert_eq!(
            json!(Rp::snooze_date(
                c["in"].as_str().expect("in"),
                at(&c["from"])
            )),
            c["out"],
            "{} {}",
            c["in"],
            c["from"]
        );
    }
}

#[test]
fn meetings() {
    let v = v();
    for c in v["bookings"].as_array().expect("bookings") {
        let got = B::parse_booking(&c["in"])
            .map_or(Value::Null, |(s, b)| json!({ "source": s, "b": b.json() }));
        let want = &c["out"];
        if want.is_null() {
            assert!(got.is_null(), "{}", c["in"]);
            continue;
        }
        assert_eq!(got["source"], want["source"]);
        for k in [
            "externalId",
            "email",
            "name",
            "startsAt",
            "cancelled",
            "company",
        ] {
            assert_eq!(got["b"][k], want["b"][k], "{k} of {}", c["in"]);
        }
    }
    for c in v["reminders"].as_array().expect("reminders") {
        let got = B::reminder_text(
            c["kind"].as_str().expect("k"),
            c["name"].as_str(),
            at(&c["starts"]),
            c["video"].as_str(),
        );
        assert_eq!(got, c["out"].as_str().expect("out"), "{c}");
    }
}

#[test]
fn planner_and_ramp() {
    let v = v();
    for c in v["plans"].as_array().expect("plans") {
        assert_eq!(
            P::plan_sending(&c["in"], P::today()),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in v["caps"].as_array().expect("caps") {
        assert_eq!(
            num(Ra::planned_cap(&c["r"], day(&c["day"]))),
            c["out"],
            "{c}"
        );
    }
    for c in v["poisson"].as_array().expect("poisson") {
        let got = Ru::poisson_le(c["k"].as_f64().expect("k"), c["l"].as_f64().expect("l"));
        let want = c["out"].as_f64().expect("out");
        assert!((got - want).abs() < 1e-12, "{c}: {got}");
    }
}

#[test]
fn reply_mining_and_scaling() {
    let v = v();
    for c in v["contacts"].as_array().expect("contacts") {
        let got = L::rule_contact(
            c["text"].as_str().expect("t"),
            c["from"].as_str().expect("f"),
        )
        .unwrap_or(Value::Null);
        assert_eq!(got, c["out"], "{}", c["text"]);
    }
    for c in v["may_name"].as_array().expect("may") {
        assert_eq!(
            json!(L::may_name(
                c["intent"].as_str().expect("i"),
                c["text"].as_str().expect("t")
            )),
            c["out"],
            "{c}"
        );
    }
    for c in v["scale"].as_array().expect("scale") {
        assert_eq!(
            L::scale_of(&c["in"]).unwrap_or(Value::Null),
            c["out"],
            "{}",
            c["in"]
        );
    }
}

#[test]
fn plans() {
    let v = v();
    for c in v["frameworks"].as_array().expect("fw") {
        let p = c["proof"].as_array().expect("p");
        let got: Vec<Value> = C::pick_frameworks(
            &c["offer"],
            p,
            c["have"]["pain"] == true,
            c["have"]["signal"] == true,
        )
        .into_iter()
        .map(|(f, cta)| json!({ "framework": f, "cta": cta }))
        .collect();
        assert_eq!(json!(got), c["out"], "{c}");
    }
    for c in v["mock_plans"].as_array().expect("mock") {
        let p = c["proof"].as_array().expect("p");
        let fws = C::pick_frameworks(&c["offer"], p, true, true);
        assert_eq!(
            C::mock_plan(&c["offer"], p, &fws, "Finance leaders"),
            c["out"],
            "{c}"
        );
    }
}

#[test]
fn find_more_filters() {
    let v = v();
    for c in v["passes"].as_array().expect("passes") {
        assert_eq!(
            json!(M::passes(&c["values"], &c["filters"])),
            c["out"],
            "{c}"
        );
    }
    for c in v["patch"].as_array().expect("patch") {
        assert_eq!(M::search_patch(&c["in"]), c["out"], "{}", c["in"]);
    }
    for c in v["lines"].as_array().expect("lines") {
        let f = |k: &str| c[k].as_f64().expect("n");
        assert_eq!(
            M::line_of(f("a") as i64, f("b") as i64, f("c") as i64),
            c["out"].as_str().expect("out")
        );
    }
}

#[test]
fn instantly_shapes() {
    let v = v();
    for c in v["events"].as_array().expect("events") {
        let e = I::parse_event(&c["in"]);
        let got = json!({ "externalId": e.external_id, "kind": e.kind, "campaignId": e.campaign_id, "email": e.email, "mailbox": e.mailbox,
            "step": e.step.map(num), "variant": e.variant.map(num), "at": e.at, "payload": e.payload });
        assert_eq!(got, c["out"], "{}", c["in"]);
    }
    for c in v["bodies"].as_array().expect("bodies") {
        let i = &c["in"];
        let spec = CampaignSpec {
            name: i["name"].as_str().expect("name").into(),
            mailboxes: i["mailboxes"]
                .as_array()
                .expect("m")
                .iter()
                .map(|x| x.as_str().expect("m").to_owned())
                .collect(),
            timezone: i["timezone"].as_str().expect("tz").into(),
            hours: i["hours"].is_object().then(|| {
                (
                    i["hours"]["from"].as_str().expect("f").into(),
                    i["hours"]["to"].as_str().expect("t").into(),
                )
            }),
            days: i["days"]
                .as_array()
                .map(|d| d.iter().map(|x| x.as_i64().expect("d")).collect()),
            start_date: i["startDate"].as_str().map(str::to_owned),
            steps: i["steps"].as_array().map(|s| {
                s.iter()
                    .map(|x| {
                        (
                            x["subject"].as_str().expect("s").into(),
                            x["body"].as_str().expect("b").into(),
                            x["delayDays"].as_i64().expect("d"),
                        )
                    })
                    .collect()
            }),
            daily_limit: i["dailyLimit"].as_i64(),
            unsubscribe_header: i["unsubscribeHeader"] == true,
        };
        assert_eq!(I::campaign_body(&spec), c["out"], "{i}");
    }
    for c in v["html"].as_array().expect("html") {
        assert_eq!(
            I::to_html(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out")
        );
    }
}
