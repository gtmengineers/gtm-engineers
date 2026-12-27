---
name: x-to-linkedin
description: LinkedIn post from a post on X. Turn a post trending on X into a fresh LinkedIn post before it reaches LinkedIn.
---

# LinkedIn post from a post on X

Turn a post trending on X into a fresh LinkedIn post before it reaches LinkedIn.

## Rules
1. Never reuse the original's sentences. Add new insight; never just restate the post.
2. Credit the author: 'Saw this from <name> on X'. If you quote, quote one short line in quotes.
3. Breakdown form works best: '[Person or company] just [did X]' plus a one-line takeaway with their number, then your analysis.
4. Add the company's angle, one of: agree plus its own proof; disagree with a reason (first say what you agree with or aren't attacking, then draw the line); how it applies to its buyers; a step-by-step to act on it.
5. At least 60% of the post is the company's own material.
6. If the claim can't be checked from what's given, call it a claim once.
7. Never name a competitor of the company, even if the original does.
8. Hook: a full sentence about the reader's problem or the news itself, 80 characters or fewer. Never 'Everyone's talking about'.
9. Test the hook: can the reader picture it, could it be proven true or false, could only this person write it? Fails two of the three: rewrite. It is a complete sentence a stranger understands with no context. Never a riddle, a number with no subject, or a question.
10. Then follow the LinkedIn post rules: 1,000 to 1,900 characters, paragraphs not one line each, no bait, 0 to 2 hashtags.
11. Keep every number, name and claim exactly as the source gives it. Never invent statistics, customers, results or first-person experience ('when I ran…', 'we cut churn…'): if a line needs the person's own result and it isn't given, write [NEED: your result] or use the claim form instead.
12. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- no run of 6 words shared with the original
- credit line present
- post ≤ 2,000 characters
- no AI-tell words or em dashes

## Output
```json
{"text": "the post", "credit": "the credit line used"}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
