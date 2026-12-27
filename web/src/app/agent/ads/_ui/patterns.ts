
import { msg } from "@/lib/i18n";
// Ads' shared-pattern entries: the keyword plan in the Library, its keyword tools in Flows › Tools (data tools named,
// the gateway never), and a typed ask for every capability.
import { addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
import { flowIntents, goTo } from "../../linkedin/_shared/patterns";
import type { MFlow } from "../../linkedin/_shared/types";

export function registerAds(flows: MFlow[]) {
  addLibraryItems([
    { id: "ads-plan-competitors", kind: "Keywords", name: msg("Google Ads plan: Competitor keywords"), by: "Ads", rows: 21, updated: "Dec 6", list: "ads.planKeywords",
      decorate: (spec) => ({ ...spec, addMany: { noun: [msg("keyword"), msg("keywords")], column: "kw", price: msg("$0.002 a keyword") } }) },
  ]);
  addTools([
    { id: "ads.ideas", agent: "ads", name: msg("Keyword ideas (Google Keyword Planner)"), line: msg("Ideas, volumes and top-of-page bids from your account"), price: msg("Included"),
      inputs: [{ id: "seed", label: msg("Seed keyword or site"), initial: "contract management software" }], action: "ads.tool.ideas" },
    { id: "ads.bids", agent: "ads", name: msg("Competitor bids (SpyFu)"), line: msg("Keywords a competitor buys on Google"), price: msg("$0.30 a competitor"),
      inputs: [{ id: "site", label: msg("Competitor"), options: ["ironclad.com", "linksquares.com", "spotdraft.com"], initial: "ironclad.com" }], action: "ads.tool.bids" },
    { id: "ads.volume", agent: "ads", name: msg("Search volume (DataForSEO)"), line: msg("Monthly searches for a list of keywords"), price: msg("$0.002 a keyword"),
      inputs: [{ id: "kws", label: msg("Keywords"), initial: "clm software, clause library software" }], action: "ads.tool.volume" },
  ]);
  addIntents([
    ...flowIntents("ads", "Ads", flows, { keywords: ["keyword plan", "google ads keywords"], campaigns: ["campaigns", "google ads results", "cost per conversion"], meta: ["meta ads", "facebook ads"] }),
    { id: "tool:ads.ideas", label: msg("Keyword ideas"), agent: "ads", sub: msg("Tool · Google Keyword Planner"), phrases: ["keyword ideas", "keyword planner"], go: goTo("flows:tool:ads.ideas") },
    { id: "tool:ads.bids", label: msg("Competitor bids"), agent: "ads", sub: msg("Tool · SpyFu"), phrases: ["competitor bids", "what do they bid on", "spyfu"], go: goTo("flows:tool:ads.bids") },
    { id: "tool:ads.volume", label: msg("Search volume"), agent: "ads", sub: msg("Tool · DataForSEO"), phrases: ["search volume", "how many searches"], go: goTo("flows:tool:ads.volume") },
    { id: "lib:ads-plan", label: msg("Google Ads keyword plan"), agent: "ads", sub: msg("Library › Keywords"), phrases: ["keyword plan table", "export keywords", "past plans"], go: goTo("library:ads-plan-competitors") },
  ]);
}
