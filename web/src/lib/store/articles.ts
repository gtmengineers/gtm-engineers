// work saved before "every idea is a new article". Ideas and planned pages that were set to replace one of
// the company's service or product pages become new articles that link to that page instead. Drafts are kept. Runs
// once the company's copy has loaded; each page says what changed in its activity, and one notice says it overall.
import { isArticlePath, pathOf } from "../article";
import type { Page, State } from "../types";
import { current, notify, pageLog } from "./page-kit";
import { uid } from "../uid";

export const folderOf = (s: State) => s.connections.publish?.folder || (s.connections.publish?.detected?.kind === "github" ? s.connections.publish.detected.folder : "") || "";

/** Is a rewrite what's offered first for this page? Articles; for a service, product or company page it's a supporting
 *  article, with "Rewrite this page instead" beside it. */
export const canRewrite = (s: State, url: string) => isArticlePath(url, folderOf(s));
/** The audit button's words for a page: what really happens when it's pressed. */
export const auditVerb = (s: State, url: string) => (canRewrite(s, url) ? "Optimize" : "Write a supporting article");
/** The page in the plan for an audited page: its rewrite, or the supporting article that links to it. */
export const plannedFor = (s: State, url: string) => { const path = pathOf(url) || url; return s.pages.find((x) => x.state !== "stopped" && ((x.url === url && x.action === "improve") || x.linksTo === path)); };

/** Cheap look before the copy store.maybe makes (the engine ticks every 400 ms). */
export const needsUpgrade = (s: State) => s.candidates.some((c) => c.action === "improve")
  || s.pages.some((p) => p.action === "improve" && !!p.url && !p.replaceOk && !p.rewriteOk && !["published", "pr", "stopped"].includes(p.state) && !isArticlePath(p.url, folderOf(s)));

/** True when anything changed (for store.maybe). */
export function upgradeArticles(s: State): boolean {
  let changed = false;
  for (const c of s.candidates) {
    if (c.action !== "improve") continue;
    c.action = "new"; if (c.url && c.url !== "/") c.linksTo = c.url; c.url = undefined;
    c.why = (c.why ?? "").replace(/^Improve [^:]+: already on your site\. ?/, "") + (c.linksTo ? ` Links to your ${c.linksTo} page.` : "");
    changed = true;
  }
  const folder = folderOf(s); const moved: string[] = [];
  for (const p of s.pages) {
    if (p.action !== "improve" || !p.url || p.replaceOk || p.rewriteOk) continue;
    if (["published", "pr", "stopped"].includes(p.state)) continue;
    if (isArticlePath(p.url, folder)) continue;   // a real article: stays a rewrite, confirmed before it goes out
    const was = p.url;
    p.action = "new"; p.linksTo = was; p.url = undefined;
    // The old "check it's live" pointed at their service page and could never pass: start the publish step fresh.
    if (p.publish && !p.publish.prUrl && p.state === "approved") { p.publish = undefined; p.checkAttempts = 0; }
    pageLog(p, `Now a new article: it links to your ${was} page instead of replacing it`);
    moved.push(p.outline?.title ?? p.keyword); changed = true;
  }
  if (moved.length) notify(s, moved.length === 1 ? `“${moved[0]}” is now a new article. Your existing page stays as it is.` : `${moved.length} articles are now new articles. Your existing pages stay as they are.`, "/content");
  return changed;
}

/** : a new article on a topic their site already has a page for always links to that page. When the
 *  draft arrives the link is placed; if the writer didn't use its words, one plain sentence carrying it goes in before the
 *  FAQ (or at the end). */
export function placeLinksTo(p: Page) {
  if (!p.linksTo || !p.outline || !p.versions.length) return;
  const o = p.outline; const bl = current(p).blocks;
  let l = o.linksOut.find((x) => pathOf(x.url) === p.linksTo || x.url === p.linksTo);
  const text = bl.filter((b) => !b.text.startsWith("Related: ")).map((b) => b.text).join("\n").toLowerCase();
  if (l && l.anchor && text.includes(l.anchor.toLowerCase())) { l.placed = true; return; }
  const words = (p.linksTo.split("/").filter(Boolean).pop() ?? "").replace(/[-_]+/g, " ").trim();
  const anchor = l?.anchor?.trim() || words || p.keyword;
  if (!l) { l = { url: p.linksTo, anchor }; o.linksOut.push(l); } else l.anchor = anchor;
  const faq = bl.findIndex((b) => b.kind === "h2" && /^(faq|frequently asked)/i.test(b.text));
  const related = bl.findIndex((b) => b.text.startsWith("Related: "));
  const at = faq >= 0 ? faq : related >= 0 ? related : bl.length;
  bl.splice(at, 0, { id: uid(), kind: "p", text: `To see how we can help with this, read about our ${anchor}.` });
  l.placed = true;
}
