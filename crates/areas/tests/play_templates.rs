use gtm_areas::plays::templates;
use serde_json::{Value, json};

#[test]
fn node_golden_templates() {
    let golden: Vec<Value> = serde_json::from_str(include_str!("../vectors/play-templates.json"))
        .expect("golden template value");
    assert_eq!(templates::all().len(), golden.len());
    for (template, expected) in templates::all().iter().zip(&golden) {
        let metadata = json!({
            "key": template.key, "name": template.name, "job": template.job,
            "description": template.description, "trigger": template.trigger,
            "entity": template.entity, "needs": template.needs, "hidden": template.hidden,
            "questions": template.questions,
        });
        let mut expected_metadata = expected.clone();
        expected_metadata
            .as_object_mut()
            .expect("golden template value")
            .remove("cases");
        assert_eq!(metadata, expected_metadata, "{} metadata", template.key);
        assert!(std::ptr::eq(
            templates::get(&template.key).expect("golden template value"),
            template
        ));
        for (i, case) in expected["cases"]
            .as_array()
            .expect("golden template value")
            .iter()
            .enumerate()
        {
            let result = templates::build(&template.key, &case["answers"]);
            if case["error"].is_string() {
                assert!(result.is_err(), "{} case {i}", template.key);
            } else {
                assert_eq!(
                    result.expect("golden template value"),
                    case["spec"],
                    "{} case {i}",
                    template.key
                );
                assert_eq!(
                    templates::summary(&template.key, &case["answers"])
                        .expect("golden template value"),
                    case["summary"],
                    "{} summary {i}",
                    template.key
                );
            }
        }
    }
}

#[test]
fn javascript_defaults_and_arbitrary_answers() {
    let empty = templates::build("tam", &json!({})).expect("default build");
    assert!(empty["source"]["search"].get("countries").is_none());
    assert!(empty["source"]["search"].get("employees_min").is_none());
    assert_eq!(empty["source"]["search"]["employees_max"], 100000);
    assert_eq!(empty["source"]["search"]["keywords"], json!(["companies"]));
    assert!(
        templates::summary("tam", &json!({}))
            .expect("summary")
            .starts_with("Find undefined companies")
    );

    let a = json!({"industry":"", "employees_min":0, "employees_max":0,
        "countries":null, "personas":[], "send":false, "slack":0});
    let spec = templates::build("tam", &a).expect("falsey values");
    assert_eq!(spec["source"]["search"]["keywords"], json!([""]));
    assert_eq!(spec["source"]["search"]["countries"], Value::Null);
    assert_eq!(spec["source"]["search"]["employees_max"], 0);
    assert_eq!(spec["columns"][2]["config"]["input"]["titles"], json!([]));
    assert_eq!(spec["destinations"], json!([]));
    assert!(
        spec["columns"][0]["config"]["question"]
            .as_str()
            .expect("question")
            .contains("0 to 0")
    );

    let capped = templates::build(
        "lookalikes",
        &json!({"seeds":"example.test", "employees_max":200000}),
    )
    .expect("lookalikes");
    assert_eq!(capped["source"]["search"]["employees_max"], 100000);
    let social = templates::build(
        "x_engagers",
        &json!({"accounts":" @alpha,\n @beta,,\n", "personas":null}),
    )
    .expect("accounts");
    assert_eq!(social["source"]["accounts"], json!(["@alpha", "@beta"]));
    assert!(templates::build("linkedin_engagers", &json!({"personas":"CEO"})).is_err());
    assert!(templates::build("x_engagers", &json!({"accounts":[42]})).is_err());
    assert!(templates::build("missing", &json!({})).is_err());
    assert!(templates::summary("missing", &json!({})).is_err());
    assert_eq!(
        templates::summary("custom", &json!({})).expect("custom summary"),
        ""
    );
}

#[test]
fn report_options_follow_nullish_and_truthy_rules() {
    let default = templates::report_steps(&json!({}));
    assert_eq!(
        default[0]["config"]["report"]["sources"],
        json!(["site", "linkedin", "jobs", "news"])
    );
    assert_eq!(default[0]["config"]["report"]["length"], "full");
    assert!(default[0].get("run_condition").is_none());
    let options =
        templates::report_steps(&json!({"length":"", "checks":false, "offer":0, "when":""}));
    assert_eq!(options[0]["config"]["report"]["length"], "");
    assert_eq!(options[0]["config"]["report"]["checks"], false);
    assert_eq!(options[1]["config"]["context"]["offer"], 0);
    assert_eq!(
        options[1]["config"]["prompt"],
        default[1]["config"]["prompt"]
    );
    assert!(options[0].get("run_condition").is_none());
}
