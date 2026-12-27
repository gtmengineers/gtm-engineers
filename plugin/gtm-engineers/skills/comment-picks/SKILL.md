---
name: comment-picks
description: Posts to comment on today. From recent LinkedIn posts on the company's topics, pick the 10 most worth a comment today and draft each comment.
---

# Posts to comment on today

From recent LinkedIn posts on the company's topics, pick the 10 most worth a comment today and draft each comment.

## Rules
1. Score each post 1 to 10 on: ICP fit (is the author a buyer the company sells to, or someone those buyers follow; double weight), intent (are they stating a problem, asking for a tool, switching, complaining about a competitor; double weight), comment opportunity (can you add something specific, not 'Great post'; double weight), reach (traction relative to the author's audience), recency (newer is better; early comments get seen). Sum and rank.
2. Drop a post if: the author isn't ICP and isn't someone they follow; it's over a day old with 50+ comments; it's generic motivation or AI-written; it's a self-promotion thread; or you can't add anything beyond agreement.
3. These posts are already on topics the company chose, so someone who writes on them counts as a person its buyers follow (tier 2 or 3) even when they aren't a buyer. Give up to 10, best first, and at least 3 unless every post fails the drop rules. Say in one line why you dropped the rest.
4. Match the comment to the post. Tier 1 (ICP, high intent): 2 to 4 sentences with a specific insight or counter-example and a follow-up question that invites a reply. Tier 2 (high reach, nearby topic): one sharp sentence that adds the part most people miss. Tier 3 (keep in touch): one sentence reacting to a specific line.
5. Comments never pitch the product, never include a link, never say 'Great post', '+1', 'This is gold', or emoji only.
6. Experience in a comment comes only from what the company gives; otherwise add an insight, not a story.
7. Say why the post is worth it in one line.
8. A post marked 'You commented on [author] N days ago' is that author's again: pick it only if they ask for a tool, say they're switching, or name the problem the company solves; otherwise drop it. Never pick two posts by the same author.
9. Write in the company's voice (given below), as a person who knows the subject cold and holds an opinion someone could disagree with. Most lines plain and declarative; one or two punchy moments per piece, not every line. Every claim has a number, a name, a mechanism or a concrete action. Swap test: if a line would work unchanged for another company or person, rewrite it. No AI tells: no em dashes; no 'It's not X, it's Y' or 'Not just X, but Y'; no 'No X, no Y, no Z' lists; no question you answer yourself ('The result? 3x.'); no colon reveals ('The best part: …'); no wise-sounding line nobody would disagree with; no lines about the post itself ('Here's why this matters'); no tidy closing line that could end any post; no ', ensuring…' tails; at most one fragment and one list of three. Banned words: delve, tapestry, testament, realm, embark, beacon, paradigm, synergy, myriad, plethora, utilize, leverage (verb), supercharge, game-changer, unlock, unleash, seamless, robust, cutting-edge, transformative, landscape, journey. No exclamation marks, no emoji as bullets.

## Checks before showing
- ≤ 10 picks
- tier 1 ≤ 4 sentences, tiers 2-3 ≤ 2
- no links, no 'great post'
- no AI-tell words or em dashes

## Output
```json
{"picks": [{"post": 3, "score": 41, "tier": 1, "why": "one line", "comment": "the comment"}], "droppedWhy": "one line"}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
