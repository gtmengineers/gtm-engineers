import { t } from "@/lib/i18n";
// Newsletter's shared-pattern entries: its issues in the Library, a typed ask for every capability.
import { addIntents, addLibraryItems } from "@/components/agent-ui/kit";
import { flowIntents, goTo } from "../../linkedin/_shared/patterns";
import type { MFlow } from "../../linkedin/_shared/types";
import "./header-views";

export function registerNewsletter(flows: MFlow[]) {
  // Rows: the endpoint's total (lib/data/demo/newsletter.ts): 5 sent + #8.
  addLibraryItems([
    { id: "nl-issues", kind: t("Issues"), name: t("The Clause issues"), by: "Newsletter", rows: 6, updated: "Dec 1", list: "newsletter.libraryIssues", display: "cards" },
  ]);
  addIntents([
    ...flowIntents("newsletter", "Newsletter", flows, { plan: ["next issue", "newsletter plan"], report: ["click rate", "how did the issue do", "newsletter results"] }),
    { id: "lib:nl-issues", label: t("Newsletter issues"), agent: "newsletter", sub: t("Library › Issues"), phrases: ["issues library", "export issues"], go: goTo("library:nl-issues") },
  ]);
}
