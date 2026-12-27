"use client";
import { t, msg, tx } from "@/lib/i18n";

// Publishing an approved page, in the kit (replaces the old content-page/publish): to the connected site (GitHub pull
// request, WordPress draft, Webflow live), the live publish's progress and errors, or the download checklist with
// "Paste its live address". Same store actions: publishToSite, publishAgain, switchToExport, setPublish, exported,
// markLive. Connecting a site never leaves the frame: it opens Search's Setup panel.
import { useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { RunningDot, useFrame } from "@/components/agent-ui/kit";
import { isLive } from "@/lib/mode";
import { helpers, isPublishing, publishState, useStore } from "@/lib/store";
import { act } from "./workspace";
import { pagePath } from "@/lib/store/page-kit";
import { isProductPage, pageKind } from "@/lib/search-kit";
import type { Block, Page } from "@/lib/types";
import { blocksToMarkdown, pageSchema, pageToHtml, pageToMarkdown, proofSourceOf } from "@/lib/markdown";
import { DEFAULT_ARTICLE_FOLDER } from "@/lib/article";
import { BrandMark } from "./logos";
import { Quiet } from "./ui";

const field = "h-11 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10";
const Box = ({ children }: { children: React.ReactNode }) => <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">{children}</div>;
const Err = ({ text }: { text?: string }) => (text ? <p role="alert" className="text-body-2-regular text-text-secondary">{text}</p> : null);

/** Paste the page's live address; we check it's up, then start tracking. */
export function LiveLink({ p }: { p: Page }) {
  const s = useStore();
  const [url, setUrl] = useState(publishState(p)?.liveGuess ?? (p.action === "improve" && p.url && p.replaceOk ? `https://${s.context?.site}${p.url}` : ""));
  if (p.publish?.checking) return <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RunningDot />{t("Checking {value1}…", { value1: p.publish.checking })}</p>;
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-body-2-medium text-text-secondary">{t("Paste its live address")}</span>
      <div className="flex flex-col gap-2 sm:flex-row"><input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Live address")} className={field} placeholder={`https://${s.context?.site ?? "yoursite.com"}/guides/…`} value={url} onChange={(e) => setUrl(e.target.value)} /><Button size="small" disabled={!/^https?:\/\/.+\..+\/.+/.test(url)} onClick={() => act.markLive(p.id, url)}>{t("Check it's live")}</Button></div>
      <Err text={p.publish?.checkError} />
    </div>
  );
}

/** Live: the pull request / Webflow item / WordPress draft being made, its error with a retry, then the live check. */
export function LivePublish({ p }: { p: Page }) {
  const ps = publishState(p); const gh = p.publish?.kind === "github"; const wp = p.publish?.kind === "wordpress";
  if (isPublishing(p)) return <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RunningDot />{gh ? t("Opening the pull request…") : wp ? t("Saving the draft in WordPress…") : t("Publishing to Webflow…")}</p>;
  if (gh && ps?.merged) return <LiveLink p={p} />;
  if (gh && ps?.prClosed) return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="small" onClick={() => act.publishAgain(p.id)}>{t("Open a new pull request")}</Button>
      <Button size="small" variant="secondary" onClick={() => act.switchToExport(p.id)}>{t("Download instead")}</Button>
      {ps.prUrl && <a href={ps.prUrl} target="_blank" rel="noreferrer" className="text-body-2-medium text-text-secondary hover:underline">{t("See the closed one")}</a>}
    </div>
  );
  if (ps?.itemId) return (
    <div className="flex flex-col gap-2">
      {wp && ps.editUrl && <div className="flex flex-wrap items-center gap-2"><span className="text-body-regular text-text-secondary">{t("A draft is waiting in WordPress. Publish it there.")}</span><a href={ps.editUrl} target="_blank" rel="noreferrer" className="inline-flex h-9 items-center rounded-lg px-3 text-body-2-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-primary-hover">{t("Open the draft in WordPress")}</a></div>}
      <LiveLink p={p} />
    </div>
  );
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2"><Button size="small" onClick={() => act.publishAgain(p.id)}>{gh ? t("Add to your site") : wp ? t("Save a draft in WordPress") : t("Publish to Webflow")}</Button><Quiet onClick={() => act.switchToExport(p.id)}>{t("Download instead")}</Quiet></div>
      <Err text={p.publish?.checkError} />
    </div>
  );
}

/** A site is connected: the approved page goes there (one button), download one click away. */
export function SiteConnected({ p }: { p: Page }) {
  const s = useStore(); const k = s.connections.publish?.kind; const gh = k === "github"; const wp = k === "wordpress"; const repo = s.connections.publish?.repo;
  const host = (s.connections.publish?.wpSite ?? "").replace(/^https?:\/\//, "").replace(/\/$/, "");
  return (
    <Box>
      <p className="flex items-center gap-2 text-body-medium text-text-primary"><BrandMark name={gh ? "GitHub" : wp ? "WordPress" : "Webflow"} size={18} />{gh ? t("Publish through GitHub{value1}", { value1: repo ? ` · ${repo}` : "" }) : wp ? t("Save a draft in WordPress{value1}", { value1: host ? ` · ${host}` : "" }) : t("Publish live to Webflow")}</p>
      <p className="text-body-regular text-text-secondary">{gh ? t("We add the page on a new branch and open a pull request. Merge it and the page is live.") : wp ? t("We create the page as a draft post. You review it and press Publish in WordPress.") : t("We create the page as a Webflow CMS item and publish it live. You can unpublish it after.")}</p>
      <Err text={p.publish?.checkError} />
      <div className="flex flex-wrap items-center gap-2"><Button size="small" disabled={isPublishing(p)} onClick={() => act.publishToSite(p.id)}>{isPublishing(p) ? (gh ? t("Opening the pull request…") : wp ? t("Saving the draft…") : t("Publishing…")) : gh ? t("Open the pull request") : wp ? t("Save a draft in WordPress") : t("Publish live on your site")}</Button><Quiet onClick={() => act.switchToExport(p.id)}>{t("Download instead")}</Quiet></div>
    </Box>
  );
}

/** No site connected yet: connect one (a pull request is the main way), or download. */
export function PublishFirst({ p }: { p: Page }) {
  const [own, setOwn] = useState(false);
  const { openArtifact } = useFrame();
  const demo = !isLive();
  return (
    <Box>
      <p className="text-body-medium text-text-primary">{t("Publish to your site")}</p>
      <p className="text-body-regular text-text-secondary">{t("Connect your site once. GitHub: a pull request you merge. Webflow: published live. WordPress: a draft post you publish there.")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="small" onClick={() => (demo ? act.setPublish({ kind: "github", repo: "fernway/site", folder: DEFAULT_ARTICLE_FOLDER }) : openArtifact("setup"))}>{t("Connect GitHub")}</Button>
        <Button size="small" variant="secondary" onClick={() => (demo ? act.setPublish({ kind: "webflow", site: "fernway.io", collection: t("Blog") }) : openArtifact("setup"))}>{t("Connect Webflow")}</Button>
        <Button size="small" variant="secondary" onClick={() => openArtifact("setup")}>{t("Connect WordPress")}</Button>
        <Quiet onClick={() => setOwn((x) => !x)}>{own ? t("Hide download") : t("Download instead")}</Quiet>
      </div>
      {own && <ExportChecklist p={p} bare />}
    </Box>
  );
}

const sourceOf = (b: Block) => { const s = helpers.state(); return proofSourceOf(b, s.proof, s.proofSources); };
const pageDoc = (p: Page, blocks: Block[]) => ({ title: p.outline?.title ?? p.keyword, meta: p.outline?.meta ?? "", slug: p.keyword.replace(/\s+/g, "-"), blocks });
const docOpts = (p: Page) => ({ links: p.outline?.linksOut ?? [], sourceOf });

/** Publishing it yourself: copy or download, the title and description to set, the links to add, then the live check. */
export function ExportChecklist({ p, bare }: { p: Page; bare?: boolean }) {
  const s = useStore();
  const links = p.outline?.linksIn.filter((l) => l.accepted !== false) ?? [];
  const addr = pagePath(p, s.connections);
  const blocks = helpers.current(p).blocks;
  const d = pageDoc(p, blocks);
  const html = pageToHtml(d, { ...docOpts(p), schema: pageSchema(d, { company: s.context?.company, product: pageKind(p.keyword, p.action, p.url) === "product" || isProductPage(p.action, p.url) }) });
  const md = blocksToMarkdown(blocks, docOpts(p));
  const [copied, setCopied] = useState(false);
  const file = (data: string, type: string, ext: string) => { const u = URL.createObjectURL(new Blob([data], { type })); const a = document.createElement("a"); a.href = u; a.download = `${p.keyword.replace(/\s+/g, "-")}.${ext}`; a.click(); URL.revokeObjectURL(u); act.exported(p.id); };
  const copy = (t: string) => { void navigator.clipboard?.writeText(t); };
  const rows: [string, string][] = [[msg("Title tag"), p.outline?.title ?? ""], [msg("Meta description"), p.outline?.meta ?? ""]];
  const body = (
    <>
      <p className="text-body-regular text-text-secondary">{p.action === "improve" && p.replaceOk ? <>{t("Put it on your site in place of your article at")} <b className="font-medium text-text-primary">{p.url}</b>.</> : <>{t("Put it on your site as a new page, for example at")} <b className="font-medium text-text-primary">{addr}</b>{t(". Don't replace a page you already have.")}</>}</p>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="small" onClick={async () => { try { await navigator.clipboard.write([new ClipboardItem({ "text/html": new Blob([html.replace(/^[\s\S]*<body>\n|\n<\/body>[\s\S]*$/g, "")], { type: "text/html" }), "text/plain": new Blob([md], { type: "text/plain" }) })]); } catch { /* clipboard blocked */ } setCopied(true); act.exported(p.id); }}>{copied ? t("Copied") : t("Copy for your editor")}</Button>
        <Button size="small" variant="secondary" onClick={() => file(html, "text/html", "html")}>{t("Download HTML")}</Button>
        <Button size="small" variant="secondary" onClick={() => file(pageToMarkdown(d, docOpts(p)), "text/markdown", "md")}>{t("Download Markdown")}</Button>
      </div>
      <dl className="flex flex-col rounded-xl bg-background-primary-default ps-3">
        {rows.map(([k, v]) => <div key={k} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-2 last:border-b-0"><dt className="w-32 shrink-0 text-body-2-regular text-text-tertiary">{tx(k)}</dt><dd className="min-w-0 flex-1 text-body-regular text-text-primary">{tx(v)}</dd><Quiet onClick={() => copy(v)}>{t("Copy")}</Quiet></div>)}
        {links.map((l) => { const [pre, anchor, post] = l.sentence.split(/\[|\]/); return <div key={l.url} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-2 last:border-b-0"><dt className="w-32 shrink-0 text-body-2-regular text-text-tertiary">{t("Link from {value1}", { value1: l.url })}</dt><dd className="min-w-0 flex-1 text-body-regular text-text-primary">“{pre}<b className="font-medium">{anchor}</b>{post}”</dd><Quiet onClick={() => copy(l.sentence.replace(/[[\]]/g, ""))}>{t("Copy")}</Quiet></div>; })}
      </dl>
      <LiveLink p={p} />
    </>
  );
  return bare ? <div className="flex flex-col gap-3">{body}</div> : <Box><p className="text-body-medium text-text-primary">{t("Publishing it yourself")}</p>{body}</Box>;
}
