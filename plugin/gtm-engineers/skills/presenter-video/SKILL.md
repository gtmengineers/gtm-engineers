---
name: presenter-video
description: Make an AI presenter video ad (UGC-style, 9:16) with GTM Engineers — a presenter says a short script in a phone-selfie style, with captions in the brand's colour. Use when the person asks for a UGC ad, a talking-head or presenter video ad, an avatar ad, or a video version of an approved ad idea.
---

# Presenter video ad

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in.

1. **The idea.** Start from an approved idea (`ad_ideas` with status approved or made) or what the person describes. If there's research (`ad_research_get`), use the buyers' own words.
2. **The script.** Write 50–90 words (20–35 seconds): a hook in the first sentence that names the pain in the buyers' words, one proof point that's true (never invent numbers or customers), and a clear ask ("Book a demo"). Plain spoken English, short sentences, no jargon. **Show it and wait for the person's yes or edits.**
3. **The presenter.** `presenters_list`. If none fit, offer `presenter_make` with a persona that matches the buyer (e.g. "a finance manager in her 40s", "a RevOps lead in his 30s") and a setting; about $0.01. Never describe or copy a real person; a founder's own face is added in the app with their consent.
4. **Cost, then make.** Say the cost in one line: about $0.12 a second (a 30-second script ≈ $3.60). On a yes, `presenter_video_make` with the script, presenter_id and idea_id if there is one.
5. **Wait and check.** It takes 5–10 minutes. Check `presenter_video_progress` now and then; when done, `creative_get` gives a link to watch. Read the word check: any piece under 0.92 had words that came out wrong; say which line.
6. **Next.** If the person approves it, `creative_approve`. Uploading videos to Meta comes next; for now they download it from Approved creatives.

Rules
- The person approves the script before anything is filmed.
- No real people's likeness, no made-up stats, customers or quotes.
