-- The shared tables take the names the rest of the world uses: Fivetran's (its open dbt models and its connectors'
-- published schemas), and where Fivetran has none, Microsoft's own metric names (Clarity).
--   posts            social_media_reporting (post_id, post_message, impressions, shares, created_timestamp)
--   email campaigns  mailchimp (campaign_id, subject_line, send_timestamp, sends, unique_opens, unique_clicks)
--   booked calls     calendly event + event_invitee, cal_com booking (start_time, end_time, status, cancel_reason)
--   rankings         sistrix keyword_domain_seo (keyword, position, url)
--   AI answers       profound answer, answer_mention, answer_citation (run_id, prompt, model, response, hostname)
--   buying signals   6sense company_score (company_domain, buying_stage, intent_score)
--   cold email       lemlist activity (type, campaign_name, lead_email, sequence_step)
-- Views over the rows the app keeps: nothing is copied. None of the renamed ones was in a released version.

-- ---- booked calls: when the call is, how it went, and who booked it (their email only) ----
alter table calendar_bookings add column if not exists start_time timestamptz;
alter table calendar_bookings add column if not exists end_time timestamptz;
alter table calendar_bookings add column if not exists status text;
alter table calendar_bookings add column if not exists cancel_reason text;
alter table calendar_bookings add column if not exists rescheduled boolean;
alter table calendar_bookings add column if not exists no_show boolean;             -- null = the calendar doesn't say
alter table calendar_bookings add column if not exists invitee_email text;
alter table calendar_bookings add column if not exists utm_source text;
alter table calendar_bookings add column if not exists utm_medium text;
alter table calendar_bookings add column if not exists utm_campaign text;
alter table calendar_bookings add column if not exists invitee_read_at timestamptz; -- Calendly gives the guest in a request of its own

drop view if exists wh_mart.fct_booking;
create view wh_mart.fct_booking with (security_barrier = true) as
select b.company_id, b.source as calendar, b.external_id as booking_id, b.event as event_name, b.booked_at as created_at, b.start_time, b.end_time,
       b.status, b.cancelled as is_canceled, b.rescheduled as is_rescheduled, b.no_show as is_no_show, b.cancel_reason,
       b.invitee_email, nullif(split_part(b.invitee_email, '@', 2), '') as invitee_domain,
       (select e.id from pipeline.entities e where e.workspace_id = b.company_id and e.kind = 'company'
           and lower(regexp_replace(e.key, '^www\.', '')) = nullif(split_part(b.invitee_email, '@', 2), '') limit 1) as account_id,
       b.utm_source, b.utm_medium, b.utm_campaign
  from pipeline.calendar_bookings b where wh_mart.wall(b.company_id);

-- ---- posts, and email campaigns on their own ----
drop view if exists wh_mart.fct_post;
create view wh_mart.fct_post with (security_barrier = true) as
select p.company_id, p.platform, p.post_key as post_id, a.id as page_id, a.handle as page_name, p.url as post_url, p.posted_at as created_timestamp,
       left(p.body, 600) as post_message, wh_mart.num(p.numbers->'views') as impressions, wh_mart.num(p.numbers->'reach') as reach,
       wh_mart.num(p.numbers->'clicks') as clicks, wh_mart.num(p.numbers->'likes') as likes, wh_mart.num(p.numbers->'comments') as comments,
       wh_mart.num(p.numbers->'reposts') as shares, wh_mart.num(p.numbers->'saves') as saves, wh_mart.num(p.numbers->'follows') as new_followers,
       p.source as numbers_from, p.read_at
  from pipeline.own_posts p left join pipeline.post_accounts a on a.id = p.account_id
 where p.platform <> 'newsletter' and wh_mart.wall(p.company_id);

create view wh_mart.fct_email_campaign with (security_barrier = true) as
select p.company_id,
       case when p.platform = 'substack' then 'substack' when p.post_key like 'mailchimp:%' then 'mailchimp' when p.post_key like 'kit:%' then 'kit' else 'newsletter' end as platform,
       regexp_replace(p.post_key, '^(mailchimp|kit):', '') as campaign_id, p.posted_at as send_timestamp,
       nullif(left(split_part(p.body, E'\n', 1), 300), '') as subject_line, p.url as archive_url,
       wh_mart.num(p.numbers->'sent') as sends, wh_mart.num(p.numbers->'opens') as unique_opens, wh_mart.num(p.numbers->'clicks') as unique_clicks,
       wh_mart.num(p.numbers->'unsubs') as unsubscribes, wh_mart.num(p.numbers->'open_rate') as open_rate, wh_mart.num(p.numbers->'click_rate') as click_rate,
       wh_mart.num(p.numbers->'subscribers') as new_subscribers, p.source as numbers_from, p.read_at
  from pipeline.own_posts p
 where (p.platform = 'newsletter' or (p.platform = 'substack' and p.numbers ?| array['sent', 'opens', 'open_rate'])) and wh_mart.wall(p.company_id);

-- ---- search rankings ----
drop view if exists wh_mart.fct_rank_week;
create view wh_mart.fct_keyword_rank with (security_barrier = true) as
select k.company_id, k.week as date_week, 'google' as search_engine, k.keyword, k.market, k.pos as position,
       min(k.pos) over (partition by k.company_id, k.keyword, k.market order by k.week) as best_position,
       k.url as page_url, wh_mart.page_path(k.url) as url_path, k.features as serp_features, k.depth as places_read, k.checked_at
  from pipeline.rank_checks k where wh_mart.wall_text(k.company_id);

-- ---- AI answers: the answer, and the pages it cites ----
drop view if exists wh_mart.fct_ai_answer;
create view wh_mart.fct_ai_answer with (security_barrier = true) as
select a.company_id, md5(concat_ws('|', a.week, a.prompt_id, a.engine, a.run)) as run_id, a.week as date_week, a.prompt_id, a.question as prompt,
       a.engine as model, a.run as run_number, a.you_at is not null as is_mentioned, a.you_at as mention_position, a.cited as is_cited,
       a.brands as mentions, left(a.text, 1500) as response, a.checked_at
  from pipeline.ai_checks a where wh_mart.wall_text(a.company_id);

create view wh_mart.fct_ai_citation with (security_barrier = true) as
select a.company_id, md5(concat_ws('|', a.week, a.prompt_id, a.engine, a.run)) as run_id, s.n::int as citation_index, a.week as date_week, a.prompt_id,
       a.question as prompt, a.engine as model, s.x->>'url' as url, h.hostname,
       w.own <> '' and (h.hostname = w.own or right(h.hostname, length(w.own) + 1) = '.' || w.own) as is_own_site
  from pipeline.ai_checks a
  cross join lateral jsonb_array_elements(case when jsonb_typeof(a.sources) = 'array' then a.sources else '[]'::jsonb end) with ordinality s(x, n)
  cross join lateral (select lower(regexp_replace(coalesce(nullif(s.x->>'domain', ''), split_part(regexp_replace(s.x->>'url', '^[a-zA-Z]+://', ''), '/', 1)), '^www\.', '')) as hostname) h
  left join lateral (select lower(regexp_replace(regexp_replace(coalesce(x.domain, ''), '^[a-zA-Z]+://', ''), '^www\.|/.*$', '', 'g')) as own
                       from pipeline.workspaces x where x.id::text = a.company_id) w on true
 where wh_mart.wall_text(a.company_id);

-- ---- website sessions (Clarity) ----
drop view if exists wh_mart.fct_visit_page;
drop view if exists wh_mart.fct_visit;
drop view if exists wh_mart.fct_page_problems_daily;
create view wh_mart.fct_session with (security_barrier = true) as
select v.company_id, v.source_relation, v.visit_id as session_id, v.started_at as session_start, v.minutes as session_minutes, v.active_minutes,
       v.pages_seen as page_count, v.clicks as click_count,
       wh_mart.page_path(v.pages->0->>'page') as first_page_path, wh_mart.page_path(v.pages->-1->>'page') as last_page_path,
       (select coalesce(sum((x->>'dead')::int), 0)::int from jsonb_array_elements(v.pages) x) as dead_click_count,
       (select coalesce(sum((x->>'rage')::int), 0)::int from jsonb_array_elements(v.pages) x) as rage_click_count,
       (select coalesce(sum((x->>'back')::int), 0)::int from jsonb_array_elements(v.pages) x) as quickback_click_count,
       (select coalesce(sum((x->>'errors')::int), 0)::int from jsonb_array_elements(v.pages) x) as error_count,
       v.recording_url, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__visit v where wh_mart.wall(v.company_id);

create view wh_mart.fct_session_page with (security_barrier = true) as
select v.company_id, v.visit_id as session_id, v.started_at as session_start, p.n::int as page_number, p.x->>'page' as page_url,
       wh_mart.page_path(p.x->>'page') as url_path, (p.x->>'seconds')::numeric::int as page_seconds,
       (p.x->>'dead')::int as dead_click_count, (p.x->>'rage')::int as rage_click_count, (p.x->>'back')::int as quickback_click_count,
       (p.x->>'errors')::int as error_count,
       (select string_agg(t, '; ') from jsonb_array_elements_text(p.x->'stuck') t) as stuck_on, v.recording_url, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__visit v cross join lateral jsonb_array_elements(v.pages) with ordinality p(x, n)
 where wh_mart.wall(v.company_id);

create view wh_mart.fct_session_page_daily with (security_barrier = true) as
select d.company_id, d.source_relation, d.date_day, d.page_url, wh_mart.page_path(d.page_url) as url_path, d.page_url is null as is_whole_site,
       d.sessions, d.dead_clicks as dead_click_count, d.rage_clicks as rage_click_count, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__daily d where wh_mart.wall(d.company_id);

-- ---- cold email ----
drop view if exists wh_mart.fct_outbound_event;
create view wh_mart.fct_outbound_activity with (security_barrier = true) as
select e.workspace_id as company_id, e.id as activity_id, e.at as occurred_at, e.kind as activity_type, e.app, e.campaign_id, c.name as campaign_name,
       lower(e.email) as lead_email, e.mailbox as send_user_email, e.step as sequence_step, e.variant
  from pipeline.outbound_events e
  left join pipeline.outbound_campaigns c on c.workspace_id = e.workspace_id and c.app = e.app and c.external_id = e.campaign_id
 where wh_mart.wall(e.workspace_id);

drop view if exists wh_mart.fct_outbound_reply;
create view wh_mart.fct_outbound_reply with (security_barrier = true) as
select r.workspace_id as company_id, r.id as reply_id, r.received_at, r.app, r.campaign_id, c.name as campaign_name, lower(r.email) as lead_email,
       r.name as lead_name, r.company as lead_company_name, r.title as job_title, r.subject, left(r.body, 600) as reply_text, r.intent, r.status, r.answered_at
  from pipeline.outbound_replies r
  left join pipeline.outbound_campaigns c on c.workspace_id = r.workspace_id and c.app = r.app and c.external_id = r.campaign_id
 where wh_mart.wall(r.workspace_id);

-- ---- buying signals: what a company did, and where it stands now ----
create view wh_mart.fct_buying_signal with (security_barrier = true) as
select s.company_id, s.id as signal_id, s.at as occurred_at, s.source, s.kind as signal_type, lower(coalesce(s.domain, a.domain)) as company_domain,
       nullif(a.name, '') as company_name, s.weight as signal_score, s.detail->>'path' as url_path, p.name as person_name, p.title as job_title,
       s.account_id is not null as is_target_account
  from pipeline.abm_signals s
  left join pipeline.abm_accounts a on a.company_id = s.company_id and a.id = s.account_id
  left join pipeline.abm_people p on p.company_id = s.company_id and p.id = s.person_id
 where wh_mart.wall_text(s.company_id);

create view wh_mart.fct_company_score with (security_barrier = true) as
select a.company_id, lower(a.domain) as company_domain, nullif(a.name, '') as company_name, a.tier, coalesce(a.manual_stage, a.stage) as buying_stage,
       a.stage_since as buying_stage_since, a.score as intent_score, a.score_7d as intent_score_7_days_ago, a.last_signal_at, a.excluded as excluded_reason, a.scored_at
  from pipeline.abm_accounts a where wh_mart.wall_text(a.company_id);

-- Each change can be told apart (one more column at the end; the rest as it was).
create or replace view wh_mart.fct_change with (security_barrier = true) as
select c.company_id, c.changed_on, c.agent, c.what, c.why, c.measure->>'name' as measured_by, c.days, c.before, c.after, c.state, c.verdict, c.id as change_id
  from pipeline.agent_changes c where wh_mart.wall(c.company_id);

do $$ begin
  grant select on wh_mart.fct_booking, wh_mart.fct_post, wh_mart.fct_email_campaign, wh_mart.fct_keyword_rank, wh_mart.fct_ai_answer, wh_mart.fct_ai_citation,
    wh_mart.fct_session, wh_mart.fct_session_page, wh_mart.fct_session_page_daily, wh_mart.fct_outbound_activity, wh_mart.fct_outbound_reply,
    wh_mart.fct_buying_signal, wh_mart.fct_company_score to wh_reader;
exception when undefined_object then null; end $$;
