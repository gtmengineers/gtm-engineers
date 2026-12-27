"use client";
import { t, msg, tx } from "@/lib/i18n";

import { flowPage } from "./flows";
// Refresh a page (research report): a page losing clicks → what changed (its clicks and position, and how it
// scores against today's top 10) → Refresh it builds a rewrite brief that keeps the page's address and lists the changes
// → brief review → draft review → it goes out as a draft or pull request, never straight live. Same store actions as the
// content audit (runPageCheck, setAuditPages, improveFromAudit).
import { useState } from "react";
import { PanelSection, Status, useFrame } from "@/components/agent-ui/kit";
import { Skeleton } from "@/components/agent-frame/ui";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import type { SitePage } from "@/lib/types";
import { BRIEF_HOVER, BRIEF_PRICE, num } from "./model";
import { DataTools } from "./data-tools";
import { useSearchNumbers } from "./numbers";
import { Figure, PanelTitle, PosMove, Primary, usePrice } from "./ui";

export const GSC_HOVER = msg("Search Console data is 2–3 days behind and leaves out rare queries.");
const guessKeyword = (url: string) => decodeURIComponent(url.replace(/\/$/, "").split("/").pop() ?? "").replace(/[-_]+/g, " ").trim();

export function RefreshView({ url }: { url: string }) {
  const s = useStore(); const n = useSearchNumbers(s); const { openArtifact } = useFrame();
  const checkPrice = usePrice("search.page_audit");
  const path = url.replace(/^https?:\/\/[^/]+/, "") || "/";
  const losing = n.losing.find((x) => x.url === path);
  // Improve an existing page: a page that isn't losing clicks gets the same rewrite, named for what it is.
  const now = n.pageNow[path]; const mine = n.improvable.find((x) => x.url === path); const improve = !losing;
  const audited = s.audit?.pages.find((x) => x.url === path || x.url === url);
  const check = (s.pageChecks ?? []).find((c) => c.url === path);
  const planned = s.pages.find((p) => p.url === path && p.action === "improve" && p.state !== "stopped");
  const [kw, setKw] = useState(audited?.keyword ?? check?.keyword ?? (guessKeyword(path) || (s.context?.offerings[0] ?? "").toLowerCase()));
  const score = audited ? { score: audited.score, top: audited.topAvg, missing: audited.missingTerms.map((t) => t.term) } : check?.state === "done" ? { score: check.score, top: check.topAvg, missing: check.terms.filter((t) => t.action === "add").map((t) => t.term) } : null;
  const changes = score ? [...score.missing.slice(0, 6).map((textValue) => t("Cover “{textValue}”, which the top pages use", { textValue })), ...(score.score < score.top ? [t("Raise the Content Score from {value1} toward the top pages' {value2}", { value1: score.score, value2: score.top })] : [])] : [];
  const refresh = () => {
    // A checked page joins the audit (its scores), so the rewrite brief starts from the same facts as the audit's.
    if (!audited && check?.state === "done") {
      const sp: SitePage = { url: path, title: path, keyword: check.keyword, volume: 0, position: losing?.pos ?? null, clicks: losing?.clicks ?? 0, impressions: 0,
        words: check.words.body, wordRange: check.wordRange, headings: check.structure.h2, headingRange: check.structure.h2Range, images: check.structure.images, imageRange: check.structure.imageRange,
        score: check.score, topAvg: check.topAvg, basis: check.basis, missingTerms: check.terms.filter((t) => t.action === "add").map((t) => ({ term: t.term, used: t.used, min: t.min, max: t.max })),
        linkIdeas: check.linkIdeas, titleLength: check.titleLength, metaLength: check.metaLength, lcp: 0, updated: "" };
      act.setAuditPages([...(s.audit?.pages ?? []), sp], s.audit?.ranAt ?? new Date().toISOString());
    }
    // A rewrite brief (research → outline you approve → your AI's draft → your review), not the page opened as it is.
    const id = act.improveFromAudit(path, false, { changes, notes: msg("Keep the page's address and what still works; change only what's listed.") });
    if (id) flowPage("refresh", id);
    if (id) { act.startPage(id); openArtifact(`page:${id}`); }
  };
  return (
    <>
      <PanelTitle title={t("{value1} {value2}", { value1: improve ? t("Improve") : t("Refresh"), value2: path === "/" ? t("your home page") : path })} sub={t("{value1}, then a rewrite you review twice. It goes out as a draft or pull request, never straight live.", { value1: improve ? t("Where it stands") : t("What changed") })}
        right={planned ? <Primary label={t("Open the rewrite")} onClick={() => openArtifact(`page:${planned.id}`)} />
          : <Primary label={improve ? t("Improve it") : t("Refresh it")} price={BRIEF_PRICE} title={t("{BRIEF_HOVER} Keeps the page's address; you review the brief and the draft.{value2}", { BRIEF_HOVER, value2: score ? "" : t(" Score your page first.") })} disabled={!score} onClick={refresh} />} />
      <PanelSection title={improve ? t("Where it stands") : t("What changed")} action={<span className="text-body-2-regular text-text-tertiary" title={tx(GSC_HOVER)}>{t("from Search Console")}</span>}>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3 py-1" title={GSC_HOVER}>
          {losing ? <>
            <Figure label={t("Clicks · {value1}", { value1: n.losingLabel.toLowerCase() })} value={num(losing.clicks)} />
            <Figure label={t("Clicks lost vs the 28 days before")} value={<Status size="sm" tone="red">{t("{value1} fewer", { value1: num(Math.abs(losing.change)) })}</Status>} />
            {losing.pos ? <Figure label={t("Position now")} value={`#${losing.pos}`} /> : null}
          </> : now ? <>
            <Figure label={t("Position · {value1}", { value1: n.losingLabel.toLowerCase() })} value={<span className="flex items-center gap-2">#{now.pos}{mine?.dPos ? <PosMove places={-Math.round(mine.dPos)} /> : null}</span>} />
            <Figure label={t("Impressions")} value={num(now.impressions)} />
            <Figure label={t("Clicks")} value={num(now.clicks)} />
          </> : <p className="py-2 text-body-regular text-text-secondary">{n.connected ? t("Not in this period's losing pages.") : t("Connect Search Console to see its clicks.")}</p>}
          {audited?.position && audited.position !== losing?.pos ? <Figure label={t("Position at the last audit")} value={<span className="flex items-center gap-2">#{audited.position}{losing?.pos && audited.position ? <PosMove places={audited.position - losing.pos} /> : null}</span>} /> : null}
        </div>
      </PanelSection>
      <PanelSection title={t("Against today's top 10")} action={score ? <span className="text-body-2-regular text-text-tertiary" title={t("Aim above the top pages' score, not 100")}>{t("Content Score")}</span> : undefined}>
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          {score ? <>
            <Figure label={t("Content Score")} hint={t("Aim above the top pages' score, not 100")} value={<span className="flex items-center gap-2">{score.score}<span className="text-body-2-regular text-text-tertiary">{t("top pages {value1}", { value1: score.top })}</span></span>} />
            {changes.length > 0 && <ul className="flex list-disc flex-col gap-1 ps-5 text-body-2-regular text-text-secondary">{changes.map((c) => <li key={c}>{c}</li>)}</ul>}
            {/* Which data tools read today's top 10 and your page, and what each cost (SPEC decision 1). */}
            <DataTools src={check?.sources} label={t("This check")} />
          </> : check?.state === "running" ? <><p className="text-body-regular text-text-secondary">{t("Reading the top 10 for “{value1}” and your page", { value1: check.keyword })}</p><Skeleton rows={2} /></> : <>
            <label className="flex flex-col gap-1"><span className="text-body-2-medium text-text-secondary">{t("The search it should rank for")}</span>
              <input aria-label={t("Keyword")} value={kw} onChange={(e) => setKw(e.target.value)} className="h-10 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" /></label>
            <Primary label={t("Score my page against the top 10")} variant="secondary" price={checkPrice} title={t("Reads your live page and today's top 10 and scores it; no rewrite yet")} disabled={!kw.trim()} onClick={() => act.runPageCheck(path, kw.trim())} />
          </>}
        </div>
      </PanelSection>
    </>
  );
}
