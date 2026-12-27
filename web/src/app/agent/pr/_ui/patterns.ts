
import { msg } from "@/lib/i18n";
// PR & Media's shared-pattern entries: the journalist list in the Library, news search in Flows › Tools, and a typed
// ask for every capability.
import { addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
import { flowIntents, goTo } from "../../linkedin/_shared/patterns";
import type { MFlow } from "../../linkedin/_shared/types";
import { PR_VIEW_INTENTS } from "./views";

export function registerPr(flows: MFlow[]) {
  addLibraryItems([
    { id: "pr-legal-press", kind: "Lists", name: msg("Legal tech press"), by: "PR & Media", rows: 8, updated: "Dec 6", list: "pr.legalPress",
      decorate: (spec) => ({ ...spec, addMany: { noun: [msg("journalist"), msg("journalists")], column: "name", price: msg("$0.01 a found email") } }) },
  ]);
  addTools([
    { id: "pr.news", agent: "pr", name: msg("News search"), line: msg("Articles from the last 30 days, with the journalist"), price: msg("$0.01 a search"),
      inputs: [{ id: "q", label: msg("Topic"), initial: "contract AI" }], action: "pr.tool.news" },
  ]);
  addIntents([
    // Ideas, Journalists, Pitches and Coverage are header-menu views now: their plain words open the view; the flows
    // keep their own names ("Find journalists", "Today's story ideas") and Coverage's check is the view's Check now.
    ...flowIntents("pr", "PR & Media", flows.filter((f) => f.id !== "coverage"), { ideas: ["what to pitch"], journalists: ["find journalists", "find reporters"], podcasts: ["podcasts", "be a guest"] }),
    ...PR_VIEW_INTENTS,
    { id: "tool:pr.news", label: msg("News search"), agent: "pr", sub: msg("Tool"), phrases: ["news", "articles", "news search"], go: goTo("flows:tool:pr.news") },
    { id: "lib:pr-press", label: msg("Legal tech press"), agent: "pr", sub: msg("Library › Lists"), phrases: ["journalist list", "press list", "my journalists"], go: goTo("library:pr-legal-press") },
  ]);
}
