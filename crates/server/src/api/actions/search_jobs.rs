//! Search's background jobs (the app's `pipeline/b/search-jobs.ts` and the competitor read in `pipeline/b/jobs.ts`),
//! each writing the company's warehouse records (area search) so the views and open pages follow:
//!   search.rankCheck        each tracked keyword's place on Google (rank, change, best, 8-week line, SERP features)
//!   search.aiAnswers        each prompt on ChatGPT, Gemini and AI Overviews: cited, named or not; the week's count
//!   search.keywordResearch  keyword ideas for a seed
//!   search.gscSync          Search Console queries, pages and clicks a week
//!   search.brief → search.draft → (review) → search.publish   an article asked for in chat (`articles.rs`)
//!   search.readCompetitors  the watched competitors' search numbers (wh.competitors)
//! The reads go out on the company's own data key (`Reads::Live`), each call and its spend recorded, and refuse with
//! nothing called or charged when no data key is set up; Search Console is read from the company's own connection
//! (the warehouse first), free. Only the demo company outside a live app answers from the recorded answers.
use super::runner::{Done, JobCtx};
use gtm_areas::b::records::{self, Rec};
use gtm_areas::b::search as sd;
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};

type E = String;
fn e<T: std::fmt::Display>(x: T) -> E {
    let m = x.to_string();
    m.strip_prefix("error returned from database: ")
        .map_or(m.clone(), str::to_owned)
}
fn done(note: String, cost: f64, provider: &str) -> Done {
    Done {
        note,
        cost_usd: cost,
        provider: Some(provider.into()),
        progress: json!({}),
    }
}

// ---- where the reads come from --------------------------------------------------------------------------------------

/// What a paid read says when the company has no data key yet: nothing is called or charged.
pub(crate) use super::outbound_jobs::FIND_NOT_SET_UP as NOT_SET_UP;
/// Search Console isn't connected: nothing is read.
pub(crate) const CONNECT_GSC: &str = "Connect Search Console first (Settings › Connections)";

const SERP: &str = "treg.google.serp.organic";
const IDEAS: &str = "treg.google.keywords.ideas";
const CHATGPT: &str = "treg.ai-search.chatgpt.scrape";
const GEMINI: &str = "treg.ai-search.gemini.scrape";
const RANKED: &str = "serpstat.google.domain.ranked_keywords";
const LINKS: &str = "treg.web.backlinks.summary";
/// The price-list actions the spend is recorded under (Activity's labels).
const RANK: &str = "search.rank_check";
const AI: &str = "search.ai_visibility";
const KW: &str = "search.keyword_research";
const COMP: &str = "search.competitor_research";

/// The company's data calls: its own data key, through the data client, every call in provider_calls and its cost in
/// the ledger (under Search).
pub(crate) struct Live<'a> {
    db: &'a gtm_db::PgPool,
    data: &'a gtm_providers::Providers,
    ws: uuid::Uuid,
    /// The company's own market (its profile), or what to ask when it isn't set or known.
    place: Result<gtm_areas::market::Place, String>,
}
pub(crate) enum Reads<'a> {
    /// The demo company outside a live app: the recorded answers, free.
    Recorded,
    Live(Live<'a>),
}
impl Reads<'_> {
    fn name<'b>(&self, live: &'b str) -> &'b str {
        match self {
            Reads::Recorded => "Recorded answers",
            Reads::Live(_) => live,
        }
    }
}
/// Where this company's reads come from. A real company (or any company in a live app) needs a data key and the data
/// client; without them it's refused before anything is called.
pub(crate) async fn reads<'a>(
    db: &'a gtm_db::PgPool,
    data: Option<&'a gtm_providers::Providers>,
    company: &str,
    live: bool,
) -> Result<Reads<'a>, E> {
    if gtm_areas::b::frame_company::stand_in_ok(company, live) {
        return Ok(Reads::Recorded);
    }
    let set_up = gtm_areas::outbound::wf::email_finding_ready(db, company)
        .await
        .map_err(e)?;
    match data {
        Some(data) if set_up => Ok(Reads::Live(Live {
            db,
            data,
            ws: uuid::Uuid::parse_str(company).map_err(e)?,
            place: gtm_areas::market::company(db, company).await,
        })),
        _ => Err(NOT_SET_UP.into()),
    }
}
/// The answer as the parsers read it: the routed `{ output }` (or the provider's own body), never unwrapped twice.
fn body_of(d: Option<Value>) -> Value {
    match d {
        Some(v)
            if ["output", "tasks", "result"]
                .iter()
                .any(|k| v.get(k).is_some()) =>
        {
            v
        }
        Some(v) => json!({ "output": v }),
        None => json!({}),
    }
}
/// A refusal's words when they're safe to show (never an address or who sits between us and the data tool).
fn plain(m: Option<String>) -> Option<String> {
    m.map(|m| js::trim(&m).to_owned())
        .filter(|m| !m.is_empty() && !m.to_lowercase().contains("treg") && !m.contains("://"))
}
impl Live<'_> {
    /// One read: `(answer, what it cost)`. The same read again the same day answers from the saved copy, free (the
    /// app's per-day request key). `dfs`: DataForSEO first, no fallback, so the rows are the shape the parsers read.
    async fn read(
        &self,
        endpoint: &str,
        input: Value,
        max_usd: f64,
        dfs: bool,
        action: &str,
    ) -> (Result<Value, String>, f64) {
        let mut op = gtm_engine::registry::lookup_operation(endpoint, None);
        op.ttl = 1.;
        let mut o = gtm_engine::data::CallOptions::new(self.ws);
        o.providers = Some(self.data.clone());
        o.column_key = Some(action.into());
        o.max_cost_usd = Some(max_usd);
        o.spend_as = Some(("search".into(), action.into()));
        if dfs && let Some(job) = endpoint.strip_prefix("treg.") {
            o.managed_routes.insert(
                job.into(),
                gtm_engine::data::ManagedRoute {
                    provider: Some("dataforseo".into()),
                    fallback: false,
                },
            );
        }
        match gtm_engine::data::call_operation(self.db, &op, &input, &o, chrono::Utc::now()).await {
            Err(x) => (Err(e(x)), 0.),
            Ok(r) => {
                let cost = r.cost_usd;
                match r.kind.as_str() {
                    "hit" | "miss" => (Ok(body_of(r.result.data)), cost),
                    _ => (
                        Err(plain(r.result.message).unwrap_or_else(|| "no answer".into())),
                        cost,
                    ),
                }
            }
        }
    }
    /// A keyword's Google results (top `depth`; with the AI Overview when asked).
    async fn serp(
        &self,
        q: &str,
        depth: u32,
        overview: bool,
        action: &str,
        at: &gtm_areas::market::Place,
    ) -> (Result<Value, String>, f64) {
        let mut input = json!({ "q": q, "country": at.code, "language": at.lang, "limit": depth });
        if overview {
            input["ai_overview"] = json!(true);
        }
        self.read(SERP, input, 0.05, true, action).await
    }
}
impl Live<'_> {
    /// Where to check: the country a row names, else the company's own. An unknown one is said, never the US instead.
    fn at(&self, country: &str) -> Result<gtm_areas::market::Place, E> {
        match (country.trim(), &self.place) {
            ("", p) => p.clone(),
            (c, p) => {
                let row = gtm_areas::market::place(c, "")?;
                Ok(match p {
                    Ok(own) if own.code == row.code => *own,
                    _ => row,
                })
            }
        }
    }
}
/// "Couldn't … this time" with the tool's own words when safe.
fn couldnt(what: &str, why: Option<&str>) -> String {
    match why.filter(|w| *w != "no answer") {
        Some(w) => format!("Couldn't {what} this time: {w}"),
        None => format!("Couldn't {what} this time. Try again in a few minutes"),
    }
}
fn failed_tail(n: usize) -> String {
    if n > 0 {
        format!(" · {n} failed")
    } else {
        String::new()
    }
}

const SPARK: [char; 7] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇'];
/// A week's spark level: higher on the page is a taller bar; not ranking is the lowest.
fn level(pos: Option<f64>) -> char {
    match pos {
        None => '▁',
        Some(p) => SPARK[(6. - ((p - 1.) / 5.).floor()).clamp(0., 6.) as usize],
    }
}
async fn setting_of(db: &gtm_db::PgPool, company: &str, key: &str) -> Result<Option<Value>, E> {
    Ok(records::get(db, company, "setting", key)
        .await
        .map_err(e)?
        .map(|d| d["value"].clone())
        .filter(|v| !v.is_null()))
}
async fn site_setting(db: &gtm_db::PgPool, company: &str) -> Result<String, E> {
    Ok(setting_of(db, company, "site")
        .await?
        .map_or_else(String::new, |v| js::string(&v)))
}
fn feature(f: &str) -> String {
    match f {
        "ai_overview" => "AI Overview",
        "people_also_ask" => "People also ask",
        "video" => "Video",
        "reviews" => "Reviews",
        "featured_snippet" => "Featured snippet",
        "related_searches" => "Related searches",
        "images" => "Images",
        "local_pack" => "Local pack",
        "top_stories" => "Top stories",
        "knowledge_graph" => "Knowledge panel",
        "shopping" => "Shopping",
        x => x,
    }
    .to_owned()
}
/// "1 keyword", "3 keywords".
fn plural(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}
/// `new URL(u).pathname`.
fn path_of(u: &str) -> Result<String, E> {
    url::Url::parse(u)
        .map(|x| x.path().to_owned())
        .map_err(|_| "Invalid URL".to_owned())
}

pub async fn run(ctx: &JobCtx<'_>, kind: &str) -> Result<Done, E> {
    let data = gtm_areas::outbound::providers_from_env();
    let (db, co, live) = (
        &ctx.api.db,
        ctx.company.as_str(),
        gtm_areas::outbound::wf::app_live(),
    );
    // Each job on the heap: the runner's future stays small (the debug build's stack is shallow).
    match kind {
        "search.rankCheck" => {
            Box::pin(rank_check_of(
                db,
                data.as_ref(),
                co,
                live,
                batch_of(&ctx.input).as_deref(),
            ))
            .await
        }
        "search.aiAnswers" => {
            Box::pin(ai_answers_of(
                db,
                data.as_ref(),
                co,
                live,
                batch_of(&ctx.input).as_deref(),
            ))
            .await
        }
        "search.keywordResearch" => {
            Box::pin(keyword_research(db, data.as_ref(), co, &ctx.input, live)).await
        }
        "search.gscSync" => Box::pin(gsc_sync(&ctx.api.search, co, live, chrono::Utc::now())).await,
        "search.brief" => Box::pin(super::articles::brief(ctx)).await,
        "search.draft" => Box::pin(super::articles::draft(ctx)).await,
        "search.publish" => Box::pin(super::articles::publish(ctx)).await,
        "search.readCompetitors" => {
            Box::pin(read_competitors(
                db,
                data.as_ref(),
                co,
                &ctx.input,
                live,
                Some(&ctx.id),
            ))
            .await
        }
        _ => Err(format!("No job called {kind}")),
    }
}

/// The batch an approved card priced: the records (keys) it counted. None: every record (a run
/// from the screen or the weekly schedule).
fn batch_of(input: &Value) -> Option<Vec<String>> {
    input["batch"].as_array().map(|a| {
        a.iter()
            .filter_map(|k| k.as_str().map(str::to_owned))
            .collect()
    })
}

/// Each tracked keyword's place on Google (top 100). A keyword whose read failed keeps what it had.
#[cfg(test)]
pub(crate) async fn rank_check(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    live: bool,
) -> Result<Done, E> {
    rank_check_of(db, data, company, live, None).await
}

/// `rank_check` over `batch` only (the keywords an approved card priced; added since: not checked).
pub(crate) async fn rank_check_of(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    live: bool,
    batch: Option<&[String]>,
) -> Result<Done, E> {
    let site = site_setting(db, company).await?;
    let mut tracked = records::of_kind(db, company, "tracked").await.map_err(e)?;
    if let Some(b) = batch {
        tracked.retain(|r| b.contains(&r.key));
    }
    let reads = reads(db, data, company, live).await?;
    if matches!(reads, Reads::Live(_)) && site.is_empty() && !tracked.is_empty() {
        return Err("Add your website first: the rank check looks for it on Google".into());
    }
    let (mut up, mut down, mut failed, mut usd) = (0, 0, 0, 0.);
    let mut why: Option<String> = None;
    let mut next = vec![];
    for r in &tracked {
        let k = &r.doc;
        let kw = js::tpl(&k["kw"]);
        let (pos, url, features) = match &reads {
            Reads::Recorded => sd::rank(&kw, &site).map_err(e)?,
            Reads::Live(l) => {
                let at = l.at(k["country"].as_str().unwrap_or(""))?;
                let (a, cost) = l.serp(&kw, 100, false, RANK, &at).await;
                usd += cost;
                match a {
                    Ok(b) => sd::rank_in(&b, &site),
                    Err(m) => {
                        failed += 1;
                        why.get_or_insert(m);
                        continue;
                    }
                }
            }
        };
        let old = k
            .get("pos")
            .map(|p| if p.is_null() { 0. } else { js::to_number(p) });
        let change = match (pos, old) {
            (Some(p), Some(o)) => js::round((o - p) * 10.) / 10.,
            _ => 0.,
        };
        if change > 0. {
            up += 1;
        } else if change < 0. {
            down += 1;
        }
        let mut doc: Map<String, Value> = k.as_object().cloned().unwrap_or_default();
        match pos {
            Some(p) => {
                doc.insert("pos".into(), js::jnum(p));
            }
            None => {
                doc.shift_remove("pos");
            }
        }
        doc.insert("change".into(), js::jnum(change));
        let best = match (pos, k.get("best")) {
            (Some(p), Some(b)) if !b.is_null() => Some(js::jnum(js::to_number(b).min(p))),
            (Some(p), _) => Some(js::jnum(p)),
            (None, b) => b.cloned(),
        };
        match best {
            Some(b) => {
                doc.insert("best".into(), b);
            }
            None => {
                doc.shift_remove("best");
            }
        }
        let spark = match &k["spark"] {
            v if js::truthy(v) => js::string(v),
            _ => String::new(),
        };
        let units: Vec<u16> = spark.encode_utf16().collect();
        let tail = String::from_utf16_lossy(&units[units.len().saturating_sub(7)..]);
        doc.insert("spark".into(), json!(format!("{tail}{}", level(pos))));
        let feats: Vec<String> = features.iter().map(|f| feature(f)).collect();
        let serp = if feats.is_empty() {
            k.get("serp").cloned()
        } else {
            Some(json!(feats.join(" · ")))
        };
        match serp {
            Some(s) => {
                doc.insert("serp".into(), s);
            }
            None => {
                doc.shift_remove("serp");
            }
        }
        if let Some(u) = url.filter(|u| !u.is_empty()) {
            doc.insert("page".into(), json!(path_of(&u)?));
        }
        next.push(Rec {
            key: r.key.clone(),
            sort: r.sort,
            doc: Value::Object(doc),
        });
    }
    records::put(db, company, "search", "tracked", &next, false)
        .await
        .map_err(e)?;
    if failed > 0 && failed == tracked.len() {
        return Err(couldnt(
            &format!("check any of the {failed} keywords"),
            why.as_deref(),
        ));
    }
    Ok(done(
        format!(
            "Checked {} · {up} up · {down} down{}",
            plural(tracked.len() - failed, "keyword"),
            failed_tail(failed)
        ),
        usd,
        reads.name("DataForSEO"),
    ))
}

/// Each prompt on ChatGPT, Gemini and Google's AI Overview: cited, named or not. An answer that failed keeps what the
/// prompt had for that engine.
#[cfg(test)]
pub(crate) async fn ai_answers(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    live: bool,
) -> Result<Done, E> {
    ai_answers_of(db, data, company, live, None).await
}

/// `ai_answers` over `batch` only (the prompts an approved card priced; added since: not asked).
pub(crate) async fn ai_answers_of(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    live: bool,
    batch: Option<&[String]>,
) -> Result<Done, E> {
    let site = site_setting(db, company).await?;
    let brand = match setting_of(db, company, "brand").await? {
        Some(v) => js::string(&v),
        None => site.split('.').next().unwrap_or("").to_owned(),
    };
    // The brand matched as written, whole words, any case (the app put it into a RegExp unescaped, so a brand
    // with a dot or a bracket matched other text or broke the run).
    let named_re = (!brand.is_empty())
        .then(|| {
            regex::RegexBuilder::new(&format!(r"(?-u:\b){}(?-u:\b)", regex::escape(&brand)))
                .case_insensitive(true)
                .build()
                .or_else(|_| {
                    regex::RegexBuilder::new(&format!(r"\b{}\b", regex::escape(&brand)))
                        .case_insensitive(true)
                        .build()
                })
                .map_err(|x| format!("Invalid regular expression: {x}"))
        })
        .transpose()?;
    let mut prompts = records::of_kind(db, company, "prompt").await.map_err(e)?;
    if let Some(b) = batch {
        prompts.retain(|r| b.contains(&r.key));
    }
    let reads = reads(db, data, company, live).await?;
    let at = match &reads {
        Reads::Live(l) if !prompts.is_empty() => Some(l.at("")?),
        _ => None,
    };
    let mut count = [0i64; 3];
    let (mut asked, mut failed, mut usd) = (0usize, 0usize, 0.);
    let mut why: Option<String> = None;
    let mut next = vec![];
    const ENGINES: [&str; 3] = ["chatgpt", "gemini", "overview"];
    for r in &prompts {
        let mut doc: Map<String, Value> = r.doc.as_object().cloned().unwrap_or_default();
        let text = js::trim(&js::tpl(&r.doc["p"])).to_owned();
        for (i, en) in ENGINES.iter().enumerate() {
            asked += 1;
            let a = match (&reads, &at) {
                (Reads::Recorded, _) | (_, None) => sd::ai_answer(&r.key, en).map_err(e)?,
                (Reads::Live(l), Some(at)) => {
                    let (b, cost) = if text.is_empty() {
                        (Err("the prompt is empty".to_owned()), 0.)
                    } else if *en == "overview" {
                        l.serp(&text, 10, true, AI, at).await
                    } else {
                        let ep = if *en == "chatgpt" { CHATGPT } else { GEMINI };
                        l.read(
                            ep,
                            json!({ "q": text, "country": at.upper() }),
                            0.02,
                            false,
                            AI,
                        )
                        .await
                    };
                    usd += cost;
                    match b {
                        Ok(b) if *en == "overview" => sd::parse_overview(&b),
                        Ok(b) => sd::parse_answer(&b),
                        Err(m) => {
                            failed += 1;
                            why.get_or_insert(m);
                            continue;
                        }
                    }
                }
            };
            // No site: nothing can cite it (the app matched every page against "", so all said Cited).
            let cited = !site.is_empty() && a.cites.iter().any(|u| u.contains(&site));
            let named = named_re.as_ref().is_some_and(|re| re.is_match(&a.text));
            doc.insert(
                (*en).into(),
                json!(if cited {
                    "Cited"
                } else if named {
                    "Named · 1 of 1"
                } else {
                    "Not named"
                }),
            );
            if cited || named {
                count[i] += 1;
            }
        }
        next.push(Rec {
            key: r.key.clone(),
            sort: r.sort,
            doc: Value::Object(doc),
        });
    }
    records::put(db, company, "search", "prompt", &next, false)
        .await
        .map_err(e)?;
    if failed > 0 && failed == asked {
        return Err(couldnt("get any AI answers", why.as_deref()));
    }
    let label = sd::short_ny(chrono::Utc::now().timestamp_millis());
    let weeks = records::of_kind(db, company, "named_week")
        .await
        .map_err(e)?;
    let sort = weeks.last().map_or(0, |w| w.sort) + 1;
    let week = Rec {
        key: label.clone(),
        sort,
        doc: json!({ "label": label, "chatgpt": count[0], "gemini": count[1], "overview": count[2] }),
    };
    records::put(db, company, "search", "named_week", &[week], false)
        .await
        .map_err(e)?;
    Ok(done(
        format!(
            "Asked {} on 3 engines · named in {}{}",
            plural(prompts.len(), "prompt"),
            count.iter().sum::<i64>(),
            if failed > 0 {
                format!(" · {failed} answers failed")
            } else {
                String::new()
            }
        ),
        usd,
        reads.name("AI answers"),
    ))
}

/// Keyword ideas for a seed: `(ideas, cost)`. Live: the provider's own rows, nothing added.
pub(crate) async fn keyword_ideas(reads: &Reads<'_>, seed: &str) -> Result<(Vec<Value>, f64), E> {
    match reads {
        Reads::Recorded => Ok((sd::keyword_ideas(seed).map_err(e)?, 0.)),
        Reads::Live(l) => {
            let at = l.at("")?;
            let input =
                json!({ "keyword": seed, "country": at.code, "language": at.lang, "limit": 50 });
            match l.read(IDEAS, input, 0.05, true, KW).await {
                (Ok(b), cost) => Ok((sd::parse_ideas(&b), cost)),
                (Err(m), _) => Err(couldnt("get keyword ideas", Some(&m))),
            }
        }
    }
}
/// A keyword's top results: `(results, features, cost)`.
pub(crate) async fn serp_of(
    reads: &Reads<'_>,
    kw: &str,
    action: &str,
) -> Result<(Vec<Value>, Vec<String>, f64), E> {
    match reads {
        Reads::Recorded => {
            let (items, f) = sd::serp(kw).map_err(e)?;
            Ok((items, f, 0.))
        }
        Reads::Live(l) => match l.serp(kw, 10, false, action, &l.at("")?).await {
            (Ok(b), cost) => Ok((sd::parse_serp(&b), sd::serp_features(&b), cost)),
            (Err(m), _) => Err(couldnt("read the top Google results", Some(&m))),
        },
    }
}

pub(crate) async fn keyword_research(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    input: &Value,
    live: bool,
) -> Result<Done, E> {
    let seed = js::trim(&match &input["seed"] {
        Value::Null => String::new(),
        v => js::string(v),
    })
    .to_owned();
    if seed.is_empty() {
        return Err("Say what to research".into());
    }
    let reads = reads(db, data, company, live).await?;
    let (ideas, usd) = keyword_ideas(&reads, &seed).await?;
    let recs: Vec<Rec> = ideas
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let mut doc = Map::new();
            doc.insert("id".into(), json!(format!("k{}", i + 1)));
            if let Value::Object(m) = x {
                for (k, v) in m {
                    doc.insert(k.clone(), v.clone());
                }
            }
            Rec {
                key: format!("k{}", i + 1),
                sort: i as i32,
                doc: Value::Object(doc),
            }
        })
        .collect();
    records::put(db, company, "search", "kw_research", &recs, true)
        .await
        .map_err(e)?;
    Ok(done(
        format!("{} ideas for “{seed}”", ideas.len()),
        usd,
        reads.name("DataForSEO"),
    ))
}

/// One Search Console row (`{ keys, clicks, impressions, ctr, position }`) from a report line.
fn gsc_row(l: &Value) -> Value {
    let (c, i) = (
        js::to_number(&l["clicks"]),
        js::to_number(&l["impressions"]),
    );
    json!({ "keys": [l["key"]], "clicks": l["clicks"], "impressions": l["impressions"], "ctr": if i > 0. { c / i } else { 0. }, "position": l["position"] })
}
/// Clicks a week (Monday to Sunday) from days, the last 8 weeks, labeled like the app ("Oct 12").
fn by_week(days: &[(chrono::NaiveDate, f64)]) -> Vec<Value> {
    use chrono::Datelike;
    let mut weeks: Vec<(chrono::NaiveDate, f64)> = vec![];
    for (d, c) in days {
        let wk = *d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64);
        match weeks.iter_mut().find(|(w, _)| *w == wk) {
            Some(w) => w.1 += c,
            None => weeks.push((wk, *c)),
        }
    }
    weeks.sort_by_key(|w| w.0);
    let skip = weeks.len().saturating_sub(8);
    weeks[skip..]
        .iter()
        .map(|(w, c)| json!({ "keys": [w.format("%b %-d").to_string()], "clicks": js::jnum(*c) }))
        .collect()
}
/// The company's own Search Console: queries and pages over 28 days and clicks a week over 8, from the warehouse (what
/// its sync already read), else one read on its own connection. Both free. `Err`: not connected.
async fn gsc_own(
    s: &gtm_areas::search::Search,
    company: &str,
    site: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<(Vec<Value>, Vec<Value>, Vec<Value>), E> {
    use gtm_areas::search::{gsc, gsc_report as gr};
    let lines = |v: &Value, k: &str| -> Vec<Value> {
        v[k].as_array()
            .map(|a| a.iter().map(gsc_row).collect())
            .unwrap_or_default()
    };
    if let Some((v, _)) = gr::warehouse_report(s, company, "28d", now)
        .await
        .map_err(e)?
    {
        let end = v["end"].as_str().unwrap_or_default().to_owned();
        let days: Vec<(chrono::NaiveDate, f64)> = sqlx::query_as(
            "select day, coalesce(sum(value), 0)::float8 from wh.metrics_daily where company_id::text = $1 and source = 'search_console'
               and dims_key = '' and metric = 'clicks' and day > $2::date - 56 and day <= $2::date group by day",
        )
        .bind(company)
        .bind(&end)
        .fetch_all(&s.db)
        .await
        .map_err(e)?;
        return Ok((lines(&v, "queries"), lines(&v, "pages"), by_week(&days)));
    }
    let domain = if site.is_empty() {
        gtm_areas::wh::site_of(&s.db, company).await
    } else {
        site.to_owned()
    };
    let prop = match gsc::property_for(s, company, &domain).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            return Err(format!(
                "No Search Console property matches {} · pick one on Connections",
                if domain.is_empty() {
                    "your website"
                } else {
                    &domain
                }
            ));
        }
        Err(x) if x.code == "not_connected" || x.code == "not_configured" => {
            return Err(CONNECT_GSC.into());
        }
        Err(x) => return Err(x.message),
    };
    let v = gr::report(s, company, &prop.site_url, "28d", now)
        .await
        .map_err(|x| x.message)?;
    let end = gsc::last_day(now);
    let days = gsc::query(
        s,
        company,
        &prop.site_url,
        end - chrono::Duration::days(55),
        end,
        &["date"],
        100,
        &[],
        false,
    )
    .await
    .map_err(|x| x.message)?;
    let days: Vec<(chrono::NaiveDate, f64)> = days
        .iter()
        .filter_map(|r| {
            chrono::NaiveDate::parse_from_str(r.keys.first()?, "%Y-%m-%d")
                .ok()
                .map(|d| (d, r.clicks))
        })
        .collect();
    Ok((lines(&v, "queries"), lines(&v, "pages"), by_week(&days)))
}

pub(crate) async fn gsc_sync(
    s: &gtm_areas::search::Search,
    company: &str,
    live: bool,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Done, E> {
    let db = &s.db;
    let recorded = gtm_areas::b::frame_company::stand_in_ok(company, live);
    let (qs, ps, ws) = if recorded {
        (
            sd::gsc_report("queries").map_err(e)?.0,
            sd::gsc_report("pages").map_err(e)?.0,
            sd::gsc_report("weeks").map_err(e)?.0,
        )
    } else {
        gsc_own(s, company, &site_setting(db, company).await?, now).await?
    };
    let old: Vec<(String, f64)> = records::of_kind(db, company, "gsc_query")
        .await
        .map_err(e)?
        .iter()
        .map(|r| (js::tpl(&r.doc["q"]), js::to_number(&r.doc["pos"])))
        .collect();
    let key0 = |r: &Value| js::tpl(&r["keys"][0]);
    let tenth = |x: f64| js::round(x * 10.) / 10.;
    let queries: Vec<Rec> = qs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let q = key0(r);
            let pos = tenth(js::to_number(&r["position"]));
            let d = old.iter().rev().find(|(k, _)| *k == q).map_or(0., |(_, o)| js::round(o - pos));
            Rec {
                key: format!("q{}", i + 1),
                sort: i as i32,
                doc: json!({
                    "id": format!("q{}", i + 1), "q": q, "clicks": r["clicks"], "imp": r["impressions"],
                    "ctr": format!("{}%", js::to_fixed(js::to_number(&r["ctr"]) * 100., 1)), "pos": js::jnum(pos), "d": js::jnum(d),
                }),
            }
        })
        .collect();
    records::put(db, company, "search", "gsc_query", &queries, true)
        .await
        .map_err(e)?;
    let pages: Vec<Rec> = ps
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let k = key0(r);
            Rec {
                key: format!("g{}", i + 1),
                sort: i as i32,
                doc: json!({
                    "id": format!("g{}", i + 1), "url": path_of(&k).unwrap_or(k), "clicks": r["clicks"], "imp": r["impressions"],
                    "pos": js::jnum(tenth(js::to_number(&r["position"]))), "d": 0,
                }),
            }
        })
        .collect();
    records::put(db, company, "search", "gsc_page", &pages, true)
        .await
        .map_err(e)?;
    let weeks: Vec<Rec> = ws
        .iter()
        .enumerate()
        .map(|(i, r)| Rec {
            key: key0(r),
            sort: i as i32,
            doc: json!({ "label": key0(r), "clicks": r["clicks"] }),
        })
        .collect();
    records::put(db, company, "search", "clicks_week", &weeks, true)
        .await
        .map_err(e)?;
    Ok(done(
        format!("Search Console: {} queries, {} pages", qs.len(), ps.len()),
        0.,
        if recorded {
            "Recorded answers"
        } else {
            "Search Console"
        },
    ))
}

// ---- the watched competitors' numbers ------------------------------------------------------------------------------

/// The Serpstat ranked-keywords request for a site in the company's market: its top 200 by traffic.
fn ranked_input(domain: &str, se: &str) -> Value {
    json!({ "method": "SerpstatDomainProcedure.getDomainKeywords", "id": "1",
        "params": { "domain": domain, "se": se, "size": 200, "sort": { "traff": "desc" }, "withIntents": true } })
}
/// One site's search numbers: its ranked keywords and its backlinks summary, both needed. `(numbers, cost)`.
async fn competitor_numbers(l: &Live<'_>, domain: &str) -> (Result<Value, String>, f64) {
    let at = match l.at("") {
        Ok(p) => p,
        Err(m) => return (Err(m), 0.),
    };
    let (kw, c1) = l
        .read(RANKED, ranked_input(domain, &at.se()), 0.2, false, COMP)
        .await;
    let kw = match kw {
        Ok(v) => v,
        Err(m) => return (Err(m), c1),
    };
    let (bl, c2) = l
        .read(LINKS, json!({ "target": domain }), 0.05, false, COMP)
        .await;
    (
        bl.map(|bl| sd::competitor_numbers(domain, &kw, &bl)),
        c1 + c2,
    )
}

pub(crate) async fn read_competitors(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    input: &Value,
    live: bool,
    job: Option<&str>,
) -> Result<Done, E> {
    let save = |p: Value| async move {
        if let Some(id) = job {
            sqlx::query("update jobs set progress = progress || $2::jsonb where id = $1::uuid")
                .bind(id)
                .bind(p)
                .execute(db)
                .await
                .map_err(e)?;
        }
        Ok::<(), E>(())
    };
    let want: Option<Vec<String>> = input["domains"]
        .as_array()
        .filter(|a| !a.is_empty())
        .map(|a| a.iter().map(js::string).collect());
    let list: Vec<String> = match &want {
        Some(w) => sqlx::query_scalar("select domain from wh.competitors where company_id = $1::uuid and domain = any($2) order by sort")
            .bind(company)
            .bind(w)
            .fetch_all(db)
            .await,
        None => sqlx::query_scalar("select domain from wh.competitors where company_id = $1::uuid and watch order by sort")
            .bind(company)
            .fetch_all(db)
            .await,
    }
    .map_err(e)?;
    let total = list.len();
    let reads = reads(db, data, company, live).await?;
    let (mut failed, mut usd) = (0, 0.);
    let mut why: Option<String> = None;
    save(json!({ "done": 0, "total": total })).await?;
    let mut got: Vec<(String, bool, Value)> = vec![];
    for (i, domain) in list.iter().enumerate() {
        let o = match &reads {
            Reads::Recorded => sd::competitor_overview(domain).map_err(e),
            Reads::Live(l) => {
                let (o, cost) = competitor_numbers(l, domain).await;
                usd += cost;
                o
            }
        };
        match o {
            Ok(o) => got.push((domain.clone(), true, o)),
            Err(m) => {
                failed += 1;
                why.get_or_insert(m);
                got.push((domain.clone(), false, Value::Null));
            }
        }
        save(json!({ "done": i + 1, "total": total })).await?;
    }
    // One statement for every site: one summary refresh and one "changed" signal for open pages.
    if !got.is_empty() {
        let int = |v: &Value| v.as_f64().map(|x| x as i32);
        sqlx::query("update wh.competitors c set traffic = case when g.ok then g.traffic else c.traffic end, keywords = case when g.ok then g.keywords else c.keywords end,
            links = case when g.ok then coalesce(g.links, c.links) else c.links end, dr = case when g.ok then coalesce(g.dr, c.dr) else c.dr end,
            read_at = now(), failed = not g.ok, updated_at = now()
          from unnest($2::text[], $3::boolean[], $4::int[], $5::int[], $6::int[], $7::int[]) as g(domain, ok, traffic, keywords, links, dr)
          where c.company_id = $1::uuid and c.domain = g.domain")
            .bind(company)
            .bind(got.iter().map(|g| g.0.clone()).collect::<Vec<_>>())
            .bind(got.iter().map(|g| g.1).collect::<Vec<_>>())
            .bind(got.iter().map(|g| int(&g.2["traffic"])).collect::<Vec<_>>())
            .bind(got.iter().map(|g| int(&g.2["keywords"])).collect::<Vec<_>>())
            .bind(got.iter().map(|g| int(&g.2["links"])).collect::<Vec<_>>())
            .bind(got.iter().map(|g| int(&g.2["dr"])).collect::<Vec<_>>())
            .execute(db)
            .await
            .map_err(e)?;
    }
    if total > 0 && failed == total {
        return Err(match (&reads, why) {
            (Reads::Live(_), Some(w)) => {
                couldnt(&format!("read any of the {total} sites"), Some(&w))
            }
            _ => format!("Couldn't read any of the {total} sites"),
        });
    }
    Ok(done(
        format!(
            "Read {} of {total} competitors{}",
            total - failed,
            failed_tail(failed)
        ),
        usd,
        reads.name("Serpstat + backlinks"),
    ))
}

#[cfg(test)]
#[path = "../../tests_search_reads.rs"]
mod tests_search_reads;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spark_levels_and_words_match_the_app() {
        assert_eq!(level(None), '▁');
        assert_eq!(level(Some(1.)), '▇');
        assert_eq!(level(Some(13.)), '▅');
        assert_eq!(level(Some(80.)), '▁');
    }
}
