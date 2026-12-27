import { t } from "@/lib/i18n";
// Ideas in the new Search: the same regrouping as Recommendations, so both UIs show the
// same rows. One row per page (the others are its related searches, "+N similar"); planning a row merges the rest of its
// group onto it first, so the page covers them all; hiding a row hides its whole group.
import { contentIdeas } from "@/lib/keyword-groups";
import { keywordKey } from "@/lib/keyword-title";
import { NOT_RELEVANT } from "@/lib/store/actions-plan";
import type { State } from "@/lib/types";

type Acts = { merge: (from: string, into: string) => void; planKeywords: (ids: string[]) => string[]; notRelevant: (ids: string[]) => void };

export function ideaGroups(s: State, a: Acts) {
  const planned = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => keywordKey(p.keyword)));
  const inPlan = (k: string) => planned.has(keywordKey(k));
  const ideas = contentIdeas(s.candidates, inPlan, NOT_RELEVANT);
  const idsOf = new Map(ideas.map((g) => [g.id, g.ids]));
  /** Every id in the groups of these rows. */
  const all = (ids: string[]) => [...new Set(ids.flatMap((id) => idsOf.get(id) ?? [id]))];
  const planGroup = (id: string) => { for (const o of idsOf.get(id) ?? []) if (o !== id) a.merge(o, id); return id; };
  return {
    ideas, inPlan, all,
    /** Plan these rows (each takes its group); returns the new page ids. */
    plan: (ids: string[]) => a.planKeywords(ids.map(planGroup)),
    /** Hide these rows and everything grouped under them; returns what was hidden (for Undo). */
    hide: (ids: string[]) => { const each = all(ids); a.notRelevant(each); return each; },
  };
}

/** "+3 similar" under a row, with the searches it also covers in the hover. */
export const similarLine = (related: string[] | undefined) => (related?.length ? { text: t("+{value1} similar", { value1: related.length }), hover: t("One page covers these too: {value1}", { value1: related.join(", ") }) } : null);
