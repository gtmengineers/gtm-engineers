//! "Write in": the language agents write the company's content in, per company. Not picked → the company's market
//! language (Search's market), else English; picked → that one; every content-writing prompt carries the one line.
use gtm_areas::b::write_in as W;
use gtm_db::testing::TempPg;
use serde_json::json;

const CO: &str = "00000000-0000-4000-8000-0000000000d1";

#[tokio::test]
async fn write_in_default_saved_and_in_prompts() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");

    // No market known: English (US).
    let got = |l: &str, saved: bool, market: &str| (l.to_owned(), saved, market.to_owned());
    assert_eq!(W::get(&db, CO).await.expect("get"), got("en", false, "en"));
    assert!(
        W::line_for(&db, CO)
            .await
            .starts_with("Write in US English,")
    );

    // A German market: German by default, formal "Sie".
    sqlx::query("insert into company_state (company_id, key, doc) values ($1::uuid, 'search', $2)")
        .bind(CO)
        .bind(json!({ "context": { "country": "Germany" } }))
        .execute(&db)
        .await
        .expect("search doc");
    assert_eq!(W::get(&db, CO).await.expect("get"), got("de", false, "de"));
    assert_eq!(
        W::view(&db, CO).await.expect("view"),
        json!({ "lang": "de", "saved": false, "market": "de" })
    );
    assert!(W::line_for(&db, CO).await.contains("formal \"Sie\""));

    // Picked: a German company selling in France writes in French; the market stays what it is.
    W::save(&db, CO, Some("fr")).await.expect("save");
    assert_eq!(W::get(&db, CO).await.expect("get"), got("fr", true, "de"));
    let system = W::with_line(&db, CO, "Write one LinkedIn ad.").await;
    assert!(system.starts_with("Write one LinkedIn ad.\n"));
    assert!(
        system.contains("\nWrite in French (France), using \"vous\", unless the request"),
        "{system}"
    );
    assert!(
        W::chat_line_for(&db, CO).await.contains("another language"),
        "a person can still ask for another language"
    );

    // Any language, region and tone, in the person's own words.
    for (say, kept, line) in [
        ("Polish", "pl", "Write in Polish,"),
        ("pt-BR", "pt-BR", "Write in Brazilian Portuguese"),
        (
            "German, informal du",
            "German, informal du",
            "Write in German, informal du,",
        ),
        ("Swahili", "Swahili", "Write in Swahili,"),
    ] {
        W::save(&db, CO, Some(say)).await.expect(say);
        assert_eq!(W::get(&db, CO).await.expect("get").0, kept);
        assert!(W::line_for(&db, CO).await.starts_with(line), "{say}");
    }
    assert!(W::save(&db, CO, Some(&"x".repeat(201))).await.is_err());
    // The market's region, and a country or language we have no line for is never turned into English.
    for (ctx, want) in [
        (json!({ "country": "Brazil" }), "pt-BR"),
        (
            json!({ "country": "Brazil", "language": "Portuguese" }),
            "pt-BR",
        ),
        (
            json!({ "country": "United Kingdom", "language": "English" }),
            "en-GB",
        ),
        (
            json!({ "country": "Kenya", "language": "Swahili" }),
            "Swahili",
        ),
        (
            json!({ "country": "Iceland" }),
            "the main business language of Iceland",
        ),
        (json!({ "country": "Germany" }), "de"),
    ] {
        sqlx::query("update company_state set doc = $2 where company_id = $1")
            .bind(CO)
            .bind(json!({ "context": ctx }))
            .execute(&db)
            .await
            .expect("market");
        assert_eq!(W::get(&db, CO).await.expect("get").2, want);
    }
    // Null goes back to the market's.
    W::save(&db, CO, None).await.expect("back to the market's");
    assert_eq!(W::get(&db, CO).await.expect("get").0, "de");
}

#[test]
fn search_writing_prompt_carries_the_line() {
    let c = json!({ "company": "Fernway", "site": "fernway.de", "country": "Germany", "language": "German", "writeIn": "de" });
    let s = gtm_areas::search::write::system_prompt("draft", &c, &[], None);
    assert!(
        s.contains("Write in German (Germany), formal \"Sie\""),
        "{s}"
    );
    assert!(
        !s.contains("written in German"),
        "one language line, from Write in"
    );
    // Without it (Node's vectors): as before.
    let c = json!({ "company": "Fernway", "site": "fernway.de", "country": "Germany", "language": "German" });
    let s = gtm_areas::search::write::system_prompt("draft", &c, &[], None);
    assert!(s.contains("written in German") && !s.contains("Write in "));
}
