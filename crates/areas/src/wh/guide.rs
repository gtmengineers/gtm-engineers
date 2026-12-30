//! The guide to the data (layout after Fivetran's dbt `agents_schema`, MIT): how the final tables go together, and
//! questions that work, said with the tables ([`super::ask::tables`]). Only what this company has data for is said.
//! Every example is run by a test, so none can name a column that isn't there.
use serde_json::{Value, json};

/// How two tables go together: the tables it needs, and how.
pub const JOINS: &[(&[&str], &str)] = &[
    (
        &["dim_account", "deals"],
        "a deal's company: wh.deals.account_id = dim_account.account_id",
    ),
    (
        &["fct_booking", "deals"],
        "a booked call and its deal: the same account_id. One company can have several of each, so add each up per account_id first",
    ),
    (
        &["dim_account", "fct_company_score"],
        "a company and its score: dim_account.domain = fct_company_score.company_domain",
    ),
    (
        &["fct_buying_signal", "fct_company_score"],
        "signals and score: the same company_domain",
    ),
    (
        &["fct_company_score", "fct_outbound_activity"],
        "a company and the cold emails to it: company_domain = lower(split_part(lead_email, '@', 2)); one company gets many, so add them up first",
    ),
    (
        &["fct_booking", "fct_outbound_activity"],
        "a booked call and the cold emails before it: lower(invitee_email) = lower(lead_email) for the person, invitee_domain = lower(split_part(lead_email, '@', 2)) for the company",
    ),
    (
        &["fct_ad_daily", "dim_campaign"],
        "an ad campaign's name and state: the same campaign_key",
    ),
    (
        &["fct_ai_answer", "fct_ai_citation"],
        "an AI answer and the pages it cites: the same run_id",
    ),
    (
        &["fct_session", "fct_session_page"],
        "a visit and its pages: the same session_id",
    ),
    (
        &["fct_keyword_rank", "fct_search_query_daily"],
        "a tracked keyword and its clicks: lower(keyword) = lower(query)",
    ),
];

/// A question, the tables it needs, and a query that answers it.
pub const EXAMPLES: &[(&str, &[&str], &str)] = &[
    (
        "How are we doing across everything?",
        &["fct_daily_number"],
        "select source, number_name, currency_code, sum(value) filter (where date_day >= current_date - 7) as last_7_days, sum(value) filter (where date_day < current_date - 7) as the_7_before, max(date_day) as up_to from wh_mart.fct_daily_number where date_day >= current_date - 14 and date_day < current_date group by 1, 2, 3 order by 1, 2",
    ),
    (
        "Which ads bring the cheapest leads?",
        &["fct_ad_daily"],
        "select platform, campaign_name, currency_code, sum(spend) as spend, sum(leads) as leads, round((sum(spend) / nullif(sum(leads), 0))::numeric, 2) as cost_per_lead from wh_mart.fct_ad_daily where date_day >= current_date - 30 group by 1, 2, 3 order by cost_per_lead nulls last limit 20",
    ),
    (
        "Which searches waste ad money?",
        &["fct_ad_search_daily"],
        "select search, sum(clicks) as clicks, sum(spend) as spend from wh_mart.fct_ad_search_daily where date_day >= current_date - 90 group by 1 having coalesce(sum(conversions), 0) = 0 order by spend desc nulls last limit 20",
    ),
    (
        "Is search growing?",
        &["fct_search_daily"],
        "with d as (select search_engine, max(date_day) as d from wh_mart.fct_search_daily group by 1) select search_engine, sum(clicks) filter (where date_day > d.d - 28) as last_28_days, sum(clicks) filter (where date_day <= d.d - 28 and date_day > d.d - 56) as the_28_before, max(d.d) as up_to from wh_mart.fct_search_daily join d using (search_engine) group by 1",
    ),
    (
        "Which pages get found but lose people?",
        &["fct_search_page_daily", "fct_session_page"],
        "with s as (select url_path, sum(clicks) as clicks from wh_mart.fct_search_page_daily where date_day >= current_date - 28 group by 1), v as (select url_path, count(distinct session_id) as visits, count(distinct session_id) filter (where dead_click_count + rage_click_count + quickback_click_count > 0) as visits_with_trouble from wh_mart.fct_session_page group by 1) select url_path, s.clicks, v.visits, v.visits_with_trouble from s join v using (url_path) order by v.visits_with_trouble desc limit 15",
    ),
    (
        "How many booked calls became deals?",
        &["fct_booking", "deals"],
        "with b as (select account_id, count(*) as calls from wh_mart.fct_booking where not is_canceled group by 1), d as (select account_id, count(*) as deals, count(*) filter (where won) as won from wh.deals where account_id is not null group by 1) select sum(b.calls) as calls, count(d.account_id) as companies_with_a_deal, coalesce(sum(d.deals), 0) as deals, coalesce(sum(d.won), 0) as won from b left join d using (account_id)",
    ),
    (
        "Which warm companies did nobody email yet?",
        &["fct_company_score", "fct_outbound_activity"],
        "select c.company_name, c.company_domain, c.buying_stage, c.intent_score from wh_mart.fct_company_score c where c.excluded_reason is null and not exists (select 1 from wh_mart.fct_outbound_activity o where o.activity_type = 'sent' and lower(split_part(o.lead_email, '@', 2)) = c.company_domain) order by c.intent_score desc nulls last limit 20",
    ),
    (
        "Which cold email campaign gets answers?",
        &["fct_outbound_activity"],
        "select campaign_name, count(distinct lead_email) filter (where activity_type = 'sent') as people, count(distinct lead_email) filter (where activity_type = 'reply') as replied from wh_mart.fct_outbound_activity group by 1 order by replied desc limit 20",
    ),
    (
        "Which posts did best?",
        &["fct_post"],
        "select platform, left(post_message, 80) as post, created_timestamp::date as day, impressions, likes, comments, clicks from wh_mart.fct_post where created_timestamp >= now() - interval '90 days' order by impressions desc nulls last limit 10",
    ),
    (
        "Which newsletter got the most clicks?",
        &["fct_email_campaign"],
        "select subject_line, send_timestamp::date as sent_on, sends, unique_opens, unique_clicks, round((100.0 * unique_clicks / nullif(sends, 0))::numeric, 1) as click_percent from wh_mart.fct_email_campaign order by click_percent desc nulls last limit 10",
    ),
    (
        "Which keywords slipped?",
        &["fct_keyword_rank"],
        "with w as (select keyword, market, date_week, position, lag(position) over (partition by keyword, market order by date_week) as before from wh_mart.fct_keyword_rank) select keyword, market, before, position, date_week from w where date_week = (select max(date_week) from w) and before is not null and (position is null or position > before) order by before limit 20",
    ),
    (
        "Which sites do AI answers trust?",
        &["fct_ai_answer", "fct_ai_citation"],
        "select c.hostname, count(distinct c.run_id) as answers, count(distinct c.run_id) filter (where a.is_mentioned) as answers_naming_us from wh_mart.fct_ai_citation c join wh_mart.fct_ai_answer a using (run_id) where not c.is_own_site group by 1 order by 2 desc limit 15",
    ),
];

/// How this company counts: its own words win.
pub const COUNTING: &str = "Count things the way the team's notes and the playbook's goal say. When a word like lead, qualified, customer or active could mean two things and nothing says which, take the usual one and say in a few words what you counted.";

/// The parts that fit what the company holds. `held`: the tables with rows, as `wh_mart.x` or `wh.deals`.
pub fn fitting(held: &[&str]) -> Value {
    let has = |need: &[&str]| {
        need.iter().all(|n| {
            held.iter()
                .any(|h| h.rsplit('.').next().is_some_and(|h| h == *n))
        })
    };
    json!({
        "joins": JOINS.iter().filter(|j| has(j.0)).map(|j| j.1).collect::<Vec<_>>(),
        "examples": EXAMPLES.iter().filter(|e| has(e.1)).map(|e| json!({ "question": e.0, "sql": e.2 })).collect::<Vec<_>>(),
        "counting": COUNTING,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_what_is_held() {
        let g = super::fitting(&["wh_mart.fct_booking", "wh.deals"]);
        assert_eq!(g["joins"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            g["examples"][0]["question"],
            "How many booked calls became deals?"
        );
        assert_eq!(g["examples"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            super::fitting(&[])["examples"].as_array().map(Vec::len),
            Some(0)
        );
    }
}
