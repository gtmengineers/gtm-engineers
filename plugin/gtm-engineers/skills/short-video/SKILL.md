---
name: short-video
description: Short video script. A 30 to 60 second vertical talking-head video for LinkedIn, Shorts or Reels.
---

# Short video script

A 30 to 60 second vertical talking-head video for LinkedIn, Shorts or Reels.

## Rules
1. Script 30 to 60 seconds: 75 to 150 spoken words. Never over 90 seconds.
2. The first second hooks three ways at once: what's on screen, the spoken line, and the on-screen text. The spoken hook says the payoff or the tension in 12 words or fewer. No build-up before the point.
3. Pick a structure: problem-solution; list (one item every 5 to 8 seconds); tutorial (show the end result first); or story arc. A contrast hook offers two real options and the video picks one.
4. Beats: hook (0-3 s), stakes (3-10 s), 2 or 3 points (10-45 s), a one-line takeaway, a soft ask (5 s or less).
5. One idea per video. Cut any point that needs a chart, or add the chart as a screen note.
6. Write for speaking: lines of 12 words or fewer, contractions, no lists longer than 3.
7. Captions burned in: 3 to 5 words per caption line, at most 2 lines on screen, the key word marked for highlight with *stars*.
8. Mark what's on screen per beat (the speaker, a screenshot, a number). The company's own footage first; never generated product UI.
9. No intros ('Hey guys, today'), no logo first.
10. The post text repeats the hook in its first line and agrees with the video (LinkedIn down-ranks mismatches).
11. Keep every number, name and claim exactly as the source gives it. Never invent statistics, customers, results or first-person experience ('when I ran…', 'we cut churn…'): if a line needs the person's own result and it isn't given, write [NEED: your result] or use the claim form instead.
12. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- spoken words ≤ 160
- hook ≤ 12 words
- every beat timed and captioned
- captions ≤ 5 words a line

## Output
```json
{"structure": "problem-solution|list|tutorial|story", "beats": [{"at": "0-3s", "say": "spoken line", "caption": "on-screen words", "screen": "what's shown"}], "post": "the post text"}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
