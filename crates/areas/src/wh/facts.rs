//! Warehouse facts for AI CMO and Ask AI (Node `pipeline/wh/facts.ts`): our exact numbers in plain lines; the AI
//! explains them and never invents figures. Everything is read behind the company wall. A source that isn't connected
//! says so ("Connect Zoho CRM to see this"), so the AI never guesses.

use super::store::wall;
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct FactSection {
    /// crm | search | linkedin_ads | analytics | meta_ads | bing | google_ads
    pub key: &'static str,
    pub label: String,
    pub connected: bool,
    pub lines: Vec<String>,
}
impl FactSection {
    fn new(key: &'static str, label: &str, connected: bool, lines: Vec<String>) -> Self {
        FactSection {
            key,
            label: label.into(),
            connected,
            lines,
        }
    }
    pub fn json(&self) -> Value {
        json!({ "key": self.key, "label": self.label, "connected": self.connected, "lines": self.lines })
    }
}

fn nf(v: f64) -> String {
    js::locale(js::round(v))
}
pub(crate) fn money(v: f64, cur: Option<&str>) -> String {
    match cur.filter(|c| !c.is_empty()) {
        Some(c) => format!("{c} {}", nf(v)),
        None => nf(v),
    }
}
/// A deal's currency as compared ("" when the CRM gives none).
pub const CUR: &str = "coalesce(upper(nullif(trim(currency), '')), '')";
/// Totals per currency: "USD 5,000 + INR 9,000"; amounts with no currency say so next to ones that have it.
fn totals<'a>(by: impl Iterator<Item = (&'a str, f64)>) -> String {
    let all: Vec<(&str, f64)> = by.collect();
    let some: Vec<&(&str, f64)> = all.iter().filter(|x| x.1 != 0.).collect();
    match some.len() {
        0 => money(0., all.first().map(|x| x.0)),
        1 => money(some[0].1, Some(some[0].0)),
        _ => some
            .iter()
            .map(|(c, v)| match *c {
                "" => format!("{} (no currency given)", nf(*v)),
                c => money(*v, Some(c)),
            })
            .collect::<Vec<_>>()
            .join(" + "),
    }
}
fn pct(a: f64, b: f64) -> String {
    if b == 0. || b.is_nan() {
        return "new".into();
    }
    format!(
        "{}{}%",
        if a >= b { "+" } else { "" },
        js::num_str(js::round((a - b) / b * 100.))
    )
}
fn num(v: &Value) -> f64 {
    let n = js::to_number(v);
    if n.is_nan() { 0. } else { n }
}
fn text(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        x => js::string(x),
    }
}

struct On {
    status: String,
    cursor: Value,
}

type Tx<'a> = Transaction<'a, Postgres>;

async fn rows(tx: &mut Tx<'_>, sql: &str, end: Option<&str>) -> Result<Vec<Value>, sqlx::Error> {
    let q = format!("select row_to_json(t_)::text from ({sql}) as t_");
    let mut qq = sqlx::query_scalar::<_, String>(&q);
    if let Some(e) = end {
        qq = qq.bind(e.to_owned());
    }
    Ok(qq
        .fetch_all(&mut **tx)
        .await?
        .iter()
        .filter_map(|t| serde_json::from_str(t).ok())
        .collect())
}
async fn first(tx: &mut Tx<'_>, sql: &str, end: Option<&str>) -> Result<Value, sqlx::Error> {
    Ok(rows(tx, sql, end)
        .await?
        .into_iter()
        .next()
        .unwrap_or(Value::Null))
}
async fn max_day(tx: &mut Tx<'_>, source: &str) -> Result<Option<String>, sqlx::Error> {
    Ok(first(
        tx,
        &format!("select max(day)::text as d from wh.metrics_daily where source = '{source}' and dims_key = ''"),
        None,
    )
    .await?["d"]
        .as_str()
        .map(str::to_owned))
}
fn sums(r: &[Value]) -> HashMap<String, f64> {
    r.iter()
        .map(|x| (text(&x["metric"]), num(&x["v"])))
        .collect()
}
fn get(m: &HashMap<String, f64>, k: &str) -> f64 {
    m.get(k).copied().unwrap_or(0.)
}

async fn bing(tx: &mut Tx<'_>, on: &HashMap<String, On>) -> Result<FactSection, sqlx::Error> {
    if !on.contains_key("bing_webmaster") {
        return Ok(FactSection::new("bing", "Bing", false, vec!["Bing Webmaster Tools not connected · add its API key on Connections to see Bing searches".into()]));
    }
    let Some(end) = max_day(tx, "bing_webmaster").await? else {
        return Ok(FactSection::new(
            "bing",
            "Bing",
            true,
            vec!["Bing: no data read yet".into()],
        ));
    };
    let t = first(tx, "select
        coalesce(sum(value) filter (where metric = 'clicks' and day > $1::date - 28), 0) as c1, coalesce(sum(value) filter (where metric = 'clicks' and day > $1::date - 56 and day <= $1::date - 28), 0) as c0,
        coalesce(sum(value) filter (where metric = 'impressions' and day > $1::date - 28), 0) as i1
      from wh.metrics_daily where source = 'bing_webmaster' and dims_key = '' and day <= $1::date", Some(&end)).await?;
    Ok(FactSection::new(
        "bing",
        "Bing",
        true,
        vec![format!(
            "Bing, 28 days to {end}: {} clicks ({} vs the 28 days before), {} impressions",
            nf(num(&t["c1"])),
            pct(num(&t["c1"]), num(&t["c0"])),
            nf(num(&t["i1"]))
        )],
    ))
}

const WIN: &str = "day > $1::date - 28 and day <= $1::date";
const PREV: &str = "day > $1::date - 56 and day <= $1::date - 28";

async fn analytics(tx: &mut Tx<'_>, on: &HashMap<String, On>) -> Result<FactSection, sqlx::Error> {
    let label = "Google Analytics";
    let Some(src) = on.get("google_analytics") else {
        return Ok(FactSection::new("analytics", label, false, vec!["Google Analytics not connected · connect it on Connections to see visits and sign-ups by channel".into()]));
    };
    let loading = if src.status == "loading_history" {
        " (still reading history)"
    } else {
        ""
    };
    let Some(end) = max_day(tx, "google_analytics").await? else {
        return Ok(FactSection::new(
            "analytics",
            label,
            true,
            vec![format!("Google Analytics: no data read yet{loading}")],
        ));
    };
    let t = first(tx, &format!("select
        coalesce(sum(value) filter (where metric = 'sessions' and {WIN}), 0) as s1, coalesce(sum(value) filter (where metric = 'sessions' and {PREV}), 0) as s0,
        coalesce(sum(value) filter (where metric = 'key_events' and {WIN}), 0) as k1, coalesce(sum(value) filter (where metric = 'key_events' and {PREV}), 0) as k0
      from wh.metrics_daily where source = 'google_analytics' and dims_key = ''"), Some(&end)).await?;
    let prop = &src.cursor["property_name"];
    let prop = if js::truthy(prop) {
        format!(" ({})", js::string(prop))
    } else {
        String::new()
    };
    let mut lines = vec![format!(
        "Google Analytics{prop}, 28 days to {end}{loading}: {} sessions ({} vs the 28 days before), {} key events such as sign-ups ({})",
        nf(num(&t["s1"])),
        pct(num(&t["s1"]), num(&t["s0"])),
        nf(num(&t["k1"])),
        pct(num(&t["k1"]), num(&t["k0"]))
    )];
    let ch = rows(tx, &format!("select dims->>'channel' as ch, coalesce(sum(value) filter (where metric = 'sessions'), 0) as s, coalesce(sum(value) filter (where metric = 'key_events'), 0) as k
        from wh.metrics_daily where source = 'google_analytics' and dims ? 'channel' and {WIN} group by 1 order by 2 desc limit 6"), Some(&end)).await?;
    if !ch.is_empty() {
        lines.push(format!(
            "by channel: {}",
            ch.iter()
                .map(|x| format!(
                    "{} {} sessions, {} key events",
                    text(&x["ch"]),
                    nf(num(&x["s"])),
                    nf(num(&x["k"]))
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let pg = rows(tx, &format!("select dims->>'page' as p, coalesce(sum(value) filter (where metric = 'key_events'), 0) as k, coalesce(sum(value) filter (where metric = 'sessions'), 0) as s
        from wh.metrics_daily where source = 'google_analytics' and dims ? 'page' and {WIN} group by 1 having sum(value) filter (where metric = 'key_events') > 0 order by 2 desc limit 5"), Some(&end)).await?;
    if !pg.is_empty() {
        lines.push(format!(
            "landing pages with the most key events: {}",
            pg.iter()
                .map(|x| format!(
                    "{} {} from {} sessions",
                    text(&x["p"]),
                    nf(num(&x["k"])),
                    nf(num(&x["s"]))
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("analytics", label, true, lines))
}

fn per(spend: f64, n: f64, what: &str, cur: Option<&str>) -> String {
    if n != 0. {
        format!(" ({} {what})", money(spend / n, cur))
    } else {
        String::new()
    }
}
fn camp_name(x: &Value) -> String {
    match &x["name"] {
        Value::Null => format!("campaign {}", text(&x["id"])),
        n => text(n),
    }
}

async fn google_ads(tx: &mut Tx<'_>, on: &HashMap<String, On>) -> Result<FactSection, sqlx::Error> {
    let label = "Google Ads";
    let Some(src) = on.get("google_ads") else {
        return Ok(FactSection::new("google_ads", label, false, vec!["Google Ads not connected · connect it on Connections and pick the ad accounts to see spend and conversions".into()]));
    };
    let cur = src.cursor["currency"]
        .as_str()
        .filter(|c| !c.is_empty())
        .map(str::to_owned);
    let cur = cur.as_deref();
    let mixed = if src.cursor["currencies"].is_array() {
        " (accounts in more than one currency, added as they are)"
    } else {
        ""
    };
    let m = sums(&rows(tx, "select metric, coalesce(sum(value), 0) as v from wh.metrics_daily where source = 'google_ads' and day > current_date - 30 group by 1", None).await?);
    if !m.values().any(|v| *v > 0.) {
        return Ok(FactSection::new(
            "google_ads",
            label,
            true,
            vec!["Google Ads: no spend in the last 30 days".into()],
        ));
    }
    let (spend, clicks, conv, value) = (
        get(&m, "spend"),
        get(&m, "clicks"),
        get(&m, "conversions"),
        get(&m, "conversion_value"),
    );
    let mut lines = vec![format!(
        "Google Ads, last 30 days{mixed}: spend {}, {} impressions, {} clicks{}, {} conversions{}{}",
        money(spend, cur),
        nf(get(&m, "impressions")),
        nf(clicks),
        per(spend, clicks, "a click", cur),
        nf(conv),
        per(spend, conv, "a conversion", cur),
        if value != 0. {
            format!(", conversion value {}", money(value, cur))
        } else {
            String::new()
        }
    )];
    let camps = rows(tx, "select m.dims->>'campaign' as id, max(r.data->>'name') as name, sum(m.value) filter (where m.metric = 'spend') as spend, sum(m.value) filter (where m.metric = 'conversions') as conv
        from wh.metrics_daily m left join wh.raw r on r.source = 'google_ads' and r.object = 'campaign' and r.external_id = m.dims->>'campaign'
        where m.source = 'google_ads' and m.metric in ('spend', 'conversions') and m.day > current_date - 30 group by 1 order by 3 desc nulls last limit 3", None).await?;
    if !camps.is_empty() {
        lines.push(format!(
            "top campaigns by spend: {}",
            camps
                .iter()
                .map(|x| format!(
                    "{} {}, {} conversions",
                    camp_name(x),
                    money(num(&x["spend"]), cur),
                    nf(num(&x["conv"]))
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("google_ads", label, true, lines))
}

async fn meta_ads(tx: &mut Tx<'_>, on: &HashMap<String, On>) -> Result<FactSection, sqlx::Error> {
    let label = "Meta Ads";
    let Some(src) = on.get("meta_ads") else {
        return Ok(FactSection::new("meta_ads", label, false, vec!["Meta Ads not connected · connect it on Connections to see spend and leads from Facebook and Instagram".into()]));
    };
    let cur = src.cursor["currency"]
        .as_str()
        .filter(|c| !c.is_empty())
        .map(str::to_owned);
    let cur = cur.as_deref();
    let m = sums(&rows(tx, "select metric, coalesce(sum(value), 0) as v from wh.metrics_daily where source = 'meta_ads' and day > current_date - 30 group by 1", None).await?);
    if !m.values().any(|v| *v > 0.) {
        return Ok(FactSection::new(
            "meta_ads",
            label,
            true,
            vec!["Meta Ads: no spend in the last 30 days".into()],
        ));
    }
    let (spend, clicks, leads) = (get(&m, "spend"), get(&m, "clicks"), get(&m, "leads"));
    let mut lines = vec![format!(
        "Meta Ads, last 30 days: spend {}, {} impressions, {} clicks{}, {} leads{}, {} website conversions",
        money(spend, cur),
        nf(get(&m, "impressions")),
        nf(clicks),
        per(spend, clicks, "a click", cur),
        nf(leads),
        per(spend, leads, "a lead", cur),
        nf(get(&m, "conversions"))
    )];
    let camps = rows(tx, "select m.dims->>'campaign' as id, max(r.data->>'name') as name, sum(m.value) as spend from wh.metrics_daily m
        left join wh.raw r on r.source = 'meta_ads' and r.object = 'campaign' and r.external_id = m.dims->>'campaign'
        where m.source = 'meta_ads' and m.metric = 'spend' and m.day > current_date - 30 group by 1 order by 3 desc limit 3", None).await?;
    if !camps.is_empty() {
        lines.push(format!(
            "top campaigns by spend: {}",
            camps
                .iter()
                .map(|x| format!("{} {}", camp_name(x), money(num(&x["spend"]), cur)))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("meta_ads", label, true, lines))
}

async fn crm(
    tx: &mut Tx<'_>,
    on: &HashMap<String, On>,
    db: &PgPool,
    company: &str,
) -> Result<FactSection, sqlx::Error> {
    let Some(src) = ["zoho_crm", "hubspot"]
        .into_iter()
        .find(|s| on.contains_key(*s))
    else {
        return Ok(FactSection::new("crm", "CRM", false, vec!["CRM not connected · connect Zoho CRM or HubSpot on Connections to see deals and where they came from".into()]));
    };
    let name = if src == "zoho_crm" {
        "Zoho CRM"
    } else {
        "HubSpot"
    };
    let loading = if on[src].status == "loading_history" {
        " (still reading the CRM's history; numbers will grow)"
    } else {
        ""
    };
    let src_lit = format!("'{src}'");
    let t = first(
        tx,
        &format!(
            "select
        count(*) filter (where created_at > now() - interval '90 days') as created,
        count(*) filter (where won and closed_at > now() - interval '90 days') as won,
        count(*) filter (where won = false and closed_at > now() - interval '90 days') as lost,
        count(*) filter (where won is null) as open,
        count(*) as total
      from wh.deals where source = {src_lit}"
        ),
        None,
    )
    .await?;
    // Money is never added across currencies: one total each, the most used first.
    let by = rows(tx, &format!("select {CUR} as cur,
        coalesce(sum(amount) filter (where created_at > now() - interval '90 days'), 0) as created_amt,
        coalesce(sum(amount) filter (where won and closed_at > now() - interval '90 days'), 0) as won_amt,
        coalesce(sum(amount) filter (where won is null), 0) as open_amt
      from wh.deals where source = {src_lit} group by 1 order by count(*) desc, 1"), None).await?;
    let total = |k: &str| {
        totals(
            by.iter()
                .map(|r| (r["cur"].as_str().unwrap_or(""), num(&r[k]))),
        )
    };
    let mut lines = vec![format!("Source: {name}{loading}")];
    if num(&t["total"]) == 0. {
        lines.push("no deals in the CRM yet".into());
        return Ok(FactSection::new("crm", name, true, lines));
    }
    let (won, lost) = (num(&t["won"]), num(&t["lost"]));
    let decided = won + lost;
    lines.push(format!(
        "last 90 days: {} deals created ({}), {} won ({}), {} lost{}",
        nf(num(&t["created"])),
        total("created_amt"),
        nf(won),
        total("won_amt"),
        nf(lost),
        if decided != 0. {
            format!(
                ", win rate {}%",
                js::num_str(js::round(won / decided * 100.))
            )
        } else {
            String::new()
        }
    ));
    lines.push(format!(
        "open pipeline now: {} deals, {}",
        nf(num(&t["open"])),
        total("open_amt")
    ));
    let heard = rows(tx, &format!("select coalesce(nullif(trim(heard_about), ''), 'not recorded') as h, count(*) as n
        from wh.deals where source = {src_lit} and won and closed_at > now() - interval '365 days' group by 1 order by 2 desc limit 6"), None).await?;
    if !heard.is_empty() {
        let amt = rows(tx, &format!("select coalesce(nullif(trim(heard_about), ''), 'not recorded') as h, {CUR} as cur, coalesce(sum(amount), 0) as amt
            from wh.deals where source = {src_lit} and won and closed_at > now() - interval '365 days' group by 1, 2 order by count(*) desc, 2"), None).await?;
        lines.push(format!(
            "won deals in the last 12 months by where they came from: {}",
            heard
                .iter()
                .map(|h| format!(
                    "{} {} ({})",
                    text(&h["h"]),
                    nf(num(&h["n"])),
                    totals(
                        amt.iter()
                            .filter(|a| a["h"] == h["h"])
                            .map(|a| (a["cur"].as_str().unwrap_or(""), num(&a["amt"])))
                    )
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    // The three biggest in each currency: amounts in different ones don't rank against each other.
    let top = rows(tx, &format!("select name, amount, cur, account_id from (
          select name, amount, {CUR} as cur, account_id, row_number() over (partition by {CUR} order by amount desc nulls last) as nth
            from wh.deals where source = {src_lit} and won and closed_at > now() - interval '90 days') d
        where nth <= 3 order by amount desc nulls last"), None).await?;
    // Accounts live outside the warehouse wall: read their websites with the app's account, this company only.
    let ids: Vec<String> = top
        .iter()
        .filter_map(|d| d["account_id"].as_str().map(str::to_owned))
        .collect();
    let dom: HashMap<String, String> = if ids.is_empty() {
        HashMap::new()
    } else {
        sqlx::query_as::<_, (String, String)>("select id::text, key from entities where workspace_id::text = $1 and id = any($2::uuid[])")
            .bind(company)
            .bind(&ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect()
    };
    if !top.is_empty() {
        lines.push(format!(
            "biggest wins (90 days): {}",
            top.iter()
                .map(|d| {
                    let n = match &d["name"] {
                        Value::Null => "deal".to_owned(),
                        v => text(v),
                    };
                    let site = d["account_id"]
                        .as_str()
                        .and_then(|a| dom.get(a))
                        .filter(|s| !s.is_empty())
                        .map(|s| format!(" ({s})"))
                        .unwrap_or_default();
                    format!("{n}{site} {}", money(num(&d["amount"]), d["cur"].as_str()))
                })
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("crm", name, true, lines))
}

async fn search(tx: &mut Tx<'_>, on: &HashMap<String, On>) -> Result<FactSection, sqlx::Error> {
    let label = "Search Console";
    let Some(src) = on.get("search_console") else {
        return Ok(FactSection::new("search", label, false, vec!["Search Console not connected · connect it on Connections to see real clicks and search terms".into()]));
    };
    let loading = if src.status == "loading_history" {
        " (still reading history)"
    } else {
        ""
    };
    let Some(end) = max_day(tx, "search_console").await? else {
        return Ok(FactSection::new(
            "search",
            label,
            true,
            vec![format!("Search Console: no data read yet{loading}")],
        ));
    };
    let tot = first(tx, &format!("select
        coalesce(sum(value) filter (where metric = 'clicks' and {WIN}), 0) as c1, coalesce(sum(value) filter (where metric = 'clicks' and {PREV}), 0) as c0,
        coalesce(sum(value) filter (where metric = 'impressions' and {WIN}), 0) as i1, coalesce(sum(value) filter (where metric = 'impressions' and {PREV}), 0) as i0
      from wh.metrics_daily where source = 'search_console' and dims_key = ''"), Some(&end)).await?;
    let mut lines = vec![format!(
        "Search Console, 28 days to {end}{loading}: {} clicks ({} vs the 28 days before), {} impressions ({})",
        nf(num(&tot["c1"])),
        pct(num(&tot["c1"]), num(&tot["c0"])),
        nf(num(&tot["i1"])),
        pct(num(&tot["i1"]), num(&tot["i0"]))
    )];
    let pages = rows(tx, &format!("select dims->>'page' as page, sum(value) filter (where metric = 'clicks') as clicks, sum(value) filter (where metric = 'impressions') as impr
        from wh.metrics_daily where source = 'search_console' and dims ? 'page' and not dims ? 'query' and {WIN} group by 1 order by 2 desc nulls last limit 30"), Some(&end)).await?;
    let top: Vec<&Value> = pages
        .iter()
        .filter(|p| num(&p["clicks"]) > 0.)
        .take(5)
        .collect();
    if !top.is_empty() {
        lines.push(format!(
            "top pages by clicks: {}",
            top.iter()
                .map(|p| format!("{} {}", text(&p["page"]), nf(num(&p["clicks"]))))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let low: Vec<&Value> = pages
        .iter()
        .filter(|p| num(&p["impr"]) >= 500. && num(&p["clicks"]) / num(&p["impr"]) < 0.01)
        .take(3)
        .collect();
    if !low.is_empty() {
        lines.push(format!(
            "seen but rarely clicked (under 1% click rate): {}",
            low.iter()
                .map(|p| format!(
                    "{} {} impressions, {} clicks",
                    text(&p["page"]),
                    nf(num(&p["impr"])),
                    nf(num(&p["clicks"]))
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let qs: Vec<(String, f64)> = rows(tx, &format!("select dims->>'query' as q, coalesce(sum(value) filter (where {WIN}), 0) as now, coalesce(sum(value) filter (where {PREV}), 0) as before
        from wh.metrics_daily where source = 'search_console' and metric = 'clicks' and dims ? 'query' and day > $1::date - 56 and day <= $1::date group by 1"), Some(&end)).await?
        .iter()
        .map(|r| (text(&r["q"]), num(&r["now"]) - num(&r["before"])))
        .collect();
    let mut up: Vec<&(String, f64)> = qs.iter().filter(|x| x.1 > 0.).collect();
    up.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut down: Vec<&(String, f64)> = qs.iter().filter(|x| x.1 < 0.).collect();
    down.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    if !up.is_empty() {
        lines.push(format!(
            "search terms gaining clicks: {}",
            up.iter()
                .take(3)
                .map(|x| format!("\"{}\" +{}", x.0, nf(x.1)))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if !down.is_empty() {
        lines.push(format!(
            "search terms losing clicks: {}",
            down.iter()
                .take(3)
                .map(|x| format!("\"{}\" {}", x.0, nf(x.1)))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("search", label, true, lines))
}

async fn linkedin_ads(
    tx: &mut Tx<'_>,
    on: &HashMap<String, On>,
    currency: Option<&str>,
) -> Result<FactSection, sqlx::Error> {
    let label = "LinkedIn Ads";
    if !on.contains_key("linkedin_ads") {
        return Ok(FactSection::new("linkedin_ads", label, false, vec!["LinkedIn Ads not connected · connect it and pick an ad account to see spend and results".into()]));
    }
    let m = sums(&rows(tx, "select metric, coalesce(sum(value), 0) as v from wh.metrics_daily where source = 'linkedin_ads' and metric <> 'reach' and day > current_date - 30 group by 1", None).await?);
    if !m.values().any(|v| *v > 0.) {
        return Ok(FactSection::new(
            "linkedin_ads",
            label,
            true,
            vec!["LinkedIn Ads: no spend in the last 30 days".into()],
        ));
    }
    let reach = num(&first(tx, "select value from wh.metrics_daily where source = 'linkedin_ads' and metric = 'reach' order by day desc limit 1", None).await?["value"]);
    let (spend, clicks) = (get(&m, "spend"), get(&m, "clicks"));
    let mut lines = vec![format!(
        "LinkedIn Ads, last 30 days: spend {}, {} impressions, {} clicks{}, {} conversions, {} form leads{}",
        money(spend, currency),
        nf(get(&m, "impressions")),
        nf(clicks),
        per(spend, clicks, "a click", currency),
        nf(get(&m, "conversions")),
        nf(get(&m, "leads")),
        if reach != 0. {
            format!("; reach this month {} people", nf(reach))
        } else {
            String::new()
        }
    )];
    let camps = rows(tx, "select m.dims->>'campaign' as id, max(r.data->>'name') as name, sum(m.value) as spend from wh.metrics_daily m
        left join wh.raw r on r.source = 'linkedin_ads' and r.object = 'campaign' and r.external_id = m.dims->>'campaign'
        where m.source = 'linkedin_ads' and m.metric = 'spend' and m.day > current_date - 30 group by 1 order by 3 desc limit 3", None).await?;
    if !camps.is_empty() {
        lines.push(format!(
            "top campaigns by spend: {}",
            camps
                .iter()
                .map(|x| format!("{} {}", camp_name(x), money(num(&x["spend"]), currency)))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    Ok(FactSection::new("linkedin_ads", label, true, lines))
}

/// Every warehouse fact for one company. `only` limits to some sections (Search's Ask AI wants search alone).
pub async fn warehouse_facts(
    db: &PgPool,
    company: &str,
    only: Option<&[&str]>,
) -> Result<Vec<FactSection>, sqlx::Error> {
    let currency: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "select currency from abm_linkedin where company_id::text = $1",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .flatten();
    let mut tx = wall(db, company).await?;
    let on: HashMap<String, On> = sqlx::query_as::<_, (String, String, Value)>(
        "select source, status, cursor from wh.sources where enabled",
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|(s, status, cursor)| (s, On { status, cursor }))
    .collect();
    let want = |k: &str| only.is_none_or(|o| o.contains(&k));
    let mut out = vec![];
    if want("crm") {
        out.push(crm(&mut tx, &on, db, company).await?);
    }
    if want("search") {
        out.push(search(&mut tx, &on).await?);
    }
    if want("bing") {
        out.push(bing(&mut tx, &on).await?);
    }
    if want("analytics") {
        out.push(analytics(&mut tx, &on).await?);
    }
    if want("linkedin_ads") {
        out.push(linkedin_ads(&mut tx, &on, currency.as_deref()).await?);
    }
    if want("google_ads") {
        out.push(google_ads(&mut tx, &on).await?);
    }
    if want("meta_ads") {
        out.push(meta_ads(&mut tx, &on).await?);
    }
    let _ = tx.rollback().await;
    Ok(out)
}

/// Lines for a prompt.
pub fn fact_lines(s: &[FactSection]) -> Vec<String> {
    let mut out =
        vec!["DATA FROM THEIR CONNECTED TOOLS (exact numbers, quote them as they are):".to_owned()];
    out.extend(
        s.iter()
            .flat_map(|x| x.lines.iter().map(|l| format!("- {l}"))),
    );
    out
}
pub fn has_data(s: &[FactSection]) -> bool {
    s.iter().any(|x| {
        x.connected
            && !x.lines.iter().any(|l| {
                l.contains("no data read yet")
                    || l.contains("no deals in the CRM yet")
                    || l.contains("no spend in the last 30 days")
            })
    })
}
