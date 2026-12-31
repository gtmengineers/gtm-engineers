//! The agents know the company's blog: its posts from the blog index (newest first, as listed), else the ones the
//! first read found; one post's text can be read, and only on the company's own site.
use gtm_areas::b::records;
use gtm_areas::b::site_first::{self, FetchFn, Fetched};
use gtm_db::testing::TempPg;
use serde_json::json;
use std::sync::Arc;

const CO: &str = "00000000-0000-4000-8000-0000000000c7";

fn fake() -> FetchFn {
    Arc::new(|url: String| {
        Box::pin(async move {
            let html = match url.as_str() {
                "https://acme.com/blog" => {
                    "<html><body><a href=\"/blog/why-one-finder-misses\">Why</a><a href=\"/blog/clay-alternatives\">Clay</a><a href=\"/pricing\">Pricing</a></body></html>"
                }
                "https://acme.com/blog/why-one-finder-misses" => {
                    "<html><head><title>Why one finder misses | Acme</title></head><body><h1>Why one finder misses</h1><p>The best finder got 40%.</p></body></html>"
                }
                _ => return None,
            };
            Some(Fetched {
                url: url.clone(),
                html: html.to_owned(),
                refused: false,
            })
        })
    })
}

#[tokio::test]
async fn blog_posts_from_the_site() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 2).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Acme')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    // No website yet: said plainly.
    let v = site_first::blog_posts(&db, CO, &fake())
        .await
        .expect("none");
    assert!(
        v["say"].as_str().unwrap_or("").contains("No website"),
        "{v}"
    );

    records::put_one(
        &db,
        CO,
        "frame",
        "frame.COMPANY",
        json!({ "name": "Acme", "site": "https://acme.com" }),
    )
    .await
    .expect("company");
    let v = site_first::blog_posts(&db, CO, &fake())
        .await
        .expect("posts");
    assert_eq!(v["site"], "acme.com");
    assert_eq!(
        v["posts"][0],
        json!({ "title": "Why one finder misses", "url": "https://acme.com/blog/why-one-finder-misses" })
    );
    assert_eq!(v["posts"].as_array().map(Vec::len), Some(2));

    let p = site_first::site_page(
        &db,
        CO,
        "https://acme.com/blog/why-one-finder-misses",
        0,
        &fake(),
    )
    .await
    .expect("page");
    assert_eq!(p["title"], "Why one finder misses");
    assert!(p["pageText"].as_str().unwrap_or("").contains("40%"), "{p}");
    assert!(
        site_first::site_page(&db, CO, "https://other.com/x", 0, &fake())
            .await
            .is_err()
    );
}
