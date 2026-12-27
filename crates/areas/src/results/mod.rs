//! Results: the warehouse as one screen (Node `pipeline/wh/results.ts` + `lib/results.ts` + `lib/gsc-window.ts`).
//! Slim rows are read behind the company wall (`wh_reader`, row-level security), then turned into tiles, deals by
//! source and weekly series. Exact sums, no estimates, no outside calls.

use crate::toolkit::js::{jnum, round};
use chrono::{Duration, NaiveDate};
use serde_json::{Map, Value, json};
use sqlx::{Executor, PgPool};

/// The ranges the API accepts (the app's RANGE_DAYS; the screen offers 30d/90d/12m).
pub const RANGES: [&str; 5] = ["7d", "28d", "30d", "90d", "12m"];
/// Things that mean "this account was on the site or clicked an ad".
const VISIT_KINDS: [&str; 4] = ["visit", "page_view", "ad_click", "click"];
pub const NOT_RECORDED: &str = "Not recorded";

fn range_days(r: &str) -> i64 {
    match r {
        "7d" => 7,
        "28d" => 28,
        "30d" => 30,
        "12m" => 365,
        _ => 90,
    }
}

pub struct DayRow {
    pub day: String,
    pub source: String,
    pub metric: String,
    pub channel: Option<String>,
    pub value: f64,
}
pub struct DealRow {
    pub created: Option<String>,
    pub closed: Option<String>,
    pub won: Option<bool>,
    pub amount: Option<f64>,
    pub currency: Option<String>,
    pub heard: Option<String>,
    pub visited: bool,
}
pub struct SourceRow {
    pub source: String,
    pub status: String,
    pub last_sync: Option<String>,
    pub error: Option<String>,
    pub currency: Option<String>,
}
pub struct Input {
    pub days: Vec<DayRow>,
    pub deals: Vec<DealRow>,
    pub sources: Vec<SourceRow>,
    pub ad_currency: Option<String>,
    pub has_visits: bool,
    pub search_end: Option<String>,
}

fn d(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
fn iso(x: NaiveDate) -> String {
    x.format("%Y-%m-%d").to_string()
}

pub struct Window {
    pub start: String,
    pub end: String,
    pub prev_start: String,
    pub prev_end: String,
    pub chart_start: String,
    pub weeks: usize,
    pub from: String,
}

/// Through yesterday (UTC), and the same number of days before it.
pub fn window_of(range: &str, today: NaiveDate) -> Window {
    let n = range_days(range);
    let e = today - Duration::days(1);
    let s = e - Duration::days(n - 1);
    let pe = s - Duration::days(1);
    let ps = pe - Duration::days(n - 1);
    let weeks = if range == "12m" { 52 } else { (n + 6) / 7 };
    let cs = e - Duration::days(weeks * 7 - 1);
    Window {
        start: iso(s),
        end: iso(e),
        prev_start: iso(ps),
        prev_end: iso(pe),
        chart_start: iso(cs),
        weeks: weeks as usize,
        from: iso(ps.min(cs)),
    }
}

/// Search Console's window (Node `gscWindow`): N days ending Pacific yesterday, or on the last synced day if earlier.
fn gsc_window(days: i64, pacific_today: NaiveDate, last: &str) -> (String, String, String, String) {
    let mut end = pacific_today - Duration::days(1);
    if let Some(l) = d(last)
        && l < end
    {
        end = l;
    }
    let start = end - Duration::days(days - 1);
    let b_end = start - Duration::days(1);
    let b_start = b_end - Duration::days(days - 1);
    (iso(start), iso(end), iso(b_start), iso(b_end))
}

pub fn pacific_today(now: chrono::DateTime<chrono::Utc>) -> NaiveDate {
    let ts = jiff::Timestamp::from_millisecond(now.timestamp_millis())
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let tz = jiff::tz::TimeZone::get("America/Los_Angeles").unwrap_or(jiff::tz::TimeZone::UTC);
    let offset = i64::from(tz.to_offset(ts).seconds());
    (now + Duration::seconds(offset)).date_naive()
}

#[derive(Clone, Copy, Default)]
struct Pair {
    now: f64,
    before: f64,
}
impl Pair {
    fn add(self, b: Pair) -> Pair {
        Pair {
            now: self.now + b.now,
            before: self.before + b.before,
        }
    }
    fn json(self) -> Value {
        json!({ "now": jnum(self.now), "before": jnum(self.before) })
    }
}

struct Week {
    start: String,
    sessions: Vec<(String, f64)>,
    google: f64,
    bing: f64,
    linkedin: f64,
    meta: f64,
    gads: f64,
    created_value: f64,
    won_value: f64,
}

fn bump(v: &mut Vec<(String, f64)>, k: &str, by: f64) {
    match v.iter_mut().find(|x| x.0 == k) {
        Some(x) => x.1 += by,
        None => v.push((k.to_owned(), by)),
    }
}

/// `a.localeCompare(b)`, close enough for names: case-insensitive first, then as written.
fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| b.cmp(a))
}

const CRM_SOURCES: [(&str, &str, &str); 3] = [
    ("zoho_crm", "Zoho CRM", "zoho-crm"),
    ("hubspot", "HubSpot", "hubspot"),
    ("salesforce", "Salesforce", "salesforce"),
];
const SRC: [(&str, &str, &str, &str); 6] = [
    (
        "analytics",
        "google_analytics",
        "Google Analytics",
        "analytics",
    ),
    (
        "search_console",
        "search_console",
        "Search Console",
        "search-console",
    ),
    ("bing", "bing_webmaster", "Bing", "bing-webmaster"),
    (
        "linkedin_ads",
        "linkedin_ads",
        "LinkedIn Ads",
        "linkedin-ads",
    ),
    ("meta_ads", "meta_ads", "Meta Ads", "meta-ads"),
    ("google_ads", "google_ads", "Google Ads", "google-ads"),
];

pub fn build(input: &Input, range: &str, today: NaiveDate, pacific: NaiveDate) -> Value {
    let w = window_of(range, today);
    let in_now = |x: Option<&str>| x.is_some_and(|x| x >= w.start.as_str() && x <= w.end.as_str());
    let in_prev =
        |x: Option<&str>| x.is_some_and(|x| x >= w.prev_start.as_str() && x <= w.prev_end.as_str());
    let sw = input
        .search_end
        .as_deref()
        .filter(|e| *e < w.end.as_str())
        .map(|e| gsc_window(range_days(range), pacific, e));
    let in_search = |x: Option<&str>| match &sw {
        Some((s, e, _, _)) => x.is_some_and(|x| x >= s.as_str() && x <= e.as_str()),
        None => in_now(x),
    };
    let in_search_prev = |x: Option<&str>| match &sw {
        Some((_, _, s, e)) => x.is_some_and(|x| x >= s.as_str() && x <= e.as_str()),
        None => in_prev(x),
    };
    let by = |src: &str| input.sources.iter().find(|s| s.source == src);
    let state = |src: Option<&str>, name: &str, href: &str| {
        let r = src.and_then(by);
        json!({
            "on": r.is_some(),
            "loading": r.is_some_and(|r| r.status == "loading_history" || r.status == "new"),
            "failing": r.filter(|r| r.status == "failing").map(|r| r.error.clone().filter(|e| !e.is_empty()).unwrap_or_else(|| "Sync failing".into())),
            "name": name, "href": format!("/connections#{href}"), "lastSync": r.and_then(|r| r.last_sync.clone()),
        })
    };
    let crm_src = CRM_SOURCES.iter().find(|c| by(c.0).is_some());
    let mut sources = Map::new();
    sources.insert(
        "crm".into(),
        state(
            crm_src.map(|c| c.0),
            crm_src.map_or("CRM", |c| c.1),
            crm_src.map_or("zoho-crm", |c| c.2),
        ),
    );
    for (k, src, name, href) in SRC {
        sources.insert(k.into(), state(Some(src), name, href));
    }
    let on = |k: &str| sources[k]["on"] == true;

    let chart_start = d(&w.chart_start).expect("window date");
    let mut weeks: Vec<Week> = (0..w.weeks)
        .map(|i| Week {
            start: iso(chart_start + Duration::days(i as i64 * 7)),
            sessions: vec![],
            google: 0.,
            bing: 0.,
            linkedin: 0.,
            meta: 0.,
            gads: 0.,
            created_value: 0.,
            won_value: 0.,
        })
        .collect();
    let week_of = |x: &str| -> Option<usize> {
        if x < w.chart_start.as_str() || x > w.end.as_str() {
            return None;
        }
        let i = (d(x)? - chart_start).num_days().div_euclid(7) as usize;
        (i < w.weeks).then_some(i)
    };
    let mut tot: Vec<(String, Pair)> = vec![];
    let mut chan_total: Vec<(String, f64)> = vec![];
    for r in &input.days {
        if by(&r.source).is_none() {
            continue;
        }
        let v = if r.value.is_finite() { r.value } else { 0. };
        if r.channel.is_none() {
            let k = format!("{}:{}", r.source, r.metric);
            let (now, before) = if r.source == "search_console" {
                (in_search(Some(&r.day)), in_search_prev(Some(&r.day)))
            } else {
                (in_now(Some(&r.day)), in_prev(Some(&r.day)))
            };
            let p = match tot.iter_mut().find(|x| x.0 == k) {
                Some(x) => &mut x.1,
                None => {
                    tot.push((k, Pair::default()));
                    &mut tot.last_mut().expect("pushed").1
                }
            };
            if now {
                p.now += v;
            } else if before {
                p.before += v;
            }
        }
        let Some(i) = week_of(&r.day) else { continue };
        let wk = &mut weeks[i];
        match (r.source.as_str(), r.metric.as_str(), &r.channel) {
            ("google_analytics", "sessions", Some(c)) => {
                bump(&mut wk.sessions, c, v);
                if in_now(Some(&r.day)) {
                    bump(&mut chan_total, c, v);
                }
            }
            ("search_console", "clicks", None) => wk.google += v,
            ("bing_webmaster", "clicks", None) => wk.bing += v,
            ("linkedin_ads", "spend", None) => wk.linkedin += v,
            ("meta_ads", "spend", None) => wk.meta += v,
            ("google_ads", "spend", None) => wk.gads += v,
            _ => {}
        }
    }
    let t = |src: &str, m: &str| {
        tot.iter()
            .find(|x| x.0 == format!("{src}:{m}"))
            .map_or(Pair::default(), |x| x.1)
    };
    let mut ranked = chan_total.clone();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let ranked: Vec<String> = ranked.into_iter().map(|x| x.0).collect();
    if ranked.len() > 5 {
        let keep = &ranked[..5];
        for wk in &mut weeks {
            let mut o = vec![];
            let mut other = 0.;
            for (c, v) in &wk.sessions {
                if keep.contains(c) {
                    o.push((c.clone(), *v));
                } else {
                    other += v;
                }
            }
            if other != 0. {
                o.push(("Other".into(), other));
            }
            wk.sessions = o;
        }
    }
    let mut channels: Vec<String> = ranked.iter().take(5).cloned().collect();
    if ranked.len() > 5 {
        channels.push("Other".into());
    }

    // Deals: money in the main currency only (others counted, not added); counts include every deal.
    let mut crm = Value::Null;
    if on("crm") {
        let mut cur_count: Vec<(String, f64)> = vec![];
        for x in &input.deals {
            if let Some(c) = &x.currency
                && !c.is_empty()
                && (in_now(x.created.as_deref())
                    || in_prev(x.created.as_deref())
                    || in_now(x.closed.as_deref())
                    || in_prev(x.closed.as_deref()))
            {
                bump(&mut cur_count, c, 1.);
            }
        }
        cur_count.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| locale_cmp(&a.0, &b.0))
        });
        let currency = cur_count.first().map(|x| x.0.clone());
        let money = |x: &DealRow| {
            let same = match (&x.currency, &currency) {
                (Some(c), Some(m)) if !c.is_empty() => c == m,
                _ => true,
            };
            if same {
                x.amount.filter(|a| a.is_finite()).unwrap_or(0.)
            } else {
                0.
            }
        };
        let (mut created, mut created_value, mut won, mut won_value, mut lost) = (
            Pair::default(),
            Pair::default(),
            Pair::default(),
            Pair::default(),
            Pair::default(),
        );
        // key → (created, createdValue, won, wonValue, lost, names)
        struct Row {
            key: String,
            created: f64,
            created_value: f64,
            won: f64,
            won_value: f64,
            lost: f64,
            names: Vec<(String, f64)>,
        }
        let mut rows: Vec<Row> = vec![];
        let mut other = 0;
        let (mut v_won, mut v_won_value, mut v_created) = (0., 0., 0.);
        for x in &input.deals {
            let (cr, cl) = (x.created.as_deref(), x.closed.as_deref());
            let created_now = in_now(cr);
            let won_now = x.won == Some(true) && in_now(cl);
            let lost_now = x.won == Some(false) && in_now(cl);
            if created_now {
                created.now += 1.;
                created_value.now += money(x);
            } else if in_prev(cr) {
                created.before += 1.;
                created_value.before += money(x);
            }
            if won_now {
                won.now += 1.;
                won_value.now += money(x);
            } else if x.won == Some(true) && in_prev(cl) {
                won.before += 1.;
                won_value.before += money(x);
            }
            if lost_now {
                lost.now += 1.;
            } else if x.won == Some(false) && in_prev(cl) {
                lost.before += 1.;
            }
            if !created_now && !won_now && !lost_now {
                continue;
            }
            if let (Some(c), Some(m)) = (&x.currency, &currency)
                && !c.is_empty()
                && c != m
            {
                other += 1;
            }
            if x.visited {
                if created_now {
                    v_created += 1.;
                }
                if won_now {
                    v_won += 1.;
                    v_won_value += money(x);
                }
            }
            let name = x
                .heard
                .as_deref()
                .map(str::trim)
                .filter(|h| !h.is_empty())
                .unwrap_or(NOT_RECORDED)
                .to_owned();
            let key = name.to_lowercase();
            let i = match rows.iter().position(|r| r.key == key) {
                Some(i) => i,
                None => {
                    rows.push(Row {
                        key,
                        created: 0.,
                        created_value: 0.,
                        won: 0.,
                        won_value: 0.,
                        lost: 0.,
                        names: vec![],
                    });
                    rows.len() - 1
                }
            };
            let r = &mut rows[i];
            bump(&mut r.names, &name, 1.);
            if created_now {
                r.created += 1.;
                r.created_value += money(x);
            }
            if won_now {
                r.won += 1.;
                r.won_value += money(x);
            }
            if lost_now {
                r.lost += 1.;
            }
        }
        for x in &input.deals {
            if let Some(i) = x.created.as_deref().and_then(week_of) {
                weeks[i].created_value += money(x);
            }
            if x.won == Some(true)
                && let Some(i) = x.closed.as_deref().and_then(week_of)
            {
                weeks[i].won_value += money(x);
            }
        }
        let lower = |v: &str| i32::from(v == v.to_lowercase());
        let mut by_source: Vec<(String, Row)> = rows
            .into_iter()
            .map(|mut r| {
                r.names.sort_by(|a, b| {
                    b.1.partial_cmp(&a.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| lower(&a.0).cmp(&lower(&b.0)))
                        .then_with(|| locale_cmp(&a.0, &b.0))
                });
                (r.names[0].0.clone(), r)
            })
            .collect();
        by_source.sort_by(|a, b| {
            i32::from(a.0 == NOT_RECORDED)
                .cmp(&i32::from(b.0 == NOT_RECORDED))
                .then_with(|| {
                    b.1.won_value
                        .partial_cmp(&a.1.won_value)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| {
                    b.1.created_value
                        .partial_cmp(&a.1.created_value)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| locale_cmp(&a.0, &b.0))
        });
        let by_source: Vec<Value> = by_source
            .into_iter()
            .map(|(source, r)| {
                json!({ "source": source, "created": jnum(r.created), "createdValue": jnum(r.created_value), "won": jnum(r.won), "wonValue": jnum(r.won_value), "lost": jnum(r.lost) })
            })
            .collect();
        crm = json!({
            "currency": currency, "otherCurrency": other, "created": created.json(), "createdValue": created_value.json(), "won": won.json(),
            "wonValue": won_value.json(), "lost": lost.json(), "bySource": by_source,
            "visited": if input.has_visits { json!({ "won": jnum(v_won), "wonValue": jnum(v_won_value), "created": jnum(v_created) }) } else { Value::Null },
        });
    }

    let r2 = |v: f64| round(v * 100.) / 100.;
    let spend_on = on("linkedin_ads") || on("meta_ads") || on("google_ads");
    let pick = |k: &str, m: &str| if on(k) { t(k, m) } else { Pair::default() };
    let (li, me, ga) = (
        pick("linkedin_ads", "spend"),
        pick("meta_ads", "spend"),
        pick("google_ads", "spend"),
    );
    let ad_currency = if on("linkedin_ads") {
        input.ad_currency.clone()
    } else if on("google_ads") {
        by("google_ads").and_then(|s| s.currency.clone())
    } else {
        by("meta_ads").and_then(|s| s.currency.clone())
    };
    let clicks = pick("linkedin_ads", "clicks").now
        + pick("meta_ads", "clicks").now
        + pick("google_ads", "clicks").now;
    let spend = if spend_on {
        let total = li.add(me).add(ga);
        json!({ "currency": ad_currency, "total": { "now": jnum(r2(total.now)), "before": jnum(r2(total.before)) },
            "linkedin": jnum(r2(li.now)), "meta": jnum(r2(me.now)), "gads": jnum(r2(ga.now)), "clicks": jnum(clicks) })
    } else {
        Value::Null
    };
    let web = if on("analytics") {
        json!({ "sessions": t("google_analytics", "sessions").json(), "keyEvents": t("google_analytics", "key_events").json(), "channels": channels })
    } else {
        Value::Null
    };
    let (g, b) = (on("search_console"), on("bing"));
    let search = if g || b {
        let gp = |m: &str| {
            if g {
                t("search_console", m)
            } else {
                Pair::default()
            }
        };
        let bp = |m: &str| {
            if b {
                t("bing_webmaster", m)
            } else {
                Pair::default()
            }
        };
        let mut s = json!({ "clicks": gp("clicks").add(bp("clicks")).json(), "impressions": gp("impressions").add(bp("impressions")).json(),
            "google": jnum(gp("clicks").now), "bing": jnum(bp("clicks").now) });
        if let (true, Some((st, en, _, _))) = (g, &sw) {
            s["start"] = json!(st);
            s["end"] = json!(en);
        }
        s
    } else {
        Value::Null
    };
    let comparable = !crm.is_null()
        && !spend.is_null()
        && crm["currency"].as_str().unwrap_or("") == spend["currency"].as_str().unwrap_or("");
    let weeks: Vec<Value> = weeks
        .into_iter()
        .map(|wk| {
            let sessions: Map<String, Value> = wk.sessions.into_iter().map(|(k, v)| (k, jnum(v))).collect();
            json!({ "start": wk.start, "sessions": sessions, "google": jnum(wk.google), "bing": jnum(wk.bing), "linkedin": jnum(r2(wk.linkedin)),
                "meta": jnum(r2(wk.meta)), "gads": jnum(r2(wk.gads)), "createdValue": jnum(wk.created_value), "wonValue": jnum(wk.won_value) })
        })
        .collect();
    json!({ "range": range, "start": w.start, "end": w.end, "prevStart": w.prev_start, "prevEnd": w.prev_end, "sources": sources,
        "crm": crm, "spend": spend, "web": web, "search": search, "comparable": comparable, "weeks": weeks })
}

type SourceTuple = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);
type DayTuple = (String, String, String, Option<String>, Option<f64>);
type DealTuple = (
    Option<String>,
    Option<String>,
    Option<bool>,
    Option<f64>,
    Option<String>,
    Option<String>,
    Option<bool>,
);

/// Read the warehouse for one company (behind its wall) and build the screen.
pub async fn results_for(
    db: &PgPool,
    company: &str,
    range: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Value, sqlx::Error> {
    let today = now.date_naive();
    let w = window_of(range, today);
    let ad_currency: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "select currency from abm_linkedin where company_id::text = $1",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .flatten();
    let mut tx = db.begin().await?;
    tx.execute("set local role wh_reader").await?;
    sqlx::query("select set_config('app.company_id', $1, true)")
        .bind(company)
        .execute(&mut *tx)
        .await?;
    let sources: Vec<SourceTuple> =
        sqlx::query_as("select source, status, last_sync_at::text, last_error, cursor->>'currency' from wh.sources where enabled")
            .fetch_all(&mut *tx)
            .await?;
    let from = iso(d(&w.from).expect("date") - Duration::days(10));
    let days: Vec<DayTuple> = sqlx::query_as(
        "select day::text, source, metric, dims->>'channel', sum(value)::float8
           from wh.metrics_daily
          where day between $1::date and $2::date and (
            (source = 'google_analytics' and ((dims_key = '' and metric in ('sessions', 'key_events')) or (metric = 'sessions' and dims ? 'channel')))
            or (source in ('search_console', 'bing_webmaster') and dims_key = '' and metric in ('clicks', 'impressions'))
            or (source in ('linkedin_ads', 'meta_ads', 'google_ads') and metric in ('spend', 'clicks')))
          group by 1, 2, 3, 4",
    )
    .bind(&from)
    .bind(&w.end)
    .fetch_all(&mut *tx)
    .await?;
    let search_end: Option<String> = sqlx::query_scalar("select max(day)::text from wh.metrics_daily where source = 'search_console' and dims_key = ''")
        .fetch_one(&mut *tx)
        .await?;
    let kinds: Vec<String> = VISIT_KINDS.iter().map(|s| (*s).to_owned()).collect();
    let has_visits: bool = sqlx::query_scalar("select exists (select 1 from wh.events where account_id is not null and kind = any($1::text[]))")
        .bind(&kinds)
        .fetch_one(&mut *tx)
        .await?;
    let deals: Vec<DealTuple> = sqlx::query_as(
        "select (d.created_at at time zone 'UTC')::date::text, (d.closed_at at time zone 'UTC')::date::text,
            d.won, d.amount::float8, d.currency, d.heard_about,
            ($3 and d.account_id is not null and exists (select 1 from wh.events e where e.account_id = d.account_id and e.kind = any($4::text[]) and e.at <= coalesce(d.created_at, now())))
          from wh.deals d
         where (d.created_at at time zone 'UTC')::date between $1::date and $2::date or (d.closed_at at time zone 'UTC')::date between $1::date and $2::date",
    )
    .bind(&w.from)
    .bind(&w.end)
    .bind(has_visits)
    .bind(&kinds)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let input = Input {
        sources: sources
            .into_iter()
            .map(|(source, status, last_sync, error, currency)| SourceRow {
                source,
                status,
                last_sync,
                error,
                currency,
            })
            .collect(),
        days: days
            .into_iter()
            .map(|(day, source, metric, channel, value)| DayRow {
                day,
                source,
                metric,
                channel,
                value: value.unwrap_or(0.),
            })
            .collect(),
        deals: deals
            .into_iter()
            .map(
                |(created, closed, won, amount, currency, heard, visited)| DealRow {
                    created,
                    closed,
                    won,
                    amount,
                    currency,
                    heard,
                    visited: visited.unwrap_or(false),
                },
            )
            .collect(),
        ad_currency,
        has_visits,
        search_end,
    };
    Ok(build(&input, range, today, pacific_today(now)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows() {
        let w = window_of("30d", NaiveDate::from_ymd_opt(2026, 12, 18).expect("d"));
        assert_eq!(
            (
                w.start.as_str(),
                w.end.as_str(),
                w.prev_start.as_str(),
                w.prev_end.as_str(),
                w.weeks
            ),
            ("2026-11-18", "2026-12-17", "2026-10-19", "2026-11-17", 5)
        );
        assert_eq!(
            (w.chart_start.as_str(), w.from.as_str()),
            ("2026-11-13", "2026-10-19")
        );
        let w = window_of("12m", NaiveDate::from_ymd_opt(2026, 12, 18).expect("d"));
        assert_eq!((w.weeks, w.chart_start.as_str()), (52, "2025-12-19"));
    }

    #[test]
    fn builds_tiles_deals_and_weeks() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("d");
        let src = |s: &str| SourceRow {
            source: s.into(),
            status: "ok".into(),
            last_sync: None,
            error: None,
            currency: None,
        };
        let day = |d: &str, s: &str, m: &str, c: Option<&str>, v: f64| DayRow {
            day: d.into(),
            source: s.into(),
            metric: m.into(),
            channel: c.map(Into::into),
            value: v,
        };
        let deal = |cr: &str, cl: Option<&str>, won: Option<bool>, amt: f64, heard: &str| DealRow {
            created: Some(cr.into()),
            closed: cl.map(Into::into),
            won,
            amount: Some(amt),
            currency: Some("USD".into()),
            heard: Some(heard.into()),
            visited: false,
        };
        let input = Input {
            sources: vec![src("hubspot"), src("google_analytics"), src("linkedin_ads")],
            days: vec![
                day("2026-12-10", "google_analytics", "sessions", None, 100.),
                day("2026-11-01", "google_analytics", "sessions", None, 50.),
                day(
                    "2026-12-10",
                    "google_analytics",
                    "sessions",
                    Some("Organic Search"),
                    70.,
                ),
                day("2026-12-10", "linkedin_ads", "spend", None, 12.345),
                day("2026-12-10", "meta_ads", "spend", None, 999.),
            ],
            deals: vec![
                deal(
                    "2026-12-01",
                    Some("2026-12-05"),
                    Some(true),
                    5000.,
                    "google search",
                ),
                deal("2026-12-02", None, None, 1000., "Google search"),
                deal("2026-12-03", None, None, 10., ""),
            ],
            ad_currency: Some("USD".into()),
            has_visits: false,
            search_end: None,
        };
        let v = build(&input, "30d", today, today);
        assert_eq!(v["web"]["sessions"], json!({ "now": 100, "before": 50 }));
        assert_eq!(v["web"]["channels"], json!(["Organic Search"]));
        assert_eq!(
            v["spend"]["total"]["now"],
            json!(12.35),
            "Meta is off, so its rows stay out"
        );
        assert_eq!(v["crm"]["created"]["now"], 3);
        assert_eq!(v["crm"]["wonValue"]["now"], 5000);
        assert_eq!(
            v["crm"]["bySource"][0]["source"], "Google search",
            "ties go to the capitalized spelling"
        );
        assert_eq!(v["crm"]["bySource"][1]["source"], NOT_RECORDED);
        assert_eq!(v["comparable"], true);
        assert_eq!(v["sources"]["crm"]["name"], "HubSpot");
        assert_eq!(v["weeks"].as_array().map(Vec::len), Some(5));
        assert_eq!(v["search"], Value::Null);
    }
}
