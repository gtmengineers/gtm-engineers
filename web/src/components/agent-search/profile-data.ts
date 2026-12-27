// @demo-data — Search & AI answers' profile: one kit ProfileCard, filled from here. Demo data for Fernway.
import type { ProfileSpec } from "@/components/agent-ui/kit";

export const SEARCH_PROFILE: ProfileSpec = {
  job: "Plans keywords, writes pages with your AI, and keeps them ranking in Google and AI answers.",
  budget: { approved: 50, used: 18.6, by: "Sarah Kim", atLimit: "stops and asks you" },
  onOwn: ["Check rankings every Monday", "Check AI answers (ChatGPT, Perplexity, Google)", "Spot pages losing clicks", "Score drafts against today's top 10"],
  asks: [{ what: "Publish a page", who: "Sarah" }, { what: "Refresh a live page", who: "Sarah" }, { what: "Buy keyword data", who: "Sarah" }],
  never: ["Name a competitor without your yes", "Publish without your review", "Change a page's address"],
  skills: [
    { name: "SEO audit", source: "marketingskills · Corey Haines (MIT)" },
    { name: "AI SEO", source: "marketingskills · Corey Haines (MIT)" },
    { name: "Content brief", source: "GTM Engineers" },
  ],
  tools: [
    { name: "Search Console", state: "connected", for: "Clicks and positions" },
    { name: "Webflow", state: "connected", for: "Publishes pages after your yes" },
    { name: "Claude", state: "connected", for: "Writes on your own plan" },
    { name: "Google Analytics", state: "later", for: "visits from search" },
  ],
  schedules: [
    { what: "Rankings check", when: "Mondays 6:00", price: "$0.12 a run" },
    { what: "AI answers check", when: "Mondays 6:30", price: "$0.30 a run" },
  ],
  settings: { notifications: "Drafts ready and pages losing clicks · in the app", voice: "Clear, expert, no fluff · from Company › Voice" },
  alerts: { events: ["A page loses clicks for 2 weeks", "A competitor starts ranking above you", "AI answers stop mentioning you"], rules: [{ id: "clicks", event: "A page loses clicks for 2 weeks", timing: "In the morning summary", where: ["app"], on: true }] },
};
