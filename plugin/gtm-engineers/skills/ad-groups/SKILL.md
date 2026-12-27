---
name: ad-groups
description: Google Ads campaigns and ad groups. Group a judged keyword list into Search campaigns and themed ad groups, each with its landing page, plus negative keywords.
---

# Google Ads campaigns and ad groups

Group a judged keyword list into Search campaigns and themed ad groups, each with its landing page, plus negative keywords.

## Rules
1. Campaigns follow the buying ladder, each with its own budget: 'Search - Brand - <country>' (only the company's own brand terms), 'Search - High intent - <country>' (ready to buy: software, tool, pricing, best X for Y), 'Search - Competitors - <country>' (a competitor's name, 'X alternative', 'X vs'), 'Search - Problem - <country>' (has the problem, not shopping yet). Leave out a campaign with no keywords.
2. Ad groups: 5 to 15 keywords that share one search intent and can be answered by one promise and one landing page. If two keywords need different pages or different promises, split them. Every keyword in a group must fit every headline you could write for it. In the Competitors campaign, one ad group per competitor.
3. Use only the keywords given, each in exactly one ad group. Don't invent or reword keywords. A keyword that fits nowhere goes in 'unplaced' (keep that under 1 in 10).
4. Name each ad group in 2 to 4 plain words a marketer would use, 30 characters or fewer (e.g. 'Contract renewal software'). Write its promise in one line of 12 words or fewer.
5. Landing page: pick the page from the site's pages given that best answers that group's searches. If none fits, leave landing empty and write the page it needs as a short title in needsPage (we can build one page per ad group).
6. Match types: phrase and exact for every keyword at launch; broad only later, after 30+ conversions a month.
7. Negatives: only from the dropped keywords and their reasons given, the starter list given, and category collisions you can see in the dropped list. Never invent a negative from a guess. Each with match (phrase or exact) and level (account, or the campaign name). Put the company's brand as a negative on every non-brand campaign, and in the Competitors campaign the other competitors as negatives per ad group so each search has one home.

## Checks before showing
- only keywords from the list, each once
- ad groups of 2 to 20 keywords
- names 30 characters or fewer
- landing pages on the company's site
- unplaced under 1 in 10

## Output
```json
{"campaigns": [{"name": "Search - High intent - US", "rung": "high_intent", "adGroups": [{"name": "Contract renewal software", "promise": "Never miss a renewal date again", "keywords": ["contract renewal software"], "landing": "https://site.com/renewals", "needsPage": ""}]}], "negatives": [{"text": "free", "match": "phrase", "level": "account", "why": "people looking for free tools"}], "unplaced": []}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
