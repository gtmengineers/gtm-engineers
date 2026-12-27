-- a brief usually costs about $0.04 (top 10 results, their pages, linking-site counts; lib/search-costs.ts),
-- and every button now says so. The wallet hold before a run was still $0.005, so it held less than the usual cost.
-- Hold the usual cost; the run still settles at what it really cost.
update price_list set est_usd = 0.04 where action_key = 'search.brief' and est_usd = 0.005;
