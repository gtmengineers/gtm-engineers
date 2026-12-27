import { msg } from "@/lib/i18n";
// ABM's hover words: stages, tiers and the words on its screens. Loaded on every agent page.
import { addHints } from "@/components/agent-ui/kit";

addHints({
  "Target": msg("On your list; no sign of interest yet. ABM warms it up with ads and content."),
  "Aware": msg("Someone there has seen you (an ad, a visit). Next: get them to engage."),
  "Interested": msg("Several people engaged this month. Next: give sales a reason to reach out."),
  "Sales ready": msg("Enough signals to hand to sales. Next: Jordan picks it up."),
  "Opportunity": msg("Sales is working a deal here. ABM keeps their buying group warm."),
  "Won": msg("They bought. ABM stops spending on them."),
  "Tier 1": msg("Your best-fit accounts: the most spend and one-to-one work."),
  "Tier 2": msg("Good fit: shared plays, lighter spend."),
  "Tier 3": msg("Fit is loose: low-cost plays only."),
  "Buying group": msg("The people at the account who decide, use and sign off."),
  "Signals": msg("What the account did lately: visits, hires, news. They move the score."),
  "Score": msg("How ready the account looks, 0–100, from fit and signals."),
});
