// @demo-data
// ABM's profile: one kit ProfileCard, filled from here. Demo data for Fernway.
import type { ProfileSpec } from "@/components/agent-ui/kit";

export const ABM_PROFILE: ProfileSpec = {
  job: "Warms up your target accounts with ads and pages, and tells sales when one is ready.",
  budget: { approved: 350, used: 212.4, by: "Sarah Kim", atLimit: "pauses ads and asks you" },
  onOwn: ["Score accounts from visits, hires and news", "Move accounts between stages", "Refresh each account's buying group", "Pause ads on accounts that went quiet"],
  asks: [{ what: "Launch or change an ad", who: "Sarah" }, { what: "Hand an account to sales", who: "Jordan" }, { what: "Send a gift", who: "Sarah" }, { what: "Add accounts to the list", who: "Jordan" }],
  never: ["Use a person's private data in a score", "Spend on accounts sales owns without asking", "Name a competitor in an ad without your yes"],
  skills: [
    { name: "Account research", source: "GTM Engineers" },
    { name: "Paid ads", source: "marketingskills · Corey Haines (MIT)" },
    { name: "Landing page copy", source: "marketingskills · Corey Haines (MIT)" },
  ],
  tools: [
    { name: "LinkedIn Ads", state: "connected", for: "Runs the account ads" },
    { name: "HubSpot", state: "connected", for: "Owners, deals and stages" },
    { name: "Google Ads", state: "later", for: "search ads to target accounts" },
    { name: "Apollo", state: "connected", for: "Buying groups" },
  ],
  schedules: [
    { what: "Account scores", when: "Every night 2:00" },
    { what: "Monday report", when: "Mondays 7:00", price: "$0.40 a run" },
  ],
  settings: { notifications: "Accounts that turn sales-ready · email and in the app", voice: "Short, plain, no hype · from Company › Voice" },
  alerts: { events: ["An account turns Sales ready", "A buying group member visits pricing", "Ad spend hits 80% of the budget"], rules: [{ id: "ready", event: "An account turns Sales ready", timing: "Right away", where: ["app", "email"], on: true }] },
};
