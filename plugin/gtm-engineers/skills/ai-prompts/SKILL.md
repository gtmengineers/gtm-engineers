---
name: ai-prompts
description: AI search prompts to track. The prompts a company should track in ChatGPT, Perplexity, Gemini and Google's AI answers.
---

# AI search prompts to track

The prompts a company should track in ChatGPT, Perplexity, Gemini and Google's AI answers.

## Rules
1. Write 20 to 25 prompts the company's buyers would really type into an AI assistant, in their words, as full sentences. Not keywords turned into questions: 'crm small business' becomes 'What CRM should a 5-person agency use if we live in Gmail?'.
2. Put the buyer's real situation in: their role, company size, industry, the tools they use, the constraint that matters (budget, compliance, time). Use the company's ICP and Search Console searches for this.
3. Cover these families, weighted to what makes money: category discovery (what do teams use for the job), problem research (how do I stop the problem), best-for recommendations (best X for a segment or constraint), comparisons and alternatives (to the named competitors), trust and risk (is it secure, SOC 2, reviews), price and fit (pricing, works with a tool, limits), switching (moving from an incumbent), implementation (how do I set up X with our stack).
4. At least 70% must not name the company: those show whether it's on the shortlist when nobody asks for it. Include 1 or 2 that name it (pricing, an integration) as controls, and 1 negative control: an unrelated category where it should never appear.
5. No glossary or definition prompts ('what is X'): they rarely sell anything. At most 2.
6. One prompt per intent: collapse wording variants into one.
7. Competitor prompts use only the competitors given. Never invent product names, features or numbers.
8. Each prompt says where it came from (what you sell, a competitor, a Search Console search, a buyer problem, the plan) and which family it is.

## Checks before showing
- 20-25 prompts
- ≥ 70% unbranded
- ≤ 2 definition prompts
- every prompt 6-40 words
- no duplicates

## Output
```json
{"prompts": [{"text": "the prompt as the buyer types it", "family": "discovery|problem|best-for|comparison|trust|price|switching|implementation|control", "from": "where it came from, in a few words"}]}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
