//! Node `pipeline/e2e-campaign.ts` C–D on a real Postgres with the stand-in writer: offer and proof saved, the plan
//! waits for the AI, then drafts 2–4 variants and 5 samples; a broken set blocks approval; 500 full emails balanced,
//! near-duplicates tagged after one rewrite, a forced spam word retried once then tagged; push sends the edit and
//! holds an email with its opt-out line removed. Parts A–B (spintax, offer score) are in `outbound_vectors.rs`.

use gtm_areas::outbound::sender as SND;
use gtm_areas::outbound::{
    campaign as C, offer as O, send, settings as S, similarity as SIM, spin,
};
use gtm_engine::tables::{self as T, ColumnSpec};
use serde_json::{Value, json};
use std::collections::HashMap;

fn checks(e: &Value) -> Vec<&Value> {
    e["checks"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}
fn similar(e: &Value) -> bool {
    checks(e).iter().any(|c| c["check"] == "similar")
}
fn copy_issues(e: &Value) -> usize {
    checks(e).iter().filter(|c| c["check"] != "similar").count()
}

#[tokio::test]
async fn plan_emails_and_push() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws = T::create_workspace(&db, "Fernway")
        .await
        .expect("ws")
        .to_string();
    S::save_icp(
        &db,
        &ws,
        &json!({ "offer": "contract management software", "titles": ["Head of Operations"] }),
    )
    .await
    .expect("icp");

    let e = O::save_offer(
        &db,
        &ws,
        &json!({ "type": "asset", "promise": "A playbook" }),
    )
    .await
    .expect_err("asset");
    assert!(e.to_string().contains("asset link"), "{e}");
    let offer = O::save_offer(&db, &ws, &json!({ "type": "front_end", "promise": "Set up contract tracking for your team free for 30 days", "answers": { "saturation": "some", "demand": "generation", "different": "somewhat" } }))
        .await
        .expect("offer");
    assert_eq!(offer["bracket"], "1 per 750–1,500");
    let e = O::save_proof(&db, &ws, &json!({ "client": "Northwind Legal", "result": "cut missed renewals", "ok_to_name": false })).await.expect_err("kind");
    assert!(e.to_string().contains("type of company"), "{e}");
    O::save_proof(&db, &ws, &json!({ "client": "Northwind Legal", "kind": "40-person law firm", "result": "cut missed renewals to zero", "timeframe": "6 months", "ok_to_name": false })).await.expect("proof");
    let proof = O::list_proof(&db, &ws).await.expect("list");
    assert_eq!(
        O::proof_line(&proof[0]).as_deref(),
        Some("a 40-person law firm cut missed renewals to zero in 6 months")
    );

    // A segment of 500 people with signals; one company's name trips the spam check (the forced failure).
    let t = T::create_table(&db, &ws, "Ops leads", "company")
        .await
        .expect("table")
        .to_string();
    let col = |key: &str, name: &str, kind: &str, config: Value| ColumnSpec {
        key: key.into(),
        name: name.into(),
        kind: kind.into(),
        config,
        run_condition: None,
    };
    let person = T::add_column(&db, &t, &col("contact", "Contact", "input", json!({})))
        .await
        .expect("contact")
        .id;
    let email = T::add_column(
        &db,
        &t,
        &col(
            "email",
            "Work email",
            "waterfall",
            json!({ "steps": [{ "op": "email.find", "input": {} }] }),
        ),
    )
    .await
    .expect("email")
    .id;
    let hiring = T::add_column(&db, &t, &col("hiring", "Hiring", "input", json!({})))
        .await
        .expect("hiring")
        .id;
    const N: usize = 500;
    let firsts = [
        "Ana", "Ben", "Cara", "Dev", "Eli", "Fay", "Gus", "Hana", "Ivo", "Jun", "Kai", "Lea", "Mo",
        "Nia", "Oto", "Pia", "Quin", "Rae", "Sol", "Tia", "Uma", "Vik", "Wes", "Xan", "Yara",
        "Zed", "Abe", "Bea", "Cy",
    ];
    let roles = [
        "operations manager",
        "contracts lead",
        "legal ops analyst",
        "procurement lead",
        "finance manager",
        "revops lead",
        "office manager",
        "vendor manager",
        "compliance analyst",
        "paralegal",
        "sales ops lead",
        "controller",
        "people ops lead",
    ];
    let titles = [
        "Head of Operations",
        "COO",
        "VP Operations",
        "Director of Legal Ops",
        "Head of Finance",
        "General Counsel",
        "Operations Director",
    ];
    let a = [
        "North", "Blue", "Iron", "Clear", "Bright", "Open", "Swift", "Stone",
    ];
    let b = [
        "field", "wave", "path", "line", "works", "stack", "gate", "ridge",
    ];
    let c = [
        "Labs",
        "Group",
        "Co",
        "Systems",
        "Partners",
        "Health",
        "Logistics",
        "Energy",
    ];
    let cos: Vec<String> = (0..N)
        .map(|i| {
            if i == 7 {
                "Act Now Logistics".into()
            } else {
                format!("{}{} {}", a[i % 8], b[(i / 8) % 8], c[(i / 64) % 8])
            }
        })
        .collect();
    let recs: Vec<Value> = cos
        .iter()
        .enumerate()
        .map(|(i, co)| {
            let d: String = co
                .to_lowercase()
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect();
            json!({ "company": co, "domain": format!("{d}{i}.com") })
        })
        .collect();
    T::add_rows(&db, &t, &recs, "manual").await.expect("rows");
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "select id::text, data from rows where table_id::text = $1 order by position",
    )
    .bind(&t)
    .fetch_all(&db)
    .await
    .expect("ids");
    let mut cells: (Vec<String>, Vec<uuid::Uuid>, Vec<Value>) = (vec![], vec![], vec![]);
    for (i, (id, data)) in rows.iter().enumerate() {
        let name = format!(
            "{} {}",
            firsts[i % firsts.len()],
            ["Ruiz", "Ode", "Lin", "Park", "Sato", "Moss", "Kerr"][i % 7]
        );
        let addr = format!("p{i}@{}", data["domain"].as_str().unwrap_or(""));
        for (col, v) in [
            (
                person,
                json!({ "display": name, "data": { "name": name, "title": titles[(i * 7) % titles.len()] } }),
            ),
            (
                email,
                json!({ "display": addr, "data": { "email": addr, "verified": "valid", "chain": [] } }),
            ),
            (
                hiring,
                json!({ "display": "x", "data": { "title": roles[(i * 5) % roles.len()], "posted": "2026-10-28" } }),
            ),
        ] {
            cells.0.push(id.clone());
            cells.1.push(col);
            cells.2.push(v);
        }
    }
    sqlx::query("insert into cells (row_id, column_id, table_id, status, value) select r::uuid, c, $4::uuid, 'done', v from unnest($1::text[], $2::uuid[], $3::jsonb[]) as x(r, c, v)")
        .bind(&cells.0).bind(&cells.1).bind(&cells.2).bind(&t).execute(&db).await.expect("cells");

    // An offer that's gone is asked about, never swapped for another.
    let e = C::make_plan(
        &db,
        &ws,
        &t,
        Some("00000000-0000-0000-0000-000000000001"),
        None,
    )
    .await
    .expect_err("gone offer");
    assert!(e.to_string().contains("Pick an offer again"), "{e}");

    // Writing waits for the AI. (Jobs run here, in order, instead of on the queue.)
    let plan = C::make_plan(&db, &ws, &t, None, None).await.expect("plan");
    let pid = plan["id"].as_str().expect("id").to_owned();
    C::build_plan(&db, &pid).await.expect("build");
    assert_eq!(
        C::plan_by_id(&db, &pid)
            .await
            .expect("by id")
            .expect("plan")["status"],
        "on_hold"
    );
    S::set_connection(&db, &ws, "claude", true)
        .await
        .expect("claude");
    C::make_plan(&db, &ws, &t, None, None)
        .await
        .expect("plan again");
    C::build_plan(&db, &pid).await.expect("build again");
    let view = C::plan_view(
        &db,
        &C::plan_by_id(&db, &pid)
            .await
            .expect("by id")
            .expect("plan"),
    )
    .await
    .expect("view");
    assert_eq!(view["status"], "draft", "{}", view["status"]);
    let vs = view["variants"].as_array().expect("variants");
    assert!((2..=4).contains(&vs.len()), "{} variants", vs.len());
    let samples = view["samples"].as_array().expect("samples");
    assert_eq!(samples.len(), 5);
    assert!(
        vs.iter().all(|v| v["problem_count"] == 0),
        "{}",
        json!(vs.iter().map(|v| &v["problems"]).collect::<Vec<_>>())
    );
    assert!(samples.iter().all(|s| {
        let b = s["body"].as_str().unwrap_or("");
        !b.contains("{{first_name}}")
            && !b.contains("{{company}}")
            && b.contains("{{sendingAccountFirstName}}")
    }));
    assert!(
        !samples
            .iter()
            .any(|s| s["body"].as_str().unwrap_or("").contains("Northwind")),
        "unnamed client stays unnamed"
    );

    // An edit that breaks a set blocks approval (style alone doesn't); fixing it lets it through.
    let va = &vs[0];
    let mut broken = va["sets"].clone();
    broken["subject"] = json!("{Free audit|quick idea for {{nickname}}}");
    C::save_plan(
        &db,
        &ws,
        &pid,
        &json!({ "variants": [{ "key": va["key"], "sets": broken }] }),
    )
    .await
    .expect("save broken");
    let e = C::approve_plan(&db, &ws, &pid).await.expect_err("blocked");
    assert!(e.to_string().contains("Fix 1 problem in variant A"), "{e}");
    C::save_plan(
        &db,
        &ws,
        &pid,
        &json!({ "variants": [{ "key": va["key"], "sets": { "subject": "{Free audit|4 ways to save cash this quarter}" } }] }),
    )
    .await
    .expect("save style only");
    let asked = C::approve_plan(&db, &ws, &pid)
        .await
        .expect("style is advice");
    assert_eq!(asked["status"], "approved");
    assert!(asked["variants"][0]["problem_count"].as_i64() > Some(0));
    C::ask_changes(&db, &ws, &pid, "").await.expect("back");
    sqlx::query("update campaign_plans set status = 'draft' where id::text = $1")
        .bind(&pid)
        .execute(&db)
        .await
        .expect("draft");
    C::save_plan(
        &db,
        &ws,
        &pid,
        &json!({ "variants": [{ "key": va["key"], "sets": va["sets"] }] }),
    )
    .await
    .expect("save fixed");
    let approved = C::approve_plan(&db, &ws, &pid).await.expect("approve");
    assert_eq!(approved["status"], "approved");
    for _ in 0..20 {
        C::write_emails(&db, &pid, 100).await.expect("write");
        let left: i64 = sqlx::query_scalar("select count(*) from outbound_emails where plan_id::text = $1 and status in ('writing','on_hold')").bind(&pid).fetch_one(&db).await.expect("left");
        if left == 0 {
            break;
        }
    }

    let all: Vec<Value> = sqlx::query_scalar("select to_jsonb(e) from outbound_emails e where plan_id::text = $1 order by created_at, row_id").bind(&pid).fetch_all(&db).await.expect("emails");
    assert_eq!(all.len(), N);
    assert!(
        all.iter().all(|e| e["status"] == "ready"),
        "all written: {:?}",
        all.iter().find(|e| e["status"] != "ready")
    );
    // Balance: variants and every version within ±5% of its fair share.
    let mut by_var: HashMap<String, Vec<&Value>> = HashMap::new();
    for e in &all {
        by_var
            .entry(e["variant"].as_str().unwrap_or("").into())
            .or_default()
            .push(e);
    }
    let nv = by_var.len() as f64;
    for list in by_var.values() {
        assert!((list.len() as f64 - N as f64 / nv).abs() <= N as f64 * 0.05);
    }
    for v in approved["variants"].as_array().expect("variants") {
        let Some(list) = by_var.get(v["key"].as_str().unwrap_or("")) else {
            continue;
        };
        for p in spin::PARTS {
            let n = spin::versions_of(v["sets"][p].as_str().unwrap_or("")).len();
            if n == 0 {
                continue;
            }
            let mut counts = vec![0usize; n];
            for e in list {
                if let Some(k) = e["picks"][p].as_u64() {
                    counts[k as usize] += 1;
                }
            }
            for c in counts {
                let dev = (c as f64 / list.len() as f64 - 1. / n as f64).abs();
                assert!(dev <= 0.05, "{}.{p}: {c}/{} vs 1/{n}", v["key"], list.len());
            }
        }
    }
    // Similarity: every pair over 60% alike has a red tag on at least one of the two (rewritten once first).
    let grams: Vec<_> = all
        .iter()
        .map(|e| SIM::trigrams(e["body"].as_str().unwrap_or("")))
        .collect();
    for (i, g) in grams.iter().enumerate() {
        let (mut best, mut with) = (0., usize::MAX);
        for (j, h) in grams.iter().enumerate() {
            let s = SIM::overlap_sets(g, h);
            if i != j && s > best {
                (best, with) = (s, j);
            }
        }
        if best > 0.6 {
            assert!(
                similar(&all[i]) || similar(&all[with]),
                "untagged pair at {:.0}%",
                best * 100.
            );
        }
    }
    let flagged: Vec<&Value> = all.iter().filter(|e| similar(e)).collect();
    assert!(
        flagged.iter().all(|e| e["tries"] == 1),
        "each went back once first"
    );
    assert!(flagged.len() <= N / 10, "{} flagged", flagged.len());

    let clean: Vec<&Value> = all.iter().filter(|e| copy_issues(e) == 0).collect();
    assert!(
        clean.len() * 100 >= N * 97,
        "{} with problems",
        N - clean.len()
    );
    let forced = all
        .iter()
        .find(|e| e["body"].as_str().unwrap_or("").contains("Act Now"))
        .expect("the forced failure was written");
    assert_eq!(forced["tries"], 1, "went back to the writer once");
    assert!(
        checks(forced).iter().any(|c| c["check"] == "spam"),
        "then a red tag"
    );
    let w = clean[0]["words"].as_u64().unwrap_or(0);
    assert!((25..=45).contains(&w), "{w} words");
    let em = C::emails_for(
        &db,
        &pid,
        &rows[..3].iter().map(|r| r.0.clone()).collect::<Vec<_>>(),
    )
    .await
    .expect("emails_for");
    assert_eq!(em.len(), 3);
    assert!(em.values().all(|x| {
        ["subject", "body", "followup"]
            .iter()
            .all(|k| x[*k].as_str().is_some_and(|s| !s.is_empty()))
    }));

    // ---- D) push ----
    SND::connect_sender(&db, &ws, "instantly", "any-key-in-mock", "owner@test")
        .await
        .expect("connect");
    let camp = send::new_campaign(&db, &ws, "instantly", "Ops leads · Wave 3")
        .await
        .expect("campaign");
    let cid = camp["id"].as_str().expect("id").to_owned();
    assert!(cid.starts_with("demo-"), "{cid}");
    let saved: i64 = sqlx::query_scalar("select count(*) from outbound_campaigns where workspace_id::text = $1 and external_id = $2").bind(&ws).bind(&cid).fetch_one(&db).await.expect("saved");
    assert_eq!(saved, 1);
    let pick: Vec<&Value> = clean[..3].to_vec();
    let b0 = pick[0]["body"].as_str().expect("body");
    let edited = json!({ "subject": pick[0]["subject"], "body": b0.replacen("\n\n", "\n\nQuick one. ", 1), "followup": pick[0]["followup"] });
    let parts: Vec<&str> = pick[1]["body"]
        .as_str()
        .expect("body")
        .split("\n\n")
        .collect();
    let broken = json!({ "subject": pick[1]["subject"], "body": parts[..parts.len() - 1].join("\n\n"), "followup": pick[1]["followup"] });
    let res = send::send_rows(
        &db,
        &ws,
        &t,
        "instantly",
        &camp,
        &[
            json!({ "row_id": pick[0]["row_id"], "first_line": "", "email": edited }),
            json!({ "row_id": pick[1]["row_id"], "first_line": "", "email": broken }),
            json!({ "row_id": pick[2]["row_id"], "first_line": "" }),
        ],
    )
    .await
    .expect("push");
    assert_eq!(res["sent"], 2, "{res}");
    assert_eq!(res["skipped"]["needs_edit"], 1, "{res}");
    let sent: Vec<Value> = sqlx::query_scalar("select to_jsonb(x) from (select row_id::text, subject, body, followup, variant, plan_id::text from sends where table_id::text = $1 order by created_at) x")
        .bind(&t).fetch_all(&db).await.expect("sends");
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter()
            .find(|s| s["row_id"] == pick[0]["row_id"])
            .expect("edited send")["body"]
            .as_str()
            .unwrap_or("")
            .contains("Quick one."),
        "the edit went out"
    );
    assert!(sent.iter().all(|s| !s["subject"].is_null()
        && !s["followup"].is_null()
        && !s["variant"].is_null()
        && s["plan_id"] == pid.as_str()));
    let was_edited: bool =
        sqlx::query_scalar("select edited from outbound_emails where row_id::text = $1")
            .bind(pick[0]["row_id"].as_str().expect("row"))
            .fetch_one(&db)
            .await
            .expect("edited");
    assert!(was_edited);
}
