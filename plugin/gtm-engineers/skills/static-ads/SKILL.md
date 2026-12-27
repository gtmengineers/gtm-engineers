---
name: static-ads
description: Make static image ads for a company from its website, the GTM Engineers way. Researches what buyers say and what competitors' ads say, writes the style guide and ideas, makes pictures in Meta (and LinkedIn) sizes after the person approves the ideas, checks them, and can upload them paused to Meta. Use when the person asks for static ads, ad creatives, Facebook/Instagram/LinkedIn image ads, or gives a URL and asks for ads.
---

# Static ads

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in.

1. **Research.** `ad_research` with the website (and competitor names if the person gave any). It costs about $0.03; say so in a short line before calling it if the person hasn't asked for ads explicitly.
2. **Read it and think.** `ad_research_get`. From the evidence only:
   - 3–8 **pains**, **outcomes** and **objections**, each with a quote copied word for word from the Reddit posts or ads, and its `source_url`.
   - A **style guide** from the brand's colors and fonts and its site: imagery, voice, a short do and don't list.
   - **Ideas** (5 unless asked for more): a headline under 9 words, a sub line, a CTA, the picture idea, the hook (question, number, proof, customer story, before/after, bold claim, offer), the buyers' words it answers, and what competitors' ads don't say (the gap).
   - Never invent numbers, customers, logos or quotes.
   Save it all with `ad_save_findings`.
3. **The plan review.** Show the ideas as a short numbered list: headline, sub, picture idea, and why (the pain it answers, the gap). Ask which to make. **Wait for the person's answer.** Then `ad_approve_ideas` with exactly those, and skip the rest.
4. **Make.** `ad_make` with the approved idea ids and the sizes: `meta-4x5` (feed) by default; add `meta-9x16` for Stories/Reels and `meta-1x1` or LinkedIn sizes if asked. 1 version each unless asked. About $0.01 a picture.
5. **Check.** Poll `creatives_list` until none are `making`. For each, `creative_get`: show the `view_url`. If the spelling check found misspelled words, or something looks off, offer `ad_edit` (with a box around the part) or `ad_remix` (one change).
6. **Approve and ship.** Ask which pictures the person likes; mark them with `creative_approve`. If Meta is connected and they want them up, `meta_ad_sets` → pick the ad set with them → `meta_upload_paused_ad` with `creative_id`, headline, primary text and the landing page. Uploads are paused. To go live they turn it on in the app (or you call `meta_ask_to_turn_on`, which waits for them).

Rules
- Never approve ideas or pictures on your own; the person decides.
- Quote buyers exactly, or don't quote.
- Name a competitor in ad copy only if the person says yes.
