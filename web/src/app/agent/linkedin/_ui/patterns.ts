import { t } from "@/lib/i18n";
// LinkedIn's shared-pattern entries: its posts and the engagers list in the Library,
// LinkedIn post search in Flows › Tools, and a typed ask for every capability.
import { addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
import { flowIntents, goTo, runFlow } from "../_shared/patterns";
import type { MFlow } from "../_shared/types";
import "./views";

export function registerLinkedIn(flows: MFlow[]) {
  // Library rows counts are the endpoints' totals (lib/data/demo/linkedin.ts): 9 planned + 6 posted, 88 engagers.
  addLibraryItems([
    { id: "li-posts", kind: "Posts", name: t("LinkedIn posts"), by: "LinkedIn", rows: 15, updated: "Today", list: "linkedin.libraryPosts", display: "cards" },
    { id: "li-engagers-soc2", kind: "Lists", name: t("Engagers: Our SOC 2 report is out"), by: "LinkedIn", rows: 88, updated: "Today", list: "linkedin.engagers",
      decorate: (spec) => ({ ...spec, addMany: { noun: ["person", "people"], column: "person", price: "$0.03 a found email" } }) },
  ]);
  addTools([
    { id: "linkedin.posts", agent: "linkedin", name: t("LinkedIn post search"), line: t("Recent posts on a topic, with reactions"), price: "$0.003 a search",
      inputs: [{ id: "topic", label: t("Topic"), initial: "clause libraries" }, { id: "since", label: t("From"), options: ["Last 7 days", "Last 30 days"], initial: "Last 30 days" }],
      action: "linkedin.postSearch" },
  ]);
  addIntents([
    ...flowIntents("linkedin", "LinkedIn", flows, { plan: ["next week", "posting plan", "content calendar"], post: ["draft a post", "write about"], trending: ["trending", "what to post"], comment: ["comments", "reply to comments"], results: ["post stats", "impressions"], infographic: ["infographic", "picture for a post"] }),
    { id: "tool:linkedin.posts", label: t("LinkedIn post search"), agent: "linkedin", sub: t("Tool"), phrases: ["linkedin posts", "post search", "find posts about"], go: goTo("flows:tool:linkedin.posts") },
    { id: "lib:li-posts", label: t("LinkedIn posts"), agent: "linkedin", sub: t("Library › Posts"), phrases: ["posts library", "export posts"], go: goTo("library:li-posts") },
    { id: "lib:li-engagers", label: t("Engagers list"), agent: "linkedin", sub: t("Library › Lists"), phrases: ["engagers", "who engaged", "turn engagers into a list"], go: goTo("library:li-engagers-soc2") },
    { id: "li:week", label: t("Next week's posts"), agent: "linkedin", sub: "LinkedIn", phrases: ["week", "next week", "scheduled posts"], go: runFlow("linkedin", "plan") },
  ]);
}
