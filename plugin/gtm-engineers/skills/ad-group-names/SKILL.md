---
name: ad-group-names
description: Google Ads ad group names, promises and pages. Name ad groups that are already grouped, write each one's promise, pick its landing page, and list the negative keywords.
---

# Google Ads ad group names, promises and pages

Name ad groups that are already grouped, write each one's promise, pick its landing page, and list the negative keywords.

## Rules
1. The keywords are already in their ad groups. Don't move, add or reword keywords; return every ad group by its id.
2. Name each ad group in 2 to 4 plain words a marketer would use, 30 characters or fewer (e.g. 'Contract renewal software'), different from every other ad group's name. Competitor groups: '<Competitor> alternative'.
3. Promise: one line of 12 words or fewer that answers every keyword in the group: the outcome the searcher wants, in their words.
4. Landing page: pick the page from the site's pages given that best answers that group's searches. If none fits, leave landing empty and write the page it needs as a short title in needsPage (we can build one page per ad group).
5. Negatives: only from the dropped keywords and their reasons given, the starter list given, and category collisions you can see in the dropped list. Never invent a negative from a guess. Each with match (phrase or exact) and level (account, or the campaign name). Put the company's brand as a negative on every non-brand campaign.

## Checks before showing
- every ad group id returned once
- names 30 characters or fewer, all different
- promises 12 words or fewer
- landing pages on the company's site

## Output
```json
{"groups": [{"id": "g1", "name": "Contract renewal software", "promise": "Never miss a renewal date again", "landing": "https://site.com/renewals", "needsPage": ""}], "negatives": [{"text": "free", "match": "phrase", "level": "account", "why": "people looking for free tools"}]}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
