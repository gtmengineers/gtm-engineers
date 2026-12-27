//! Outbound's pure helpers against vectors made by Node (`vectors/gen-outbound.mts` → `vectors/outbound.json`): spintax,
//! balanced picks, similarity, email checks, frameworks and the stand-in writer, offer scores, proof lines, the Results
//! diagnosis, shared-market keys, "why here", what a play needs, US states.
use gtm_areas::outbound::{
    checks as C, diagnose as D, frameworks as F, needs as N, offer as O, registries as R,
    shared as Sh, similarity as Si, spin as Sp, views as V,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/outbound.json")).expect("vectors")
}
fn st(x: &Value) -> &str {
    x.as_str().unwrap_or("")
}
fn strs(x: &Value) -> Vec<String> {
    x.as_array()
        .map(|a| a.iter().map(|s| st(s).to_owned()).collect())
        .unwrap_or_default()
}
fn opt(x: &Value) -> Option<&str> {
    x.as_str()
}

#[test]
fn spintax_and_picks() {
    let v = v();
    for c in v["versions"].as_array().expect("versions") {
        let src = st(&c["in"]);
        assert_eq!(json!(Sp::versions(src, 200)), c["out"], "versions {src:?}");
        assert_eq!(json!(Sp::versions(src, 3)), c["cap3"], "cap 3 {src:?}");
        assert_eq!(json!(Sp::has_spin(src)), c["has"], "has_spin {src:?}");
    }
    let p = &v["picks"];
    let mut counts: BTreeMap<String, Vec<i64>> = Sp::count_picks(&[]);
    for (i, seed) in p["seeds"].as_array().expect("seeds").iter().enumerate() {
        let picks = Sp::pick_all(&p["sets"], &mut counts, st(seed));
        assert_eq!(picks, p["picks"][i], "picks {i}");
        assert_eq!(
            Value::Object(Sp::resolve(&p["sets"], &picks)),
            p["resolved"][i],
            "resolve {i}"
        );
    }
    let node: BTreeMap<String, Vec<i64>> =
        serde_json::from_value(p["counts"].clone()).expect("counts");
    let ours: BTreeMap<String, Vec<i64>> = counts
        .into_iter()
        .filter(|(k, _)| node.contains_key(k))
        .collect();
    assert_eq!(ours, node);
    let keys = vec!["A".to_owned(), "B".to_owned(), "C".to_owned()];
    let mut used: HashMap<String, i64> = HashMap::new();
    for (i, seed) in p["seeds"].as_array().expect("seeds").iter().enumerate() {
        assert_eq!(
            Sp::pick_variant(&keys, &mut used, st(seed)),
            st(&p["variants"][i]),
            "variant {i}"
        );
    }
}

#[test]
fn similarity() {
    let v = v();
    let texts = strs(&v["texts"]);
    let mut k = 0;
    for a in &texts {
        for b in &texts {
            let want = v["overlap"][k].as_f64().expect("n");
            assert!(
                (Si::overlap(a, b) - want).abs() < 1e-12,
                "overlap {a:?} {b:?}"
            );
            k += 1;
        }
    }
    let rep: Vec<Value> = Si::repeated_sentences(&texts)
        .into_iter()
        .map(|(s, c, share)| json!({ "sentence": s, "count": c, "share": share }))
        .collect();
    assert_eq!(json!(rep), v["repeated"]);
    let flagged: HashSet<String> =
        ["We help legal teams sign contracts in two days.".to_owned()].into();
    for (i, t) in texts.iter().enumerate() {
        assert_eq!(
            json!(Si::uses_sentence(t, &flagged)),
            v["uses"][i],
            "uses {i}"
        );
    }
}

#[test]
fn email_checks() {
    let v = v();
    let mut texts = strs(&v["texts"]);
    texts.extend(["{{first_name}} hi  there", "", "  a\tb\nc "].map(String::from));
    for (i, t) in texts.iter().enumerate() {
        assert_eq!(json!(C::word_count(t)), v["words"][i], "words {t:?}");
    }
    for (i, t) in [
        "Hi {{first_name}}",
        "Hi {{sendingAccountFirstName}}",
        "Hi [Name]",
        "{a|b}",
        "{x}",
        "clean",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(json!(C::unfilled(t)), v["unfilled"][i], "unfilled {t:?}");
    }
    for c in v["emails"].as_array().expect("emails") {
        let e = &c["e"];
        let email = C::Email {
            subject: st(&e["subject"]),
            body: st(&e["body"]),
            followup: st(&e["followup"]),
            words: e["words"].as_u64().expect("w") as usize,
            optout: st(&e["optout"]),
        };
        assert_eq!(
            json!(C::check_email(
                &email,
                "soft",
                None,
                &["Acme Legal".to_owned()]
            )),
            c["soft"],
            "soft {}",
            e["subject"]
        );
        assert_eq!(
            json!(C::check_email(&email, "hard", Some("soft"), &[])),
            c["hard"],
            "hard {}",
            e["subject"]
        );
    }
    for c in v["subjects"].as_array().expect("subjects") {
        assert_eq!(
            json!(C::subject_problems(st(&c["in"]))),
            c["out"],
            "subject {}",
            c["in"]
        );
    }
    for c in v["sets"].as_array().expect("sets") {
        let out = C::check_sets(&c["sets"], &strs(&c["unnamed"]), c["ps"] == true);
        assert_eq!(Value::Object(out.clone()), c["out"], "sets {}", c["sets"]);
        assert_eq!(json!(C::set_problem_count(&out)), c["n"]);
    }
    for c in v["assemble"].as_array().expect("assemble") {
        let p = c["in"].as_object().expect("parts");
        assert_eq!(C::assemble(p), c["out"]);
        assert_eq!(json!(C::body_words(p)), c["words"]);
    }
}

#[test]
fn frameworks_and_stand_in_writer() {
    let v = v();
    for c in v["available"].as_array().expect("available") {
        let h = &c["in"];
        let have = F::Have {
            proof: h["proof"] == true,
            asset: h["asset"] == true,
            kind: st(&h["type"]),
            guarantee: h["guarantee"] == true,
            pain: h["pain"] == true,
            signal: h["signal"] == true,
        };
        assert_eq!(
            json!(F::available(&have).iter().map(|f| f.id).collect::<Vec<_>>()),
            c["out"],
            "{h}"
        );
    }
    for c in v["signals"].as_array().expect("signals") {
        assert_eq!(
            F::signal_phrase(st(&c["raw"]), st(&c["co"])),
            st(&c["out"]),
            "{}",
            c["raw"]
        );
    }
    let facts = v["facts"].as_array().expect("facts");
    for c in v["mocks"].as_array().expect("mocks") {
        let x = &facts[c["facts"].as_u64().expect("i") as usize];
        let f = F::Facts {
            company: st(&x["company"]),
            title: opt(&x["title"]),
            signal: opt(&x["signal"]),
            promise: st(&x["promise"]),
            proof: opt(&x["proof"]),
        };
        let got = F::mock_middle(
            F::framework(c["f"].as_i64().expect("f")),
            &f,
            c["attempt"].as_u64().expect("a"),
            &strs(&c["avoid"]),
            c["shorter"] == true,
        );
        assert_eq!(
            got,
            st(&c["out"]),
            "framework {} facts {} attempt {}",
            c["f"],
            c["facts"],
            c["attempt"]
        );
    }
    for c in v["prompts"].as_array().expect("prompts") {
        let o = &c["o"];
        let (avoid, reasons) = (strs(&o["avoid"]), strs(&o["reasons"]));
        let p = F::PromptIn {
            promise: st(&o["promise"]),
            asset: opt(&o["asset"]),
            proof: opt(&o["proof"]),
            avoid: &avoid,
            reasons: &reasons,
        };
        assert_eq!(
            F::writer_prompt(F::framework(c["f"].as_i64().expect("f")), &p),
            st(&c["out"]),
            "prompt {}",
            c["f"]
        );
    }
}

#[test]
fn offer_scores_and_proof() {
    let v = v();
    for c in v["scores"].as_array().expect("scores") {
        assert_eq!(
            O::score_json(st(&c["type"]), &c["a"]),
            c["out"],
            "{} {}",
            c["type"],
            c["a"]
        );
    }
    for c in v["proofs"].as_array().expect("proofs") {
        assert_eq!(json!(O::proof_line(&c["in"])), c["out"], "{}", c["in"]);
    }
}

fn input(d: &Value) -> D::Input {
    let f = |k: &str| d[k].as_f64().unwrap_or(0.);
    D::Input {
        contacts: f("contacts"),
        emails: d["emails"].as_f64(),
        replies: f("replies"),
        positive: f("positive"),
        bounces: f("bounces"),
        meetings: f("meetings"),
        fit: d["fit"].as_object().map(|x| {
            (
                x["judged"].as_f64().unwrap_or(0.),
                x["keep"].as_f64().unwrap_or(0.),
            )
        }),
        median_reply_minutes: d["median_reply_minutes"].as_f64(),
        groups: d["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|g| D::Group {
                key: st(&g["key"]).into(),
                name: st(&g["name"]).into(),
                contacts: g["contacts"].as_f64().unwrap_or(0.),
                positive: g["positive"].as_f64().unwrap_or(0.),
                bounces: g["bounces"].as_f64(),
                emails: g["emails"].as_f64(),
                href: g["href"].as_str().map(str::to_owned),
            })
            .collect(),
        others: d["others"]
            .as_object()
            .map(|o| (o["pcpl"].as_f64(), o["senders"].as_f64().unwrap_or(0.))),
    }
}

#[test]
fn results_diagnosis() {
    let v = v();
    for c in v["limits"].as_array().expect("limits") {
        assert_eq!(
            D::limits_of(&c["in"]).json(),
            c["out"],
            "limits {}",
            c["in"]
        );
    }
    for c in v["diag"].as_array().expect("diag") {
        let got = D::diagnose(&input(&c["in"]), &D::limits_of(&c["limits"]));
        assert_eq!(got, c["out"], "diagnose {} with {}", c["in"], c["limits"]);
    }
}

#[test]
fn markets_sources_why_needs_states() {
    let v = v();
    for c in v["markets"].as_array().expect("markets") {
        assert_eq!(
            Sh::market_of(&c["in"]).json(),
            c["out"],
            "market {}",
            c["in"]
        );
        assert_eq!(Sh::industry_key(&c["in"]), st(&c["industry"]));
    }
    for c in v["sources"].as_array().expect("sources") {
        assert_eq!(
            Sh::source_key(&c["in"]),
            st(&c["out"]),
            "source {}",
            c["in"]
        );
    }
    for c in v["why"].as_array().expect("why") {
        assert_eq!(
            V::why_here(c["in"].as_object().expect("o")),
            st(&c["out"]),
            "why {}",
            c["in"]
        );
    }
    for c in v["needs"].as_array().expect("needs") {
        let needs: Vec<N::Need> = c["in"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| N::Need {
                app: st(&n["app"]).into(),
                name: st(&n["name"]).into(),
                why: st(&n["why"]).into(),
                required: n["required"] == true,
                connected: n["connected"] == true,
            })
            .collect();
        assert_eq!(json!(N::missing_message(&needs)), c["out"]);
    }
    for c in v["tneeds"].as_array().expect("tneeds") {
        let f = strs(&c["in"]);
        assert_eq!(
            json!(N::template_needs(
                &f.iter().map(String::as_str).collect::<Vec<_>>()
            )),
            c["out"]
        );
    }
    for c in v["states"].as_array().expect("states") {
        assert_eq!(
            json!(R::state_of(
                &strs(&c["in"]["locations"]),
                &strs(&c["in"]["places"])
            )),
            c["out"],
            "state {}",
            c["in"]
        );
    }
}
