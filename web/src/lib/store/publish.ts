// Publishing an approved page: live (GitHub pull request, Webflow item) and the demo stand-in.
import { demoCompetitorOnly } from "../demo-lazy";
import { blocksToHtml, imagePath, pageToMarkdown, proofSourceOf, slugFor } from "../markdown";
import { isLive } from "../mode";
import { pathOf } from "../article";
import { scoreOwnKeyword } from "../search-kit";
import type { Block, Page, State } from "../types";
import { now, stamp, store } from "./state";
import { sentSteps } from "./sent";
import { current, notify, pageLog, pagePath, toPage } from "./page-kit";

// ---- live publishing ------------------------------------------------------------------------------------------------
/** What the content page shows while a live publish runs, and what came back (PublishInfo in lib/types.ts). */
export type PublishState = NonNullable<Page["publish"]>;
export const publishState = (p: Page) => p.publish as PublishState | undefined;
/** A publish asked for in the last 2 minutes and not answered yet (older ones were lost to a reload: offer it again). */
export const isPublishing = (p: Page) => { const t = publishState(p)?.publishing; return !!t && now() - t < 120_000; };
const liveSlug = (p: Page) => slugFor(p.action === "improve" && p.url ? p.url.split("/").filter(Boolean).pop() ?? p.keyword : p.slug || p.keyword);

/** The page as Markdown (GitHub) and body HTML (Webflow), from the same blocks Export uses. */
function publishBody(s: State, p: Page, kind: SiteKind) {
  const set = s.connections.publish;
  const doc = { title: p.outline?.title ?? p.keyword, meta: p.outline?.meta ?? "", slug: liveSlug(p), blocks: current(p).blocks };
  const links = p.outline?.linksOut ?? [];
  const sourceOf = (b: Block) => proofSourceOf(b, s.proof, s.proofSources);
  const target = set?.detected?.kind === kind && set.detected.found ? set.detected : undefined;
  const fm = target?.kind === "github" && Object.keys(target.frontMatter).length ? { keys: target.frontMatter, style: target.fmStyle } : undefined;
  const htmlSite = target?.kind === "github" && target.format === "html";
  return {
    pageId: p.id, kind, title: doc.title, meta: doc.meta, slug: doc.slug,
    images: doc.blocks.filter((b) => b.kind === "image" && b.img).map((b) => ({ key: b.img!.key, path: imagePath(b.img!) })),
    markdown: kind === "github" && !htmlSite ? pageToMarkdown(doc, { links, sourceOf, fm }) : "",
    // HTML always (also for GitHub): a repository found to be a plain HTML site at publish time needs it.
    html: blocksToHtml(doc.blocks, { links, dropH1: true, clean: true }),
    // A plain HTML site: a rewritten article replaces the file behind its address, only once the person
    // confirmed it (the server refuses it otherwise; and says so for Webflow; which only takes new items).
    ...(kind !== "wordpress" && p.action === "improve" && p.url ? { replaceUrl: p.url, replaceOk: !!p.replaceOk } : {}), keyword: p.keyword,
    settings: { repo: set?.repo, folder: set?.folder, branch: set?.branch, site: set?.site, collection: set?.collection, target },
  };
}

/**: what publishing this page would add to their GitHub site, and where it goes live, without sending
 *  anything. Null when the site isn't on GitHub. */
export type PublishPreview = { path: string; liveUrl?: string; files: string[]; changes: string[] };
export async function previewPublish(p: Page): Promise<PublishPreview | { error: string } | null> {
  const s = store.get(); if (s.connections.publish?.kind !== "github" || !isLive()) return null;
  const r = await fetch("/api/search/publish", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ...publishBody(s, p, "github"), preview: true }) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok) return { error: String(j?.error ?? "Couldn't reach GitHub to check. Try again in a minute") };
  return j?.preview ?? null;
}

/** The site section a committed file usually shows under: its folder's name ("content/blog/x.md" → "blog", "_posts" → "blog"). */
const guessSection = (path: string, slug: string) => {
  const parts = path.split("/"); parts.pop();
  if (parts[parts.length - 1] === slug) parts.pop();
  const d = (parts.pop() ?? "blog").replace(/^_/, "");
  return d === "posts" ? "blog" : d;
};

/** The tools an approved page can go to on its own. */
export type SiteKind = "github" | "webflow" | "wordpress";
export const isSiteKind = (k?: string): k is SiteKind => k === "github" || k === "webflow" || k === "wordpress";
const TOOL: Record<SiteKind, string> = { github: "GitHub", webflow: "Webflow", wordpress: "WordPress" };

function publishLive(s: State, p: Page, kind: SiteKind) {
  const body = publishBody(s, p, kind);
  p.state = "approved"; p.publish = { kind, publishing: now() } as PublishState;
  pageLog(p, kind === "github" ? "Opening the pull request" : kind === "wordpress" ? "Saving a draft in WordPress" : "Publishing to Webflow");
  const done = (f: (x: State, q: Page) => void) => store.set((x) => { const q = x.pages.find((y) => y.id === p.id); if (q && publishState(q)?.publishing) f(x, q); });
  const failed = (msg: string) => done((x, q) => {
    q.publish = { kind, checkError: msg }; pageLog(q, `Couldn't publish: ${msg}`);
    x.toast = { at: now(), href: `/content/${q.id}`, text: `“${q.keyword}”: ${msg}` };
  });
  // After this step is on its way (it's sent once this returns) and saved.
  void Promise.resolve().then(sentSteps).then(() => fetch("/api/search/publish", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }))
    .then(async (r) => {
      const j = await r.json().catch(() => ({}));
      if (!r.ok || !j?.result) return failed(String(j?.error ?? `${TOOL[kind]} didn't answer. Try again in a minute`));
      const res = j.result;
      done((x, q) => {
        const site = x.context?.site ?? "";
        if (res.kind === "github") {
          q.state = "pr";
          q.publish = { kind: "github", prUrl: res.prUrl, prOpenedAt: now(), ...(typeof res.number === "number" ? { prNumber: res.number } : {}), prRepo: body.settings.repo, path: res.path, slug: res.slug ?? body.slug, liveGuess: res.liveUrl ?? (!site ? undefined : q.action === "improve" && q.url ? `https://${site}${pathOf(q.url)}` : `https://${site}/${guessSection(String(res.path), res.slug ?? body.slug)}/${res.slug ?? body.slug}`) } as PublishState;
          pageLog(q, `Pull request${res.number ? ` #${res.number}` : ""} opened on ${body.settings.repo}`);
          const m = x.connections.publish?.merger;
          if (m) notify(x, `Asked ${m} to merge “${q.keyword}”`, `/content/${q.id}`);
        } else if (res.kind === "wordpress") {
          q.publish = { kind: "wordpress", itemId: String(res.postId), slug: res.slug, editUrl: res.editUrl, liveGuess: site ? `https://${site}/${res.slug}` : undefined } as PublishState;
          pageLog(q, `Draft saved in WordPress · /${res.slug}`);
          notify(x, `“${q.keyword}” is a draft in WordPress. Publish it there, then check it's live.`, `/content/${q.id}`);
        } else {
          q.publish = { kind: "webflow", itemId: res.itemId, slug: res.slug, liveGuess: site ? `https://${site}/${res.collectionSlug ?? slugFor(String(res.collection ?? "guides"))}/${res.slug}` : undefined } as PublishState;
          pageLog(q, `Published to Webflow · ${res.collection} · /${res.slug}`);
          notify(x, `“${q.keyword}” is live on Webflow. Check it's live to start tracking.`, `/content/${q.id}`);
        }
      });
    })
    .catch(() => failed("Couldn't reach us. Check your connection and try again"));
}

function publishNow(s: State, p: Page, kind: SiteKind | "export") {
  p.state = "published";
  p.publish = { ...(p.publish ?? { kind }), kind, liveUrl: `https://${s.context?.site ?? "yoursite.com"}${pagePath({ ...p, publish: undefined }, s.connections)}`, publishedAt: stamp() };
  p.results = { weeks: [], ai: [] };
  pageLog(p, `${kind === "export" ? "We checked the page is live" : "Live · indexable"}${s.connections.searchConsole ? " · Google asked to index it" : ""}`);
  notify(s, `“${p.keyword}” is live. First ranking check on Monday.`, `/content/${p.id}`);
  if (!s.pages.some((x) => x.auto) && !isLive()) {
    // A new suggestion needs a new reason: a search a competitor wins that isn't in your map or your plan yet.
    const fresh = demoCompetitorOnly().find((x) => x.fit >= 2 && !s.candidates.some((c) => c.keyword === x.keyword) && !s.pages.some((p) => p.keyword === x.keyword));
    if (fresh) {
      const c = scoreOwnKeyword(fresh.keyword);
      Object.assign(c, { topic: fresh.topic, volume: fresh.volume, tp: Math.round(fresh.volume * 2.2), kd: fresh.kd, bp: fresh.fit, mine: false, ranks: { ...c.ranks, you: null, [fresh.who]: fresh.pos }, gap: "missing" });
      const why = `New this week: ${fresh.who} ranks #${fresh.pos} for it, you don't rank, and it isn't in your map. ${fresh.volume.toLocaleString("en-US")} SV, KD ${fresh.kd}.`;
      const np = toPage({ ...c, why }, Math.max(...s.pages.map((x) => x.order)) + 1, "", "proposed"); np.auto = true; s.pages.push(np);
    }
  }
}
export { publishLive, publishNow };
