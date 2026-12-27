//! No arbitrary limits: what the person asked for is done in full, what waits is said, and a price that
//! would go up is asked about once.
use gtm_areas::pr::{
    angles as an,
    settings::{Competitor, Profile},
};
use gtm_areas::schedules::cards;
use gtm_areas::search::{jobs, plan_import, weekly};
use gtm_areas::{abm_linkedin::campaigns, swipe, video::plan};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};

const CO: &str = "00000000-0000-4000-8000-0000000000e7";

fn doc(country: &str, keywords: usize, prompts: usize) -> Value {
    json!({
        "context": { "site": "larkfield.example", "company": "Larkfield", "country": country, "language": "" },
        "trackedKeywords": (0..keywords).map(|i| json!({ "keyword": format!("keyword {i}") })).collect::<Vec<_>>(),
        "prompts": (0..prompts).map(|i| json!({ "id": format!("p{i}"), "text": format!("question {i}"), "on": true, "tracked": true })).collect::<Vec<_>>(),
    })
}

#[test]
fn a_weekly_check_uses_the_companys_country_and_never_the_us_by_default() {
    let p = weekly::plan_from(CO, &doc("Germany", 250, 40)).expect("plan");
    assert!(
        p.market_key.starts_with("de-") && p.ask.is_none(),
        "{}",
        p.market_key
    );
    assert_eq!(p.keywords.len(), 250, "every keyword, not the first 100");
    let p = weekly::plan_from(CO, &doc("", 3, 0)).expect("plan");
    assert!(
        p.market_key.is_empty() && p.ask.is_some(),
        "no country: it asks"
    );
    let p = weekly::plan_from(CO, &doc("Atlantis", 3, 0)).expect("plan");
    assert!(
        p.market_key.is_empty() && p.ask.is_some(),
        "an unknown country: it asks"
    );
}

#[tokio::test]
async fn more_keywords_than_agreed_ask_once() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query(
        "insert into workspaces (id, name, tz) values ($1::uuid, 'Larkfield', 'Europe/Berlin')",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("company");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(CO)
        .bind(doc("Germany", 250, 0))
        .execute(&db)
        .await
        .expect("doc");
    let card = || async {
        cards::cards(&db, CO, false)
            .await
            .expect("cards")
            .into_iter()
            .find(|c| c["key"] == "search.rank_check")
            .expect("the rank check")
    };
    // Off: its price is for all of them, and it runs all of them.
    assert_eq!(weekly::covered(&db, CO, true, 250).await.expect("n"), 250);
    // On since before today: still what they said yes to, and the card asks about the rest.
    card().await;
    sqlx::query(
        "update schedules set enabled = true where company_id = $1 and key = 'search.rank_check'",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("on");
    assert_eq!(weekly::covered(&db, CO, true, 250).await.expect("n"), 100);
    let c = card().await;
    assert_eq!(
        (&c["more"]["now"], &c["more"]["all"]),
        (&json!(100), &json!(250)),
        "{c}"
    );
    // Their yes: all of them from now on, and nothing left to ask.
    cards::update(
        &db,
        CO,
        "search.rank_check",
        &json!({ "checkAll": 250 }),
        "me@x.co",
        false,
    )
    .await
    .expect("yes");
    assert_eq!(weekly::covered(&db, CO, true, 250).await.expect("n"), 250);
    assert!(card().await["more"].is_null());
}

#[tokio::test]
async fn reading_sites_is_unlimited_on_a_persons_own_computer() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let c = gtm_areas::competitors::net::Comp::from_env(db);
    for _ in 0..30 {
        assert_eq!(
            gtm_areas::site::reader::rate_limit(&c, CO, "1.2.3.4", true).await,
            None
        );
    }
    let mut refused = 0;
    for _ in 0..5 {
        if gtm_areas::site::reader::rate_limit(&c, CO, "1.2.3.4", false)
            .await
            .is_some()
        {
            refused += 1;
        }
    }
    assert!(refused > 0, "a public server keeps its limit");
}

#[test]
fn audits_and_imports_take_what_was_asked() {
    assert_eq!(jobs::audit_limit(&json!({})), 50);
    assert_eq!(jobs::audit_limit(&json!({ "limit": 1200 })), 1200);
    let heads: Vec<String> = (0..45).map(|i| format!("Heading {i}")).collect();
    let items: Vec<Value> = (0..420)
        .map(|i| json!({ "keyword": format!("k{i}"), "title": format!("Page {i}"), "outline": heads }))
        .collect();
    let got = plan_import::parse_items(&json!({ "items": items }).to_string()).expect("items");
    assert_eq!(got.len(), 420);
    assert_eq!(got[0]["outline"].as_array().map(Vec::len), Some(45));
}

#[test]
fn a_long_swipe_is_kept_whole() {
    let tags: Vec<String> = (0..40).map(|i| format!("tag{i}")).collect();
    let v = swipe::clean_input(&json!({ "url": "https://x.example/a", "text": "a".repeat(60_000), "note": "n".repeat(8_000), "tags": tags }))
        .expect("saved");
    assert_eq!(v["text"].as_str().map(str::len), Some(60_000));
    assert_eq!(v["note"].as_str().map(str::len), Some(8_000));
    assert_eq!(v["tags"].as_array().map(Vec::len), Some(40));
}

#[test]
fn every_pr_topic_gets_its_turn() {
    let p = Profile {
        topics: (0..11).map(|i| format!("topic {i}")).collect(),
        offerings: vec!["One".into(), "Two".into()],
        competitors: (0..5)
            .map(|i| Competitor {
                domain: format!("c{i}.example"),
                name: format!("c{i}"),
            })
            .collect(),
        ..Default::default()
    };
    let mut seen = std::collections::HashSet::new();
    for day in 0..11 {
        let q = an::queries_on(&p, day);
        assert_eq!(q.len(), 7, "the same amount, and price, every day");
        seen.extend(q.into_iter().map(|x| x.0));
    }
    assert_eq!(seen.len(), 18, "all of them within days");
    assert_eq!(an::all_queries(&p).len(), 18);
    assert!(
        (an::all_units(18) - 3.0).abs() < 1e-9,
        "priced as three scans"
    );
    // Few enough for a day: the same list as always.
    let few = Profile {
        topics: vec!["a".into()],
        ..Default::default()
    };
    assert_eq!(an::queries_on(&few, 3), an::queries_for(&few));
}

#[test]
fn a_long_script_is_filmed_in_takes_within_the_models_limit() {
    let script = "This is one sentence of eight whole words. ".repeat(60);
    let takes = plan::pieces_of(&script, 28);
    assert!(takes.len() > 10);
    for t in &takes {
        let secs = (t.split_whitespace().count() as f64 / 2.6).ceil() as u32 + 1;
        assert!(
            (plan::SHOT_SECS.0..=plan::SHOT_SECS.1).contains(&secs),
            "{secs}: {t}"
        );
    }
    assert_eq!(
        takes.join(" ").split_whitespace().count(),
        480,
        "no word lost"
    );
}

#[test]
fn linkedin_targeting_leaves_nobody_out_silently() {
    let t = campaigns::targeting_of(&[], &[], &[], &["urn:li:organization:1".into()]);
    assert!(!t.to_string().contains("interfaceLocales"), "{t}");
    let e = campaigns::too_many(230).message();
    assert!(
        e.contains("200") && e.contains("230") && e.contains("take out 30"),
        "{e}"
    );
}

/// A company with a time zone and a Search workspace.
async fn company(pg: &TempPg, tz: Option<&str>, search: Value) -> sqlx::PgPool {
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name, tz) values ($1::uuid, 'Larkfield', $2)")
        .bind(CO)
        .bind(tz)
        .execute(&db)
        .await
        .expect("company");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(CO)
        .bind(search)
        .execute(&db)
        .await
        .expect("doc");
    db
}

#[tokio::test]
async fn who_bids_on_your_name_runs_mondays_at_nine_in_the_companys_time_zone() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = company(&pg, Some("Europe/Berlin"), json!({})).await;
    // Sunday 27 December 2026, noon UTC: the next one is Monday 09:00 in Berlin, 08:00 UTC.
    let sunday = chrono::DateTime::parse_from_rfc3339("2026-12-27T12:00:00Z").expect("date");
    gtm_areas::ads::brand_watch::weekly_from_here(&db, CO, sunday.timestamp_millis())
        .await
        .expect("weekly");
    let (tz, next): (String, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        "select tz, next_at from agent_schedules where company_id = $1::uuid and id = 'ads.brandCheck'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("row");
    assert_eq!(
        (tz.as_str(), next.to_rfc3339().as_str()),
        ("Europe/Berlin", "2026-12-28T08:00:00+00:00")
    );
    // Outbound's sending hours and a new agent schedule start in the same zone; a saved one keeps its own.
    let rules = gtm_areas::outbound::rules::get_thresholds(&db, CO)
        .await
        .expect("rules");
    assert_eq!(rules["timezone"], "Europe/Berlin");
    assert_eq!(
        cards::schedule_tz(&db, CO, "playbook:x").await,
        "Europe/Berlin"
    );
    sqlx::query("update agent_schedules set tz = 'Asia/Tokyo'")
        .execute(&db)
        .await
        .expect("tz");
    assert_eq!(
        cards::schedule_tz(&db, CO, "ads.brandCheck").await,
        "Asia/Tokyo"
    );
}

#[tokio::test]
async fn a_guessed_country_is_named_until_it_is_chosen() {
    use gtm_areas::{b::search_act, market, site::read::detect_market};
    // Nothing on the site says where they sell: a suggestion, marked as one. A country's own domain is a real sign.
    assert!(detect_market("larkfield.com", &[]).guessed);
    assert!(!detect_market("larkfield.de", &[]).guessed);
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let mut d = doc("United States", 3, 0);
    d["context"]["countryGuessed"] = json!(true);
    let db = company(&pg, None, d.clone()).await;
    let covers = || async {
        cards::cards(&db, CO, false)
            .await
            .expect("cards")
            .into_iter()
            .find(|c| c["key"] == "search.rank_check")
            .expect("the rank check")["covers"]
            .to_string()
    };
    assert!(
        covers().await.contains("United States (our guess"),
        "{}",
        covers().await
    );
    cards::update(
        &db,
        CO,
        "search.rank_check",
        &json!({ "enabled": true }),
        "me@x.co",
        false,
    )
    .await
    .expect("on");
    assert_eq!(market::guess_of(&db, CO).await, None, "their yes chose it");
    assert!(!covers().await.contains("our guess"));
    // Picking a country (the same one too) is a choice.
    let mut cx = search_act::Cx::new(0, |_| 0, None);
    search_act::act(&mut cx, &mut d, "setMarket", &[json!("United States")]).expect("set");
    assert_eq!(market::guessed(&d), None);
    // Confirming the set-up card is one as well, and the language follows the country picked there.
    let mut new = json!({ "setup": "website", "competitors": [] });
    let facts = json!({ "site": "larkfield.com", "sell": "Contracts", "market": "Germany" });
    gtm_areas::b::profile::apply_to_search(&mut cx, &mut new, &facts).expect("confirm");
    assert_eq!(new["context"]["country"], "Germany");
    assert_eq!(new["context"]["language"], "German");
    assert_eq!(market::guessed(&new), None);
    let mut bare = json!({ "setup": "website", "competitors": [] });
    let facts = json!({ "site": "larkfield.com", "sell": "Contracts" });
    gtm_areas::b::profile::apply_to_search(&mut cx, &mut bare, &facts).expect("confirm");
    assert_eq!(market::guessed(&bare).as_deref(), Some("United States"));
}

#[tokio::test]
async fn every_plan_file_is_read_or_named() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = company(&pg, None, json!({})).await;
    let mut search = gtm_areas::search::Search::from_env(db);
    search.ai = None;
    let mut files: Vec<plan_import::ReadPlan> = (0..14)
        .map(|i| {
            plan_import::read_file(
                &format!("plan-{i}.csv"),
                format!("Keyword,Title\nkeyword {i},Page {i}\n").as_bytes(),
            )
            .expect("read")
        })
        .collect();
    // Needs the company's AI, which isn't connected here: the sheets still come in, and it's named.
    files.push(
        plan_import::read_file("notes.txt", b"A planned guide about renewals").expect("read"),
    );
    let got = plan_import::extract_all(&search, files)
        .await
        .expect("rows");
    assert_eq!(got["rows"].as_array().map(Vec::len), Some(14), "{got}");
    assert_eq!(got["notRead"][0]["name"], "notes.txt", "{got}");
    assert_eq!(got["notRead"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn companies_over_linkedins_limit_are_counted_as_left_out() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = company(&pg, None, json!({})).await;
    let id = |i: usize| format!("acc{i}");
    for i in 0..230 {
        sqlx::query("insert into abm_accounts (id, company_id, domain, name, tier, li_org_urn, li_status) values ($1, $2, $3, $1, 2, $4, 'found')")
            .bind(id(i))
            .bind(CO)
            .bind(format!("a{i}.example"))
            .bind(format!("urn:li:organization:{}", i + 1))
            .execute(&db)
            .await
            .expect("account");
    }
    sqlx::query("insert into abm_li_campaigns (id, company_id, tier, name, kind, cluster_key, account_ids) values ('c1', $1, 2, 'Tier 2 · Other', 'cluster', '2|Other', $2)")
        .bind(CO)
        .bind(json!((0..150).map(id).collect::<Vec<_>>()))
        .execute(&db)
        .await
        .expect("campaign");
    let li = gtm_areas::abm_linkedin::Li::from_env(db);
    let more: Vec<String> = (150..230).map(id).collect();
    let made = li.add_to_cluster(CO, "me@x.co", &more).await.expect("add");
    assert_eq!(
        (
            &made[0]["added"],
            &made[0]["companies"],
            &made[0]["leftOut"]
        ),
        (&json!(50), &json!(200), &json!(30)),
        "{made:?}"
    );
    let page = li.view_campaign(CO, "c1").await.expect("page");
    assert_eq!(page["leftOut"], 30);
}
