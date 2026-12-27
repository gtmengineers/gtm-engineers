//! Playbooks' and goal playbooks' background work (the app's `pipeline/b/playbook-jobs.ts` and `goal-jobs.ts`).
//!
//! - `playbook.test`: the steps on 10 people: what each step would do, no sends, no spend, no records written.
//! - `playbook.run`: the steps for real on the people new since the last run (never the same person twice per
//!   playbook): ICP fits become ABM accounts + buying-group people + a signal, rep to-dos and email cards land on Work,
//!   the run on Work as done.
//! - `goal.plan` → `goal.approvePlan` → `goal.review` daily, and what a move's button does (`goal.moveBudget`,
//!   `goal.boost`, `goal.addDrafts`), and the influencer finder (`goal.findLaunches`, `goal.readBoosters`,
//!   `goal.rateBatch`, `goal.sendEmails`, `goal.pick`).
//!
//! Research and numbers are recorded answers while data reads are off, and say so. Money and sends never move from
//! here without the accounts connected; each says so. Outside reads (follower counts, the X read) are never made here.
use super::runner::{Done, JobCtx};
use super::work::put_need_db;
use gtm_areas::b::ai::live_for;
use gtm_areas::b::playbook_abm::{self as abm, Engager, Find};
use gtm_areas::b::playbook_data::{
    self as data, company_context, docs_of, finder_of, outreach_of, playbook_of, put_recs,
    save_outreach, save_people, slug,
};
use gtm_areas::b::{pb, price_links, records};
use gtm_areas::outbound::wf::app_live;
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

type E = String;
fn e<T: std::fmt::Display>(x: T) -> E {
    let m = x.to_string();
    m.strip_prefix("error returned from database: ")
        .map_or(m.clone(), str::to_owned)
}
fn done(note: String, cost: f64, provider: Option<&str>, progress: Value) -> Done {
    Done {
        note,
        cost_usd: cost,
        provider: provider.map(str::to_owned),
        progress,
    }
}
/// `String(v ?? "")`.
fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// `new Date().toISOString().slice(0, 10)`.
fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}
/// `new Date().toLocaleDateString("en-US", { month: "short", day: "numeric" })` (this server's time zone).
fn local_day() -> String {
    chrono::Local::now().format("%b %-d").to_string()
}
fn plural(n: usize, w: &str) -> String {
    format!("{n} {w}{}", if n == 1 { "" } else { "s" })
}
/// `Number(x.toFixed(2))`.
fn cents(x: f64) -> Value {
    js::jnum(js::to_fixed(x, 2).parse().unwrap_or(0.))
}
fn label_of(step: &str) -> String {
    pb::step_of(step)
        .map(|s| sv(&s["label"]))
        .unwrap_or_default()
}

/// Said when a step would answer from recorded (made-up) data for a company's own ABM: nothing of it is ever added.
pub const NOT_LIVE: &str = "Live data isn't on here: nothing added";
const EMAIL_PRICE: f64 = 0.03;

/// One step's count in a test or a run.
pub struct Count {
    pub key: String,
    pub label: String,
    pub n: usize,
    pub line: Option<String>,
}
impl Count {
    pub fn json(&self) -> Value {
        let mut m = Map::new();
        m.insert("key".into(), json!(self.key));
        m.insert("label".into(), json!(self.label));
        m.insert("n".into(), json!(self.n));
        if let Some(l) = self.line.as_ref().filter(|l| !l.is_empty()) {
            m.insert("line".into(), json!(l));
        }
        Value::Object(m)
    }
}

/// A person a playbook works on.
#[derive(Clone, Default)]
struct Row {
    p: Engager,
    internal: bool,
    fit: Option<(String, f64)>,
    email: bool,
    /// From a trigger's event (a form's person, a deal's company).
    from_event: bool,
}

/// A person's buying role from their title (the demo's ABM words).
fn role_of(title: &str) -> &'static str {
    let rx = |s: &str| gtm_areas::search::jre(s, "i");
    if rx(r"\b(cfo|chief financial|vp finance|general counsel|chief procurement|cpo)\b")
        .is_match(title)
    {
        "Economic buyer"
    } else if rx(r"\b(head|director|vp)\b").is_match(title) {
        "Champion"
    } else if rx(r"\b(it|security|engineer)\b").is_match(title) {
        "Technical evaluator"
    } else if rx(r"\bprocurement\b").is_match(title) {
        "Procurement"
    } else {
        "User"
    }
}
/// ICP fit by title: a person fits an ICP when their title holds one of its titles (or its main words).
fn fit_of(title: &str, icps: &[Value]) -> Option<(String, f64)> {
    let t = title.to_lowercase();
    let split = gtm_areas::search::jre(r"[,·/;]| or ", "");
    for i in icps {
        let titles: Vec<String> = split
            .split(&sv(&i["titles"]))
            .map(|x| js::trim(x).to_lowercase())
            .filter(|x| !x.is_empty())
            .collect();
        let hit = titles.iter().any(|x| {
            let words: Vec<&str> = x.split(js::is_ws).filter(|w| !w.is_empty()).collect();
            t.contains(x.as_str())
                || (x.split(js::is_ws).count() > 1
                    && words
                        .iter()
                        .filter(|w| w.encode_utf16().count() > 3)
                        .all(|w| t.contains(w)))
        });
        if hit {
            let tier = i["tier"].as_f64().unwrap_or(3.);
            return Some((js::tpl(&i["name"]), tier));
        }
    }
    None
}
fn lower_words(s: &str) -> String {
    js::trim(&gtm_areas::search::jre(r"[^a-z0-9]+", "g").replace_all(&s.to_lowercase(), " "))
        .to_owned()
}

/// What a test or a run found.
pub struct Ran {
    pub counts: Vec<Count>,
    pub rows: usize,
    pub usd: f64,
    pub sample: Vec<Value>,
}

/// To-dos one run puts on Work; the rest wait for the next runs.
const TODOS_A_RUN: usize = 15;
/// A playbook's to-do cards still waiting their turn: `{pid}:{kind}` → `{ cards, given }`.
const WAITING: &str = "chief.PLAYBOOK_WAITING";

/// Put a run's to-do cards on Work, oldest waiting first, `TODOS_A_RUN` at most, and keep the rest for the next runs
/// (nobody is dropped, nobody is asked for twice). `now`: a trigger's own person, who doesn't wait. Returns (put on Work,
/// still waiting).
pub(crate) async fn put_todos(
    db: &PgPool,
    company: &str,
    pid: &str,
    kind: &str,
    cards: Vec<Value>,
    now: bool,
) -> Result<(usize, usize), E> {
    if now {
        for c in &cards {
            put_need_db(db, company, c).await.map_err(e)?;
        }
        return Ok((cards.len(), 0));
    }
    let key = format!("{pid}:{kind}");
    let kept = records::get(db, company, WAITING, &key)
        .await
        .map_err(e)?
        .unwrap_or(Value::Null);
    let mut given: Vec<String> = kept["given"]
        .as_array()
        .into_iter()
        .flatten()
        .map(sv)
        .collect();
    let mut seen: std::collections::HashSet<String> = given.iter().cloned().collect();
    let mut line: Vec<Value> = kept["cards"].as_array().cloned().unwrap_or_default();
    line.extend(cards);
    line.retain(|c| seen.insert(sv(&c["id"])));
    let rest = line.split_off(line.len().min(TODOS_A_RUN));
    for c in &line {
        put_need_db(db, company, c).await.map_err(e)?;
        given.push(sv(&c["id"]));
    }
    let given = given.split_off(given.len().saturating_sub(5000));
    put_recs(
        db,
        company,
        "chief",
        WAITING,
        vec![(key, json!({ "cards": rest, "given": given }), None)],
        false,
    )
    .await
    .map_err(e)?;
    Ok((line.len(), rest.len()))
}
/// "12 more wait for the next runs".
fn waiting_line(n: usize) -> Option<String> {
    (n > 0).then(|| format!("{n} more wait for the next runs"))
}

/// Runs a playbook's steps: `dry` for a test (nothing written), else for real. `subject`: who a trigger's event is about.
pub async fn execute(
    db: &PgPool,
    company: &str,
    p: &Value,
    dry: bool,
    limit: Option<usize>,
    subject: Option<&Value>,
    started_by: Option<&str>,
) -> Result<Ran, E> {
    let steps = p["steps"].as_array().cloned().unwrap_or_default();
    let has = |id: &str| {
        steps
            .iter()
            .any(|s| s["step"].as_str() == Some(id) && s["can"] != "no")
    };
    let mut counts: Vec<Count> = vec![];
    let say = |counts: &mut Vec<Count>, key: &str, label: &str, n: usize, line: Option<String>| {
        counts.push(Count {
            key: key.into(),
            label: label.into(),
            n,
            line,
        });
    };
    let pid = sv(&p["id"]);
    let pname = sv(&p["name"]);
    let url = p["url"].as_str().filter(|u| !u.is_empty());
    let mut usd = 0.;
    let mut rows: Vec<Row> = vec![];
    let page = url.map(pb::name_from_link).unwrap_or_default();
    // A company's own ABM (every company but the demo) never gets made-up rows.
    let own = gtm_areas::b::frame_company::own_abm(db, company)
        .await
        .map_err(e)?;
    let made_up_refused = own;

    if let Some(sj) = subject {
        let g = |k: &str| sv(&sj[k]);
        let company_name = if g("company").is_empty() {
            if g("domain").is_empty() {
                String::new()
            } else {
                pb::name_from_link(&g("domain"))
            }
        } else {
            g("company")
        };
        let key_src = [g("email"), g("domain"), company_name.clone()]
            .into_iter()
            .find(|x| !x.is_empty())
            .unwrap_or_default();
        rows.push(Row {
            p: Engager {
                id: format!("ev-{}", slug(&key_src)),
                name: g("name"),
                title: g("title"),
                company: company_name.clone(),
                domain: g("domain"),
                did: "liked".into(),
                ..Default::default()
            },
            email: !g("email").is_empty(),
            from_event: true,
            ..Default::default()
        });
        let who = if g("name").is_empty() {
            g("email")
        } else {
            g("name")
        };
        let at = if company_name.is_empty() {
            g("domain")
        } else {
            company_name
        };
        let line = [who, at]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        say(&mut counts, "source", "From the event", 1, Some(line));
    } else if has("src.engagers") {
        let Some(url) = url else {
            return Err("Add the LinkedIn profile or page link first".into());
        };
        let own_domain = format!("{}.example", slug(&page));
        let (people, dry_run) = abm::read_engagers(url, (&page, &own_domain)).map_err(e)?;
        if dry_run && made_up_refused {
            say(
                &mut counts,
                "src.engagers",
                &label_of("src.engagers"),
                0,
                Some(NOT_LIVE.into()),
            );
            return Ok(Ran {
                counts,
                rows: 0,
                usd,
                sample: vec![],
            });
        }
        let mut people = people;
        if !dry {
            let seen: Vec<String> = records::get(db, company, "chief.PLAYBOOK_SEEN", &pid)
                .await
                .map_err(e)?
                .and_then(|d| d["keys"].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(js::string)
                .collect();
            people.retain(|x| !seen.contains(&x.profile));
            let mut keys = seen.clone();
            keys.extend(people.iter().map(|x| x.profile.clone()));
            let keys: Vec<String> = keys[keys.len().saturating_sub(5000)..].to_vec();
            put_recs(
                db,
                company,
                "chief",
                "chief.PLAYBOOK_SEEN",
                vec![(pid.clone(), json!({ "keys": keys }), None)],
                false,
            )
            .await
            .map_err(e)?;
        }
        people.truncate(limit.unwrap_or(people.len()));
        rows = people
            .into_iter()
            .map(|p| Row {
                p,
                ..Default::default()
            })
            .collect();
        usd += rows.len() as f64 * abm::ENGAGER_PRICE;
        let c = rows.iter().filter(|r| r.p.did == "commented").count();
        let l = rows.iter().filter(|r| r.p.did == "liked").count();
        say(
            &mut counts,
            "src.engagers",
            &label_of("src.engagers"),
            rows.len(),
            Some(format!(
                "{c} commented · {l} liked{}",
                if dry {
                    ""
                } else {
                    " · new since the last run"
                }
            )),
        );
    } else if has("src.visitors") && own {
        // Companies seen on the website (the company's ABM: website signals on its accounts); their known people.
        let (accounts, found) = abm::visited_people(db, company).await.map_err(e)?;
        rows = found
            .into_iter()
            .take(limit.unwrap_or(500))
            .map(|f| Row {
                p: Engager {
                    id: f.id,
                    name: f.name,
                    title: f.title,
                    company: f.company,
                    domain: f.domain,
                    size: f
                        .employees
                        .filter(|n| *n != 0. && !n.is_nan())
                        .map(|n| format!("{} people", pb::fmt(n)))
                        .unwrap_or_default(),
                    did: "liked".into(),
                    post: String::new(),
                    profile: f.profile.unwrap_or_default(),
                },
                ..Default::default()
            })
            .collect();
        say(
            &mut counts,
            "src.visitors",
            &label_of("src.visitors"),
            rows.len(),
            Some(format!("{accounts} companies visited · their known people")),
        );
    } else if has("src.visitors") {
        // Companies seen on the website (the ABM signals); their known people.
        let sigs: Vec<Value> = docs_of(db, company, "abm.SIGNALS")
            .await
            .map_err(e)?
            .into_iter()
            .filter(|s| {
                gtm_areas::search::jre("visit", "i").is_match(&js::tpl(&s["value"]["type"]))
            })
            .map(|s| s["value"]["account"].clone())
            .collect();
        let accts: Vec<Value> = docs_of(db, company, "abm.ACCOUNTS")
            .await
            .map_err(e)?
            .into_iter()
            .map(|r| r["value"].clone())
            .filter(|a| sigs.iter().any(|s| js::strict_eq(s, &a["id"])))
            .collect();
        let people: Vec<Value> = docs_of(db, company, "abm.PEOPLE")
            .await
            .map_err(e)?
            .into_iter()
            .map(|r| r["value"].clone())
            .collect();
        rows = accts
            .iter()
            .flat_map(|a| {
                people
                    .iter()
                    .filter(|p| js::strict_eq(&p["account"], &a["id"]))
                    .map(|p| Row {
                        p: Engager {
                            id: sv(&p["id"]),
                            name: sv(&p["name"]),
                            title: sv(&p["title"]),
                            company: sv(&a["name"]),
                            domain: sv(&a["domain"]),
                            size: sv(&a["size"]),
                            did: "liked".into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            })
            .take(limit.unwrap_or(500))
            .collect();
        say(
            &mut counts,
            "src.visitors",
            &label_of("src.visitors"),
            rows.len(),
            Some(format!(
                "{} companies visited · their known people",
                accts.len()
            )),
        );
    } else {
        let src = steps
            .iter()
            .find(|s| s["step"].as_str().is_some_and(|x| x.starts_with("src.")));
        let (label, line) = match src {
            Some(s) => {
                let st = pb::step_of(&sv(&s["step"])).unwrap_or(Value::Null);
                (sv(&st["label"]), st["note"].as_str().map(str::to_owned))
            }
            None => (
                "Where the people come from".into(),
                Some("Say where the people come from: a LinkedIn page, website visitors…".into()),
            ),
        };
        say(&mut counts, "source", &label, 0, line);
        return Ok(Ran {
            counts,
            rows: 0,
            usd,
            sample: vec![],
        });
    }

    if has("find.company") {
        let mut names: Vec<&str> = vec![];
        for r in &rows {
            if !names.contains(&r.p.company.as_str()) {
                names.push(&r.p.company);
            }
        }
        let n = rows
            .iter()
            .filter(|r| !r.p.company.is_empty() && r.p.company != "Freelance")
            .count();
        say(
            &mut counts,
            "find.company",
            &label_of("find.company"),
            n,
            Some(format!("{} companies", names.len())),
        );
    }
    // The watched page's own company is never an account, whichever steps the playbook has.
    let page_name = lower_words(&page);
    for r in &mut rows {
        r.internal = !page_name.is_empty() && lower_words(&r.p.company) == page_name;
    }
    if has("split.internal") {
        let inside = rows.iter().filter(|r| r.internal).count();
        let out = rows.len() - inside;
        say(
            &mut counts,
            "split.internal",
            &label_of("split.internal"),
            out,
            Some(format!("{inside} internal (kept apart) · {out} external")),
        );
    }
    let outside: Vec<usize> = (0..rows.len())
        .filter(|i| !rows[*i].internal && rows[*i].p.company != "Freelance")
        .collect();
    let fits_rule = |r: &Row| r.fit.is_some() || (r.from_event && r.p.title.is_empty());
    if has("judge.icp") {
        let icps: Vec<Value> = sqlx::query_scalar(
            "select doc->'value' v from wh.records where company_id = $1::uuid and kind in ('frame.ICPS', 'abm.ICPS', 'outbound.ICPS')",
        )
        .bind(company)
        .fetch_all(db)
        .await
        .map_err(e)?;
        for i in &outside {
            let f = fit_of(&rows[*i].p.title, &icps);
            rows[*i].fit = f;
        }
        let fits: Vec<&Row> = outside
            .iter()
            .map(|i| &rows[*i])
            .filter(|r| fits_rule(r))
            .collect();
        let line = if icps.is_empty() {
            "No ICPs saved yet: add one in Company › ICPs".to_owned()
        } else {
            [1., 2., 3.]
                .iter()
                .map(|t| {
                    format!(
                        "tier {t}: {}",
                        fits.iter()
                            .filter(|r| r.fit.as_ref().is_some_and(|f| f.1 == *t))
                            .count()
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ")
        };
        say(
            &mut counts,
            "judge.icp",
            &label_of("judge.icp"),
            fits.len(),
            Some(line),
        );
    }
    let fit_ix: Vec<usize> = if has("judge.icp") {
        outside
            .iter()
            .copied()
            .filter(|i| fits_rule(&rows[*i]))
            .collect()
    } else {
        outside.clone()
    };
    if has("find.email") && made_up_refused {
        say(
            &mut counts,
            "find.email",
            &label_of("find.email"),
            0,
            Some(NOT_LIVE.into()),
        );
    } else if has("find.email") {
        for i in &fit_ix {
            let r = &mut rows[*i];
            if !r.from_event {
                // recorded answers: about 7 in 10 found
                r.email =
                    (r.p.name.encode_utf16().count() + r.p.title.encode_utf16().count()) % 10 < 7;
            }
        }
        let found = fit_ix.iter().filter(|i| rows[**i].email).count();
        usd += found as f64 * EMAIL_PRICE;
        say(
            &mut counts,
            "find.email",
            &label_of("find.email"),
            found,
            Some(format!("{} not found", fit_ix.len() - found)),
        );
    }
    let fits: Vec<Row> = fit_ix.iter().map(|i| rows[*i].clone()).collect();
    if has("todo.connect") {
        say(
            &mut counts,
            "todo.connect",
            &label_of("todo.connect"),
            fits.len().min(TODOS_A_RUN),
            waiting_line(fits.len().saturating_sub(TODOS_A_RUN)),
        );
    }
    // A company's own ABM: whether there's a work email is ABM's to say (below), never a recorded answer.
    let mail: Vec<Row> = fits
        .iter()
        .filter(|r| own || r.email || !has("find.email"))
        .cloned()
        .collect();
    if has("todo.email") {
        say(
            &mut counts,
            "todo.email",
            &label_of("todo.email"),
            mail.len().min(TODOS_A_RUN),
            waiting_line(mail.len().saturating_sub(TODOS_A_RUN)),
        );
    }
    // One per company, at its first place, holding its last person (a Map of company → row).
    let mut companies: Vec<Row> = vec![];
    for r in &fits {
        match companies.iter_mut().find(|c| c.p.company == r.p.company) {
            Some(c) => *c = r.clone(),
            None => companies.push(r.clone()),
        }
    }
    if has("abm.add") {
        say(
            &mut counts,
            "abm.add",
            &label_of("abm.add"),
            companies.len(),
            Some(
                if own {
                    "Into ABM as target accounts · find each buying group there"
                } else {
                    "Buying groups found at the next team review"
                }
                .into(),
            ),
        );
    }
    if has("ads.air") {
        say(
            &mut counts,
            "ads.air",
            &label_of("ads.air"),
            companies.len(),
            Some(
                if own {
                    "ABM's plays draft the ads · nothing runs until you approve"
                } else {
                    "Drafted at the next team review, launched on Approve"
                }
                .into(),
            ),
        );
    }
    if has("tell.team") {
        say(&mut counts, "tell.team", &label_of("tell.team"), 1, None);
    }
    let skipped: Vec<&Value> = steps.iter().filter(|s| s["can"] == "no").collect();
    if !skipped.is_empty() {
        let why = skipped
            .iter()
            .map(|s| sv(&s["why"]))
            .collect::<Vec<_>>()
            .join(" · ");
        say(
            &mut counts,
            "skipped",
            "Not possible, skipped",
            skipped.len(),
            Some(why),
        );
    }

    let judge = has("judge.icp");
    let sample: Vec<Value> = rows
        .iter()
        .take(10)
        .map(|r| {
            let kept = if r.internal {
                "Internal".into()
            } else if r.p.company == "Freelance" {
                "No company".into()
            } else if let Some((icp, tier)) = &r.fit {
                format!("Tier {} · {icp}", js::num_str(*tier))
            } else if judge {
                "Not a fit".into()
            } else {
                "External".into()
            };
            json!({ "name": r.p.name, "title": r.p.title, "company": r.p.company, "kept": kept })
        })
        .collect();
    let nrows = rows.len();
    if dry {
        return Ok(Ran {
            counts,
            rows: nrows,
            usd,
            sample,
        });
    }

    // For real, a company's own ABM: accounts, buying-group people and their engagement as signals, in its ABM document.
    let mut in_abm: Option<abm::Added> = None;
    if own && (has("abm.add") || has("todo.email")) {
        let finds: Vec<Find> = fits
            .iter()
            .map(|r| Find {
                id: r.p.id.clone(),
                name: r.p.name.clone(),
                title: r.p.title.clone(),
                company: r.p.company.clone(),
                domain: r.p.domain.clone(),
                employees: Some(
                    r.p.size
                        .chars()
                        .filter(char::is_ascii_digit)
                        .collect::<String>()
                        .parse()
                        .unwrap_or(0.),
                ),
                did: r.p.did.clone(),
                profile: Some(r.p.profile.clone()),
                post: Some(r.p.post.clone()),
            })
            .collect();
        in_abm = abm::add_from_playbook(db, company, (&pid, &pname), &finds, &page, has("abm.add"))
            .await
            .map_err(e)?;
        if let Some(c) = counts.iter_mut().find(|c| c.key == "abm.add") {
            c.line = Some(match &in_abm {
                Some(a) => format!(
                    "{} new in ABM · {} people · {} signals",
                    a.accounts, a.people, a.signals
                ),
                None => "ABM isn't set up: nothing added".into(),
            });
        }
    }
    // For real (the demo company): accounts, people and a signal for ABM (the team review takes it from there).
    if !own && (has("abm.add") || has("todo.email")) {
        let have: Vec<String> = records::of_kind(db, company, "abm.ACCOUNTS")
            .await
            .map_err(e)?
            .into_iter()
            .map(|r| r.key)
            .collect();
        let mut add: Vec<(String, Value, Option<i32>)> = vec![];
        for r in &companies {
            let id = slug(if r.p.domain.is_empty() {
                &r.p.company
            } else {
                &r.p.domain
            });
            if !have.contains(&id) {
                let (icp, tier) = r.fit.clone().unwrap_or((String::new(), 3.));
                let sort = 1000 + add.len() as i32;
                add.push((
                    id.clone(),
                    json!({ "value": { "id": id, "name": r.p.company, "domain": r.p.domain, "icp": icp, "tier": js::jnum(tier), "owner": "", "stage": "Target", "score": 0, "week": 0, "people": 0, "engaged": 0, "size": r.p.size, "city": "", "signals": 0, "why": format!("From the playbook “{pname}”"), "spark": [], "lastTouch": "", "spend": 0 } }),
                    Some(sort),
                ));
            }
        }
        put_recs(db, company, "abm", "abm.ACCOUNTS", add, false)
            .await
            .map_err(e)?;
        let people = fits
            .iter()
            .map(|r| {
                let mut v = json!({ "id": format!("pb-{}", r.p.id), "name": r.p.name, "title": r.p.title, "role": role_of(&r.p.title),
                    "account": slug(if r.p.domain.is_empty() { &r.p.company } else { &r.p.domain }) });
                if !page.is_empty() {
                    v["engaged"] = json!(format!("{} on {page}'s {}", r.p.did, r.p.post.to_lowercase()));
                }
                v["touch"] = json!("Not touched yet");
                v["source"] = json!(format!("Playbook · {pname}"));
                v["email"] = json!(if r.email { "verified" } else { "none" });
                (format!("pb-{}", r.p.id), json!({ "value": v }), None)
            })
            .collect();
        put_recs(db, company, "abm", "abm.PEOPLE", people, false)
            .await
            .map_err(e)?;
        if !page.is_empty() {
            let day = today();
            let date = local_day();
            let sigs = companies
                .iter()
                .map(|r| {
                    let n = fits.iter().filter(|f| f.p.company == r.p.company).count();
                    (
                        format!("pb-{pid}-{}-{day}", slug(&r.p.company)),
                        json!({ "value": { "id": format!("pb-{pid}-{}", slug(&r.p.company)), "type": "Social engagement",
                            "account": slug(if r.p.domain.is_empty() { &r.p.company } else { &r.p.domain }),
                            "text": format!("{n} at {} engaged with {page}'s posts", r.p.company), "date": date,
                            "source": format!("Playbook · {pname}"), "strength": "Medium" } }),
                        None,
                    )
                })
                .collect();
            put_recs(db, company, "abm", "abm.SIGNALS", sigs, false)
                .await
                .map_err(e)?;
        }
    }
    // Work and Slack say what started a run a trigger started.
    let by = started_by
        .map(|s| format!(" · started by {s}"))
        .unwrap_or_default();
    let tier = |r: &Row| {
        r.fit
            .as_ref()
            .map(|f| format!(" · tier {}", js::num_str(f.1)))
            .unwrap_or_default()
    };
    // A trigger's own person goes straight on; a daily run's people take turns.
    let direct = subject.is_some();
    let mut still = 0;
    if has("todo.connect") {
        let mut cards = vec![];
        for r in &fits {
            let on = if page.is_empty() {
                String::new()
            } else {
                format!(" · {} on {page}'s post", r.p.did)
            };
            let card = json!({ "id": format!("pb:{pid}:connect:{}", r.p.id), "agent": "outbound", "grp": "needs",
                "title": format!("Connect with {} ({}) on LinkedIn", r.p.name, r.p.company),
                "sub": format!("{}{}{on} · {}{by}", r.p.title, tier(r), r.p.profile),
                "primary": { "label": "Done" }, "secondary": { "label": "Skip" }, "source": format!("playbook:{pid}"),
                "action": { "kind": "done", "say": format!("Connect request sent to {}", r.p.name.split(' ').next().unwrap_or("")) },
                "alt": { "kind": "done", "say": "Skipped" } });
            cards.push(card);
        }
        let (put, wait) = put_todos(db, company, &pid, "connect", cards, direct).await?;
        still += wait;
        if let Some(c) = counts.iter_mut().find(|c| c.key == "todo.connect") {
            c.n = put;
            c.line = waiting_line(wait);
        }
    }
    // A company's own ABM: an email card only for someone ABM has a work email for; it opens a draft in ABM › Drafts.
    if has("todo.email") && own {
        let at = |r: &Row| {
            in_abm.as_ref().and_then(|a| {
                a.ids
                    .iter()
                    .rev()
                    .find(|(k, _)| *k == r.p.id)
                    .map(|(_, v)| v.clone())
            })
        };
        let with_email: Vec<&Row> = mail.iter().filter(|r| at(r).is_some_and(|x| x.2)).collect();
        let no_email = mail.len() - with_email.len();
        let mut cards = vec![];
        for r in with_email {
            let (account, person, _) = at(r).unwrap_or_default();
            let card = json!({ "id": format!("pb:{pid}:email:{}", r.p.id), "agent": "outbound", "grp": "needs",
                "title": format!("Email {} ({})", r.p.name, r.p.company),
                "sub": format!("{}{} · written by your AI, you approve it in ABM{by}", r.p.title, tier(r)),
                "primary": { "label": "Write the email" }, "secondary": { "label": "Skip" }, "source": format!("playbook:{pid}"),
                "action": { "kind": "job", "job": "abm.draftRepEmail", "input": { "account": account, "person": person } },
                "alt": { "kind": "done", "say": "Skipped" } });
            cards.push(card);
        }
        let (put, wait) = put_todos(db, company, &pid, "email", cards, direct).await?;
        still += wait;
        if let Some(c) = counts.iter_mut().find(|c| c.key == "todo.email") {
            c.n = put;
            let line = [
                (no_email > 0).then(|| format!("{no_email} need a work email in ABM first")),
                waiting_line(wait),
            ];
            c.line = Some(line.into_iter().flatten().collect::<Vec<_>>().join(" · "));
        }
    }
    if has("todo.email") && !own {
        let mut cards = vec![];
        for r in &mail {
            let account = slug(if r.p.domain.is_empty() {
                &r.p.company
            } else {
                &r.p.domain
            });
            let card = json!({ "id": format!("pb:{pid}:email:{}", r.p.id), "agent": "outbound", "grp": "needs",
                "title": format!("Email {} ({})", r.p.name, r.p.company),
                "sub": format!("{}{} · written by your AI, you approve it{by}", r.p.title, tier(r)),
                "primary": { "label": "Write the email" }, "secondary": { "label": "Skip" }, "source": format!("playbook:{pid}"),
                "action": { "kind": "job", "job": "abm.draftRepEmail", "input": { "account": account, "person": format!("pb-{}", r.p.id) } },
                "alt": { "kind": "done", "say": "Skipped" } });
            cards.push(card);
        }
        let (put, wait) = put_todos(db, company, &pid, "email", cards, direct).await?;
        still += wait;
        if let Some(c) = counts.iter_mut().find(|c| c.key == "todo.email") {
            c.n = put;
            c.line = waiting_line(wait);
        }
    }
    let first_word = gtm_areas::search::jre(r"^\w+\.", "");
    let line = counts
        .iter()
        .filter(|c| c.key != "skipped")
        .map(|c| {
            let what = match c.key.as_str() {
                "src.engagers" => "people".to_owned(),
                "abm.add" => "accounts".to_owned(),
                k => first_word.replace(k, "").into_owned(),
            };
            format!("{} {what}", c.n)
        })
        .take(4)
        .collect::<Vec<_>>()
        .join(" · ");
    // Every run lands on Work as done, with what it found (what "tell the team" asks for).
    let card = json!({ "id": format!("pb:{pid}:run:{}", chrono::Utc::now().timestamp_millis()), "agent": "chief", "grp": "done",
        "title": format!("{pname}: {} ICP {} today", fits.len(), if fits.len() == 1 { "fit" } else { "fits" }),
        "sub": format!("{line}{}{by}", if still > 0 { format!(" · {still} to-dos wait for the next runs") } else { String::new() }), "source": format!("playbook:{pid}") });
    put_need_db(db, company, &card).await.map_err(e)?;
    Ok(Ran {
        counts,
        rows: nrows,
        usd,
        sample,
    })
}

async fn playbook_or_gone(ctx: &JobCtx<'_>) -> Result<Value, E> {
    playbook_of(&ctx.api.db, &ctx.company, &sv(&ctx.input["id"]))
        .await
        .map_err(e)?
        .ok_or_else(|| "That playbook is gone".to_owned())
}

/// playbook.test: the steps on 10 people, saved on the playbook as its test.
pub async fn playbook_test(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let p = playbook_or_gone(ctx).await?;
    let r = execute(db, &ctx.company, &p, true, Some(10), None, None).await?;
    let tested = json!({ "at": gtm_areas::b::now_iso(), "counts": r.counts.iter().map(Count::json).collect::<Vec<_>>(), "sample": r.sample });
    sqlx::query("update playbooks set tested = $3::jsonb, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(&ctx.company)
        .bind(sv(&p["id"]))
        .bind(gtm_areas::wh::store::stringify(&tested))
        .execute(db)
        .await
        .map_err(e)?;
    Ok(done(
        format!(
            "Tested “{}” on {} people: nothing sent, nothing spent",
            sv(&p["name"]),
            r.rows
        ),
        0.,
        Some("Recorded answers"),
        json!({ "usdLive": cents(r.usd) }),
    ))
}

/// playbook.run: the steps for real (its daily switch, or a trigger's run).
pub async fn playbook_run(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let p = playbook_or_gone(ctx).await?;
    let started = js::truthy(&ctx.input["startedBy"]).then(|| js::string(&ctx.input["startedBy"]));
    if p["state"] != "on" && started.is_none() {
        return Ok(done(
            format!("“{}” is off: nothing ran", sv(&p["name"])),
            0.,
            None,
            json!({}),
        ));
    }
    let subject = js::truthy(&ctx.input["subject"]).then_some(&ctx.input["subject"]);
    let r = execute(
        db,
        &ctx.company,
        &p,
        false,
        None,
        subject,
        started.as_deref(),
    )
    .await?;
    let cut = gtm_areas::search::jre("[:(]", "");
    let line = r
        .counts
        .iter()
        .filter(|c| c.key != "skipped")
        .map(|c| {
            format!(
                "{}: {}",
                js::trim(cut.split(&c.label).next().unwrap_or("")),
                c.n
            )
        })
        .collect::<Vec<_>>()
        .join(" · ");
    sqlx::query("update playbooks set last_run = $3, updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(&ctx.company)
        .bind(sv(&p["id"]))
        .bind(format!("{} · {line}", local_day()))
        .execute(db)
        .await
        .map_err(e)?;
    Ok(done(
        format!("{}: {line}", sv(&p["name"])),
        0.,
        Some("Recorded answers"),
        json!({ "usdLive": cents(r.usd) }),
    ))
}

// ---- goal playbooks -------------------------------------------------------------------------------------------------

/// Save a goal (and the playbook's state or last run when given).
async fn save_goal(
    db: &PgPool,
    company: &str,
    id: &str,
    goal: &Value,
    state: Option<&str>,
    last_run: Option<&str>,
) -> Result<(), E> {
    sqlx::query("update playbooks set goal = $3::jsonb, state = coalesce($4, state), last_run = coalesce($5, last_run), updated_at = now() where company_id = $1::uuid and id = $2")
        .bind(company)
        .bind(id)
        .bind(gtm_areas::wh::store::stringify(goal))
        .bind(state)
        .bind(last_run)
        .execute(db)
        .await
        .map_err(e)?;
    Ok(())
}
async fn goal_of(db: &PgPool, company: &str, id: &str) -> Result<Value, E> {
    playbook_of(db, company, id)
        .await
        .map_err(e)?
        .filter(|p| js::truthy(&p["goal"]))
        .ok_or_else(|| "That goal playbook is gone".to_owned())
}
/// `{ ...a, k: v }`.
fn with(a: &Value, k: &str, v: Value) -> Value {
    let mut m = a.as_object().cloned().unwrap_or_default();
    m.insert(k.into(), v);
    Value::Object(m)
}

/// A goal playbook that's on: one schedule, the daily review at 09:00 (same row a people playbook uses).
pub async fn schedule_goal(
    db: &PgPool,
    company: &str,
    pid: &str,
    name: &str,
    on: bool,
) -> Result<(), sqlx::Error> {
    let tz =
        gtm_areas::schedules::cards::schedule_tz(db, company, &format!("playbook:{pid}")).await;
    let next = on
        .then(|| {
            gtm_areas::b::schedules::next_run(
                &json!({ "frequency": "daily", "time": "09:00", "on": true }),
                chrono::Utc::now().timestamp_millis(),
                &tz,
            )
        })
        .flatten()
        .and_then(chrono::DateTime::from_timestamp_millis);
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, input, frequency, time, enabled, price, next_at, tz) values ($1::uuid, $2, 'chief', $3, 'goal.review', $4::jsonb, 'daily', '09:00', $5, 'Reads your numbers: no cost', $6, $7)
           on conflict (company_id, id) do update set name = excluded.name, job = excluded.job, enabled = excluded.enabled, next_at = case when excluded.enabled then coalesce(agent_schedules.next_at, excluded.next_at) else null end, updated_at = now()")
        .bind(company)
        .bind(format!("playbook:{pid}"))
        .bind(name)
        .bind(gtm_areas::wh::store::stringify(&json!({ "id": pid })))
        .bind(on)
        .bind(next)
        .bind(&tz)
        .execute(db)
        .await?;
    Ok(())
}

/// goal.plan: research → the plan (review 1 waits on Work: "Approve the plan").
pub async fn goal_plan(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    // A live app never shows recorded research: the plan is the pace and the steps only.
    let test = !live_for("data") && !app_live();
    let (company, offer, buyers) = company_context(db, &ctx.company).await.map_err(e)?;
    let steps: Vec<String> = p["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| js::truthy(&x["step"]) && x["can"] != "no")
        .map(|x| js::string(&x["step"]))
        .collect();
    let plan = pb::make_plan(
        &p["goal"],
        &company,
        &offer,
        &buyers,
        chrono::Utc::now(),
        test,
        Some(&steps),
    );
    let plan = if app_live() {
        with(&plan, "research", json!([]))
    } else {
        plan
    };
    let mut goal = with(&p["goal"], "plan", plan.clone());
    if test {
        goal = with(&goal, "source", json!("test"));
    }
    save_goal(db, &ctx.company, &id, &goal, None, None).await?;
    let items = plan["items"].as_array().cloned().unwrap_or_default();
    let name = sv(&p["name"]);
    let card = json!({ "id": format!("goal:{id}:plan"), "agent": "chief", "grp": "needs", "title": format!("Approve the plan: {name}"),
        "sub": items.iter().map(|i| sv(&i["label"])).collect::<Vec<_>>().join(" · "), "source": format!("playbook:{id}"),
        "primary": { "label": "Approve the plan" }, "action": { "kind": "job", "job": "goal.approvePlan", "input": { "id": id }, "say": "Approved: the daily review starts" },
        "secondary": { "label": "Not yet" }, "alt": { "kind": "done", "say": "Not yet: change it in words on the playbook" } });
    put_need_db(db, &ctx.company, &card).await.map_err(e)?;
    Ok(done(
        format!(
            "{name}: plan ready ({}){}",
            plural(items.len(), "part"),
            if test { " · test research" } else { "" }
        ),
        0.,
        Some(if test {
            "Recorded answers"
        } else if app_live() && !live_for("data") {
            "Your goal"
        } else {
            "Data reads"
        }),
        json!({}),
    ))
}

/// goal.approvePlan: the playbook turns on, a daily review is scheduled, the first review runs.
pub async fn goal_approve_plan(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    if !js::truthy(&p["goal"]["plan"]) {
        return Err("Make the plan first".into());
    }
    let mut plan = p["goal"]["plan"].clone();
    plan["state"] = json!("approved");
    plan["approvedAt"] = json!(gtm_areas::b::now_iso());
    let goal = with(&p["goal"], "plan", plan);
    save_goal(db, &ctx.company, &id, &goal, Some("on"), None).await?;
    schedule_goal(db, &ctx.company, &id, &sv(&p["name"]), true)
        .await
        .map_err(e)?;
    sqlx::query("update needs_attention set grp = 'done', done_at = now(), sub = 'Approved' where company_id = $1::uuid and id = $2 and grp <> 'done'")
        .bind(&ctx.company)
        .bind(format!("goal:{id}:plan"))
        .execute(db)
        .await
        .map_err(e)?;
    let (usd, said) = read_counts();
    let r = review(db, &ctx.company, &id).await?;
    Ok(done(
        format!(
            "{}: plan approved · daily review at 09:00 · {said}{r}",
            sv(&p["name"])
        ),
        usd,
        Some(if usd != 0. {
            "Public profiles"
        } else {
            "Postgres"
        }),
        json!({}),
    ))
}

/// Followers goals with accounts: today's public follower counts. Those are outside reads, never made from here: with
/// data reads off (always on this server) there's nothing to read, as in the app.
fn read_counts() -> (f64, String) {
    (0., String::new())
}

/// A goal's readings of one kind, by day.
async fn readings(db: &PgPool, company: &str, kind: &str) -> Result<Vec<Value>, E> {
    let mut v: Vec<Value> = docs_of(db, company, kind)
        .await
        .map_err(e)?
        .into_iter()
        .map(|d| d["value"].clone())
        .collect();
    v.sort_by(|a, b| gtm_areas::b::locale_cmp(&js::tpl(&a["day"]), &js::tpl(&b["day"])));
    Ok(v)
}

/// The daily review: numbers (connected accounts, or recorded test numbers) → the goal's review → Work cards.
async fn review(db: &PgPool, company: &str, id: &str) -> Result<String, E> {
    let p = goal_of(db, company, id).await?;
    let g = p["goal"].clone();
    let day = today();
    let start_src = if g["plan"]["approvedAt"].is_null() {
        sv(&p["createdAt"])
    } else {
        sv(&g["plan"]["approvedAt"])
    };
    let start = js::slice(&start_src, 10);
    let connected = readings(db, company, &format!("goal.READINGS.{id}")).await?;
    let kind = sv(&g["kind"]);
    // Influencers: the finder's own list is the reading (asked so far, prices in).
    let people = if kind == "influencers" {
        finder_of(db, company, id).await.map_err(e)?.1
    } else {
        vec![]
    };
    let own = (!people.is_empty()).then(|| {
        let mut v: Vec<Value> = g["progress"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["day"].as_str() != Some(day.as_str()))
            .cloned()
            .collect();
        v.push(
            json!({ "day": day, "value": people.iter().filter(|x| x["state"] != "new").count() }),
        );
        v
    });
    // Any goal: the numbers you log (never made-up ones), from where it started.
    let by_hand = kind == "custom" || (kind == "followers" && g["handles"] == "none");
    let logged = if by_hand {
        readings(db, company, &format!("goal.LOGGED.{id}")).await?
    } else {
        vec![]
    };
    // Ads: the real spend and conversions from the ad accounts' syncs, once any have come in since the start.
    let ads = if kind == "ads" {
        ads_numbers(db, company, &start, &day).await?
    } else {
        None
    };
    let progress = if by_hand {
        if logged.is_empty() {
            json!([{ "day": start, "value": if g["start"].is_null() { json!(0) } else { g["start"].clone() } }])
        } else {
            Value::Array(logged)
        }
    } else if let Some(a) = &ads {
        a["progress"].clone()
    } else if let Some(o) = &own {
        Value::Array(o.clone())
    } else if !connected.is_empty() {
        Value::Array(connected.clone())
    } else if live_for("data") || app_live() {
        // A live app: only real numbers (none yet until an account is connected or a number is logged).
        if g["progress"].is_null() {
            json!([])
        } else {
            g["progress"].clone()
        }
    } else {
        pb::test_progress(&g, id, &start, &day)
    };
    let source = if by_hand {
        "logged"
    } else if ads.is_some()
        || !connected.is_empty()
        || (own.is_some() && !people.iter().any(|x| js::truthy(&x["test"])))
    {
        "connected"
    } else if app_live() {
        "none"
    } else {
        "test"
    };
    let mut goal = with(&g, "progress", progress);
    goal = with(&goal, "source", json!(source));
    let seen = if own.is_some() {
        Some(json!({ "prices": people.iter().filter(|x| js::truthy(&x["price"])).count() }))
    } else {
        ads.as_ref()
            .map(|a| json!({ "ads": { "spent": a["spent"], "campaigns": a["campaigns"] } }))
    };
    let rv = pb::review_goal(&goal, id, &day, seen.as_ref());
    goal = with(&goal, "review", rv.clone());
    // Reached: stop here and ask what's next on the playbook (no more daily runs on a finished goal).
    let reached = pb::goal_reached(&goal);
    let last = format!(
        "{} · {}",
        js::slice(&day[5.min(day.len())..], 100),
        sv(&rv["line"])
    );
    save_goal(
        db,
        company,
        id,
        &goal,
        reached.then_some("off"),
        Some(&last),
    )
    .await?;
    let name = sv(&p["name"]);
    if reached {
        schedule_goal(db, company, id, &name, false)
            .await
            .map_err(e)?;
    }
    // Only moves with something to do become cards; "keep going" notes stay on the playbook.
    let moves: Vec<Value> = rv["moves"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| js::truthy(&m["action"]))
        .cloned()
        .collect();
    for m in &moves {
        let agent = if m["kind"] == "budget" && kind == "ads" {
            "ads"
        } else if kind == "influencers" {
            "pr"
        } else {
            "chief"
        };
        let card = json!({ "id": format!("goal:{id}:{}", js::tpl(&m["key"])), "agent": agent, "grp": "needs", "title": m["title"],
            "sub": format!("{} · {name}", js::tpl(&m["why"])), "source": format!("playbook:{id}"),
            "primary": { "label": m["action"]["label"] }, "action": { "kind": "job", "job": m["action"]["job"], "input": m["action"]["input"], "say": "Started" },
            "secondary": { "label": "Not now" }, "alt": { "kind": "done", "say": "Skipped today" } });
        put_need_db(db, company, &card).await.map_err(e)?;
    }
    Ok(format!("{} on Work", plural(moves.len(), "move")))
}

/// Any goal: today's number, logged by the customer, then the review again.
pub async fn log_reading(db: &PgPool, company: &str, id: &str, value: f64) -> Result<String, E> {
    let day = today();
    put_recs(
        db,
        company,
        "chief",
        &format!("goal.LOGGED.{id}"),
        vec![(
            day.clone(),
            json!({ "value": { "day": day, "value": js::jnum(value) } }),
            None,
        )],
        false,
    )
    .await
    .map_err(e)?;
    review(db, company, id).await
}

/// One campaign's numbers: (key, campaign, platform, spend, conversions, days seen).
type Camp = (String, String, &'static str, f64, f64, Vec<String>);

/// An ads goal's real numbers: spend and conversions per campaign from the warehouse (the Google Ads and Meta syncs)
/// since the plan was approved. None when no ad account has synced anything since then.
async fn ads_numbers(
    db: &PgPool,
    company: &str,
    start: &str,
    today: &str,
) -> Result<Option<Value>, E> {
    use sqlx::Row;
    let rows = sqlx::query(
        "select day::text as day, source, metric, coalesce(dims->>'campaign', '') as campaign, sum(value)::text as v
           from wh.metrics_daily
          where company_id = $1::uuid and source in ('google_ads', 'meta_ads') and day between $2::date and $3::date and metric in ('spend', 'conversions', 'leads')
          group by 1, 2, 3, 4",
    )
    .bind(company)
    .bind(start)
    .bind(today)
    .fetch_all(db)
    .await
    .map_err(e)?;
    if rows.is_empty() {
        return Ok(None);
    }
    let names: Vec<(String, Option<String>)> = sqlx::query(
        "select source, external_id, data->>'name' as name from wh.raw where company_id = $1::uuid and object = 'campaign' and source in ('google_ads', 'meta_ads')",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .map_err(e)?
    .iter()
    .map(|r| (format!("{}:{}", r.get::<String, _>("source"), r.get::<String, _>("external_id")), r.get("name")))
    .collect();
    let platform = |s: &str| if s == "google_ads" { "Google" } else { "Meta" };
    // (key, campaign, platform, spend, conversions, days seen)
    let mut by: Vec<Camp> = vec![];
    let mut per_day: Vec<(String, f64)> = vec![];
    let mut spent = 0.;
    for r in &rows {
        let v: f64 = r
            .get::<Option<String>, _>("v")
            .and_then(|x| x.parse().ok())
            .unwrap_or(f64::NAN);
        let source: String = r.get("source");
        let campaign: String = r.get("campaign");
        let day: String = r.get("day");
        let key = format!("{source}:{campaign}");
        let i = match by.iter().position(|c| c.0 == key) {
            Some(i) => i,
            None => {
                let shown = names
                    .iter()
                    .rev()
                    .find(|(k, _)| *k == key)
                    .and_then(|(_, n)| n.clone())
                    .unwrap_or_else(|| {
                        let tail: Vec<u16> = campaign.encode_utf16().collect();
                        format!(
                            "campaign {}",
                            String::from_utf16_lossy(&tail[tail.len().saturating_sub(6)..])
                        )
                    });
                by.push((
                    key.clone(),
                    format!("{} · {shown}", platform(&source)),
                    platform(&source),
                    0.,
                    0.,
                    vec![],
                ));
                by.len() - 1
            }
        };
        if r.get::<String, _>("metric") == "spend" {
            by[i].3 += v;
            spent += v;
            if !by[i].5.contains(&day) {
                by[i].5.push(day);
            }
        } else {
            by[i].4 += v;
            match per_day.iter_mut().find(|(d, _)| *d == day) {
                Some(x) => x.1 += v,
                None => per_day.push((day, v)),
            }
        }
    }
    let mut progress = vec![];
    let mut total = 0.;
    let mut d = chrono::NaiveDate::parse_from_str(start, "%Y-%m-%d").map_err(e)?;
    loop {
        let ds = d.format("%Y-%m-%d").to_string();
        if ds.as_str() > today {
            break;
        }
        total += per_day.iter().find(|(x, _)| *x == ds).map_or(0., |x| x.1);
        progress.push(json!({ "day": ds, "value": js::jnum(js::round(total)) }));
        d = d.succ_opt().ok_or("day overflow")?;
    }
    let round = |n: f64| js::round(n * 100.) / 100.;
    Ok(Some(json!({
        "progress": progress,
        "spent": js::jnum(round(spent)),
        "campaigns": by.iter().map(|c| json!({ "campaign": c.1, "platform": c.2, "spend": js::jnum(round(c.3)), "conversions": js::jnum(js::round(c.4)), "days": c.5.len() })).collect::<Vec<_>>(),
    })))
}

/// goal.review: daily, today's numbers against the goal → moves on Work.
pub async fn goal_review(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let name = sv(&p["name"]);
    if p["state"] != "on" {
        return Ok(done(
            format!("{name} is off: no review"),
            0.,
            Some("Postgres"),
            json!({}),
        ));
    }
    let (usd, said) = read_counts();
    if p["goal"]["kind"] == "influencers" {
        // Email answers onto the people every morning too (replies, unsubscribes, bounces).
        let (_, was) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
        let o = outreach_of(db, &ctx.company, &id).await.map_err(e)?;
        let answers = email_answers(db, &ctx.company, &o)
            .await
            .unwrap_or_default();
        let w = pb::with_email_answers(&was, &answers);
        let changed = w["changed"].as_array().cloned().unwrap_or_default();
        if !changed.is_empty() {
            save_people(db, &ctx.company, &id, &changed, false)
                .await
                .map_err(e)?;
        }
    }
    let r = review(db, &ctx.company, &id).await?;
    Ok(done(
        format!("{name}: {said}{r}"),
        usd,
        Some(if usd != 0. {
            "Public profiles"
        } else {
            "Postgres"
        }),
        json!({}),
    ))
}

/// goal.moveBudget: a campaign in the plan moves on the plan (a dry run without ad accounts); a real campaign is a to-do.
pub async fn goal_move_budget(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let i = &ctx.input;
    let id = sv(&i["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let (from, to, amount) = (js::tpl(&i["from"]), js::tpl(&i["to"]), &i["amount"]);
    let split: Vec<Value> = p["goal"]["plan"]["split"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let in_plan = split
        .iter()
        .any(|s| s["campaign"].as_str() == Some(from.as_str()) && i["from"].is_string());
    let parts = |s: &str| s.split(" · ").map(str::to_owned).collect::<Vec<_>>();
    if !in_plan {
        let (f, t) = (parts(&from), parts(&to));
        return Ok(done(
            format!(
                "To do in {} Ads: move ${}/day from {} to {}. Tomorrow's review reads the new spend.",
                f[0],
                js::tpl(amount),
                f[1..].join(" · "),
                t[1..].join(" · ")
            ),
            0.,
            Some("Your ad accounts"),
            json!({}),
        ));
    }
    let a = js::to_number(amount);
    let split: Vec<Value> = split
        .iter()
        .map(|s| {
            let daily = js::to_number(&s["daily"]);
            if s["campaign"].as_str() == Some(from.as_str()) {
                with(
                    s,
                    "daily",
                    js::jnum(if (daily - a).is_nan() {
                        f64::NAN
                    } else {
                        (daily - a).max(0.)
                    }),
                )
            } else if s["campaign"].as_str() == Some(to.as_str()) && i["to"].is_string() {
                with(s, "daily", js::jnum(daily + a))
            } else {
                s.clone()
            }
        })
        .collect();
    let plan = with(&p["goal"]["plan"], "split", Value::Array(split));
    save_goal(
        db,
        &ctx.company,
        &id,
        &with(&p["goal"], "plan", plan),
        None,
        None,
    )
    .await?;
    let live = live_for("sending");
    Ok(done(
        format!(
            "Moved ${}/day from {from} to {to}{}",
            js::tpl(amount),
            if live {
                ""
            } else {
                " (dry run: ad accounts aren't connected here, nothing spent)"
            }
        ),
        0.,
        Some(if live { "Ad accounts" } else { "Dry run" }),
        json!({}),
    ))
}

/// goal.boost: a boost drafted (a dry run without ad accounts).
pub async fn goal_boost(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let p = goal_of(&ctx.api.db, &ctx.company, &sv(&ctx.input["id"])).await?;
    Ok(done(
        format!(
            "{}: ${} boost drafted{}",
            sv(&p["name"]),
            js::tpl(&ctx.input["amount"]),
            if live_for("sending") {
                ""
            } else {
                " (dry run: ad accounts aren't connected here, nothing spent)"
            }
        ),
        0.,
        Some("Dry run"),
        json!({}),
    ))
}

/// goal.addDrafts: this week's extra drafts go on the plan.
pub async fn goal_add_drafts(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let what = &ctx.input["what"];
    let p = goal_of(db, &ctx.company, &id).await?;
    let plan = &p["goal"]["plan"];
    if js::truthy(plan) {
        let mut items: Vec<Value> = plan["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["key"] != "extra")
            .cloned()
            .collect();
        let mut extra = json!({ "key": "extra", "label": "Added this week" });
        if !what.is_null() {
            extra["line"] = what.clone();
        }
        extra["agent"] = json!("creatives");
        items.push(extra);
        let plan = with(plan, "items", Value::Array(items));
        save_goal(
            db,
            &ctx.company,
            &id,
            &with(&p["goal"], "plan", plan),
            None,
            None,
        )
        .await?;
    }
    Ok(done(
        format!("Added to this week's plan: {}", js::tpl(what)),
        0.,
        Some("Postgres"),
        json!({}),
    ))
}

// ---- the influencer finder ------------------------------------------------------------------------------------------

/// goal.findLaunches: launches like yours (recorded sample launches while the paid directory read is parked).
pub async fn goal_find_launches(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    if live_for("data") || app_live() {
        return Err("Paste the launches' X links: picking from the launch-video directory isn't switched on yet".into());
    }
    let (_, offer, _) = company_context(db, &ctx.company).await.map_err(e)?;
    let (have, _) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
    let add: Vec<Value> = pb::sample_launches(&offer, 20)
        .into_iter()
        .filter(|l| !have.iter().any(|h| js::strict_eq(&h["key"], &l["key"])))
        .collect();
    let sort = have.len() as i32;
    let recs = add
        .iter()
        .map(|x| (js::string(&x["key"]), x.clone(), Some(sort)))
        .collect();
    put_recs(
        db,
        &ctx.company,
        "chief",
        &data::launches_kind(&id),
        recs,
        false,
    )
    .await
    .map_err(e)?;
    Ok(done(
        format!(
            "{}: {} launches like yours from the launch-video directory (test research)",
            sv(&p["name"]),
            add.len()
        ),
        0.,
        Some("Recorded sample"),
        json!({}),
    ))
}

/// goal.readBoosters: who quoted and reposted the launches (recorded sample people while data reads are off).
pub async fn goal_read_boosters(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let (launches, people) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
    if launches.is_empty() {
        return Err("Add launches first".into());
    }
    if live_for("data") || app_live() {
        // The real X read is an outside, paid call: not made from this server (and a live app never shows samples).
        return Err("Couldn't read X this time. Try again in a few minutes.".into());
    }
    let read: Vec<Value> = pb::sample_people(
        &launches,
        &format!("{}:{id}:{}", ctx.company, launches.len()),
    )
    .into_iter()
    .map(|x| {
        match people
            .iter()
            .rev()
            .find(|w| js::strict_eq(&w["key"], &x["key"]))
        {
            Some(was) => {
                let mut m = x.as_object().cloned().unwrap_or_default();
                for (k, v) in was.as_object().into_iter().flatten() {
                    m.insert(k.clone(), v.clone());
                }
                let mut ls: Vec<Value> = vec![];
                for l in was["launches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(x["launches"].as_array().into_iter().flatten())
                {
                    if !ls
                        .iter()
                        .any(|y| js::strict_eq(y, l) || (y == l && !l.is_object() && !l.is_array()))
                    {
                        ls.push(l.clone());
                    }
                }
                m.insert("launches".into(), Value::Array(ls));
                Value::Object(m)
            }
            None => x,
        }
    })
    .collect();
    save_people(db, &ctx.company, &id, &read, true)
        .await
        .map_err(e)?;
    Ok(done(
        format!(
            "{}: {} people quoted or reposted {} launches (test numbers)",
            sv(&p["name"]),
            pb::fmt(read.len() as f64),
            launches.len()
        ),
        0.,
        Some("Recorded sample"),
        json!({}),
    ))
}

/// The email answers for this playbook's campaign: Instantly's arrive as events (kept in outbound_events); Smartlead's
/// are read from the campaign's statistics (no Smartlead sender on this server: none).
pub async fn email_answers(db: &PgPool, company: &str, o: &Value) -> Result<Vec<Value>, E> {
    if !js::truthy(&o["campaignId"]) || !js::truthy(&o["sender"]) {
        return Ok(vec![]);
    }
    if o["sender"] == "Instantly" {
        use sqlx::Row;
        let kind = |k: &str| match k {
            "reply" | "interest" => "replied",
            "opt_out" => "unsubscribed",
            _ => "bounced",
        };
        let rows = sqlx::query("select email, kind from outbound_events where workspace_id = $1::uuid and campaign_id = $2 and email is not null and kind = any($3)")
            .bind(company)
            .bind(js::string(&o["campaignId"]))
            .bind(vec!["reply", "interest", "opt_out", "bounce"])
            .fetch_all(db)
            .await
            .map_err(e)?;
        return Ok(rows
            .iter()
            .map(|r| json!({ "email": r.get::<String, _>("email"), "kind": kind(&r.get::<String, _>("kind")) }))
            .collect());
    }
    Ok(vec![])
}

/// goal.rateBatch: today's asks: the DM list on the X account's ramp, emails ready, earlier asks' answers.
pub async fn goal_rate_batch(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let (_, mut people) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
    let name = sv(&p["name"]);
    if people.is_empty() {
        return Ok(done(
            format!("{name}: no people yet: read who quoted and reposted the launches first"),
            0.,
            Some("Postgres"),
            json!({}),
        ));
    }
    let day = today();
    // Test numbers: earlier asks get recorded replies (about 31% with a price); real people answer on the price form.
    if !app_live() && people.iter().any(|x| js::truthy(&x["test"])) {
        let asked_today = |x: &Value| x["askedOn"].as_str() == Some(day.as_str());
        let reset: Vec<Value> = people
            .iter()
            .map(|x| {
                if asked_today(x) {
                    with(x, "state", json!("new"))
                } else {
                    x.clone()
                }
            })
            .collect();
        let replied = pb::sample_replies(&reset, &format!("{id}:{day}"));
        people = replied
            .into_iter()
            .enumerate()
            .map(|(i, x)| {
                if people.get(i).is_some_and(asked_today) {
                    people[i].clone()
                } else {
                    x
                }
            })
            .collect();
    }
    let o = outreach_of(db, &ctx.company, &id).await.map_err(e)?;
    // Who answered the emails first, so nobody who replied gets a DM on top (a bounce does go on the DM list).
    let answers = email_answers(db, &ctx.company, &o)
        .await
        .unwrap_or_default();
    people = pb::with_email_answers(&people, &answers)["people"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let r = pb::ready_today(&people, &day, Some(&o));
    let add: Vec<String> = r["add"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| js::string(&x["key"]))
        .collect();
    let links = price_links::links_for(db, &ctx.company, &id, &add)
        .await
        .map_err(e)?;
    people = people
        .into_iter()
        .map(|x| {
            let k = js::string(&x["key"]);
            if !add.contains(&k) {
                return x;
            }
            let mut y = with(&x, "dmDue", json!(day));
            if let Some((_, t)) = links.iter().find(|(pk, _)| *pk == k) {
                y = with(&y, "link", json!(t));
            }
            y
        })
        .collect();
    save_people(db, &ctx.company, &id, &people, false)
        .await
        .map_err(e)?;
    let len = |k: &str| r[k].as_array().map_or(0, Vec::len);
    let dms = len("due") + len("add");
    let emails = len("email");
    if dms > 0 {
        let card = json!({ "id": format!("goal:{id}:asks-{day}"), "agent": "pr", "grp": "needs", "title": format!("Send {dms} DMs on X"),
            "sub": format!("Day {} of warming up your X account: {} today. Each one: copy the message, open their profile, paste, send{} · {name}",
                js::tpl(&r["day"]), js::tpl(&r["cap"]), if emails > 0 { format!(" · {emails} emails ready to send too") } else { String::new() }),
            "source": format!("playbook:{id}"), "primary": { "label": "Sent them" }, "action": { "kind": "done", "say": "Sent" },
            "secondary": { "label": "Not today" }, "alt": { "kind": "done", "say": "Not today" } });
        put_need_db(db, &ctx.company, &card).await.map_err(e)?;
    }
    let s = pb::finder_summary(&[], &people, p["goal"]["budget"].as_f64().unwrap_or(0.));
    Ok(done(
        format!(
            "{dms} DMs for today (day {}, {} a day) · {emails} emails ready · {} prices in so far",
            js::tpl(&r["day"]),
            js::tpl(&r["cap"]),
            js::tpl(&s["prices"])
        ),
        0.,
        Some("Postgres"),
        json!({}),
    ))
}

/// The app's `isMock()` (pipeline/engine/registry.ts): stand-ins unless the app is live (`APP_MODE`) or its data are
/// (`PROVIDER_MODE=live`).
fn engine_mock() -> bool {
    let var = |k: &str| std::env::var(k).ok();
    let app = var("APP_MODE").or_else(|| var("NEXT_PUBLIC_APP_MODE"));
    app.as_deref() != Some("live") && var("PROVIDER_MODE").as_deref().unwrap_or("mock") != "live"
}

/// goal.sendEmails: everyone with an email, not yet emailed → the company's Instantly (or Smartlead) campaign, one
/// per playbook; the tool spreads the sends over the inboxes.
pub async fn goal_send_emails(ctx: &JobCtx<'_>) -> Result<Done, E> {
    use gtm_areas::outbound::goes;
    use gtm_areas::outbound::sender::{CampaignSpec, Sender, SenderLead, sender_for};
    use gtm_db::effects::Who;
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let (_, people) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
    let day = today();
    let o = outreach_of(db, &ctx.company, &id).await.map_err(e)?;
    let batch: Vec<Value> = pb::ready_today(&people, &day, Some(&o))["email"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let pname = sv(&p["name"]);
    if batch.is_empty() {
        return Ok(done(
            format!("{pname}: no one with an email left to ask"),
            0.,
            Some("Postgres"),
            json!({}),
        ));
    }
    // The app's senderFor: its stand-in Instantly unless the app or its data are live (`isMock`); live, a tool with a
    // saved key. Live with `PROVIDER_MODE=mock` (a test setup), no tool here sends for real: none is connected.
    let tools = if engine_mock() {
        [
            ("Instantly", Some(Sender::Mock(ctx.company.clone()))),
            ("Smartlead", None),
        ]
    } else if gtm_areas::outbound::is_mock() {
        [("Instantly", None), ("Smartlead", None)]
    } else {
        [
            (
                "Instantly",
                sender_for(db, &ctx.company, "instantly").await.map_err(e)?,
            ),
            (
                "Smartlead",
                sender_for(db, &ctx.company, "smartlead").await.map_err(e)?,
            ),
        ]
    };
    let wanted = o["sender"].as_str().filter(|s| !s.is_empty());
    let pick = wanted
        .and_then(|w| tools.iter().find(|(n, t)| *n == w && t.is_some()))
        .or_else(|| tools.iter().find(|(_, t)| t.is_some()));
    let Some((name, Some(s))) = pick else {
        return Err(
            "Connect Instantly or Smartlead first: Outbound › Settings › Connections".into(),
        );
    };
    let boxes: Vec<_> = s
        .mailboxes()
        .await
        .map_err(e)?
        .into_iter()
        .filter(|b| b.status == "Active")
        .collect();
    if boxes.is_empty() {
        return Err(format!(
            "No active inboxes in {name}: turn one on there first"
        ));
    }
    let per_day: f64 = boxes.iter().map(|b| b.daily_limit.unwrap_or(15.)).sum();
    let fresh = !(js::truthy(&o["campaignId"]) && o["sender"].as_str() == Some(*name));
    let campaign_id = if fresh {
        let hours = gtm_areas::outbound::rules::send_hours(db, &ctx.company)
            .await
            .map_err(e)?;
        let spec = hours.on(CampaignSpec {
            name: format!("Price asks · {pname}"),
            mailboxes: boxes.iter().map(|b| b.email.clone()).collect(),
            ..Default::default()
        });
        goes::make_campaign(
            db,
            &ctx.company,
            s,
            &format!("playbook:{id}"),
            &Who::approval(None, format!("playbook:{id}")),
            &spec,
            None,
        )
        .await
        .map_err(e)?
        .0
    } else {
        js::string(&o["campaignId"])
    };
    let keys: Vec<String> = batch.iter().map(|x| js::string(&x["key"])).collect();
    let links = price_links::links_for(db, &ctx.company, &id, &keys)
        .await
        .map_err(e)?;
    let (company, offer, buyers) = company_context(db, &ctx.company).await.map_err(e)?;
    let link_of = |k: &str| links.iter().find(|(pk, _)| pk == k).map(|(_, t)| t.clone());
    let base = gtm_areas::b::playbook_triggers::public_url();
    let leads: Vec<SenderLead> = batch
        .iter()
        .map(|x| {
            let k = js::string(&x["key"]);
            let link = link_of(&k).or_else(|| {
                x["link"]
                    .as_str()
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned)
            });
            let mut ask = json!({ "company": company, "offer": offer, "buyers": buyers });
            if js::truthy(&p["goal"]["by"]) {
                ask["by"] = json!(pb::short_date(
                    &js::string(&p["goal"]["by"]),
                    chrono::Utc::now()
                ));
            }
            if let Some(l) = &link {
                ask["link"] = json!(format!("{base}/share/price/{l}"));
            }
            let m = pb::email_ask(x, &ask);
            let pn = js::tpl(&x["name"]);
            let mut parts = pn.split(' ');
            let first = parts.next().unwrap_or("").to_owned();
            let last = parts.collect::<Vec<_>>().join(" ");
            SenderLead {
                email: js::tpl(&x["email"]),
                first_name: Some(first),
                last_name: Some(last),
                custom: vec![
                    ("subject".into(), sv(&m["subject"])),
                    ("body".into(), sv(&m["body"])),
                    ("followup".into(), sv(&m["followup"])),
                ],
                ..Default::default()
            }
        })
        .collect();
    let who = Who::approval(None, format!("playbook:{id}"));
    let what = format!("{} price asks for {pname}", leads.len());
    let res = goes::add_leads(
        db,
        &ctx.company,
        s,
        &campaign_id,
        &leads,
        &format!("playbook:{id}"),
        &who,
        &what,
    )
    .await
    .map_err(e)?;
    if fresh {
        goes::switch(db, &ctx.company, s, &campaign_id, true, None, &who, &what)
            .await
            .map_err(e)?;
    }
    let people: Vec<Value> = people
        .into_iter()
        .map(|x| {
            let k = js::string(&x["key"]);
            if !keys.contains(&k) {
                return x;
            }
            let mut y = with(&x, "state", json!("asked"));
            let asked = if x["askedOn"].is_null() {
                json!(day)
            } else {
                x["askedOn"].clone()
            };
            y = with(&y, "askedOn", asked);
            y = with(&y, "emailedOn", json!(day));
            if let Some(t) = link_of(&k) {
                y = with(&y, "link", json!(t));
            }
            y
        })
        .collect();
    save_people(db, &ctx.company, &id, &people, false)
        .await
        .map_err(e)?;
    let mut out = o.as_object().cloned().unwrap_or_default();
    out.insert("sender".into(), json!(name));
    out.insert("campaignId".into(), json!(campaign_id));
    out.insert("inboxes".into(), json!(boxes.len()));
    out.insert("perDay".into(), js::jnum(per_day));
    save_outreach(db, &ctx.company, &id, &Value::Object(out))
        .await
        .map_err(e)?;
    let skipped: usize = res.skipped.iter().sum();
    let days = 1f64.max((res.added as f64 / per_day).ceil());
    Ok(done(
        format!(
            "{} price-ask emails with {name} · {} inboxes, about {} a day · all out in about {} days{}",
            res.added,
            boxes.len(),
            js::num_str(per_day),
            js::num_str(days),
            if skipped > 0 {
                format!(" · {skipped} skipped by {name} (blocked, bad or already in a campaign)")
            } else {
                String::new()
            }
        ),
        0.,
        Some(name),
        json!({}),
    ))
}

/// goal.pick: the picks within the budget.
pub async fn goal_pick(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = &ctx.api.db;
    let id = sv(&ctx.input["id"]);
    let p = goal_of(db, &ctx.company, &id).await?;
    let (_, people) = finder_of(db, &ctx.company, &id).await.map_err(e)?;
    let budget = p["goal"]["budget"].as_f64().unwrap_or(0.);
    if budget == 0. || budget.is_nan() {
        return Ok(done(
            format!(
                "{}: say a budget first (\"Budget: $5,000\")",
                sv(&p["name"])
            ),
            0.,
            Some("Postgres"),
            json!({}),
        ));
    }
    let pick = pb::pick_within(&people, budget);
    let keys: Vec<Value> = pick["keys"].as_array().cloned().unwrap_or_default();
    let next: Vec<Value> = people
        .iter()
        .map(|x| {
            if keys.iter().any(|k| js::strict_eq(k, &x["key"])) {
                with(x, "state", json!("picked"))
            } else if x["state"] == "picked" {
                with(x, "state", json!("price"))
            } else {
                x.clone()
            }
        })
        .collect();
    save_people(db, &ctx.company, &id, &next, false)
        .await
        .map_err(e)?;
    Ok(done(
        js::tpl(&pick["line"]),
        0.,
        Some("Postgres"),
        json!({}),
    ))
}
