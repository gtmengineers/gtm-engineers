//! The whole site is read, not its first few pages: a 40-page site with a sitemap, an alternatives hub naming 10
//! tools, a strip of integration logos and a long home page. Every listed page is read (up to the cap), the home page
//! is kept whole, the competitors are the hub's list (not the one comparison page the AI picked), tool logos are never
//! customers, every page is kept for the chat tools (list, read in parts, search), and no title is cut mid-word.
use gtm_areas::b::site_first::{self as sf, AiFn, Deps, FetchFn, Fetched};
use gtm_areas::b::{records, site_pages};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const CO: &str = "00000000-0000-4000-8000-0000000000e4";
const RIVALS: [&str; 10] = [
    "Clay", "Apollo", "ZoomInfo", "Lusha", "Semrush", "Ahrefs", "Taplio", "Foreplay", "6sense",
    "Qwoted",
];

fn nav() -> String {
    // The same menu and footer on every page (in a div, not <nav>, as many sites do).
    r#"<div class="menu"><ul><li><a href="/product/platform">Platform</a></li><li><a href="/pricing">Pricing</a></li><li><a href="/alternatives">Compare</a></li><li><a href="/blog">Blog</a></li></ul></div>"#.to_owned()
}
fn foot() -> String {
    "<div class=\"foot\"><p>Acmeflow Inc. All rights reserved.</p><p>Made for B2B teams everywhere.</p></div>".to_owned()
}
fn page(title: &str, body: &str) -> String {
    format!(
        "<html><head><title>{title} | Acmeflow</title></head><body>{}<h1>{title}</h1>{body}{}</body></html>",
        nav(),
        foot()
    )
}

fn site() -> HashMap<String, String> {
    let mut m = HashMap::new();
    let mut paths: Vec<String> = vec![];
    for p in [
        "platform",
        "signals",
        "routines",
        "agent-builder",
        "sales-intelligence",
        "account-intelligence",
    ] {
        paths.push(format!("/product/{p}"));
    }
    for p in [
        "founders",
        "marketing-teams",
        "agencies",
        "fractional-marketers",
    ] {
        paths.push(format!("/for/{p}"));
    }
    for p in ["clay", "apollo", "zoominfo"] {
        paths.push(format!("/alternatives/{p}"));
    }
    for p in [
        "security",
        "faq",
        "open-source",
        "data-providers",
        "download",
        "why-warehouse",
        "what-you-save",
        "partners",
    ] {
        paths.push(format!("/{p}"));
    }
    for i in 0..12 {
        paths.push(format!("/playbooks/play-{i}"));
    }
    paths.extend(
        [
            "/pricing",
            "/alternatives",
            "/blog",
            "/blog/no-finder-finds-most-emails",
            "/about",
            "/customers",
            "/integrations",
        ]
        .map(str::to_owned),
    );
    assert_eq!(paths.len(), 40);
    let locs: String = paths
        .iter()
        .chain(std::iter::once(&"/".to_owned()))
        .map(|p| format!("<url><loc>https://acmeflow.com{p}</loc></url>"))
        .chain((0..30).map(|i| format!("<url><loc>https://acmeflow.com/de/seite-{i}</loc></url>")))
        .collect();
    m.insert(
        "https://acmeflow.com/robots.txt".into(),
        "User-agent: *\nAllow: /\nSitemap: https://acmeflow.com/sitemap.xml\n".into(),
    );
    m.insert(
        "https://acmeflow.com/sitemap.xml".into(),
        format!("<?xml version=\"1.0\"?><urlset>{locs}</urlset>"),
    );
    // A long home page: the hero, a strip of integration logos, a customers section, and much more text.
    let long: String = (0..400)
        .map(|i| format!("<p>Section {i}: Acmeflow agents research accounts and write outreach for B2B teams.</p>"))
        .collect();
    let home = format!(
        r#"<h2>Your free marketing team</h2><p>AI agents for every marketing job.</p>
        <h2>Works with the tools you already use</h2>
        <img src="/logos/claude.webp" alt="Claude logo"><img src="/logos/hubspot.webp" alt="HubSpot logo"><img src="/logos/slack.png" alt="Slack logo">
        <img src="/logos/salesforce.png" alt="Salesforce logo"><img src="/logos/gmail.png" alt="Gmail logo"><img src="/logos/zapier.png" alt="Zapier logo">
        {long}<p>THE-VERY-END-OF-THE-HOME-PAGE</p>"#
    );
    m.insert("https://acmeflow.com/".into(), page("Acmeflow", &home));
    for p in &paths {
        let body = match p.as_str() {
            "/alternatives" => {
                let items: String = RIVALS
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        if i < 3 {
                            format!(r#"<li><a href="/alternatives/{}"><img src="/l/{}.webp" alt=""><span><b>{r}</b><em>Compare →</em></span></a></li>"#, r.to_lowercase(), r.to_lowercase())
                        } else {
                            format!(r#"<li><div><img src="/l/{}.webp" alt=""><span><b>{r}</b><small>Coming soon</small></span></div></li>"#, r.to_lowercase())
                        }
                    })
                    .collect();
                format!(
                    "<p>Alternatives to the tools you pay for.</p><ul class=\"hub\">{items}</ul>"
                )
            }
            "/alternatives/clay" => {
                "<p>Acmeflow vs Clay: the same enrichment at cost.</p>".to_owned()
            }
            "/pricing" => {
                "<p>Free app. Data from $0.02 a contact.</p><p>Team plan $49 per month.</p>"
                    .to_owned()
            }
            "/blog" => {
                r#"<a href="/blog/no-finder-finds-most-emails">No finder finds most emails</a>"#
                    .to_owned()
            }
            other => format!(
                "<p>Page {other} explains how Acmeflow helps.</p><p>Unique words for {other}.</p>"
            ),
        };
        let title = if p == "/blog/no-finder-finds-most-emails" {
            "No email finder finds most emails".to_owned()
        } else {
            p.trim_start_matches('/').replace(['/', '-'], " ")
        };
        m.insert(format!("https://acmeflow.com{p}"), page(&title, &body));
    }
    m
}

fn fetcher(pages: HashMap<String, String>) -> FetchFn {
    Arc::new(move |url: String| {
        let hit = pages.get(&url).cloned();
        Box::pin(async move {
            hit.map(|html| Fetched {
                url,
                html,
                refused: false,
            })
        })
    })
}

fn ai(prompts: Arc<Mutex<Vec<String>>>) -> AiFn {
    Arc::new(move |_s: String, prompt: String| {
        prompts.lock().expect("lock").push(prompt);
        // The AI names only the one comparison page it noticed, and a long topic.
        let a = json!({
            "sell": "AI agents that do a B2B company's marketing",
            "buyers": [{ "name": "Founders", "titles": ["CEO"] }],
            "proof": [],
            "competitors": [{ "name": "Clay", "site": "clay.com", "guess": false }],
            "tone": "Plain",
            "topics": ["Why single-database email finder tools miss most work emails and what to do instead of guessing"],
            "keywords": ["gtm agents"],
            "market": "United States",
            "sources": { "sell": "/" },
        });
        Box::pin(async move { Ok(a.to_string()) })
    })
}

async fn wait(db: &sqlx::PgPool, id: &str) -> Value {
    for _ in 0..400 {
        let v = sf::view(db, CO, id).await.expect("view");
        if v["state"] != "reading" {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the read never finished");
}

#[tokio::test]
async fn reads_the_whole_site() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Acmeflow')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    let prompts = Arc::new(Mutex::new(vec![]));
    let id = sf::start(
        db.clone(),
        CO,
        "acmeflow.com",
        Deps {
            fetch: fetcher(site()),
            ai: Some(ai(prompts.clone())),
        },
    )
    .await
    .expect("start");
    let v = wait(&db, &id).await;
    assert_eq!(v["state"], "done", "{v}");

    // Every page listed (40 + home; the German copies left out) and every one read.
    let pr = &v["progress"];
    assert_eq!(pr["found"], 41, "{pr}");
    assert_eq!(pr["read"], 41, "{pr}");
    assert_eq!(pr["failed"], json!([]));
    assert_eq!(pr["phase"], "done");
    assert!(pr["thinkingSince"].is_string());

    // The home page whole, the menu and footer taken out of the AI's digest.
    let prompt = prompts.lock().expect("lock")[0].clone();
    assert!(
        prompt.contains("Site map: 41 pages found, 41 read"),
        "{}",
        &prompt[..400]
    );
    // The long home page fills its share of the digest (far past the old 7,000 characters); all of it is kept below.
    assert!(
        prompt.contains("Section 150"),
        "the long home page is read well past its top"
    );
    assert!(
        !prompt.contains("All rights reserved"),
        "the repeated footer is dropped: {}",
        &prompt[prompt.find("All rights").unwrap_or(0).saturating_sub(600)..][..800]
    );
    assert!(prompt.contains("=== /product/routines (product)"));
    assert!(prompt.contains("=== /playbooks/play-11 (other)"));

    // Competitors: every name on the hub reaches the AI; who they are is its answer, all found on the site.
    for r in RIVALS {
        assert!(prompt.contains(r), "{r} reaches the AI");
    }
    let f = &v["facts"];
    let names: Vec<&str> = f["competitors"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(|c| c["name"].as_str())
        .collect();
    assert!(
        !names.is_empty() && names.iter().all(|n| RIVALS.contains(n)),
        "{f}"
    );
    assert!(
        f["competitors"]
            .as_array()
            .expect("list")
            .iter()
            .all(|c| c["guess"] == false)
    );
    assert_eq!(f["competitors"][0]["site"], "clay.com");
    for menu in ["Platform", "Pricing", "Blog"] {
        assert!(
            !names.contains(&menu),
            "menu item {menu} is not a competitor"
        );
    }

    // Lines: integration logos never counted as customers; the comparison pages' tools counted.
    let lines = v["lines"].to_string();
    assert!(!lines.contains("customer logos"), "{lines}");
    assert!(lines.contains("comparison page"), "{lines}");
    assert!(lines.contains("Found your pricing, from $49"), "{lines}");

    // No title cut mid-word.
    let topic = f["topics"][0].as_str().expect("topic");
    assert!(
        topic.ends_with('…') && topic.chars().count() <= 80,
        "{topic}"
    );
    let kept = topic.trim_end_matches('…');
    let full = "Why single-database email finder tools miss most work emails and what to do instead of guessing";
    assert!(
        full[kept.len()..].starts_with(' '),
        "cut at a word: {topic}"
    );

    // Every page kept for the chat tools.
    let listed = site_pages::list(&db, CO).await;
    assert_eq!(listed.len(), 41);
    records::put_one(
        &db,
        CO,
        "frame",
        "frame.COMPANY",
        json!({ "name": "Acmeflow", "site": "https://acmeflow.com" }),
    )
    .await
    .expect("company");
    let all = site_pages::site_pages(&db, CO).await.expect("pages");
    assert_eq!(all["pages"], 41);
    assert!(
        all["pageList"]
            .as_str()
            .unwrap_or("")
            .contains("/alternatives (compare")
    );

    // The long home page in parts, to its end, with no fetch (a fetcher that knows nothing).
    let none: FetchFn = Arc::new(|_u: String| Box::pin(async { None }));
    let mut offset = 0;
    let mut whole = String::new();
    let mut parts = 0;
    loop {
        let p = site_pages::site_page(&db, CO, "/", offset, &none)
            .await
            .expect("part");
        assert_eq!(p["from"], "stored");
        let t = p["pageText"].as_str().expect("text");
        assert!(t.chars().count() <= site_pages::CHUNK);
        whole.push_str(t);
        parts += 1;
        if p["more"] != true {
            break;
        }
        offset = p["nextOffset"].as_u64().expect("next") as usize;
    }
    assert!(parts >= 4, "{parts} parts");
    assert!(whole.contains("Section 399") && whole.contains("THE-VERY-END-OF-THE-HOME-PAGE"));
    // A page not kept and not opening: said plainly.
    let e = site_pages::site_page(&db, CO, "/nope", 0, &none)
        .await
        .expect_err("a page that won't open")
        .to_string();
    assert!(e.contains("/nope") && e.contains("try again"), "{e}");
    assert!(
        site_pages::site_page(&db, CO, "https://other.com/x", 0, &none)
            .await
            .is_err()
    );

    // Search over everything read.
    let s = site_pages::search_site(&db, CO, "Coming soon")
        .await
        .expect("search");
    assert_eq!(s["hits"][0]["path"], "/alternatives", "{s}");
    // The chat's brief names the pages and the rule.
    let b = site_pages::chat_brief(&db, CO).await;
    assert!(
        b.contains("41 pages") && b.contains("Never ask the person to paste"),
        "{b}"
    );
}

/// A page only another page links to (a menu that differs from the home page's) joins the read while it runs
/// ended at "read 95 of 96 listed pages". Here /about links /team and /team links /security, none in a sitemap or the home page: all are read.
#[tokio::test]
async fn pages_found_mid_read_are_read_too() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Acmeflow')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    let mut m = HashMap::new();
    let link = |to: &str| format!(r#"<p>Words about this page.</p><a href="{to}">next</a>"#);
    m.insert(
        "https://acmeflow.com/".to_owned(),
        page("Acmeflow", &link("/about")),
    );
    m.insert(
        "https://acmeflow.com/about".to_owned(),
        page("About", &link("/team")),
    );
    m.insert(
        "https://acmeflow.com/team".to_owned(),
        page("Team", &link("/security")),
    );
    m.insert(
        "https://acmeflow.com/security".to_owned(),
        page("Security", "<p>How we keep data safe.</p>"),
    );
    // The shared menu links the usual pages too; give them bodies so none fails.
    for p in ["/product/platform", "/pricing", "/alternatives", "/blog"] {
        m.insert(
            format!("https://acmeflow.com{p}"),
            page(p, "<p>A page.</p>"),
        );
    }
    let id = sf::start(
        db.clone(),
        CO,
        "acmeflow.com",
        Deps {
            fetch: fetcher(m.clone()),
            ai: Some(ai(Arc::new(Mutex::new(vec![])))),
        },
    )
    .await
    .expect("start");
    let v = wait(&db, &id).await;
    let pr = &v["progress"];
    assert_eq!(pr["failed"], json!([]), "{pr}");
    assert_eq!(pr["found"], 8, "{pr}");
    assert_eq!(pr["read"], 8, "N of N: {pr}");
    let kept: Vec<String> = site_pages::list(&db, CO)
        .await
        .into_iter()
        .map(|r| r.0)
        .collect();
    assert!(kept.contains(&"/security".to_owned()), "{kept:?}");

    // The background read does the same: a page it reads links one nobody listed, and that one is read too.
    m.insert(
        "https://acmeflow.com/later".to_owned(),
        page("Later", &link("/later-still")),
    );
    m.insert(
        "https://acmeflow.com/later-still".to_owned(),
        page("Later still", "<p>End.</p>"),
    );
    gtm_areas::b::site_rest::queue(
        &db,
        CO,
        "r1",
        "acmeflow.com",
        "https://acmeflow.com",
        &[("/later".to_owned(), "other")],
    )
    .await
    .expect("queue");
    let note = gtm_areas::b::site_rest::run(&db, CO, &fetcher(m))
        .await
        .expect("run");
    assert!(note.contains("Read the other 2 pages"), "{note}");
    let kept: Vec<String> = site_pages::list(&db, CO)
        .await
        .into_iter()
        .map(|r| r.0)
        .collect();
    assert!(kept.contains(&"/later-still".to_owned()), "{kept:?}");
    let (left, _) = gtm_areas::b::site_rest::unread_list(&db, CO, 5).await;
    assert_eq!(left, 0);
}
