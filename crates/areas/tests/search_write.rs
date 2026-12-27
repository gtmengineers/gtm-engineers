//! Node `pipeline/search/write.check.ts` (with `test-fixtures.ts`): Search writing with a canned writer, no AI account.
//! Fernway and its customers are made up.

use gtm_areas::search::Fail;
use gtm_areas::search::write::{self, PLACEHOLDER, Writer, banned_words, check_draft};
use gtm_areas::write::BoxFut;
use gtm_areas::write::knowledge::Facts;
use serde_json::{Value, json};
use std::sync::Mutex;

#[derive(Default)]
struct Canned {
    replies: Mutex<Vec<String>>,
    calls: Mutex<Vec<(String, String)>>,
}
impl Canned {
    fn set(&self, r: Vec<String>) {
        *self.replies.lock().expect("test") = r;
        self.calls.lock().expect("test").clear();
    }
    fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().expect("test").clone()
    }
}
impl Writer for Canned {
    fn turn<'a>(
        &'a self,
        prompt: &'a str,
        system: &'a str,
        _t: u64,
    ) -> BoxFut<'a, Result<String, Fail>> {
        self.calls
            .lock()
            .expect("test")
            .push((prompt.into(), system.into()));
        let mut r = self.replies.lock().expect("test");
        let next = if r.is_empty() {
            Err(Fail::Other("no canned reply".into()))
        } else {
            Ok(r.remove(0))
        };
        Box::pin(async move { next })
    }
}

fn context() -> Value {
    json!({
        "site": "fernway.io", "company": "Fernway",
        "offerings": ["Contract management software", "Contract templates and clause library", "Renewal reminders", "E-signature"],
        "buyers": "Operations and legal leads at 10–200 person companies without a full legal team",
        "country": "United States", "language": "English", "sellerType": "product",
        "voice": "Plain, practical, a little dry. Short sentences. No legal jargon unless it's explained.",
        "productFacts": [
            "Stores every contract in one searchable place",
            "Sends renewal reminders 90, 60 and 30 days before a contract renews",
            "Has a clause library and 40 templates",
            "Has built-in e-signature",
            "Approval workflows route a contract to the right person",
            "Does NOT negotiate contracts or give legal advice",
        ],
    })
}
/// The renewals items of testProofItems: the Northwind result and the video.
fn proof() -> Vec<Value> {
    vec![
        json!({ "id": "tf_1", "sourceId": "s1", "fact": "Northwind (80 people) went from 11 missed renewals a year to 0 in the first 12 months.", "type": "case study", "date": "2026-03", "topics": ["renewals", "contract management"] }),
        json!({ "id": "tf_3", "sourceId": "s2", "fact": "Video: Northwind's COO walks through their renewal calendar (4 min).", "type": "video", "date": "2026-04", "topics": ["renewals"] }),
    ]
}
fn research(keyword: &str) -> Value {
    let others = [
        "guidebook.example",
        "forum.example",
        "reviews.example",
        "quillsign.example",
        "automate.example",
        "crmblog.example",
        "softwarelist.example",
        "glossary.example",
        "lawhelp.example",
        "workboard.example",
    ];
    let slug = keyword.replace(' ', "-");
    let mut cap = keyword.to_owned();
    cap[..1].make_ascii_uppercase();
    let serp: Vec<Value> = others
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let title = [format!("{cap}: a complete guide"), format!("{cap} in 2026"), format!("{cap}, explained"), format!("A practical guide to {keyword}")][i % 4].clone();
            json!({ "pos": i + 1, "url": format!("https://{d}/{}/{slug}", ["blog", "guides", "resources", "learn", "articles"][i % 5]),
                "title": title,
                "authority": 50 + i * 4, "refDomains": 80 + i * 150, "words": 1400 + i * 120, "headings": 6 + i, "faq": i % 2 == 0,
                "updated": "Sep 2026", "readable": *d != "reviews.example", "mine": false })
        })
        .collect();
    json!({
        "serp": serp, "wordRange": [1400, 1900],
        "headings": [{ "h": format!("What is {keyword}?"), "share": 9 }, { "h": "Why it matters", "share": 7 }, { "h": "FAQ", "share": 5 }],
        "terms": [
            { "term": keyword, "min": 6, "max": 12 }, { "term": "renewal date", "min": 3, "max": 8 }, { "term": "contract repository", "min": 2, "max": 5 },
            { "term": "approval", "min": 4, "max": 10 }, { "term": "e-signature", "min": 2, "max": 6 }, { "term": "auto-renewal", "min": 2, "max": 5 },
            { "term": "notice period", "min": 1, "max": 4 }, { "term": "stakeholders", "min": 2, "max": 5 },
        ],
        "questions": [format!("What is {keyword}?"), "Who should own each contract?"],
        "entities": ["Google Sheets", "SOC 2"], "contentType": "How-to guide",
        "aiOverview": { "present": true, "text": format!("{cap} means tracking each contract's key dates and owners so nothing renews or expires by surprise. Most guides suggest a central repository, reminders 30–90 days ahead, and a named owner per contract."), "cited": [] },
        "aiAnswers": [{ "engine": "ChatGPT", "says": format!("Explains {keyword} in steps and suggests a shared calendar or a contract tool."), "cited": [] }],
    })
}
const KW: &str = "contract renewal tracking";
fn rules() -> Value {
    json!(["Never say “cheap”."])
}
fn kinds<'a>(flags: &'a [Value], k: &str) -> Vec<&'a Value> {
    flags.iter().filter(|f| f["kind"] == k).collect()
}

#[tokio::test]
async fn outline_draft_and_checks() {
    let w = Canned::default();
    let k = Facts::default();
    let proof = proof();
    let good = json!({
        "angle": "The no-lawyer version for a 50-person company.", "angles": ["Step by step"], "titles": ["Contract renewal tracking for small teams"], "title": "Contract renewal tracking for small teams",
        "meta": "How small teams track contract renewals without a legal department: the steps, the reminders and the mistakes to avoid.",
        "sections": [
            { "h": "What is contract renewal tracking?", "tag": "everyone", "question": "What is it?", "terms": ["renewal date"], "block": "definition" },
            { "h": "How to set it up", "tag": "everyone", "question": "How?", "terms": ["contract repository"], "block": "list" },
            { "h": "What Northwind did", "tag": "ours", "question": "Does it work?", "terms": [], "block": "paragraph", "proofId": proof[1]["id"] },
            { "h": "What Acme did", "tag": "ours", "question": "Another?", "terms": [], "block": "paragraph", "proofId": "made-up" },
            { "h": "FAQ", "tag": "everyone", "question": "Common questions", "terms": [], "block": "faq" },
        ],
        "linksOut": [{ "url": "/features/renewals/", "anchor": "renewal reminders" }, { "url": "/pricing", "anchor": "pricing" }, { "url": "/templates", "anchor": "templates" }],
        "linksIn": [{ "url": "/features/renewals", "sentence": "New to this? Read our guide to [contract renewal tracking]." }, { "url": "/nowhere", "sentence": "x [y]" }],
    });
    let input = json!({ "keyword": KW, "research": research(KW), "context": context(), "proof": proof, "rules": rules(),
        "existingPages": [{ "url": "/features/renewals", "keyword": "renewal reminders" }, { "url": "https://fernway.io/templates/", "keyword": "contract templates" }],
        "kind": "How-to guide" });

    // 1. Outline: a malformed first reply, repaired on the second turn.
    w.set(vec![
        "Sure! Here's the outline: {angle: oops".into(),
        format!("```json\n{good}\n```"),
    ]);
    let o = write::outline(&w, &k, &input).await.expect("outline");
    let calls = w.calls();
    assert_eq!(calls.len(), 2, "repair retry ran once");
    assert!(calls[1].0.contains("could not be used"));
    assert!(calls[0].1.contains("Never invent anything"));
    assert!(calls[0].1.contains("Never say “cheap”"));
    assert!(calls[0].1.contains("JSON only"));
    assert_eq!(o["title"], good["title"]);
    let out: Vec<&str> = o["linksOut"]
        .as_array()
        .expect("test")
        .iter()
        .map(|l| l["url"].as_str().expect("test"))
        .collect();
    assert_eq!(
        out,
        ["/features/renewals", "https://fernway.io/templates/"],
        "links only to existing pages"
    );
    assert_eq!(o["linksIn"].as_array().expect("test").len(), 1);
    assert_eq!(o["sections"][1]["block"], "steps");
    assert_eq!(o["sections"][2]["proofId"], proof[1]["id"]);
    assert_eq!(o["sections"][3]["tag"], "needs", "unknown proof id → needs");
    assert!(o["sections"][3].get("proofId").is_none());
    assert_eq!(o["schema"], "Article + FAQPage");
    assert_eq!(o["target"], 1700);

    // Bad twice → a clear error.
    w.set(vec!["nope".into(), "still nope".into()]);
    let e = write::outline(&w, &k, &input).await.expect_err("bad twice");
    assert!(e.message().contains("wasn't usable"), "{}", e.message());

    // 2. Draft: an invented number, a competitor, a placeholder, a banned word, AI phrasing, a product-fact breach.
    let reply = json!({ "blocks": [
        { "kind": "p", "text": "Contract renewal tracking keeps renewal dates in front of the right people. Fernway sends reminders 90, 60 and 30 days ahead." },
        { "kind": "h2", "text": "What is contract renewal tracking?" },
        { "kind": "p", "text": "In today's fast-paced business landscape, tracking renewals seamlessly is crucial. Teams save 12 hours a week once they do this." },
        { "kind": "p", "text": "Unlike Stonehelm, it's not cheap to get wrong." },
        { "kind": "p", "text": "Fernway negotiates better renewal terms for you." },
        { "kind": "h2", "text": "How to set it up" },
        { "kind": "list", "text": "1. Put every contract in one place.\n2. Add each renewal date.\n3. Turn on reminders." },
        { "kind": "h2", "text": "What Northwind did" },
        { "kind": "p", "text": proof[0]["fact"] },
        { "kind": "p", "text": "One customer cut renewal misses by 73%." },
        { "kind": "p", "text": PLACEHOLDER },
        { "kind": "h2", "text": "FAQ" },
        { "kind": "faq", "text": "Q: Do I need software?\nA: Not at first." },
    ] });
    w.set(vec![reply.to_string()]);
    let mut di = input.clone();
    di["outline"] = o.clone();
    di["competitors"] = json!(["stonehelm.example"]);
    let d = write::draft(&w, &k, &di).await.expect("draft");
    let blocks = d["blocks"].as_array().expect("test");
    let flags = d["flags"].as_array().expect("test");
    assert_eq!(blocks[0]["kind"], "h1");
    assert_eq!(blocks[0]["text"], o["title"]);
    assert!(
        blocks.iter().any(|b| b["kind"] == "video"),
        "video proof shown under its section"
    );
    let no_source = kinds(flags, "No source");
    assert_eq!(no_source.len(), 1, "the invented 12 hours: {no_source:?}");
    assert!(
        no_source[0]["text"]
            .as_str()
            .expect("test")
            .contains("12 hours")
    );
    assert_eq!(no_source[0]["level"], "red");
    let fix = no_source[0]["fix"].as_str().expect("test");
    assert!(
        !fix.contains("12 hours") && !fix.is_empty(),
        "fix removes the sentence"
    );
    let cust = kinds(flags, "Customer result needed");
    assert_eq!(cust.len(), 2, "invented customer result + placeholder");
    assert!(
        cust.iter()
            .any(|f| f["text"].as_str().expect("test").contains("73%") && f["fix"] == PLACEHOLDER)
    );
    let comp = kinds(flags, "Competitor named");
    assert_eq!(comp.len(), 1);
    assert_eq!(comp[0]["level"], "red");
    assert!(
        comp[0]["text"]
            .as_str()
            .expect("test")
            .contains("stonehelm.example")
    );
    assert_eq!(kinds(flags, "Your rule").len(), 1);
    let pf = kinds(flags, "Product fact");
    assert_eq!(pf.len(), 1);
    assert!(pf[0]["text"].as_str().expect("test").contains("negotiate"));
    let ai = kinds(flags, "Reads AI-written");
    assert!(
        !ai.is_empty()
            && ai[0]["level"] == "amber"
            && !ai[0]["fix"].as_str().expect("test").contains("seamlessly")
    );
    assert!(
        kinds(flags, "Missing term")
            .iter()
            .all(|f| f["level"] == "amber" && f["fix"] == "")
    );
    let proof_block = blocks
        .iter()
        .find(|b| b["text"] == proof[0]["fact"])
        .expect("test");
    assert!(
        !flags.iter().any(|f| f["blockId"] == proof_block["id"]),
        "a proof item word for word is never flagged"
    );
    assert!(
        !flags.iter().any(|f| f["kind"] == "No source"
            && ["90", "60", "30"]
                .iter()
                .any(|n| f["text"].as_str().expect("test").contains(n))),
        "product-fact numbers are sourced"
    );

    // With namesOk: the customer said yes to naming Stonehelm.
    let mut ci = di.clone();
    ci["blocks"] = d["blocks"].clone();
    ci["namesOk"] = json!(["stonehelm"]);
    assert_eq!(kinds(&check_draft(&ci), "Competitor named").len(), 0);
    // Asking for the name is that yes; naming it to rule it out, or a keyword the plan picked, isn't.
    for (key, say, flagged) in [
        (
            "instructions",
            json!("Compare us with Stonehelm fairly."),
            false,
        ),
        (
            "instructions",
            json!("Compare us with our competitors."),
            false,
        ),
        ("instructions", json!("Don't mention Stonehelm."), true),
        ("instructions", json!("Keep it practical."), true),
        ("keyword", json!("stonehelm alternatives"), true),
    ] {
        let mut ci = di.clone();
        ci["blocks"] = d["blocks"].clone();
        ci[key] = say.clone();
        assert_eq!(
            !kinds(&check_draft(&ci), "Competitor named").is_empty(),
            flagged,
            "{say}"
        );
    }
    assert!(
        !write::system_prompt("draft", &di["context"], &[], None).contains("Don't name"),
        "a comparison may name the companies it compares"
    );
    let words: Vec<String> = banned_words(&[
        "Don't use the word synergy".into(),
        "Avoid 'world-class'".into(),
    ])
    .into_iter()
    .map(|x| x.0)
    .collect();
    assert_eq!(words, ["synergy", "world-class"]);
}

#[tokio::test]
async fn revise_keeps_to_the_facts() {
    let w = Canned::default();
    let k = Facts::default();
    let blocks = json!([{ "id": "a", "kind": "h1", "text": "T" }, { "id": "b", "kind": "p", "text": "Renewals sneak up on small teams." }, { "id": "c", "kind": "list", "text": "1. One place.\n2. Reminders." }]);
    w.set(vec![json!({
        "changes": [
            { "id": "b", "kind": "p", "text": "Renewals sneak up on small teams. It saves 40% of admin time." },
            { "id": "c", "kind": "list", "text": "1. One place.\n2. Add the notice period.\n3. Reminders." },
            { "id": null, "after": "c", "kind": "p", "text": "Acme went from 9 missed renewals to none." },
        ],
        "replies": [{ "id": "n1", "status": "changed", "reply": "Done." }, { "id": "n2", "status": "changed", "reply": "Added it." }, { "id": "n3", "status": "changed", "reply": "Added Acme." }],
    }).to_string()]);
    let n = |id: &str, text: &str, block: Option<&str>| json!({ "id": id, "n": 1, "round": 1, "text": text, "status": "sent", "blockId": block });
    let input = json!({ "keyword": KW, "blocks": blocks, "proof": proof(), "rules": rules(), "context": context(),
        "notes": [n("n1", "Punchier please", Some("b")), n("n2", "Mention the notice period, always", Some("c")), n("n3", "Add a customer example", Some("c"))] });
    let r = write::revise(&w, &k, &input).await.expect("revise");
    assert_eq!(w.calls().len(), 1);
    let rb = r["blocks"].as_array().expect("test");
    let by = |id: &str| {
        r["replies"]
            .as_array()
            .expect("test")
            .iter()
            .find(|x| x["id"] == id)
            .expect("test")
            .clone()
    };
    let block = |id: &str| rb.iter().find(|b| b["id"] == id).expect("test").clone();
    assert_eq!(
        block("b")["text"],
        "Renewals sneak up on small teams.",
        "unsourced 40% stripped"
    );
    assert!(
        by("n1")["reply"]
            .as_str()
            .expect("test")
            .contains("couldn't back up")
    );
    assert_eq!(block("c")["changed"], true);
    assert_eq!(by("n2")["rule"], true);
    assert!(
        !rb.iter()
            .any(|b| b["text"].as_str().expect("test").contains("Acme")),
        "invented customer result removed"
    );
    assert_eq!(
        by("n3")["status"],
        "needs",
        "no real example in the page → needs"
    );
    assert!(block("a").get("changed").is_none());

    // No examples on file: answered "needs" without a turn.
    w.set(vec![]);
    let mut i2 = input.clone();
    i2["notes"] = json!([n("n9", "Add a customer example", None)]);
    i2["proof"] = json!([]);
    let r2 = write::revise(&w, &k, &i2).await.expect("revise 2");
    assert_eq!(w.calls().len(), 0);
    assert_eq!(r2["replies"][0]["status"], "needs");
}

#[tokio::test]
async fn outreach_and_signed_out() {
    let w = Canned::default();
    let k = Facts::default();
    w.set(vec![
        r#"{"subject":" Mentioning Fernway ","body":" Hi,\nWould you consider…\n[Your name] "}"#
            .into(),
    ]);
    let i = json!({ "domain": "guidebook.example", "brand": "Quillsign", "context": context(), "rules": [] });
    let r = write::outreach(&w, &k, &i).await.expect("outreach");
    assert_eq!(r["subject"], "Mentioning Fernway");
    assert!(r["body"].as_str().expect("test").ends_with("[Your name]"));
    let calls = w.calls();
    assert!(calls[0].0.contains("guidebook.example") && calls[0].0.contains("Quillsign"));
    assert!(calls[0].1.contains("write one short outreach email"));

    // No AI set up: the error passes through as WriterOff (the job waits for the AI, nothing charged).
    struct Off;
    impl Writer for Off {
        fn turn<'a>(&'a self, _: &'a str, _: &'a str, _: u64) -> BoxFut<'a, Result<String, Fail>> {
            Box::pin(async { Err(Fail::WriterOff("AI_API_KEY isn't set".into())) })
        }
    }
    assert!(matches!(
        write::outreach(&Off, &k, &i).await,
        Err(Fail::WriterOff(_))
    ));
}

// ---- the jobs (Node e2e-search.ts steps 3–6): on the real queue and ledger, the AI a fake on 127.0.0.1 ----------------

struct AiFake(Mutex<Vec<String>>);
impl wiremock::Respond for AiFake {
    fn respond(&self, _: &wiremock::Request) -> wiremock::ResponseTemplate {
        let mut q = self.0.lock().expect("test");
        let reply = if q.is_empty() {
            "no canned reply".to_owned()
        } else {
            q.remove(0)
        };
        wiremock::ResponseTemplate::new(200)
            .set_body_json(json!({ "choices": [{ "message": { "role": "assistant", "content": reply }, "finish_reason": "stop" }] }))
    }
}

async fn wait_for(s: &gtm_areas::search::Search, co: &str, id: &str) -> Value {
    for _ in 0..200 {
        let j = gtm_areas::search::jobs::get_jobs(s, co, &[id.to_owned()])
            .await
            .expect("jobs");
        let st = j[0]["status"].as_str().unwrap_or("").to_owned();
        if !["queued", "running"].contains(&st.as_str()) {
            return j[0].clone();
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("job {id} never finished");
}

#[tokio::test(flavor = "multi_thread")]
async fn writing_jobs_on_the_queue() {
    use gtm_areas::search::{Ctx, Search, jobs as J};
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = wiremock::MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    let canned = std::sync::Arc::new(AiFake(Mutex::new(vec![])));
    struct Shared(std::sync::Arc<AiFake>);
    impl wiremock::Respond for Shared {
        fn respond(&self, r: &wiremock::Request) -> wiremock::ResponseTemplate {
            self.0.respond(r)
        }
    }
    wiremock::Mock::given(wiremock::matchers::method("POST"))
        .and(wiremock::matchers::path("/chat/completions"))
        .respond_with(Shared(canned.clone()))
        .mount(&fake)
        .await;
    let mut s = Search::from_env(db.clone());
    s.inline = true;
    s.data = None;
    s.ai = Some(std::sync::Arc::new(
        gtm_ai::Client::new(gtm_ai::Config {
            key: "local-fake-value".into(),
            base_url: fake.uri(),
            model: "fake".into(),
            ..Default::default()
        })
        .expect("fake AI"),
    ));
    let ctx = Ctx::new(&co, "u1");
    let set = |r: Vec<String>| *canned.0.lock().expect("test") = r;
    let research = research(KW);
    let context = json!({ "site": "fernway.io", "company": "Fernway", "offerings": ["Contract renewals"], "buyers": "ops leads", "country": "United States", "language": "English", "sellerType": "product", "voice": "plain", "productFacts": [] });

    // Outline, on their AI (free).
    let outline = json!({ "angle": "For small teams", "angles": ["Step by step"], "titles": ["Contract renewal reminders that work"], "title": "Contract renewal reminders that work",
        "meta": "How to set contract renewal reminders so nothing auto-renews by accident.",
        "sections": [{ "h": "What a renewal reminder is", "tag": "everyone", "question": "What is it?", "terms": ["renewal"], "block": "definition" }, { "h": "How to set them up", "tag": "everyone", "question": "How?", "terms": [], "block": "list" }, { "h": "FAQ", "tag": "everyone", "question": "Questions", "terms": [], "block": "faq" }],
        "linksOut": [], "linksIn": [] });
    set(vec![outline.to_string()]);
    let (id, _) = J::create_job(&s, &ctx, "outline", "page-1", &json!({ "keyword": KW, "research": research, "context": context, "proof": [], "rules": [], "existingPages": [], "kind": "How-to guide" })).await.expect("outline job");
    let oj = wait_for(&s, &co, &id).await;
    assert_eq!(oj["status"], "done", "{oj}");
    assert_eq!(oj["result"]["title"], outline["title"]);
    let credits: f64 = sqlx::query_scalar("select coalesce(sum(credits), 0)::float8 from ledger where company_id = $1::uuid and ref = 'outline:page-1'")
        .bind(&co).fetch_one(&db).await.expect("ledger");
    assert_eq!(credits, 0., "writing costs nothing of ours");

    // Draft: an invented number gets a must-fix flag.
    set(vec![json!({ "blocks": [
        { "kind": "p", "text": "A contract renewal reminder tells the contract owner a renewal date is coming, early enough to decide." },
        { "kind": "h2", "text": "What a renewal reminder is" }, { "kind": "p", "text": "Teams save 12 hours a week once reminders are set." },
        { "kind": "h2", "text": "How to set them up" }, { "kind": "list", "text": "1. List every contract.\n2. Add the renewal date.\n3. Set reminders at 90, 60 and 30 days." },
        { "kind": "h2", "text": "FAQ" }, { "kind": "faq", "text": "Q: Do I need software?\nA: Not at first." },
    ] }).to_string()]);
    let (id, _) = J::create_job(&s, &ctx, "draft", "page-1", &json!({ "keyword": KW, "outline": oj["result"], "research": research, "context": context, "proof": [], "rules": [], "competitors": ["stonehelm.example"] })).await.expect("draft job");
    let dj = wait_for(&s, &co, &id).await;
    assert_eq!(dj["status"], "done", "{dj}");
    let blocks = dj["result"]["blocks"].as_array().expect("test").clone();
    assert_eq!(blocks[0]["kind"], "h1");
    let flagged = dj["result"]["flags"]
        .as_array()
        .expect("test")
        .iter()
        .any(|f| {
            f["level"] == "red"
                && blocks.iter().any(|b| {
                    b["id"] == f["blockId"]
                        && b["text"].as_str().expect("test").contains("12 hours")
                })
        });
    assert!(flagged, "the invented number is a must-fix");

    // Notes → revision.
    let target = blocks
        .iter()
        .find(|b| b["kind"] == "list")
        .expect("test")
        .clone();
    set(vec![json!({ "changes": [{ "id": target["id"], "kind": "list", "text": format!("{}\n4. Name one owner per contract.", target["text"].as_str().expect("test")) }], "replies": [{ "id": "n1", "status": "changed", "reply": "Added an owner step." }] }).to_string()]);
    let (id, _) = J::create_job(&s, &ctx, "revise", "page-1", &json!({ "keyword": KW, "blocks": blocks, "notes": [{ "id": "n1", "n": 1, "round": 1, "blockId": target["id"], "text": "Add a step about owners", "status": "sent" }], "proof": [], "rules": [], "context": context, "research": research })).await.expect("revise job");
    let vj = wait_for(&s, &co, &id).await;
    assert_eq!(vj["status"], "done", "{vj}");
    assert!(
        vj["result"]["blocks"]
            .as_array()
            .expect("test")
            .iter()
            .any(|b| b["text"]
                .as_str()
                .expect("test")
                .contains("owner per contract"))
    );
    assert_eq!(vj["result"]["replies"][0]["status"], "changed");

    // No AI set up: the draft waits for it, nothing charged.
    let mut off = s.clone();
    off.ai = None;
    let (id, _) = J::create_job(&off, &ctx, "draft", "page-2", &json!({ "keyword": KW, "outline": oj["result"], "research": research, "context": context, "proof": [], "rules": [] })).await.expect("draft job 2");
    let wj = wait_for(&off, &co, &id).await;
    assert_eq!(wj["status"], "waiting_ai", "{wj}");
    let held: f64 = sqlx::query_scalar("select coalesce(sum(credits), 0)::float8 from ledger where company_id = $1::uuid and ref = 'draft:page-2' and status <> 'refunded'")
        .bind(&co).fetch_one(&db).await.expect("ledger 2");
    assert_eq!(held, 0.);
}

/// lib/humanize repeatedText: a sentence of 5+ words said again is flagged once per later copy, and the draft check
/// offers the text without the copy.
#[test]
fn repeated_text_is_flagged() {
    let blocks = vec![
        json!({ "id": "a", "kind": "p", "text": "Every contract gets one clear owner. Short one." }),
        json!({ "id": "b", "kind": "h2", "text": "Every contract gets one clear owner." }),
        json!({ "id": "c", "kind": "p", "text": "Renewals stay visible. Every contract gets one CLEAR owner! Short one." }),
    ];
    let reps = write::repeated_text(&blocks);
    assert_eq!(
        reps,
        vec![(
            "c".to_owned(),
            "Every contract gets one CLEAR owner!".to_owned()
        )]
    );
}
