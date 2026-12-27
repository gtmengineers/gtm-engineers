//! Rules that lost the customer's work or did something other than what they asked for: LinkedIn posting,
//! writing, pictures and publishing. One test per finding.
use gtm_areas::social::{Social, publish as P};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn page(n: u32, name: &str) -> Value {
    json!({ "urn": format!("urn:li:organization:{n}"), "name": name })
}
fn conn(person: &str, status: &str, pages: Vec<Value>) -> P::LiConn {
    P::LiConn {
        person: person.into(),
        user: "co".into(),
        name: person.into(),
        status: status.into(),
        account_id: Some("ca_1".into()),
        account_info: json!({ "urn": format!("urn:li:person:{person}"), "name": person, "pages": pages }),
        prefs: Value::Null,
    }
}
fn who(account: &str, conns: &[P::LiConn], post_as: Option<&str>) -> Result<String, String> {
    P::author_for(account, conns, post_as, &|_| None).map(|x| x.0)
}

/// Item 1: a post never goes out as another page or person than the chosen one.
#[test]
fn a_post_never_changes_who_it_goes_out_as() {
    let two = [conn(
        "profile",
        "active",
        vec![page(1, "Acme"), page(2, "Beta")],
    )];
    let one = [conn("profile", "active", vec![page(1, "Acme")])];
    let gone = Some("urn:li:organization:9");
    assert_eq!(
        who("page", &two, Some("urn:li:organization:2")).as_deref(),
        Ok("urn:li:organization:2")
    );
    for c in [&two, &one] {
        assert_eq!(who("page", c, gone), Err(P::PAGE_GONE.into()));
        assert_eq!(who("profile", c, gone), Err(P::PAGE_GONE.into()));
        assert_eq!(
            who("profile", c, Some("urn:li:person:left")),
            Err(P::PAGE_GONE.into())
        );
        assert_eq!(
            who("profile", c, None).as_deref(),
            Ok("urn:li:person:profile")
        );
    }
    // No choice yet: the only page, or a question.
    assert_eq!(
        who("page", &one, None).as_deref(),
        Ok("urn:li:organization:1")
    );
    let ask = who("page", &two, None).expect_err("asks");
    assert!(
        ask.contains("Acme, Beta") && ask.contains("choose Post as"),
        "{ask}"
    );
    // The same page through two people is one page.
    let shared = [
        conn("profile", "active", vec![page(1, "Acme")]),
        conn("ana", "active", vec![page(1, "Acme")]),
    ];
    assert_eq!(
        who("page", &shared, None).as_deref(),
        Ok("urn:li:organization:1")
    );
    // Signed out stays "reconnect", whatever was chosen.
    let off = [conn("profile", "expired", vec![page(1, "Acme")])];
    assert!(
        who("page", &off, gone)
            .expect_err("off")
            .contains("reconnecting")
    );
}

/// LinkedIn that takes everything and remembers which pictures it got.
#[derive(Default, Clone)]
struct Fake(Arc<Mutex<Vec<Vec<u8>>>>);
impl P::LinkedIn for Fake {
    fn execute<'a>(&'a self, _: &'a str, _: Value) -> BoxFut<'a, Result<Value, String>> {
        Box::pin(async { Ok(json!({ "id": "urn:li:share:1" })) })
    }
    fn upload_image<'a>(
        &'a self,
        bytes: Vec<u8>,
        _: String,
        _: String,
        _: String,
    ) -> BoxFut<'a, Result<Value, String>> {
        self.0.lock().expect("lock").push(bytes);
        Box::pin(async { Ok(json!({ "id": "urn:li:image:1" })) })
    }
}
impl P::LinkedInFor for Fake {
    fn client(&self, _: &str, _: &P::LiConn) -> Arc<dyn P::LinkedIn> {
        Arc::new(self.clone())
    }
}

/// Item 2: the picture that goes out is the one that was approved, whatever was made since.
#[tokio::test]
async fn a_scheduled_post_goes_out_with_the_approved_picture() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let li = Fake::default();
    let s = Social {
        linkedin: Arc::new(li.clone()),
        ..Social::from_env(db.clone())
    };
    let pre = gtm_areas::infographics::company_prefix(&co);
    let key = |n: &str| format!("{pre}{n}.png");
    for n in ["old", "new"] {
        s.files
            .put(&key(n), n.as_bytes(), "image/png")
            .await
            .expect("put");
    }
    let doc = json!({ "social": { "posts": [], "infographics": [{ "id": "ig", "cur": 1, "versions": [{ "keys": [key("old")] }, { "keys": [key("new")] }] }] } });
    let conns = [conn("profile", "active", vec![])];
    let go = |id: &str, picture: Value| {
        let p = json!({ "id": id, "state": "scheduled", "account": "profile", "kind": "image", "text": "Hello", "infographicId": "ig", "picture": picture });
        let (s, doc, co, conns) = (&s, &doc, &co, &conns);
        async move { P::publish_one(s, co, doc, &p, conns, None).await }
    };
    let sent = || std::mem::take(&mut *li.0.lock().expect("lock"));
    let o = go("p1", json!({ "ig": "ig", "keys": [key("old")] })).await;
    assert!(o.ok, "{o:?}");
    assert_eq!(
        sent(),
        [b"old".to_vec()],
        "the approved version, not the later one"
    );
    // Scheduled before the picture was kept with the post: the current one, as before.
    assert!(go("p2", Value::Null).await.ok);
    assert_eq!(sent(), [b"new".to_vec()]);
    // Another picture put on the post since: nothing goes out.
    let o = go("p3", json!({ "ig": "other", "keys": [key("old")] })).await;
    assert!(!o.ok && o.reason.contains("approve again"), "{o:?}");
    // More than LinkedIn takes: refused, never cut.
    let o = go("p4", json!({ "ig": "ig", "keys": vec![key("old"); 21] })).await;
    assert!(!o.ok && o.reason.contains("up to 20"), "{o:?}");
    assert!(sent().is_empty());
}

/// Item 4: extraction is left alone, the person's instruction decides, and only outreach starts short.
#[test]
fn a_table_field_follows_its_instruction() {
    use gtm_ai::writer::{field_prompt, unfilled};
    let p = field_prompt(
        "Copy the job description, 200 words",
        &json!({}),
        None,
        false,
    );
    assert!(
        !p.contains("30 words") && p.contains("exactly as they are given"),
        "{p}"
    );
    assert!(p.contains("the instruction decides"), "{p}");
    assert!(field_prompt("First line", &json!({}), None, true).contains("under 30 words"));
    // A long email with a dash is kept; one with a blank left in it isn't.
    assert!(!unfilled(&format!("{} — done", "word ".repeat(90))));
    assert!(unfilled("Hi {{first_name}}") && unfilled("Hi [name]"));
}

/// An AI that answers from a list (the last answer again when it runs out) and remembers what it was asked.
struct Says(Mutex<Vec<String>>, Mutex<Vec<String>>);
impl Says {
    fn new(answers: &[&str]) -> Self {
        Self(
            Mutex::new(answers.iter().rev().map(|x| (*x).to_owned()).collect()),
            Mutex::default(),
        )
    }
    fn asked(&self) -> Vec<String> {
        self.1.lock().expect("lock").clone()
    }
}
impl gtm_areas::write::Ai for Says {
    fn ready(&self) -> bool {
        true
    }
    fn write<'a>(&'a self, prompt: &'a str) -> BoxFut<'a, Result<String, String>> {
        self.1.lock().expect("lock").push(prompt.to_owned());
        let mut a = self.0.lock().expect("lock");
        let out = if a.len() > 1 {
            a.pop().expect("answer")
        } else {
            a[0].clone()
        };
        Box::pin(async move { Ok(out) })
    }
    fn see<'a>(&'a self, _: &'a str, _: &'a [Vec<u8>]) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async { Err("no pictures".into()) })
    }
}

/// Items 5 and 6: a narrow edit is written once and kept as it is; a fresh draft still gets its fix round; the whole
/// source reaches the writer.
#[tokio::test]
async fn an_edit_changes_only_what_was_asked_and_the_whole_source_is_read() {
    use gtm_areas::write::format as F;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let text = format!(
        "Is this {} the hook?\n\nIt runs long — on purpose!\n\nAgree? #a #b #c",
        "very ".repeat(20)
    );
    let answer = json!({ "text": text }).to_string();
    let mut i = F::WriteIn {
        company: co,
        user: None,
        format: "linkedin-post".into(),
        source: F::Source::from_json(&json!({ "kind": "text", "text": text })),
        account: None,
        extra: Some("Change Friday to Monday".into()),
        edit: true,
    };
    let ai = Says::new(&[&answer]);
    let out = F::write_format(&ai, &db, &i).await.expect("edit");
    assert_eq!(ai.asked().len(), 1, "no second round over style");
    assert!(ai.asked()[0].contains("Make only this change: Change Friday to Monday"));
    assert_eq!(
        (out.out["text"].as_str(), out.failed.len()),
        (Some(text.as_str()), 0)
    );

    // A fresh draft: the AI tells are still fixed once, and what LinkedIn takes is the only length limit.
    i.edit = false;
    let ai = Says::new(&[&answer, &json!({ "text": "x".repeat(2900) }).to_string()]);
    let out = F::write_format(&ai, &db, &i).await.expect("draft");
    assert_eq!(
        (ai.asked().len(), out.failed.len()),
        (2, 0),
        "{:?}",
        out.failed
    );

    // A 120,000-character source goes in whole; a longer one is read in parts, to its last line.
    i.source.text = format!("{}THE LAST LINE", "word ".repeat(24_000));
    let ai = Says::new(&[&json!({ "text": "Short." }).to_string()]);
    F::write_format(&ai, &db, &i).await.expect("long");
    assert!(ai.asked()[0].contains("THE LAST LINE"));
    let long = format!("{}THE LAST LINE", "ord é\n".repeat(80_000));
    let ai = Says::new(&["the notes"]);
    let notes = F::whole(&ai, &long).await.expect("parts");
    let asked = ai.asked();
    assert!(asked.len() >= 3 && asked.last().is_some_and(|p| p.contains("THE LAST LINE")));
    assert_eq!(notes.matches("the notes").count(), asked.len());
    assert_eq!(
        asked
            .iter()
            .map(|p| p.matches("ord é").count())
            .sum::<usize>(),
        80_000,
        "nothing dropped between parts"
    );
}

/// Item 12: a title in any script gets its own readable address, and a page that is there is never written over.
#[test]
fn every_title_gets_its_own_address() {
    use gtm_areas::search::publish as S;
    assert_eq!(S::slug_for("合同续签 指南"), "合同续签-指南");
    assert_eq!(S::slug_for("دليل تجديد العقود"), "دليل-تجديد-العقود");
    assert_eq!(S::slug_for("계약 갱신"), "계약-갱신");
    assert_eq!(S::slug_for("Café & crème"), "cafe-creme");
    let page = |kind: &str, title: &str| {
        S::parse_input(&json!({ "kind": kind, "pageId": "p", "title": title, "html": "<p>x</p>", "markdown": "x",
            "settings": { "repo": "a/b", "folder": "content/blog", "collection": "Blog" } }))
        .expect("input")
    };
    // Webflow takes a-z only: still one address per title.
    let (a, b) = (page("webflow", "合同续签"), page("webflow", "合同管理"));
    assert!(
        a["slug"].as_str().is_some_and(|s| s.is_ascii()) && a["slug"] != b["slug"],
        "{a} {b}"
    );
    let files: Vec<String> = ["content/blog/合同续签.md", "content/blog/合同续签-2.md"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(
        S::pick_path(&files, &page("github", "合同续签"), "2026-12-27"),
        Ok(("content/blog/合同续签-3.md".into(), "合同续签-3".into()))
    );
    let mut dated = page("github", "Renewals");
    dated["settings"]["target"] =
        json!({ "folder": "_posts", "ext": "md", "filename": "date-slug" });
    assert_eq!(
        S::pick_path(
            &["_posts/2025-01-01-renewals.md".into()],
            &dated,
            "2026-12-27"
        ),
        Ok((
            "_posts/2026-12-27-renewals-2.md".into(),
            "renewals-2".into()
        )),
        "taken on another day"
    );
}

/// Item 13: a page they picked is replaced once confirmed, at the file behind it, or nothing is sent.
#[test]
fn a_picked_page_is_replaced_once_confirmed() {
    use gtm_areas::search::publish as S;
    let input = |url: &str, ok: bool| {
        S::parse_input(
            &json!({ "kind": "github", "pageId": "p", "title": "Pricing", "markdown": "Short and done.",
            "replaceUrl": url, "replaceOk": ok, "settings": { "repo": "a/b", "folder": "content/blog" } }),
        )
    };
    assert!(
        input("/pricing/", false)
            .expect_err("asks")
            .contains("Confirm")
    );
    let files: Vec<String> = [
        "src/content/pages/pricing.md",
        "content/blog/2025-02-01-old.md",
        "content/ratgeber/preise.md",
        "README.md",
    ]
    .map(str::to_owned)
    .to_vec();
    let at = |url: &str| {
        S::pick_path(&files, &input(url, true).expect("confirmed"), "2026-12-27").map(|x| x.0)
    };
    assert_eq!(
        at("/pricing/").as_deref(),
        Ok("src/content/pages/pricing.md")
    );
    assert_eq!(
        at("https://x.com/ratgeber/preise").as_deref(),
        Ok("content/ratgeber/preise.md")
    );
    assert_eq!(
        at("/insights/old").as_deref(),
        Ok("content/blog/2025-02-01-old.md")
    );
    assert!(
        at("/product/")
            .expect_err("no file")
            .contains("nothing was sent")
    );
}

/// Item 9: names, closing lines and every slide stay; more than LinkedIn takes is said before anything is made.
#[test]
fn a_carousel_keeps_what_was_asked_for() {
    use gtm_areas::infographics::engine as E;
    let plan = |n: usize| {
        let mut slides: Vec<Value> = (1..n)
            .map(|k| json!({ "role": "point", "texts": [format!("Point {k}"), "Ana Ruiz, CFO"] }))
            .collect();
        slides.push(json!({ "role": "closing", "texts": ["The takeaway", "Follow Ana for more", "Comment GUIDE"] }));
        E::to_plan(&json!({ "title": "T", "slides": slides }), "carousel")
    };
    let p = plan(18).expect("18 slides");
    assert_eq!(p["slides"].as_array().map(Vec::len), Some(18));
    assert_eq!(
        p["slides"][17]["texts"],
        json!(["The takeaway", "Follow Ana for more", "Comment GUIDE"])
    );
    let e = plan(21).expect_err("over the limit");
    assert!(
        e.contains("21 slides") && e.contains("Nothing was made"),
        "{e}"
    );
}

/// Item 11: an unsupported country is asked about, never read as the United States; X is searched in their language.
#[test]
fn research_uses_the_companys_country_and_language() {
    use gtm_areas::competitors::search_research::competitor_market as m;
    let doc = |c: Value| json!({ "context": c });
    assert_eq!(
        m(&doc(json!({ "country": "Germany" }))).as_deref(),
        Ok("Germany")
    );
    assert_eq!(
        m(&doc(
            json!({ "country": "Germany", "competitorMarket": "United States" })
        ))
        .as_deref(),
        Ok("United States")
    );
    assert_eq!(
        m(&doc(json!({ "country": "Brazil" }))).as_deref(),
        Ok("Brazil")
    );
    assert!(
        m(&doc(json!({ "country": "Atlantis" })))
            .expect_err("asks")
            .contains("Atlantis")
    );
    assert!(m(&doc(json!({}))).is_err());
    assert_eq!(gtm_areas::social::x_lang("pt-BR"), " lang:pt");
    assert_eq!(gtm_areas::social::x_lang("German, informal du"), "");
}
