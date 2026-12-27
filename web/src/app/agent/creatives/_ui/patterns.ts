
import { msg } from "@/lib/i18n";
// Creatives' shared-pattern entries: approved creatives in the Library, its "More tools" in Flows › Tools, and a typed
// ask for every capability (including Products, which now live in Settings › Company › Products).
import { addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
import { flowIntents, goTo } from "../../linkedin/_shared/patterns";
import type { MFlow } from "../../linkedin/_shared/types";
import { approvedLibraryView, CREATIVES_VIEW_INTENTS } from "./views";

export function registerCreatives(flows: MFlow[]) {
  addLibraryItems([
    { id: "cr-approved", kind: "Creatives", name: msg("Approved creatives"), by: "Creatives", rows: 6, updated: "Dec 5", list: "creatives.approvedList", view: approvedLibraryView },
  ]);
  addTools([
    { id: "creatives.adlib", agent: "creatives", name: msg("Ad library search"), line: msg("1,067 LinkedIn B2B ads by company, stage and hook"), price: msg("Included"), panel: "adlib",
      inputs: [{ id: "q", label: msg("Company or words"), initial: "security" }, { id: "stage", label: msg("Stage"), options: ["Any", "Awareness", "Consideration", "Conversion"], initial: "Any" }], action: "creatives.tool.adlib" },
    { id: "creatives.resize", agent: "creatives", name: msg("Resize to every size"), line: msg("One approved picture in LinkedIn, Meta and Google sizes"), price: msg("$0.01 a size"), panel: "make:set",
      // The approved pictures to pick from (the tool's input choices).
      inputs: [{ id: "pic", label: msg("Picture"), options: ["SOC 2 in a day, not a quarter", "missed renewals in 3 months", "We stopped finding renewals after they happened.", "Your clause library is lying to you.", "Renewals you can see coming", "Find any clause in 3 seconds"], initial: "SOC 2 in a day, not a quarter" }], action: "creatives.tool.resize" },
  ]);
  addIntents([
    // Swipe files and Approved creatives are header-menu views now: their words open the view, not the flow.
    ...flowIntents("creatives", "Creatives", flows.filter((f) => f.id !== "swipe" && f.id !== "approved"), { ads: ["ad creative", "proof ads"], carousel: ["slides", "carousel"], library: ["find ad ideas", "swipe"] }),
    ...CREATIVES_VIEW_INTENTS,
    { id: "tool:creatives.adlib", label: msg("Ad library search"), agent: "creatives", sub: msg("Tool"), phrases: ["search the ad library", "ads by company", "competitor ads"], go: goTo("flows:tool:creatives.adlib") },
    { id: "tool:creatives.resize", label: msg("Resize to every size"), agent: "creatives", sub: msg("Tool"), phrases: ["resize", "every size", "make sizes"], go: goTo("flows:tool:creatives.resize") },
    { id: "lib:cr-approved", label: msg("Approved creatives"), agent: "creatives", sub: msg("Library › Creatives"), phrases: ["approved creatives in the library", "my creatives", "download creatives"], go: goTo("library:cr-approved") },
    { id: "settings:products", label: msg("Products"), agent: "creatives", sub: msg("Settings › Company › Products"), phrases: ["products", "what we sell", "product list"], go: () => window.dispatchEvent(new CustomEvent("media:settings", { detail: "products" })) },
  ]);
}
