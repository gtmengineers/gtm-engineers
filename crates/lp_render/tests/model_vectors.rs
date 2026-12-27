//! Golden vectors from Node (`vectors/gen-model.mts` → `vectors/model.json`) for the landing-page model cluster:
//! lp, lp-versions, lp-proof, lp-ebook, lp-ads, lp-results, lp-results-more, lp-designs (+ lp-samples), abm-ad.
use gtm_lp_render::{abm_ad, ads, designs, ebook, lp, proof, results, results_more, versions};
use serde_json::{Value, json};

fn data() -> Value {
    serde_json::from_str(include_str!("../vectors/model.json")).expect("model.json")
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn os(v: &Value) -> Option<&str> {
    v.as_str()
}
fn ov(v: &Value) -> Option<&Value> {
    if v.is_null() { None } else { Some(v) }
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}
fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
fn opt_str(o: Option<String>) -> Value {
    o.map_or(Value::Null, Value::String)
}

/// Equal as JSON, numbers within 1e-9 relative (libm vs V8 can differ in the last bits).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (
                x.as_f64().unwrap_or(f64::NAN),
                y.as_f64().unwrap_or(f64::NAN),
            );
            x == y || (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1e-300)
        }
        (Value::Null, Value::String(n)) | (Value::String(n), Value::Null) => n == "NaN",
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((k1, v1), (k2, v2))| k1 == k2 && same(v1, v2))
        }
        _ => a == b,
    }
}

fn run(name: &str, a: &[Value]) -> Value {
    let g = |i: usize| a.get(i).unwrap_or(&Value::Null);
    match name {
        // lp-proof
        "https_ok" => json!(proof::https_ok(g(0))),
        "approval_problem" => opt_str(proof::approval_problem(g(0))),
        "usable" => json!(proof::usable(g(0))),
        "proof_name" => json!(proof::proof_name(g(0))),
        "proof_text" => json!(proof::proof_text(g(0))),
        "target_of" => proof::target_of(ov(g(0)), ov(g(1))),
        "industry_score" => json!(proof::industry_score(&strs(g(0)), &strs(g(1)))),
        "rank_proof" => json!(proof::rank_proof(&arr(g(0)), &strs(g(1)), g(2))),
        "pick_for" => proof::pick_for(
            s(g(0)),
            ov(g(1)),
            g(2),
            g(3),
            g(4).as_u64().map(|n| n as usize),
        ),
        "fill_proof" => proof::fill_proof(s(g(0)), ov(g(1)), ov(g(2)), g(3)).unwrap_or(Value::Null),
        "proof_fields" => Value::Object(proof::proof_fields(s(g(0)), &arr(g(1)))),
        "numbers_in" => json!(proof::numbers_in(s(g(0)))),
        "unsourced" => json!(proof::unsourced(s(g(0)), &strs(g(1)))),
        "names_competitor" => opt_str(proof::names_competitor(s(g(0)), &strs(g(1)))),
        "clean_proof" => proof::clean_proof(g(0), ov(g(1))),
        "case_from_html" => proof::case_from_html(s(g(0)), s(g(1))),
        "kinds_for" => proof::kinds_for().clone(),
        // lp-ebook
        "edition_for" => ebook::edition_for(g(0), ov(g(1)), os(g(2))),
        "edition_name" => json!(ebook::edition_name(g(0), ov(g(1)))),
        "edition_blocks" => ebook::edition_blocks(g(0), os(g(1)), g(2)),
        "reader_html" => json!(ebook::reader_html(
            g(0),
            os(g(1)),
            g(2),
            g(3),
            g(4),
            g(5).as_i64().unwrap_or(0)
        )),
        "new_edition" => ebook::new_edition(g(0), g(1)),
        "clean_ebook" => {
            let mut q = strs(g(2)).into_iter();
            ebook::clean_ebook_with(g(0), ov(g(1)), &mut || q.next().unwrap_or_default())
        }
        "changed_fields" => json!(ebook::changed_fields(g(0), s(g(1)), s(g(2)))),
        "block_for" => ebook::block_for(g(0), s(g(1)), s(g(2))),
        "apply_ebook_patch" => ebook::apply_ebook_patch(g(0), g(1)),
        // abm-ad
        "fill" => opt_str(abm_ad::fill(s(g(0)), g(1))),
        "check_ad" => json!(abm_ad::check_ad(g(0), s(g(1)), &strs(g(2)))),
        "ad_out" => abm_ad::ad_out().clone(),
        // lp-results
        "norm_cdf" => json!(results::norm_cdf(f(g(0)))),
        "two_proportion" => results::two_proportion(f(g(0)), f(g(1)), f(g(2)), f(g(3))),
        "verdict" => results::verdict(g(0), g(1)),
        "build_results" => results::build_results(g(0), g(1).as_i64().unwrap_or(0)),
        // lp-results-more
        "meetings_card" => results_more::meetings_card(g(0)),
        "norm_name" => json!(results_more::norm_name(g(0))),
        "host_of" => json!(results_more::host_of(g(0))),
        "booking_matcher" => results_more::booking_matcher(&arr(g(0))).booking(g(1)),
        "account_matcher" => results_more::account_matcher(&arr(g(0))).company(g(1)),
        "section_label" => json!(results_more::section_label(ov(g(0)))),
        "read_to" => results_more::read_to(&arr(g(0)), &arr(g(1)), &arr(g(2))),
        // lp-versions
        "bucket" => json!(versions::bucket(s(g(0)))),
        "in_holdout" => json!(versions::in_holdout(s(g(0)), s(g(1)), f(g(2)))),
        "letter_for" => json!(versions::letter_for(s(g(0)), &strs(g(1)))),
        "color_for" => json!(versions::color_for(g(0))),
        "cond_words" => json!(versions::cond_words(g(0))),
        "audience_words" => json!(versions::audience_words(g(0))),
        "match_audience" => opt_str(versions::match_audience(g(0), g(1))),
        "account_audience" => versions::to_audience_account(g(0)),
        "apply_overrides" => {
            versions::apply_overrides(g(0), g(1), g(2).as_bool().unwrap_or(false), g(3))
        }
        "merge_overrides" => versions::merge_overrides(g(0), g(1)),
        "fold_rules" => versions::fold_rules(g(0).clone()),
        "resolve" => versions::resolve(g(0), g(1), g(2)),
        "fill_part" => json!(versions::fill_part(g(0), s(g(1)), ov(g(2)))),
        "clean_audience" => versions::clean_audience(g(0)),
        // lp
        "fields" => lp::fields().clone(),
        "kind_label" => lp::kind_label().clone(),
        "slugify" => json!(lp::slugify(s(g(0)))),
        "lines" => json!(lp::lines(g(0))),
        "cells" => json!(lp::cells(s(g(0)))),
        "tag_values" => lp::tag_values(g(0), s(g(1))),
        "fill_field" => opt_str(lp::fill_field(s(g(0)), g(1), s(g(2)))),
        "computed" => {
            let (v, w) = lp::computed(g(0), g(1), s(g(2)));
            json!([v, w])
        }
        "migrate_page" => lp::migrate_page(g(0)),
        "original" => json!(lp::original(g(0), s(g(1)))),
        "part_label" => json!(lp::part_label(g(0), s(g(1)))),
        "shown" => json!(lp::shown(g(0), g(1), s(g(2)), s(g(3)))),
        "check_version" => {
            let comps = strs(g(3));
            json!(lp::check_version(g(0), g(1), g(2), &comps))
        }
        // lp-ads
        "slug" => json!(ads::slug(s(g(0)))),
        "free_campaign" => json!(ads::free_campaign(s(g(0)), g(1), os(g(2)))),
        "tracked_link" => json!(ads::tracked_link(s(g(0)), g(1))),
        "read_link" => ads::read_link(s(g(0))),
        "lands_on" => json!(ads::lands_on(g(0), s(g(1)))),
        "link_problems" => json!(ads::link_problems(g(0), g(1), s(g(2)))),
        "ad_audience" => ads::ad_audience(g(0)),
        "utm_catches" => json!(ads::utm_catches(g(0), g(1))),
        "ctr_of" => ads::ctr_of(g(0)).map_or(Value::Null, |x| json!(x)),
        "read_landing" => ads::read_landing(os(g(0)), g(1)),
        "landing_warnings" => json!(ads::landing_warnings(g(0), g(1))),
        "industries_of" => json!(ads::industries_of(ov(g(0)))),
        "version_for_industry" => json!(ads::version_for_industry(g(0), os(g(1)))),
        "campaign_link" => json!(ads::campaign_link(s(g(0)), s(g(1)), g(2), os(g(3)))),
        // lp-designs / lp-samples
        "design_keys" => json!(designs::design_keys()),
        "designs_for" => json!(designs::designs_for(s(g(0)))),
        "design_type_label" => json!(designs::design_type_label(s(g(0)))),
        "design_theme" => json!(designs::design_theme(s(g(0)))),
        "topic_of" => designs::topic_of(os(g(0))).clone(),
        "firms_for" => json!(designs::firms_for(g(0))),
        "shot_for" => designs::shot_for(g(0), s(g(1)), os(g(2))),
        // seq
        "from_template" => lp::from_template(s(g(0)), g(1), g(2).as_i64().unwrap_or(0)),
        "from_design" => designs::from_design(
            s(g(0)),
            g(1),
            g(2).as_i64().unwrap_or(0),
            g(3).as_bool().unwrap_or(false),
        ),
        "sid" => json!(lp::sid(g(0).as_i64().unwrap_or(0))),
        other => panic!("no port for {other}"),
    }
}

fn check(list: &Value) -> (usize, Vec<String>) {
    let mut bad = Vec::new();
    let cases = list.as_array().expect("cases");
    for (i, c) in cases.iter().enumerate() {
        let name = s(&c["f"]);
        let got = run(name, c["a"].as_array().map_or(&[][..], Vec::as_slice));
        if !same(&got, &c["o"]) {
            let short = |v: &Value| {
                let t = v.to_string();
                if t.len() > 1500 {
                    format!(
                        "{}…",
                        &t[..t.char_indices().nth(1500).map_or(t.len(), |x| x.0)]
                    )
                } else {
                    t
                }
            };
            bad.push(format!(
                "#{i} {name}({})\n  want {}\n  got  {}",
                short(&c["a"]),
                short(&c["o"]),
                short(&got)
            ));
        }
    }
    (cases.len(), bad)
}

#[test]
fn model_vectors() {
    let d = data();
    let (n, bad) = check(&d["cases"]);
    assert!(
        bad.is_empty(),
        "{} of {n} cases differ:\n{}",
        bad.len(),
        bad.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn model_vectors_seq() {
    // fromTemplate / fromDesign share the section-id counter: replay them in order from a fresh counter.
    lp::reset_sid();
    let d = data();
    let (n, bad) = check(&d["seq"]);
    assert!(
        bad.is_empty(),
        "{} of {n} seq cases differ:\n{}",
        bad.len(),
        bad.iter().take(10).cloned().collect::<Vec<_>>().join("\n")
    );
}
