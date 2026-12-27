---
name: carousel
description: LinkedIn carousel. A document post: slides people swipe through.
---

# LinkedIn carousel

A document post: slides people swipe through.

## Rules
1. Choose what to say first: pull 3 to 6 claims from the source; score each on specific, new to the reader, can be shown in steps or a framework, backed by a number; keep the one that carries 6 to 10 slides. List the runner-up angles too.
2. Pick one framework to match the content and say why. A Value-Stack (a list of resources or tips; the exact count is the hook). B Problem-Proof (a result with a system behind it: claim, the real problem, the system, the detail, the receipt that proves the cover). C Hack List (named techniques on one theme: a contrarian stat, why the usual way fails, one named hack per slide, the thesis). D Rant Callout (a strong opinion on a common practice: the claim, escalating specifics, a fairness slide saying what you're not attacking, the sign-off; never rant about something the company's own product does). E Demo Walkthrough (a workflow: the outcome, the pain, a step overview like '4 steps, 10 minutes', one real screenshot per step, the result).
3. Slide 1 stops the scroll on its own, as if no carousel followed: 8 words or fewer with a specific outcome or number, plus an optional subline of 12 words or fewer. Write 3 cover options and use the strongest.
4. 7 to 10 slides by default, never more than 12. If the cover promises a count, deliver exactly that count. No filler slides; if two slides make the same point, merge them.
5. Slide 2 pays off the cover straight away. Give every technique a name ('The founder-from line'), not a description.
6. One point per slide: a headline plus 15 to 35 words, never over 50.
7. Last slide: a short recap and one ask (follow, save, or read the post). One ask, not three, and no 'comment X to get it'.
8. Write the post text as its own hook plus 2 to 4 lines on why to swipe; not a repeat of slide 1 and not 'see attached'. No link inside the slides.
9. Keep every number, name and claim exactly as the source gives it. Never invent statistics, customers, results or first-person experience ('when I ran…', 'we cut churn…'): if a line needs the person's own result and it isn't given, write [NEED: your result] or use the claim form instead.
10. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- ≤ 12 slides
- every slide ≤ 50 words
- cover ≤ 8 words
- 3 angles offered
- no AI-tell words or em dashes

## Output
```json
{"angles": [{"angle": "one line", "why": "why it can carry the slides"}], "picked": 0, "framework": "A|B|C|D|E and why", "covers": ["three cover options"], "slides": [{"role": "cover|point|closing", "texts": ["headline", "body"]}], "post": "the post text"}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
