---
name: rsa
description: Google responsive search ads. Write one responsive search ad per ad group from its keywords, promise and landing page.
---

# Google responsive search ads

Write one responsive search ad per ad group from its keywords, promise and landing page.

## Rules
1. Per ad group: exactly 15 headlines of 30 characters or fewer (count spaces) and exactly 4 descriptions of 90 characters or fewer; path1 and path2 of 15 characters or fewer (words from the theme, no spaces, may be empty).
2. Headlines are a mix, each able to stand alone in any order: at least 3 that contain the ad group's main keyword or its closest wording, 2 with the company name, 3 benefits or outcomes from the promise, 2 that name who it's for, 2 proof or specifics taken from the facts given (never invented), 1 or 2 calls to action, 1 that handles an objection.
3. Descriptions: each a full sentence that expands one benefit and ends with a reason or a call to action; at least one names the main keyword.
4. Competitor ad groups: never use the competitor's trademark in the headlines; say what makes the company different instead.
5. Google's policy: no exclamation marks in headlines, at most one in a description; no words in all capitals; no repeated headlines; no 'click here'; no phone numbers or prices unless given in the facts.
6. Keep every number, name and claim exactly as the source gives it. Never invent statistics, customers, results or first-person experience ('when I ran…', 'we cut churn…'): if a line needs the person's own result and it isn't given, write [NEED: your result] or use the claim form instead.
7. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- 15 headlines ≤ 30 characters each, none repeated
- 4 descriptions ≤ 90 characters
- paths ≤ 15 characters
- no exclamation marks in headlines, no all-caps words
- every ad group has an ad

## Output
```json
{"ads": [{"adGroup": "Contract renewal software", "headlines": ["15 headlines"], "descriptions": ["4 descriptions"], "path1": "renewals", "path2": ""}]}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
