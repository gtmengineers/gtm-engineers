use gtm_core::{countries, dates, job_title, money, uid};
use serde_json::Value;
fn vectors(name: &str) -> Vec<Value> {
    serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{}/vectors/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("vectors exist"),
    )
    .expect("valid vectors")
}
#[test]
fn money_vectors() {
    for v in vectors("money") {
        let n = v["input"].as_f64().unwrap_or_else(|| {
            match v["input"].as_str().expect("number label") {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                _ => panic!("unknown number"),
            }
        });
        let per = v["per"].as_str();
        let actual = match v["fn"].as_str().expect("fn") {
            "money" => money::money(n, per),
            "cents" => money::cents(n, per),
            _ => money::about(n, per),
        };
        assert_eq!(actual, v["output"].as_str().expect("output"), "{v}");
    }
}
#[test]
fn title_vectors() {
    for v in vectors("job-title") {
        assert_eq!(
            job_title::job_title(v["input"].as_str().expect("input")),
            v["output"].as_str().expect("output"),
            "{v}"
        );
    }
}
#[test]
fn country_vectors() {
    for v in vectors("countries") {
        let s = v["input"].as_str().expect("input");
        assert_eq!(countries::country_code(s), v["code"].as_str(), "{v}");
        assert_eq!(
            countries::country_name(s),
            v["name"].as_str().expect("name"),
            "{v}"
        );
    }
    let actual: Value = serde_json::to_value(countries::COUNTRIES).expect("serialize");
    let expected: Value =
        serde_json::from_str(include_str!("../vectors/country-list.json")).expect("list");
    assert_eq!(actual, expected);
}
#[test]
fn date_vectors() {
    for v in vectors("dates") {
        let kind = v["fn"].as_str().expect("fn");
        let actual = match kind {
            "fmtClock" => dates::fmt_clock(v["input"].as_str().expect("string")),
            "fmtHour" => dates::fmt_hour(v["input"].as_f64().expect("number")),
            _ => {
                let zone = v["zone"].as_str().expect("zone");
                let options = dates::DateOptions {
                    zone,
                    utc: v["utc"].as_bool().expect("utc"),
                    year: v["year"].as_bool().expect("year"),
                };
                if let Some(n) = v["input"].as_f64()
                    && n.abs() > 8_640_000_000_000_000.0
                {
                    assert_eq!(
                        dates::format_number(n, zone, kind),
                        v["output"].as_str().expect("output")
                    );
                    continue;
                }
                let input = if let Some(s) = v["input"].as_str() {
                    dates::DateInput::Text(s)
                } else {
                    dates::DateInput::Milliseconds(v["input"].as_i64().expect("ms"))
                };
                match kind {
                    "fmtDay" => dates::fmt_day(input, options),
                    "fmtDate" => dates::fmt_date(input, options),
                    "fmtWeekday" => dates::fmt_weekday(input, options),
                    "fmtTime" => dates::fmt_time(input, options),
                    "fmtDayTime" => dates::fmt_day_time(input, options),
                    _ => dates::fmt_weekday_time(input, options),
                }
            }
        };
        assert_eq!(actual, v["output"].as_str().expect("output"), "{v}");
    }
}
#[test]
fn id_shapes() {
    for v in vectors("uid") {
        assert!(v["length"].as_u64().expect("length") <= 8);
        assert_eq!(v["alphabet"], true);
    }
    for i in 0..1000 {
        let id = uid::uid(f64::from(i) / 1000.0);
        assert!(id.len() <= 8);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        );
    }
    assert_eq!(uid::uid(0.0), "");
}

#[test]
fn config_inventory_covers_every_field() {
    let inventory: Value =
        serde_json::from_str(include_str!("../vectors/env-inventory.json")).expect("inventory");
    let source = include_str!("../src/config.rs");
    let names = inventory.as_object().expect("object");
    assert_eq!(names.len(), 86);
    let fields: Vec<_> = source
        .split("pub struct Config {")
        .nth(1)
        .expect("Config")
        .split("}\n")
        .next()
        .expect("fields")
        .lines()
        .filter(|line| line.trim().starts_with("pub ") && line.contains(": "))
        .collect();
    assert_eq!(fields.len(), names.len());
    for name in names.keys() {
        assert!(
            source.contains(&format!("pub {}:", name.to_lowercase())),
            "missing field {name}"
        );
        assert!(
            source.contains(&format!("/// | `{name}` |")),
            "missing docs {name}"
        );
    }
}
#[test]
fn config_empty_fallbacks_and_secret_debug() {
    let c = gtm_core::Config::from_lookup(|name| {
        Some(
            if name == "DATABASE_URL" {
                "synthetic-private-db"
            } else {
                ""
            }
            .into(),
        )
    })
    .expect("config");
    assert_eq!(c.ai_base_url, "https://openrouter.ai/api/v1");
    assert_eq!(c.linkedin_api_version, "202610");
    assert_eq!(c.shared_salt.expose(), "gtme-shared-v1");
    assert_eq!(c.queue_mode, ""); // OSS uses ?? rather than ||.
    assert_eq!(c.db_pool_max, 0.0); // Number("") is zero.
    let c = gtm_core::Config::from_lookup(|name| {
        Some(
            if name == "DATABASE_URL" {
                "synthetic-private-db"
            } else if name.ends_with("_KEY")
                || name.ends_with("_SECRET")
                || name.ends_with("_TOKEN")
            {
                "synthetic-private-key"
            } else {
                return None;
            }
            .into(),
        )
    })
    .expect("config");
    let debug = format!("{c:?}");
    assert!(!debug.contains("synthetic-private"));
}
