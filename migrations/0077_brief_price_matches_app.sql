-- 0077_brief_price_matches_app.sql: the price list was seeded from an older copy of the app, where a brief's hold was
-- $0.005. The app holds the usual cost of a brief, $0.04 (its 0036_brief_hold_matches_usual, here 0044), and the seed
-- now says so too. A database seeded after 0044 ran kept the old $0.005: bring it to $0.04. The prices the older copy
-- lacked (search.ai_probe, search.read_page, ads.brand_check, abm.data, chief.page_watch, creatives.presenter_video,
-- creatives.video_hook_picture) are added by the seed itself (ensure_prices), as the app does.
update price_list set est_usd = 0.04 where action_key = 'search.brief' and est_usd = 0.005;
