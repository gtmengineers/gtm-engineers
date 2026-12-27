"use client";
import { pagePath } from "@/lib/store/page-kit";
// Publishing an approved page: to the connected site (GitHub / Webflow), or exported and checked live.
import { useState } from "react";
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { act, helpers, isPublishing, publishState, useStore } from "@/lib/store";
import { isProductPage, pageKind } from "@/lib/search-kit";
import type { Block, Page } from "@/lib/types";
import { blocksToMarkdown, pageSchema, pageToHtml, pageToMarkdown, proofSourceOf } from "@/lib/markdown";
import { DEFAULT_ARTICLE_FOLDER } from "@/lib/article";

export function LiveLink({ p, small }: { p: Page; /** A fallback next to a check that runs on its own (after a merge). */ small?: boolean }) {
  const s = useStore();
  // no guessed address to check (his site has no /guides/, so a guess could never pass): the address it was
  // really put at, or empty for them to paste.
  const [url, setUrl] = useState(publishState(p)?.liveGuess ?? (p.action === "improve" && p.url && p.replaceOk ? `https://${s.context?.site}${p.url}` : ""));
  if (p.publish?.checking) return <span className="row small"><span className="spin" /> Checking {p.publish.checking}…</span>;
  return (
    <div className="col" style={{ gap: 4 }}>
      <div className="row"><input className={`input${small ? " small" : ""}`} aria-label="Live address" placeholder="Paste the new article's link" title="The address where you put the new article" style={{ width: small ? 280 : 340 }} value={url} onChange={(e) => setUrl(e.target.value)} /><button className={small ? "btn small" : "btn primary"} disabled={!/^https?:\/\/.+\..+\/.+/.test(url)} onClick={() => act.markLive(p.id, url)}>Check it's live</button></div>
      {p.publish?.checkError && <span className="tiny" style={{ color: "var(--bad)" }}>{p.publish.checkError}</span>}
    </div>
  );
}

/** Live: the pull request or Webflow item being made, its error with a retry, then "Check it's live". */
export function LivePublish({ p }: { p: Page }) {
  const ps = publishState(p); const gh = p.publish?.kind === "github"; const wp = p.publish?.kind === "wordpress";
  if (isPublishing(p)) return <span className="row small"><span className="spin" /> {gh ? "Opening the pull request…" : wp ? "Saving the draft in WordPress…" : "Publishing to Webflow…"}</span>;
  // Merged: the live check runs on its own; "Check it's live" stays as a small fallback.
  if (gh && ps?.merged) return <LiveLink p={p} small />;
  // Closed without merging: a new pull request, or the download.
  if (gh && ps?.prClosed) return (
    <div className="col" style={{ gap: 4 }}>
      <div className="row"><button className="btn primary" onClick={() => act.publishAgain(p.id)}>Open a new pull request</button><button className="btn" onClick={() => act.switchToExport(p.id)}>Download instead</button>{ps.prUrl && <a className="btn ghost small" href={ps.prUrl} target="_blank" rel="noreferrer">See the closed one ↗</a>}</div>
    </div>
  );
  if (ps?.itemId) return <div className="col" style={{ gap: 8 }}>{wp && ps.editUrl && <div className="row small"><span>A draft is waiting in WordPress. Publish it there.</span><a className="btn small" href={ps.editUrl} target="_blank" rel="noreferrer">Open the draft in WordPress</a></div>}<LiveLink p={p} /></div>;
  return (
    <div className="col" style={{ gap: 4 }}>
      <div className="row"><button className="btn primary" title={gh ? "Opens a pull request that adds this article as a new page. Nothing already on your site changes." : undefined} onClick={() => act.publishAgain(p.id)}>{gh ? "Add to your site" : wp ? "Save a draft in WordPress" : "Publish to Webflow"}</button><button className="linkbtn small dim" onClick={() => act.switchToExport(p.id)}>Download instead</button></div>
      {p.publish?.checkError && <span className="tiny" style={{ color: "var(--bad)" }}>{p.publish.checkError}</span>}
    </div>
  );
}

/** When the site is connected, an approved page goes there instead of being downloaded. */
export const toSite = (s: { connections: { publish?: { kind?: string; wpSite?: string } | null } }, p: Page) => { const k = s.connections.publish?.kind; return (k === "github" || k === "webflow" || (k === "wordpress" && !!s.connections.publish?.wpSite)) && !p.publish?.chose; };

export function SiteConnected({ p }: { p: Page }) {
  const s = useStore(); const gh = s.connections.publish?.kind === "github"; const wp = s.connections.publish?.kind === "wordpress"; const repo = s.connections.publish?.repo;
  const wpHost = (s.connections.publish?.wpSite ?? "").replace(/^https?:\/\//, "").replace(/\/$/, "");
  return (
    <div className="card col" style={{ gap: 8, padding: 16 }}>
      <b>{gh ? `Publish through GitHub${repo ? ` · ${repo}` : ""}` : wp ? `Save a draft in WordPress${wpHost ? ` · ${wpHost}` : ""}` : "Publish to Webflow"}</b>
      <div className="small dim">{gh ? "We add the page to your site's code on a new branch and open a pull request. Merge it and the page is live; nothing to download." : wp ? "We create the page as a draft post. You review it and press Publish in WordPress." : "We create the page as a Webflow CMS item and publish it live. Nothing to download."}</div>
      {p.publish?.checkError && <span className="tiny" style={{ color: "var(--bad)" }}>{p.publish.checkError}</span>}
      <div className="row"><button className="btn primary" disabled={isPublishing(p)} onClick={() => act.publishToSite(p.id)}>{isPublishing(p) ? (gh ? "Opening the pull request…" : wp ? "Saving the draft…" : "Publishing…") : gh ? "Create page and open pull request" : wp ? "Save a draft in WordPress" : "Publish to Webflow"}</button><button className="btn ghost" onClick={() => act.switchToExport(p.id)}>Download instead</button></div>
    </div>
  );
}

/** No site connected yet: the pull request is still the main way. Connect GitHub once, then each
 *  approved page is a pull request; downloading stays one click away. */
export function PublishFirst({ p }: { p: Page }) {
  const [own, setOwn] = useState(false);
  return (
    <div className="card col" style={{ gap: 8, padding: 16 }}>
      <b>Publish to your site</b>
      <div className="small dim">Connect your site once. GitHub: a pull request you merge. Webflow: a blog item published live. WordPress: a draft post you publish there.</div>
      <div className="row">
        {isLive() ? <Link className="btn primary" href="/connections#github">Connect GitHub</Link>
          : <button className="btn primary" onClick={() => act.setPublish({ kind: "github", repo: "fernway/site", folder: DEFAULT_ARTICLE_FOLDER })}>Connect GitHub</button>}
        {isLive() ? <Link className="btn" href="/connections#webflow">Connect Webflow</Link>
          : <button className="btn" onClick={() => act.setPublish({ kind: "webflow", site: "fernway.io", collection: "Blog" })}>Connect Webflow</button>}
        <Link className="btn" href="/search/settings?tab=publish" onClick={() => act.setPublish({ kind: "wordpress" })}>Connect WordPress</Link>
        <button className="btn ghost" aria-expanded={own} onClick={() => setOwn((x) => !x)}>{own ? "Hide download" : "Download instead"}</button>
      </div>
      {own && <ExportChecklist p={p} bare />}
    </div>
  );
}

export function ExportChecklist({ p, bare }: { p: Page; bare?: boolean }) {
  const s = useStore();
  const links = p.outline?.linksIn.filter((l) => l.accepted !== false) ?? [];
  const addr = pagePath(p, s.connections);
  return (
    <div className={bare ? "col" : "card col"} style={{ gap: 8, padding: bare ? 0 : 16 }}>
      {!bare && <b>Publishing it yourself</b>}
      <div className="small">1. Put the page on your site{p.action === "improve" && p.replaceOk ? <>, replacing your article at <b>{p.url}</b></> : <> as a new page, for example at <b>{addr}</b>. Don't replace any page you already have</>}.</div>
      <ExportButtons p={p} />
      <div className="small">Set the title tag and meta description in your editor:</div>
      <div className="well spread small" style={{ background: "#fff" }}><span><b>Title tag:</b> {p.outline?.title}</span><button className="btn small" onClick={() => navigator.clipboard?.writeText(p.outline?.title ?? "")}>Copy title</button></div>
      <div className="well spread small" style={{ background: "#fff" }}><span><b>Meta description:</b> {p.outline?.meta}</span><button className="btn small" onClick={() => navigator.clipboard?.writeText(p.outline?.meta ?? "")}>Copy description</button></div>
      {helpers.current(p).blocks.some((b) => b.kind === "video") && <div className="small">Embed your video (the page has a note marking where it goes): {helpers.current(p).blocks.find((b) => b.kind === "video")!.text.replace(/^Video:\s*/, "")} ({s.proofSources.find((x) => x.kind === "youtube")?.label ?? "your video"}).</div>}
      {links.length > 0 && <div className="small">2. Add these links on your other pages: copy the sentence, then link the highlighted words to <b>{addr}</b>.</div>}
      {links.map((l) => { const [pre, anchor, post] = l.sentence.split(/\[|\]/); return <div key={l.url} className="well spread small" style={{ background: "#fff" }}><span>On <b>{l.url}</b>: “{pre}<mark>{anchor}</mark>{post}”</span><button className="btn small" onClick={() => navigator.clipboard?.writeText(l.sentence.replace(/[[\]]/g, ""))}>Copy sentence</button></div>; })}
      <div className="small">{links.length ? 3 : 2}. Paste the page's link above and press <b>Check it's live</b>. We check the new version is up, then start tracking.</div>
    </div>
  );
}

/** Where a customer result came from, kept in the page code for the team (never shown to visitors). */
const sourceOf = (b: Block) => { const s = helpers.state(); return proofSourceOf(b, s.proof, s.proofSources); };
/** The page as it will go live (lib/markdown.ts): head (title, description, schema) plus the body; Markdown from the same blocks. */
const pageDoc = (p: Page, blocks: Block[]) => ({ title: p.outline?.title ?? p.keyword, meta: p.outline?.meta ?? "", slug: p.keyword.replace(/\s+/g, "-"), blocks });
const docOpts = (p: Page) => ({ links: p.outline?.linksOut ?? [], sourceOf });

export function ExportButtons({ p }: { p: Page }) {
  const [copied, setCopied] = useState(false);
  const blocks = helpers.current(p).blocks;
  const company = useStore().context?.company;
  const d = pageDoc(p, blocks);
  const html = pageToHtml(d, { ...docOpts(p), schema: pageSchema(d, { company, product: pageKind(p.keyword, p.action, p.url) === "product" || isProductPage(p.action, p.url) }) });
  const md = blocksToMarkdown(blocks, docOpts(p));
  const file = (data: string, type: string, ext: string) => { const u = URL.createObjectURL(new Blob([data], { type })); const a = document.createElement("a"); a.href = u; a.download = `${p.keyword.replace(/\s+/g, "-")}.${ext}`; a.click(); URL.revokeObjectURL(u); act.exported(p.id); };
  return (
    <div className="row">
      <button className="btn" onClick={async () => { try { await navigator.clipboard.write([new ClipboardItem({ "text/html": new Blob([html.replace(/^[\s\S]*<body>\n|\n<\/body>[\s\S]*$/g, "")], { type: "text/html" }), "text/plain": new Blob([md], { type: "text/plain" }) })]); } catch { /* clipboard blocked */ } setCopied(true); act.exported(p.id); }}>{copied ? "Copied ✓" : "Copy for your editor"}</button>
      <button className="btn" onClick={() => file(html, "text/html", "html")}>Download HTML</button>
      <button className="btn" onClick={() => file(pageToMarkdown(d, docOpts(p)), "text/markdown", "md")}>Download Markdown</button>
    </div>
  );
}
