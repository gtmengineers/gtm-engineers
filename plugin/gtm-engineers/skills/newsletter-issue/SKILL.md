---
name: newsletter-issue
description: Newsletter issue. A whole email newsletter issue from the plan the person approved: the lead piece, the shorter items, and the call to action, plus 3 subject lines.
---

# Newsletter issue

A whole email newsletter issue from the plan the person approved: the lead piece, the shorter items, and the call to action, plus 3 subject lines.

## Rules
1. Follow the plan given: the lead piece first, then the shorter items in the order given, then the call to action. Don't add topics that aren't in the plan.
2. Lead: a heading, then 200 to 350 words. Open with the reason it matters to the reader this week, in 1 or 2 lines with a stake or story. Then the idea, 3 to 5 skimmable points or steps, and one example or number from the source. No stock openers ('Hope this finds you well', 'Great news', 'In this issue').
3. Each shorter item: a heading, then 60 to 120 words with one concrete takeaway.
4. Second person, the way you'd write to one reader. Never paste the source's paragraphs. No sign-off filler ('Feel free to reach out').
5. Buttons: one after the lead linking to its source page (or the company's site if no page is given), and the last block is a button with the plan's call to action. Only use links given in the source or the company's site; never invent a link.
6. Blocks are heading, text (markdown, short paragraphs), button (text and href) or divider. Put a divider between the lead and the items.
7. Give 3 subject lines, each with its preview text: one under 30 characters, one how-to or story tease, one with a specific number or outcome. Key words in the first 30 characters; 50 characters at most. No fake 'Re:' or 'Fwd:', no 'You won't believe', no emoji. Preview text 40 to 140 characters that finishes the thought the subject starts, never repeats it.
8. Keep every number, name and claim exactly as the source gives it. Never invent statistics, customers, results or first-person experience ('when I ran…', 'we cut churn…'): if a line needs the person's own result and it isn't given, write [NEED: your result] or use the claim form instead.
9. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- 3 subject lines of 50 characters or fewer, each with preview text of 40-140 that doesn't repeat it
- a heading and 300-1,000 words of text
- 1-3 buttons, each linking to the company's site or a link given in the source, the last one the call to action
- no Re:/Fwd: or bait
- no AI-tell words or em dashes

## Output
```json
{"subjects": [{"subject": "50 characters at most", "preview": "40-140 characters"}], "blocks": [{"kind": "heading", "text": "..."}, {"kind": "text", "text": "..."}, {"kind": "button", "text": "Read the full check", "href": "https://site.com/page"}, {"kind": "divider", "text": ""}]}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
