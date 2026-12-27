// Actions, B: "I already have the article". The customer's own text lands straight In review with the editor,
// guidelines and Content Score; no research, no writing job, nothing waits on their AI. "Check it against the top 10"
// runs the brief's research later (paid, said on the button) to fill the score's targets and terms.
import { isLive } from "../mode";
import { jobKey } from "../search-live";
import { scoreOwnKeyword } from "../search-kit";
import { spent } from "../search-costs";
import type { Block, Page, State } from "../types";
import { now, stamp, store, today } from "./state";
import { findPage, pageLog, redate, toPage } from "./page-kit";
import { ensureJob, marketOf } from "./live-jobs";

/** The check against the top 10 is in flight for this page (its job or the demo's timer), not just asked for once. */
export const checkingTop = (s: State, p: Page) => !!p.checkingTop && (isLive() ? !!s.jobs?.[jobKey("research", p.id)] : s.pending.some((j) => j.kind === "checkTop" && j.data.pageId === p.id));

const FROM: Record<NonNullable<Page["imported"]>["from"], string> = { paste: "pasted", file: "uploaded", link: "read from a link" };

export const importActions = {
  /** A page from the customer's own article. Returns its id. `costUsd`: what reading the link cost, for History. */
  importContent(o: { keyword: string; market?: { country: string; language: string }; folder?: string; title: string; meta: string; blocks: Block[];
    from: NonNullable<Page["imported"]>["from"]; name?: string; costUsd?: number }) {
    let id = "";
    store.set((s) => {
      const k = o.keyword.trim().toLowerCase();
      const c = s.candidates.find((x) => x.keyword === k) ?? scoreOwnKeyword(k);
      s.candidates = s.candidates.filter((x) => x.keyword !== k);
      const np = toPage(c, Math.min(0, ...s.pages.map((x) => x.order)) - 1, today());
      const title = o.title.trim() || o.blocks.find((b) => b.kind === "h1")?.text || k;
      const blocks = o.blocks.map((b) => (b.kind === "h1" ? { ...b, text: title } : b));
      const words = blocks.filter((b) => b.kind !== "h1").reduce((n, b) => n + b.text.split(/\s+/).filter(Boolean).length, 0);
      Object.assign(np, {
        state: "review", round: 1, flags: [], startedOn: today(), t: now(), folder: o.folder || undefined, template: "Your own article", selfWrite: true,
        market: o.market && (o.market.country !== s.context?.country || o.market.language !== s.context?.language) ? o.market : undefined,
        versions: [{ v: 1, at: stamp(), blocks, by: "you" }],
        // The outline is the article's own: its title, description and sections (no angle, no planned links).
        outline: { angle: "", angles: [], titles: [title], title, meta: o.meta.trim(), sections: blocks.filter((b) => b.kind === "h2").map((b) => ({ h: b.text, tag: "everyone", question: b.text, terms: [], block: "paragraph" })), linksOut: [], linksIn: [], schema: "Article", target: words },
        imported: { from: o.from, ...(o.name ? { name: o.name.slice(0, 300) } : {}) },
      } satisfies Partial<Page>);
      np.log = [{ at: stamp(), text: `Your own article, ${FROM[o.from]}${o.name ? ` (${o.name.slice(0, 80)})` : ""}${spent(o.costUsd)} · no brief, nothing written` }];
      s.pages.push(np); id = np.id; redate(s);
    });
    return id;
  },
  /** "Check it against the top 10": the brief's research for an imported page, so the score has targets and terms.
   *  The page stays In review; the article isn't touched. */
  checkTop(pageId: string) {
    store.set((s) => {
      const p = findPage(s, pageId); if (!p || checkingTop(s, p)) return;
      p.checkingTop = now(); pageLog(p, `Checking it against the top 10 for “${p.keyword}”`);
      if (isLive()) {
        ensureJob(s, "research", p.id, () => ({ keyword: p.keyword, market: marketOf(s, p), site: s.context?.site ?? "", basisTop: p.basisTop ?? 10, company: s.context?.company ?? "", offerings: s.context?.offerings ?? [] }));
        return;
      }
      s.pending.push({ kind: "checkTop", due: now() + 4000, data: { pageId } });
    });
  },
  /** The SEO title of a page whose title is typed, not picked from suggestions (an imported article): also its H1. */
  setTitle(pageId: string, title: string) {
    store.set((s) => { const p = findPage(s, pageId); const o = p.outline; if (!o) return; o.title = title; o.titles = [title, ...o.titles.slice(1).filter((t) => t !== title)];
      const h = p.versions.at(-1)?.blocks.find((b) => b.kind === "h1"); if (h) h.text = title; });
  },
};
