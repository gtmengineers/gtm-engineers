//! Search Ask AI: grounded numbers, durable reads and threads, explicit action decisions.
use super::{Fail, Search, jre, s};
use serde_json::{Value, json};
use std::collections::HashSet;
pub const SYSTEM: &str = "You are the head of marketing for this company, looking at search (Google and AI answers). Plain English, short, marketers' words (keyword, SV, KD, CPC, SERP). Use only the numbers you are given; never invent figures, clients or claims. Reply with one JSON object only.";
fn a(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn id() -> String {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).expect("the system random number source failed");
    hex::encode(b)
}
fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn cut(t: &str, n: usize) -> String {
    crate::toolkit::js::slice(t, n)
}
pub fn reach_kd_for(n: Option<f64>) -> i32 {
    match n {
        None => 30,
        Some(n) if n < 30.0 => 20,
        Some(n) if n < 200.0 => 30,
        Some(n) if n < 1000.0 => 45,
        _ => 60,
    }
}
pub fn offer_words(offerings: &[String]) -> Vec<String> {
    let stop = [
        "and",
        "the",
        "for",
        "with",
        "our",
        "your",
        "of",
        "to",
        "in",
        "a",
        "an",
        "services",
        "service",
        "management",
        "managed",
        "solutions",
    ];
    let mut out = vec![];
    for w in jre("[^a-z0-9]+", "").split(&offerings.join(" ").to_lowercase()) {
        if w.len() >= 2 && !stop.contains(&w) && !out.iter().any(|s| s == w) {
            out.push(w.into());
        }
    }
    out
}
fn nf(n: f64) -> String {
    let t = format!("{:.0}", crate::toolkit::js::round(n));
    let sign = if t.starts_with('-') { "-" } else { "" };
    let t = t.trim_start_matches('-');
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}
pub fn numbers_from(
    rows: &[Value],
    period: Value,
    rivals: &[String],
    offerings: &[String],
    ideas: &[Value],
) -> Value {
    let mine: Vec<_> = rows.iter().filter(|r| r["mine"] == true).collect();
    let links = mine
        .iter()
        .find_map(|r| r["metrics"]["refDomains"].as_f64());
    let reach = reach_kd_for(links);
    let mut markets: Vec<String> = vec![];
    for r in rows {
        let m = s(&r["market"]);
        if !markets.contains(&m) {
            markets.push(m);
        }
    }
    let mut out =
        json!({"period":period,"markets":[],"gaps":[],"reachKd":reach,"blockers":[],"needsYes":[]});
    let mut gaps: Vec<Value> = vec![];
    for market in markets {
        let here: Vec<_> = rows.iter().filter(|r| r["market"] == market).collect();
        let you = here.iter().find(|r| r["mine"] == true);
        let yours = you.map(|r| a(&r["keywords"])).unwrap_or_default();
        let mut stands:Vec<_>=here.iter().map(|r|{let m=&r["metrics"];json!({"domain":r["domain"],"mine":r["mine"],"nonbrand":m["nonbrand"],"brandShare":m["brandShare"],"keywords":m["keywords"],"top10":m["top10"],"refDomains":m["refDomains"],"benchmark":r["mine"]==true||(num(&m["brandShare"])<70.0&&num(&m["nonbrand"])>0.0),"winsOn":a(&r["pages"]).iter().take(3).map(|p|p["top"].clone()).collect::<Vec<_>>()})}).collect();
        stands.sort_by(|a, b| {
            b["mine"]
                .as_bool()
                .cmp(&a["mine"].as_bool())
                .then_with(|| num(&b["nonbrand"]).total_cmp(&num(&a["nonbrand"])))
        });
        out["markets"]
            .as_array_mut()
            .expect("markets")
            .push(json!({"market":market,"stand":stands}));
        for r in here.iter().filter(|r| r["mine"] != true) {
            for k in a(&r["keywords"]) {
                if k["brand"] == true
                    || num(&k["pos"]) <= 0.0
                    || num(&k["pos"]) > 20.0
                    || num(&k["sv"]) == 0.0
                {
                    continue;
                }
                if yours
                    .iter()
                    .any(|m| m["k"] == k["k"] && num(&m["pos"]) <= 10.0)
                {
                    continue;
                }
                let g = json!({"k":k["k"],"market":market,"sv":k["sv"],"kd":k["kd"],"cpc":k["cpc"],"who":r["domain"],"pos":k["pos"],"url":k["url"],"reachable":k["kd"].is_null()||num(&k["kd"])<=reach as f64});
                if let Some(old) = gaps
                    .iter_mut()
                    .find(|g| g["market"] == market && g["k"] == k["k"])
                {
                    if num(&k["pos"]) < num(&old["pos"]) {
                        *old = g;
                    }
                } else {
                    gaps.push(g);
                }
            }
        }
    }
    for i in ideas {
        if num(&i["sv"]) > 0.0
            && !gaps
                .iter()
                .any(|g| g["market"] == i["market"] && g["k"] == i["k"])
        {
            gaps.push(json!({"k":i["k"],"market":i["market"],"sv":i["sv"],"kd":i["kd"],"cpc":i["cpc"],"who":"","pos":0,"url":"","reachable":i["kd"].is_null()||num(&i["kd"])<=reach as f64}));
        }
    }
    let words = offer_words(offerings);
    let score = |g: &Value| {
        num(&g["sv"])
            * if g["reachable"] == true { 1.0 } else { 0.25 }
            * if g["cpc"].is_null() {
                0.15
            } else {
                (0.15 + num(&g["cpc"]) / 20.0).min(1.5)
            }
            * if jre("[^a-z0-9]+", "")
                .split(&s(&g["k"]))
                .any(|w| words.iter().any(|x| x == w))
            {
                3.0
            } else {
                1.0
            }
    };
    gaps.sort_by(|a, b| score(b).total_cmp(&score(a)));
    gaps = gaps
        .into_iter()
        .enumerate()
        .filter(|(i, g)| *i < 120 || s(&g["who"]).is_empty())
        .map(|(_, g)| g)
        .collect();
    let theirs: Vec<_> = rows
        .iter()
        .filter(|r| r["mine"] != true)
        .filter_map(|r| r["metrics"]["refDomains"].as_f64())
        .collect();
    if let Some(links) = links
        && !theirs.is_empty()
    {
        let lo = theirs.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = theirs.iter().copied().fold(0.0, f64::max);
        let span = if lo == hi {
            nf(lo)
        } else {
            format!("{}–{}", nf(lo), nf(hi))
        };
        let block = if links * 10.0 < lo {
            Some(
                json!({"level":"Blocker","title":format!("{} site{} link to you; competitors have {span}",nf(links),if links==1.0{""}else{"s"}),"detail":format!("Until this grows, only keywords up to KD {reach} are realistic")}),
            )
        } else if links * 3.0 < lo {
            Some(
                json!({"level":"Major","title":format!("{} sites link to you; competitors have {span}",nf(links)),"detail":"More links widen what you can rank for"}),
            )
        } else {
            None
        };
        if let Some(b) = block {
            out["blockers"].as_array_mut().expect("blockers").push(b);
        }
    }
    if !mine.is_empty()
        && mine
            .iter()
            .map(|r| num(&r["metrics"]["nonbrand"]))
            .sum::<f64>()
            == 0.0
    {
        out["blockers"].as_array_mut().expect("blockers").push(json!({"level":"Major","title":"No visits from non-brand searches yet","detail":"Every page from here is new ground; start where KD is lowest"}));
    }
    let labels: Vec<_> = rivals
        .iter()
        .map(|r| {
            super::tracking::host_of(r)
                .split('.')
                .next()
                .unwrap_or("")
                .to_owned()
        })
        .filter(|s| s.len() >= 4)
        .collect();
    let naming: Vec<_> = gaps
        .iter()
        .filter(|g| {
            jre(r" alternatives?\b| competitors?\b|\bcompanies\b", "")
                .is_match(&format!(" {} ", s(&g["k"])))
                || labels
                    .iter()
                    .any(|l| jre(r"\s", "").replace_all(&s(&g["k"]), "").contains(l))
        })
        .collect();
    if !naming.is_empty() {
        out["needsYes"] = json!([{"title":"Pages that name competitors","detail":format!("{} keyword{}, e.g. {}",naming.len(),if naming.len()==1{""}else{"s"},naming.iter().take(3).map(|g|format!("\"{}\"",s(&g["k"]))).collect::<Vec<_>>().join(", "))}]);
    }
    out["gaps"] = json!(gaps);
    super::norm(out)
}
pub async fn numbers_for(search: &Search, company: &str) -> Result<Value, sqlx::Error> {
    let (rows, _, period, _) = super::routes::snapshots(search, company).await?;
    let doc = search.doc(company).await?;
    let plan: HashSet<_> = a(&doc["pages"])
        .iter()
        .filter(|p| p["state"] != "stopped")
        .map(|p| s(&p["keyword"]).to_lowercase())
        .collect();
    let ideas:Vec<_>=a(&doc["candidates"]).iter().filter(|c|!s(&c["keyword"]).is_empty()&&c["section"]!="notfor"&&!plan.contains(&s(&c["keyword"]).to_lowercase())).map(|c|json!({"k":s(&c["keyword"]).to_lowercase(),"market":c["market"].as_str().or_else(||doc["context"]["country"].as_str()).unwrap_or("United States"),"sv":c["volume"].as_f64().unwrap_or(0.0),"kd":c["kd"],"cpc":c["cpc"]})).collect();
    let rivals = a(&doc["competitors"])
        .iter()
        .map(|r| s(&r["domain"]))
        .collect::<Vec<_>>();
    let offerings = a(&doc["context"]["offerings"])
        .iter()
        .map(s)
        .collect::<Vec<_>>();
    Ok(numbers_from(
        &rows,
        json!(period),
        &rivals,
        &offerings,
        &ideas,
    ))
}
fn base(numbers: Value) -> Value {
    json!({"numbers":numbers,"bets":[],"notNow":"","firstMoves":[],"writtenAt":null})
}
pub async fn read(search: &Search, company: &str) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar("select jsonb_build_object('read',read,'status',status,'error',error,'at',to_char(at at time zone 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')) from ask_reads where company_id=$1 and agent='search'").bind(company).fetch_optional(&search.db).await
}
pub async fn thread(search: &Search, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let v: Option<Value> = sqlx::query_scalar(
        "select messages from ask_threads where company_id=$1 and agent='search'",
    )
    .bind(company)
    .fetch_optional(&search.db)
    .await?;
    Ok(v.map(|v| a(&v)).unwrap_or_default())
}
async fn save_thread(search: &Search, company: &str, msgs: &[Value]) -> Result<(), sqlx::Error> {
    sqlx::query("insert into ask_threads(company_id,agent,messages,updated_at) values($1,'search',$2,now()) on conflict(company_id,agent) do update set messages=excluded.messages,updated_at=now()").bind(company).bind(json!(&msgs[msgs.len().saturating_sub(60)..])).execute(&search.db).await?;
    Ok(())
}
async fn save_read(
    search: &Search,
    company: &str,
    read: &Value,
    status: &str,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("insert into ask_reads(company_id,agent,read,status,error,at) values($1,'search',$2,$3,$4,now()) on conflict(company_id,agent) do update set read=excluded.read,status=excluded.status,error=excluded.error,at=now()").bind(company).bind(read).bind(status).bind(error).execute(&search.db).await?;
    Ok(())
}
pub async fn get(search: &Search, company: &str) -> Result<Value, sqlx::Error> {
    let r = read(search, company).await?;
    let read = match &r {
        Some(r) => r["read"].clone(),
        None => base(numbers_for(search, company).await?),
    };
    let msgs = thread(search, company).await?;
    let progress:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('kind',kind,'steps',steps,'status',status,'started_at',to_char(started_at at time zone 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'),'finished_at',case when finished_at is null then null else to_char(finished_at at time zone 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') end) from run_progress where company_id=$1").bind(company).fetch_all(&search.db).await?;
    let mut p = json!({});
    for x in progress {
        let kind = s(&x["kind"]);
        p[kind] = x;
    }
    let r = r.unwrap_or(Value::Null);
    Ok(
        json!({"read":read,"status":r["status"].as_str().unwrap_or("none"),"error":r["error"],"at":r["at"],"messages":msgs,"progress":p}),
    )
}
fn parse_object(raw: &str) -> Result<Value, String> {
    let a = raw.find('{').ok_or("no JSON object in the reply")?;
    let b = raw.rfind('}').ok_or("no JSON object in the reply")?;
    serde_json::from_str(raw.get(a..=b).ok_or("no JSON object in the reply")?)
        .map_err(|e| e.to_string())
}
fn string_bound(v: &Value, min: usize, max: usize) -> bool {
    v.as_str().is_some_and(|s| {
        let n = s.encode_utf16().count();
        n >= min && n <= max
    })
}
fn valid_read(r: &Value) -> bool {
    let bets = a(&r["bets"]);
    !bets.is_empty()
        && bets.len() <= 3
        && bets.iter().all(|b| {
            string_bound(&b["name"], 1, 40)
                && string_bound(&b["title"], 1, 90)
                && string_bound(&b["why"], 1, 320)
                && b["keywords"].as_array().is_some_and(|k| {
                    !k.is_empty() && k.len() <= 15 && k.iter().all(Value::is_string)
                })
        })
        && r.get("notNow").is_none_or(|x| string_bound(x, 0, 300))
        && r.get("firstMoves").is_none_or(|v| {
            v.as_array().is_some_and(|a| {
                a.len() <= 10
                    && a.iter().all(|m| {
                        string_bound(&m["page"], 1, 90)
                            && string_bound(&m["keyword"], 1, usize::MAX)
                            && m.get("bet").is_none_or(Value::is_string)
                    })
            })
        })
}
fn valid_turn(r: &Value) -> bool {
    string_bound(&r["text"], 1, 2500)
        && r.get("used").is_none_or(|v| {
            v.as_array()
                .is_some_and(|a| a.len() <= 5 && a.iter().all(Value::is_string))
        })
        && r.get("actions").is_none_or(|v| {
            v.as_array().is_some_and(|a| {
                a.len() <= 8
                    && a.iter().all(|x| {
                        [
                            "add_to_plan",
                            "move_to_top",
                            "make_card",
                            "refresh_competitors",
                        ]
                        .contains(&s(&x["kind"]).as_str())
                            && string_bound(&x["label"], 1, 120)
                            && x.get("args").is_none_or(Value::is_object)
                    })
            })
        })
        && r.get("questions").is_none_or(|v| {
            v.as_array().is_some_and(|a| {
                a.len() <= 6
                    && a.iter().all(|q| {
                        string_bound(&q["q"], 1, 160)
                            && q["options"].as_array().is_some_and(|o| {
                                o.len() >= 2
                                    && o.len() <= 6
                                    && o.iter().all(|x| string_bound(x, 1, 60))
                            })
                            && q.get("why").is_none_or(|v| string_bound(v, 0, 160))
                    })
            })
        })
}
async fn ask_json(
    search: &Search,
    prompt: &str,
    is_read: bool,
    writer: Option<(&dyn crate::competitors::net::Net, &str, &str)>,
) -> Result<Value, Fail> {
    let mut prompt = prompt.to_owned();
    for attempt in 0..2 {
        let timeout = if is_read { 300000 } else { 180000 };
        let raw = match writer {
            Some((net, company, user)) => net
                .write(user, company, &prompt, Some(SYSTEM), timeout)
                .await
                .map_err(|e| {
                    if e.not_connected {
                        Fail::WriterOff(e.message)
                    } else {
                        Fail::Other(e.message)
                    }
                }),
            None => search.write(&prompt, Some(SYSTEM), timeout).await,
        }?;
        match parse_object(&raw) {
            Ok(r)
                if if is_read {
                    valid_read(&r)
                } else {
                    valid_turn(&r)
                } =>
            {
                return Ok(r);
            }
            other => {
                let problem = other.err().unwrap_or("reply fields are invalid".into());
                if attempt == 1 {
                    return Err(Fail::Other(format!(
                        "The reply wasn't usable ({})",
                        cut(&problem, 160)
                    )));
                }
                prompt = format!(
                    "{prompt}\n\nYour last reply couldn't be used: {problem}. Reply again with only the JSON object."
                );
            }
        }
    }
    unreachable!()
}
fn company_lines(doc: &Value) -> String {
    let c = &doc["context"];
    format!(
        "Company: {} ({})\nSells: {}\nBuyers: {}\nFacts: {}\nMarkets: {}",
        s(&c["company"]),
        s(&c["site"]),
        a(&c["offerings"])
            .iter()
            .map(s)
            .collect::<Vec<_>>()
            .join("; "),
        s(&c["buyers"]),
        a(&c["productFacts"])
            .iter()
            .take(12)
            .map(s)
            .collect::<Vec<_>>()
            .join("; "),
        std::iter::once(c["country"].clone())
            .chain(a(&c["markets"]))
            .filter(crate::toolkit::js::truthy)
            .map(|v| s(&v))
            .collect::<Vec<_>>()
            .join(", ")
    )
}
fn gap_line(g: &Value) -> String {
    format!(
        "{} | {} | SV {} | KD {} | CPC {} | {}{}",
        s(&g["k"]),
        s(&g["market"]),
        nf(num(&g["sv"])),
        if g["kd"].is_null() {
            "?".into()
        } else {
            s(&g["kd"])
        },
        if g["cpc"].is_null() {
            "?".into()
        } else {
            format!("${}", s(&g["cpc"]))
        },
        if s(&g["who"]).is_empty() {
            "nobody ranks well (open ground)".into()
        } else {
            format!("{} #{}", s(&g["who"]), s(&g["pos"]))
        },
        if g["reachable"] == true {
            ""
        } else {
            " | out of reach for now"
        }
    )
}
fn stand_lines(n: &Value) -> String {
    a(&n["markets"]).iter().map(|m|format!("{}:\n{}",s(&m["market"]),a(&m["stand"]).iter().map(|x|format!("  {}{}: {} non-brand visits/mo, brand share {}%, {} keywords, {} linking sites{}; wins on {}",s(&x["domain"]),if x["mine"]==true{" (you)"}else{""},nf(num(&x["nonbrand"])),s(&x["brandShare"]),nf(num(&x["keywords"])),if x["refDomains"].is_null(){"?".into()}else{s(&x["refDomains"])},if x["benchmark"]==true{""}else{" (mostly brand; not a benchmark)"},if a(&x["winsOn"]).is_empty(){"–".into()}else{a(&x["winsOn"]).iter().map(s).collect::<Vec<_>>().join(", ")})).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n")
}
async fn progress(search: &Search, company: &str, steps: &[&str], done: usize, status: &str) {
    let steps: Vec<_> = steps
        .iter()
        .enumerate()
        .map(|(i, l)| json!({"label":l,"done":i<done}))
        .collect();
    let _=sqlx::query("insert into run_progress(company_id,kind,steps,status,started_at,finished_at) values($1,'read',$2,$3,now(),case when $3='running' then null else now() end) on conflict(company_id,kind) do update set steps=excluded.steps,status=excluded.status,finished_at=excluded.finished_at,started_at=case when $4 then now() else run_progress.started_at end").bind(company).bind(json!(steps)).bind(status).bind(done==0).execute(&search.db).await;
}
pub async fn write_read(search: &Search, company: &str) -> Result<Value, Fail> {
    write_read_using(search, company, None).await
}
/// Follow competitor research using its existing company writer, including test fakes.
pub async fn after_research(
    c: &crate::competitors::Comp,
    company: &str,
    user: &str,
) -> Result<Value, Fail> {
    let search = Search {
        db: c.db.clone(),
        data: None,
        ai: None,
        composio_base: String::new(),
        bing_api: String::new(),
        credits: c.credits,
        http: super::public_http(),
        retry_ms: 0,
        parallel: 1,
        inline: true,
        test_origin: None,
    };
    write_read_using(&search, company, Some((c.net.as_ref(), company, user))).await
}
async fn write_read_using(
    search: &Search,
    company: &str,
    writer: Option<(&dyn crate::competitors::net::Net, &str, &str)>,
) -> Result<Value, Fail> {
    let doc = search.doc(company).await?;
    let numbers = numbers_for(search, company).await?;
    let empty = base(numbers.clone());
    if a(&numbers["markets"]).is_empty() {
        save_read(search, company, &empty, "done", None).await?;
        return Ok(empty);
    }
    sqlx::query("insert into ask_reads(company_id,agent,read,status,at) values($1,'search',$2,'writing',now()) on conflict(company_id,agent) do update set status='writing',error=null,at=now()").bind(company).bind(&empty).execute(&search.db).await?;
    let labels = [
        format!(
            "Reading competitors · {}",
            a(&numbers["markets"])
                .iter()
                .map(|m| s(&m["market"]))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        format!("Finding gaps · {} keywords", a(&numbers["gaps"]).len()),
        "Writing the bets on your AI".into(),
        "Checking every keyword against your data".into(),
    ];
    let steps: Vec<_> = labels.iter().map(String::as_str).collect();
    progress(search, company, &steps, 0, "running").await;
    progress(search, company, &steps, 2, "running").await;
    let facts = super::ask_facts::facts(search, company)
        .await
        .unwrap_or_default();
    let prompt = format!(
        "{}\n\nWHERE THEY STAND (monthly visits from Google):\n{}\n{}\nRealistic now: keywords up to KD {} (from how many sites link to them).\nBLOCKERS:\n{}\n\nKEYWORDS THEY DON'T RANK FOR YET: competitors' wins and open ground (keyword | market | SV | KD | CPC | who ranks):\n{}\n\nMake the call. Pick 3 bets: topics where competitors are weak or absent, that fit what this company sells and can prove, and that are within reach. One bet may be buyer pages (high CPC, low SV). Say what to leave for later and why (notNow).\nThen up to 10 first pages (firstMoves), best first, each with the exact keyword from the list above and its bet's name.\nEvery keyword you use must be copied exactly from the list. JSON: {{\"bets\":[{{\"name\":\"2-3 words\",\"title\":\"what to own\",\"why\":\"one or two sentences with the numbers\",\"keywords\":[\"…\"]}}],\"notNow\":\"…\",\"firstMoves\":[{{\"page\":\"page name\",\"keyword\":\"…\",\"bet\":\"bet name\"}}]}}",
        company_lines(&doc),
        stand_lines(&numbers),
        fact_prompt(&facts, true),
        s(&numbers["reachKd"]),
        a(&numbers["blockers"])
            .iter()
            .map(|b| format!("- {}", s(&b["title"])))
            .collect::<Vec<_>>()
            .join("\n"),
        a(&numbers["gaps"])
            .iter()
            .take(100)
            .map(gap_line)
            .collect::<Vec<_>>()
            .join("\n")
    );
    match ask_json(search, &prompt, true, writer).await {
        Ok(r) => {
            progress(search, company, &steps, 3, "running").await;
            let gaps = a(&numbers["gaps"]);
            let bets:Vec<_>=a(&r["bets"]).into_iter().filter_map(|b|{let mut ks:Vec<String>=vec![];for k in a(&b["keywords"]){let k=s(&k).trim().to_lowercase();if gaps.iter().any(|g|s(&g["k"]).to_lowercase()==k)&&!ks.contains(&k){ks.push(k);}}if ks.is_empty(){return None;}let gs:Vec<_>=ks.iter().filter_map(|k|gaps.iter().rev().find(|g|s(&g["k"]).to_lowercase()==*k)).collect();let kd:Vec<_>=gs.iter().filter_map(|g|g["kd"].as_f64()).collect();let cpc:Vec<_>=gs.iter().filter_map(|g|g["cpc"].as_f64()).collect();Some(json!({"name":b["name"],"title":b["title"],"why":b["why"],"keywords":ks,"sv":gs.iter().map(|g|num(&g["sv"])).sum::<f64>(),"kdMin":kd.iter().copied().reduce(f64::min),"kdMax":kd.iter().copied().reduce(f64::max),"cpcMax":cpc.iter().copied().reduce(f64::max)}))}).collect();
            let moves:Vec<_>=a(&r["firstMoves"]).iter().filter_map(|m|gaps.iter().rev().find(|g|s(&g["k"]).to_lowercase()==s(&m["keyword"]).trim().to_lowercase()).map(|g|json!({"page":m["page"],"keyword":g["k"],"market":g["market"],"sv":g["sv"],"kd":g["kd"],"bet":m["bet"].as_str().unwrap_or("")}))).take(10).collect();
            let read = super::norm(
                json!({"numbers":numbers,"bets":bets,"notNow":r["notNow"].as_str().unwrap_or(""),"firstMoves":moves,"writtenAt":now()}),
            );
            save_read(search, company, &read, "done", None).await?;
            progress(search, company, &steps, 4, "done").await;
            Ok(read)
        }
        Err(e) => {
            progress(search, company, &steps, 2, "failed").await;
            let prev = read(search, company)
                .await?
                .map(|r| r["read"].clone())
                .unwrap_or(Value::Null);
            let keep_bets = !a(&prev["bets"]).is_empty();
            let mut keep = if keep_bets { prev } else { empty };
            keep["numbers"] = numbers;
            let waiting = matches!(e, Fail::WriterOff(_))
                || jre("not connected|signed out|WRITER=mock", "i").is_match(&e.message());
            save_read(
                search,
                company,
                &keep,
                if keep_bets {
                    "done"
                } else if waiting {
                    "waiting_ai"
                } else {
                    "failed"
                },
                Some(if waiting {
                    "Writing is off: connect your AI in Settings › Your AI to get the 3 bets"
                } else {
                    "That didn't work this time. Try again in a few minutes."
                }),
            )
            .await?;
            Ok(keep)
        }
    }
}
pub async fn ask(
    search: &Search,
    company: &str,
    user: &str,
    text: &str,
) -> Result<Vec<Value>, sqlx::Error> {
    let mut msgs = thread(search, company).await?;
    if msgs.iter().any(|m| m["pending"] == true) {
        return Ok(msgs);
    }
    let at = now();
    msgs.push(json!({"id":id(),"role":"me","text":cut(text,2000),"by":user,"at":at}));
    msgs.push(json!({"id":id(),"role":"ai","text":"","at":at,"pending":true}));
    save_thread(search, company, &msgs).await?;
    let search = search.clone();
    let co = company.to_owned();
    tokio::spawn(gtm_engine::spend::carry(async move {
        if let Err(e) = answer(&search, &co).await {
            eprintln!("ask ai: {e:?}");
        }
    }));
    Ok(msgs)
}
async fn set_steps(
    search: &Search,
    company: &str,
    pending: &str,
    done: usize,
) -> Result<(), sqlx::Error> {
    let mut msgs = thread(search, company).await?;
    if let Some(m) = msgs
        .iter_mut()
        .find(|m| m["id"] == pending && m["pending"] == true)
    {
        m["steps"] = steps(done);
        save_thread(search, company, &msgs).await?;
    }
    Ok(())
}
fn steps(done: usize) -> Value {
    json!(
        [
            "Reading competitors and keyword gaps",
            "Reading your plan and Activity",
            "Writing on your AI",
            "Checking against your data"
        ]
        .iter()
        .enumerate()
        .map(|(i, l)| json!({"label":l,"done":i<done}))
        .collect::<Vec<_>>()
    )
}
pub async fn answer(search: &Search, company: &str) -> Result<(), Fail> {
    let msgs = thread(search, company).await?;
    let Some(pending) = msgs.iter().find(|m| m["pending"] == true) else {
        return Ok(());
    };
    let pending_id = s(&pending["id"]);
    set_steps(search, company, &pending_id, 0).await?;
    let doc = search.doc(company).await?;
    let read = match read(search, company).await? {
        Some(r) => r["read"].clone(),
        None => base(numbers_for(search, company).await?),
    };
    let n = &read["numbers"];
    set_steps(search, company, &pending_id, 1).await?;
    let mut plan = a(&doc["pages"]);
    plan.retain(|p| p["state"] != "stopped");
    plan.sort_by(|a, b| num(&a["order"]).total_cmp(&num(&b["order"])));
    plan.truncate(25);
    let acts = super::ask_facts::activity(search, company).await?;
    let cards:Vec<String>=sqlx::query_scalar("select title from todo_cards where company_id=$1 and status='open' order by created_at desc limit 10").bind(company).fetch_all(&search.db).await?;
    set_steps(search, company, &pending_id, 2).await?;
    let facts = super::ask_facts::facts(search, company)
        .await
        .unwrap_or_default();
    let mut sources = vec![];
    for f in &facts {
        if f["key"] == "search" || (f["key"] == "bing" && f["connected"] == true) {
            let label = s(&f["label"]);
            let line = s(&f["lines"][0]);
            sources.push(json!({"label":label,"detail":if f["connected"]==true{jre(&format!("^{label},?\\s*"),"").replace(&line,"").into_owned()}else{"not connected".into()}}));
        }
    }
    let sites: HashSet<_> = a(&n["markets"])
        .iter()
        .flat_map(|m| a(&m["stand"]))
        .map(|x| s(&x["domain"]))
        .collect();
    sources.extend([json!({"label":"Competitors","detail":if n["period"].is_null(){"not read yet".into()}else{format!("{} · {} sites · {}",s(&n["period"]),sites.len(),a(&n["markets"]).iter().map(|m|s(&m["market"])).collect::<Vec<_>>().join(", "))}}),json!({"label":"Keyword gaps","detail":format!("{} keywords · reach KD {}",a(&n["gaps"]).len(),s(&n["reachKd"]))}),json!({"label":"Your plan","detail":format!("{} page{}",plan.len(),if plan.len()==1{""}else{"s"})}),json!({"label":"Activity","detail":format!("last {} run{}",acts.len(),if acts.len()==1{""}else{"s"})}),json!({"label":"To-do cards","detail":format!("{} open",cards.len())})]);
    let history: Vec<_> = msgs.iter().filter(|m| m["pending"] != true).collect();
    let prompt = format!(
        "{}\n\nWHERE THEY STAND:\n{}\nRealistic now: KD up to {}.\nBLOCKERS:\n{}\nTHE BETS:\n{}\n{}\nTHEIR PLAN:\n{}\nKEYWORD GAPS (keyword | market | SV | KD | CPC | who ranks):\n{}\nRECENT ACTIVITY:\n{}\nOPEN TO-DO CARDS:\n{}\n\nCONVERSATION:\n{}\n\nAnswer their last message in a few short sentences or bullets, with numbers from above only. If a next step would help, offer at most 2 actions; they run only if they press the button:\n- add_to_plan {{\"keywords\":[\"exact keywords from KEYWORD GAPS\"]}}\n- move_to_top {{\"keyword\":\"exact keyword from THEIR PLAN\"}}\n- make_card {{\"title\":\"…\",\"saw\":\"what the data shows\",\"matters\":\"why\",\"suggest\":\"what to do\"}}\n- refresh_competitors {{\"domains\":[\"optional\"],\"markets\":[\"optional\"]}} = re-read competitor data (costs money; only if the data looks stale or they ask; label it \"Refresh competitor data\", never \"refresh competitors\")\nIf a fact about the company would change your advice and it isn't above (a certification, a price, which market matters most), ask up to 3 short questions instead of guessing, each with 2-4 options.\nJSON: {{\"text\":\"…\",\"used\":[\"which of: Search Console, Bing, Competitors, Keyword gaps, Your plan, Activity, To-do cards\"],\"actions\":[{{\"kind\":\"…\",\"label\":\"button text: verb + object\",\"args\":{{}}}}],\"questions\":[{{\"q\":\"…\",\"options\":[\"…\",\"…\"],\"why\":\"why it matters, one line\"}}]}}",
        company_lines(&doc),
        stand_lines(n),
        s(&n["reachKd"]),
        a(&n["blockers"])
            .iter()
            .map(|b| format!("- {}", s(&b["title"])))
            .collect::<Vec<_>>()
            .join("\n"),
        a(&read["bets"])
            .iter()
            .map(|b| format!(
                "- {}: {} ({})",
                s(&b["name"]),
                s(&b["title"]),
                a(&b["keywords"])
                    .iter()
                    .map(s)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            .collect::<Vec<_>>()
            .join("\n"),
        fact_prompt(&facts, false),
        if plan.is_empty() {
            "(empty)".into()
        } else {
            plan.iter()
                .enumerate()
                .map(|(i, p)| format!("{}. {} ({})", i + 1, s(&p["keyword"]), s(&p["state"])))
                .collect::<Vec<_>>()
                .join("\n")
        },
        a(&n["gaps"])
            .iter()
            .take(50)
            .map(gap_line)
            .collect::<Vec<_>>()
            .join("\n"),
        if acts.is_empty() {
            "(none)".into()
        } else {
            acts.join("\n")
        },
        if cards.is_empty() {
            "(none)".into()
        } else {
            cards
                .iter()
                .map(|s| format!("- {s}"))
                .collect::<Vec<_>>()
                .join("\n")
        },
        history[history.len().saturating_sub(12)..]
            .iter()
            .map(|m| format!(
                "{}: {}",
                if m["role"] == "me" { "THEM" } else { "YOU" },
                s(&m["text"])
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let reply = match ask_json(search, &prompt, false, None).await {
        Ok(r) => {
            set_steps(search, company, &pending_id, 3).await?;
            let gaps = a(&n["gaps"]);
            let pages = a(&doc["pages"]);
            let actions: Vec<_> = a(&r["actions"])
                .into_iter()
                .filter_map(|x| {
                    let mut x = json!({"kind":x["kind"],"label":x["label"],"args":x["args"]});
                    x["id"] = json!(id());
                    if x["args"].is_null() {
                        x["args"] = json!({});
                    }
                    match s(&x["kind"]).as_str() {
                        "add_to_plan" => {
                            let ks: Vec<_> = a(&x["args"]["keywords"])
                                .iter()
                                .map(|k| s(k).trim().to_lowercase())
                                .filter(|k| gaps.iter().any(|g| s(&g["k"]).to_lowercase() == *k))
                                .collect();
                            if ks.is_empty() {
                                return None;
                            }
                            x["args"]["keywords"] = json!(ks);
                        }
                        "move_to_top" => {
                            if !pages.iter().any(|p| {
                                s(&p["keyword"]).to_lowercase()
                                    == s(&x["args"]["keyword"]).to_lowercase()
                            }) {
                                return None;
                            }
                        }
                        "make_card" if s(&x["args"]["title"]).trim().is_empty() => return None,
                        _ => {}
                    }
                    Some(x)
                })
                .take(2)
                .collect();
            let used = a(&r["used"]);
            for src in &mut sources {
                src["cited"] = json!(used.iter().any(|u| {
                    s(u).to_lowercase().starts_with(
                        s(&src["label"])
                            .to_lowercase()
                            .split(' ')
                            .next()
                            .unwrap_or(""),
                    )
                }));
            }
            let questions:Vec<_>=a(&r["questions"]).iter().take(3).map(|q|json!({"id":id(),"q":q["q"],"options":a(&q["options"]).iter().take(4).collect::<Vec<_>>(),"why":q["why"].as_str().unwrap_or("")})).collect();
            let mut m = json!({"id":pending_id,"role":"ai","text":r["text"],"used":used,"actions":actions,"sources":sources,"steps":steps(4),"at":now()});
            if !questions.is_empty() {
                m["questions"] = json!(questions);
            }
            m
        }
        Err(e) => {
            json!({"id":pending_id,"role":"ai","text":if matches!(e,Fail::WriterOff(_))||jre("not connected|signed out|WRITER=mock","i").is_match(&e.message()){"Writing is off: connect your AI in Settings › Your AI to chat."}else{"That didn't work this time. Ask again in a moment."},"at":now(),"error":true})
        }
    };
    let mut latest = thread(search, company).await?;
    for m in &mut latest {
        if m["id"] == pending_id {
            *m = reply.clone();
        }
    }
    save_thread(search, company, &latest).await?;
    Ok(())
}
pub async fn answers(
    search: &Search,
    company: &str,
    user: &str,
    msg: &str,
    items: &[Value],
) -> Result<Vec<Value>, sqlx::Error> {
    let mut msgs = thread(search, company).await?;
    let Some(m) = msgs
        .iter_mut()
        .find(|m| m["id"] == msg && !a(&m["questions"]).is_empty() && m["answered"] != true)
    else {
        return Ok(msgs);
    };
    m["answered"] = json!(true);
    save_thread(search, company, &msgs).await?;
    let text = items
        .iter()
        .take(3)
        .map(|x| (cut(&s(&x["q"]), 160), cut(&s(&x["a"]), 200)))
        .filter(|(_, a)| !a.trim().is_empty())
        .map(|(q, a)| format!("{q} {a}"))
        .collect::<Vec<_>>()
        .join("\n");
    ask(search, company, user, &text).await
}
pub async fn decide(
    search: &Search,
    company: &str,
    msg: &str,
    action: &str,
    status: &str,
) -> Result<Value, sqlx::Error> {
    let mut msgs = thread(search, company).await?;
    let Some(a) = msgs
        .iter_mut()
        .find(|m| m["id"] == msg)
        .and_then(|m| m["actions"].as_array_mut())
        .and_then(|a| a.iter_mut().find(|a| a["id"] == action))
    else {
        return Ok(json!({"ok":false}));
    };
    if crate::toolkit::js::truthy(&a["status"]) {
        return Ok(json!({"ok":false}));
    }
    if status == "done" && a["kind"] == "make_card" {
        let args = &a["args"];
        let reasoning = json!({"saw":s(&args["saw"]),"matters":s(&args["matters"]),"suggest":s(&args["suggest"]),"ifYes":"You do it, or tell Ask AI to plan it","ifNo":"Nothing changes","source":"Ask AI"});
        let title = args
            .get("title")
            .filter(|x| !x.is_null())
            .unwrap_or(&a["label"]);
        sqlx::query("insert into todo_cards(id,company_id,agent,kind,title,reasoning,action,source,ref) values($1,$2,'search','change',$3,$4,null,'ask','') on conflict do nothing").bind(format!("td_{}",id())).bind(company).bind(cut(&s(title),160)).bind(reasoning).execute(&search.db).await?;
    }
    a["status"] = json!(status);
    save_thread(search, company, &msgs).await?;
    Ok(json!({"ok":true}))
}

fn fact_prompt(facts: &[Value], is_read: bool) -> String {
    let mut lines = vec![];
    for f in facts {
        if f["key"] == "search" && (!is_read || f["connected"] == true) {
            lines.push(
                if is_read {
                    "THEIR REAL GOOGLE RESULTS (Search Console, exact):"
                } else {
                    "THEIR REAL GOOGLE RESULTS (Search Console, exact; quote as written):"
                }
                .to_owned(),
            );
        } else if f["key"] == "bing" && f["connected"] == true {
            lines.push("THEIR BING RESULTS (Bing Webmaster Tools, exact):".into());
        } else {
            continue;
        }
        lines.extend(a(&f["lines"]).iter().map(|l| format!("- {}", s(l))));
        if is_read && f["key"] == "search" {
            lines.push("Build on what already gets clicks; don't bet on a topic their own pages already win.".into());
        }
        if is_read {
            lines.push(String::new());
        }
    }
    lines.join("\n")
}
