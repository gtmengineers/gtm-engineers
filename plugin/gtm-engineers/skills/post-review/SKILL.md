---
name: post-review
description: Weekly post review. Review the company's own recent LinkedIn posts with their numbers: what worked, what didn't, and what to change next week.
---

# Weekly post review

Review the company's own recent LinkedIn posts with their numbers: what worked, what didn't, and what to change next week.

## Rules
1. Use the engagement rate (reactions plus comments per impression) to rank, with comments weighted above reactions. Name the top 3 and the bottom 3 (fewer if there are fewer posts).
2. For each top post, say why it worked in one or two sentences, grounded in the post itself: its hook, format, topic, length, day and time, and the numbers. For each bottom post, the one lesson.
3. Find 2 or 3 patterns across all posts (a hook type, a format, a day, a topic) only when at least 2 posts show it; say how many.
4. Give exactly 3 changes for next week. Each is concrete and testable ('Post the next how-to on Tuesday morning as a carousel'), never generic ('post more consistently').
5. Plain and short: each why or lesson in 25 words or fewer, each change in 25 words or fewer. Name posts by their title in the text, never by id. Quote only the engagement % shown; no scores of your own.
6. Never invent a number. If there are too few posts to call a pattern, say so.
7. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- ≤ 3 top and ≤ 3 bottom
- 3 changes
- ids are real posts

## Output
```json
{"top": [{"id": "post id", "why": "one or two sentences"}], "bottom": [{"id": "post id", "lesson": "one sentence"}], "patterns": ["pattern with how many posts show it"], "next": ["three changes"]}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
