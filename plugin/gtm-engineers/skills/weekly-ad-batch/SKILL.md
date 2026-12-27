---
name: weekly-ad-batch
description: Run the weekly Meta ads loop: read what won last week, make the next batch of static ads built on the winners, upload them paused, and set or check the media buyer's rules. Use when the person asks for this week's ads, a weekly batch, "what worked", or to keep their Meta ads fresh.
---

# Weekly ad batch

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in.

1. **What won.** `ads_what_won` (last 4 weeks). Say in 3 lines: the best ad and its cost per lead, the worst, and the pattern (the pain, the angle, the picture style) that the best ones share. If there's nothing yet, say so and go straight to step 3 with the static-ads skill.
2. **Pick the angles.** 3 to 5 for this week: more like the best (same pain, a new hook or picture), one new angle from the latest `ad_research_get` findings, none like the worst. Show them to the person as a short list and wait for a yes; this is the plan review.
3. **Make them.** Follow the static-ads skill from its ideas step: `ad_ideas` → the person approves → `ad_make` → read each picture's spelling check, `ad_remix` or `ad_edit` anything off.
4. **Upload paused.** For each approved picture: `meta_ad_sets`, pick the ad set the best ad ran in (ask if unsure), then `meta_upload_paused_ad` with `creative_id`. Ads go up paused; a person turns them on in the app. Never ask to turn on more than the person agreed to.
5. **The media buyer.** `media_buyer_rules`. If it's off, offer to turn it on with a target cost per lead the person gives you (`media_buyer_set_rules`): it suggests pausing ads that spend 2× the target with no lead and 20% more budget for winners, never above their daily cap, and raises always wait for them. Change a rule only when the person says so.
6. **Report.** What you uploaded (ad ids), what waits for them on Home, and when to run this again (next week).
