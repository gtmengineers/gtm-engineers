"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// One page in the plan, as an artifact. At panel width: where it is, the one next step, and the brief or the
// draft in short (≤3 sections). Expanded: the real brief, or the real draft editor (Content Score, terms, checks,
// comments, versions, SEO title, Approve), reused as is. Both human reviews stay exactly as they are today.
import { AddMoneyButton } from "./add-money";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { RiMoreLine } from "@remixicon/react";
import { stopReason } from "@/lib/store/stops";
import { flowAt, flowOf, type FlowId } from "./flows";
import { BrandMark, SiteLogo, publishMarkOf } from "./logos";
import { RiAddLine, RiArrowDownLine, RiArrowUpLine, RiCheckLine, RiCloseLine, RiLayoutRightLine, RiPencilLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { ProgressTrack } from "@/components/agent-ui/base/progress/progress";
import { PanelSection, RunningDot, Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AskStatus, AskTeammate, MeaningAsk, ReviewBar } from "./reviews";
import { ExportChecklist, LiveLink, LivePublish, PublishFirst, SiteConnected } from "./publish-blocks";
import { DraftEditor } from "./draft-editor";
import { toSite } from "./page-model";
import { useMyEmail } from "./support";
import { nextStep, stepAt, stepsFor } from "./page-model";
import { demoFacts, demoSitePages } from "@/lib/demo-lazy";
import { isLive } from "@/lib/mode";
import { mustFix, namedCompetitors, needsMeaning, outlineWaits, searchWorking } from "@/lib/page-review";
import { basis, liveScore } from "@/lib/score";
import { pageKind } from "@/lib/search-kit";
import { helpers, isSiteKind, useStore } from "@/lib/store";
import { act } from "./workspace";
import type { Page } from "@/lib/types";
import { BRIEF_HOVER, BRIEF_PRICE, num, plural, titleOf, kwLine } from "./model";
import { AutoTextarea, CalmTabs, Figure, PanelTitle, Primary, Quiet } from "./ui";
import { DataTools } from "./data-tools";

export function PageView({ id }: { id: string }) {
  const s = useStore(); const me = useMyEmail();
  const { state, setExpanded } = useFrame();
  const p = s.pages.find((x) => x.id === id);
  // Approved in the full editor: the next step (where it goes, the pull request) lives in the summary, so the panel
  // returns to it instead of leaving a read-only article with nothing to press.
  const was = useRef(p?.state);
  useEffect(() => {
    const before = was.current; was.current = p?.state;
    if (state.expanded && (before === "review" || before === "changes") && p && ["approved", "pr", "published"].includes(p.state)) setExpanded(false);
  }, [p?.state, state.expanded, setExpanded]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!p || p.state === "stopped") return <PanelTitle title={t("This page isn't in your plan")} sub={t("It was removed or merged into another page.")} />;
  const n = nextStep(s, p, me);
  const reviewing = p.state === "review" || p.state === "changes";

  // Expanded: the real screens.
  if (state.expanded) {
    if (reviewing && p.versions.length) {
      return <DraftEditor p={p} />;
    }
    // Review 1, the brief: the Ghost-style document.
    if (p.outline && !needsMeaning(p) && ["queued", "researching", "waiting_claude", "paused"].includes(p.state)) return <BriefGhost p={p} />;
    // Approved, waiting to merge or live: the same Ghost canvas, read only, with the next step in a slim bar (QA grades 1).
    if (["approved", "pr", "published"].includes(p.state) && p.versions.length) return (
      <DraftEditor p={p} banner={
        <div className="flex flex-col gap-2"><span className="text-body-regular text-text-primary">{tx(n.text)}</span><NextActions p={p} />{p.state === "approved" && <PublishBlock p={p} />}</div>} />
    );
    if (p.state !== "published") return (
      <>
        {(p.state === "approved" || p.state === "pr") && (
          <div className="sticky top-0 z-10 flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            <span className="text-body-medium text-text-primary">{tx(n.text)}</span>
            <NextActions p={p} />
            {p.state === "approved" && <PublishBlock p={p} />}
          </div>
        )}
        {p.state === "researching" && outlineWaits(s, p) && (
          <div className="sticky top-0 z-10 flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            <span className="text-body-medium text-text-primary">{t("Review the brief: change the outline below, then approve it or ask a teammate.")}</span>
            <NextActions p={p} />
          </div>
        )}
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-4">
            <ReviewBar p={p} />
            {p.versions.length && !["researching", "queued"].includes(p.state) ? <DraftEditor p={p} /> : p.outline ? <BriefGhost p={p} /> : <p className="rounded-2xl bg-background-secondary-default p-3 text-body-regular text-text-secondary">{tx(n.text)}</p>}
          </div>
        </div>
      </>
    );
  }

  // Once it's under way, the same steps and count as its flow card in the chat: one model, one number.
  const fid: FlowId = p.imported ? "import" : p.action === "improve" ? "refresh" : "article";
  const byFlow = !["queued", "paused", "proposed", "stopped"].includes(p.state);
  const steps = byFlow ? flowOf(fid).steps.map((x) => x.name) : stepsFor(s, p);
  const at = byFlow ? flowAt(fid, s, p.id) : stepAt(s, p);
  const working = !n.you && searchWorking(s, p, me);
  return (
    <>
      <PanelTitle title={titleOf(p)} sub={<span className="tabular-nums">{kwLine(p)}{p.action === "improve" && p.url ? t(" · rewrite of {value1}", { value1: p.url }) : ""}</span>} right={<PageMore p={p} />} />
      {at >= 0 && (
        // One line and a slim bar, not seven pills (QA grades 3).
        <div className="flex flex-col gap-1.5 px-1" aria-label={t("Step {value1} of {value2}: {value3}", { value1: Math.min(at + 1, steps.length), value2: steps.length, value3: steps[Math.min(at, steps.length - 1)] })}>
          <span className="text-body-2-regular text-text-secondary"><span className="text-text-primary">{steps[Math.min(at, steps.length - 1)]}</span> {t("· step {value1} of {value2}", { value1: Math.min(at + 1, steps.length), value2: steps.length })}</span>
          <span className="h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><i className="block h-full rounded-full bg-accent-500" style={{ width: `${(Math.min(at + 1, steps.length) / steps.length) * 100}%` }} /></span>
        </div>
      )}

      {/* 1 · The next step */}
      <section className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        {/* Asked a teammate: their line (with Remind) says it once. */}
        {!(p.ask && !p.ask.error && ((p.ask.what === "outline" && p.state === "researching") || (p.ask.what === "draft" && p.state === "review"))) && <p className={cx("flex items-start gap-2 text-body-regular", n.you ? "text-text-primary" : "text-text-secondary")}>{working && <RunningDot className="mt-1.5" />}<span>{p.state === "queued" && p.startError && !p.go ? t("Stopped: {value1}", { value1: stopReason(p.startError) }) : p.state === "waiting_claude" && p.versions.length ? t("Your comments are waiting for your AI. Connect it and it works through them; nothing is lost.") : n.text}</span></p>}
        {p.ask && <AskStatus p={p} what={p.ask.what} />}
        <NextActions p={p} />
      </section>

      {/* 2 · The review in short: the outline (brief), the draft's score, or where it is live */}
      {p.state === "researching" && needsMeaning(p) && <MeaningAsk p={p} price={BRIEF_PRICE} />}
      {p.outline && ["researching", "queued", "paused", "waiting_claude"].includes(p.state) && !needsMeaning(p) && <OutlineEditor p={p} editable={p.state !== "waiting_claude"} />}
      {(reviewing || p.state === "approved" || p.state === "pr") && p.versions.length > 0 && <DraftSummary p={p} />}
      {p.state === "approved" && <PublishBlock p={p} />}
      {p.state === "published" && <Results p={p} />}

      {/* 3 · Research in short */}
      {p.research && ["researching", "queued", "waiting_claude"].includes(p.state) && <ResearchSummary p={p} />}

      <div className="flex flex-wrap gap-x-4">
        {!reviewing && p.state !== "published" && (p.research || p.versions.length > 0) && <button type="button" onClick={() => setExpanded(true)} className="inline-flex min-h-11 items-center self-start rounded-lg px-1 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{p.versions.length && p.state !== "researching" ? t("Read the draft") : t("Open the full brief")}</button>}
      </div>
    </>
  );
}

/** The page's other actions (release round: nothing reachable before is lost): plan moves here, and every
 *  other page action (start day, merge, needs, results, white paper, facts) on the full page by name. */
function PageMore({ p }: { p: Page }) {
  const planned = ["queued", "paused", "proposed"].includes(p.state);
  const live = p.publish?.liveUrl;
  const items: [string, () => void][] = [
    ...(planned ? [[msg("Move to the top of the plan"), () => act.doNext(p.id)], [msg("Back to ideas"), () => act.backToIdeas(p.id)], [msg("Remove from plan"), () => act.removePage(p.id)]] as [string, () => void][] : []),
    ...(p.state === "published" ? [[p.done ? msg("Mark as not done") : msg("Mark as done"), () => act.markDone(p.id)]] as [string, () => void][] : []),
    ...(live ? [[msg("View the live page"), () => window.open(live, "_blank", "noopener")]] as [string, () => void][] : []),
  ];
  return (
    <Dropdown>
      <DropdownTrigger aria-label={t("More page actions")} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary outline-none hover:bg-background-secondary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:size-11">
        <RiMoreLine className="size-[18px]" aria-hidden />
      </DropdownTrigger>
      <DropdownPopover aria-label={t("More page actions")} placement="bottom end" className="w-72">
        {items.map(([label, run]) => <DropdownItem key={label} onSelect={run}>{tx(label)}</DropdownItem>)}
      </DropdownPopover>
    </Dropdown>
  );
}

/** The one primary for where the page is (same rules as the page header today), plus at most one more. */
function NextActions({ p }: { p: Page }) {
  const s = useStore(); const me = useMyEmail();
  const { setExpanded, openArtifact } = useFrame();
  const [asking, setAsking] = useState(false);
  const live = isLive();
  switch (p.state) {
    case "proposed": return <Row><Primary label={t("Add to plan")} onClick={() => act.approveProposed(p.id)} /><Primary label={t("Skip")} variant="secondary" onClick={() => act.rejectProposed(p.id)} /></Row>;
    // An empty wallet stopped it: Add money here, then Try again.
    case "queued": return p.go ? null : <Row>{p.startError && /wallet|credit|not enough|add money|402/i.test(p.startError) && <AddMoneyButton />}<Primary label={p.startError ? t("Try again") : t("Write the brief")} variant={p.startError && /wallet|credit|not enough|add money|402/i.test(p.startError) ? "secondary" : "primary"} price={BRIEF_PRICE} title={BRIEF_HOVER} onClick={() => (s.mode === "auto" ? act.doNext(p.id) : act.startPage(p.id))} /><Primary label={t("Pause")} variant="ghost" onClick={() => act.pausePage(p.id)} /></Row>;
    case "paused": return <Row><Primary label={t("Resume")} onClick={() => act.pausePage(p.id)} /><Primary label={t("Remove from plan")} variant="ghost" onClick={() => act.removePage(p.id)} /></Row>;
    case "waiting_claude": return <Row><Primary label={t("Connect your AI")} onClick={() => (live ? openArtifact("ai-connect") : act.connect("claude", true))} /></Row>;
    case "researching": return outlineWaits(s, p)
      ? <div className="flex flex-col gap-2">
          <Row><Primary label={t("Approve the outline")} title={t("Your AI writes the draft from this outline")} onClick={() => act.approveBrief(p.id, me || undefined)} />{!(p.ask?.what === "outline" && !p.ask.error) && <Primary label={t("Ask a teammate")} variant="secondary" onClick={() => setAsking(true)} />}</Row>
          {asking && <AskTeammate p={p} what="outline" onSent={() => setAsking(false)} onCancel={() => setAsking(false)} />}
          {!s.connections.claude && <p className="flex flex-wrap items-center gap-x-2 text-body-2-regular text-text-tertiary">{t("Next, your own Claude or ChatGPT writes the draft, on your plan. It isn't connected yet.")}<button type="button" className="font-medium text-accent-600 hover:underline" onClick={() => (live ? openArtifact("ai-connect") : act.connect("claude", true))}>{t("Connect your AI")}</button></p>}
        </div>
      : null;
    case "review": case "changes": { const drafts = p.notes.filter((x) => x.status === "draft").length; return <div className="flex flex-col gap-2">
        <Row><Primary label={t("Review the draft")} title={t("The editor: Content Score, terms, checks, comments, versions, SEO title")} onClick={() => setExpanded(true)} />{drafts ? <Primary label={t("Request changes · {drafts}", { drafts })} variant="secondary" onClick={() => act.sendNotes(p.id)} />
          : p.state === "review" && !(p.ask?.what === "draft" && !p.ask.error) && <Primary label={t("Ask a teammate")} variant="secondary" onClick={() => setAsking(true)} />}</Row>
        {asking && <AskTeammate p={p} what="draft" onSent={() => setAsking(false)} onCancel={() => setAsking(false)} />}
      </div>; }
    case "pr": return live
      ? <Row>{p.publish?.prUrl && <Primary label={t("Open pull request")} href={p.publish.prUrl} variant={s.connections.publish?.merger ? "secondary" : "primary"} />}<Primary label={t("Download instead")} variant="ghost" onClick={() => act.switchToExport(p.id)} /></Row>
      : <Row><Primary label={t("Merge it (demo)")} title={t("Demo only: does what merging the pull request on GitHub would")} onClick={() => act.prMerged(p.id)} /><Primary label={t("Download instead")} variant="ghost" onClick={() => act.switchToExport(p.id)} /></Row>;
    case "published": return (
      <div className="flex flex-col gap-2">
        {p.publish?.liveUrl && <span className="flex flex-wrap items-center gap-1.5 text-body-2-regular text-text-secondary">{publishMarkOf(p.publish?.kind) && <BrandMark name={publishMarkOf(p.publish?.kind)} size={16} />}Live at {live ? <a className="text-accent-600 hover:underline" href={p.publish.liveUrl} target="_blank" rel="noreferrer">{p.publish.liveUrl.replace(/^https?:\/\//, "")}</a> : <span className="text-text-primary">{p.publish.liveUrl.replace(/^https?:\/\//, "")}</span>}{!live && t(" (demo address)")}</span>}
        <Row>
          <Primary label={t("Repurpose it")} title={t("LinkedIn post and carousel, a short video, a newsletter section")} onClick={() => { act.startRepurpose(p.id); openArtifact(`repurpose:${p.id}`); }} />
          {(p.results?.weeks.length ?? 0) >= 4 && <Primary label={t("Refresh it")} variant="ghost" price={BRIEF_PRICE} onClick={() => act.refreshPage(p.id)} />}
        </Row>
      </div>
    );
    case "approved": return null;
    default: return null;
  }
}
const Row = ({ children }: { children: React.ReactNode }) => <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">{children}</div>;

/** Review 1, in the panel: rename, move, remove or add a heading before approving. The full brief has the rest. */
function OutlineEditor({ p, editable }: { p: Page; editable: boolean }) {
  const o = p.outline!;
  const [edit, setEdit] = useState<number | null>(null); const [text, setText] = useState(""); const [add, setAdd] = useState("");
  const rows = o.sections.map((x, i) => ({ ...x, i })).filter((x) => x.block !== ("skip" as string));
  return (
    <PanelSection title={tn(rows.length, "Outline · {count} section", "Outline · {count} sections")} action={<span className="text-body-2-regular text-text-tertiary">{o.angle ? "" : ""}</span>}>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
        <p className="px-3 pt-2 pb-1 text-body-2-regular text-text-tertiary" title={o.angle}>{t("Angle: {value1}", { value1: o.angle })}</p>
        {rows.map((x, k) => (
          <div key={x.i} className="group flex min-h-11 items-center gap-x-2 rounded-xl px-3 py-1 max-sm:px-1.5 hover:bg-background-tertiary-default">
            <span className="w-5 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums">{k + 1}</span>
            {edit === x.i ? (
              <input autoFocus onFocus={(e) => e.currentTarget.select()} aria-label={t("Heading")} value={text} onChange={(e) => setText(e.target.value)} onBlur={() => { if (text.trim() && text.trim() !== x.h) act.outlineRename(p.id, x.i, text.trim()); setEdit(null); }}
                onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setEdit(null); }}
                className="h-9 min-w-0 flex-1 rounded-lg bg-background-primary-default px-2 text-body-regular text-text-primary ring-1 ring-border-focus-ring outline-none" />
            ) : <span className="min-w-0 flex-1 text-body-regular text-text-primary">{x.h}</span>}
            {editable && edit !== x.i && (
              <span className="ms-auto flex shrink-0 items-center opacity-100 lg:opacity-0 lg:group-hover:opacity-100 lg:group-focus-within:opacity-100">
                <IconBtn label={t("Rename")} onClick={() => { setEdit(x.i); setText(x.h); }}><RiPencilLine className="size-4" /></IconBtn>
                <IconBtn label={t("Move up")} disabled={k === 0} onClick={() => act.outlineMove(p.id, x.i, -1)}><RiArrowUpLine className="size-4" /></IconBtn>
                <IconBtn label={t("Move down")} disabled={k === rows.length - 1 /* not-a-count: last section */} onClick={() => act.outlineMove(p.id, x.i, 1)}><RiArrowDownLine className="size-4" /></IconBtn>
                <IconBtn label={t("Remove")} onClick={() => act.outlineRemove(p.id, x.i)}><RiCloseLine className="size-4" /></IconBtn>
              </span>
            )}
          </div>
        ))}
        {editable && (
          <form className="flex items-center gap-2 px-3 py-2" onSubmit={(e) => { e.preventDefault(); if (add.trim()) { act.outlineAdd(p.id, add.trim(), ""); setAdd(""); } }}>
            <input aria-label={t("Add a heading")} placeholder={t("Add a heading")} value={add} onChange={(e) => setAdd(e.target.value)} className="h-10 min-w-0 flex-1 rounded-lg bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />
            <Button size="small" variant="secondary" type="submit" disabled={!add.trim()} className="h-10">{t("Add")}</Button>
          </form>
        )}
      </div>
    </PanelSection>
  );
}
function IconBtn({ label, onClick, disabled, children }: { label: string; onClick: () => void; disabled?: boolean; children: React.ReactNode }) {
  return <button type="button" aria-label={tx(label)} title={tx(label)} disabled={disabled} onClick={onClick} className="flex size-9 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-tertiary-default disabled:opacity-30 lg:size-8">{children}</button>;
}

/** Research in short: who ranks, the word range, and Exclude for a result that isn't a fair comparison. */
function ResearchSummary({ p }: { p: Page }) {
  const r = p.research!;
  const [all, setAll] = useState(false);
  const can = ["researching", "queued"].includes(p.state);
  const list = all ? r.serp : r.serp.slice(0, 5);
  return (
    <PanelSection title={t("Top 10 for “{value1}”", { value1: p.keyword })} action={<span className="text-body-2-regular text-text-tertiary tabular-nums">{t("{value1}–{value2} words", { value1: num(basis(r, p.basisTop ?? 5).words[0]), value2: num(basis(r, p.basisTop ?? 5).words[1]) })}</span>}>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
        {list.map((x) => (
          <div key={x.url} className={cx("flex min-h-11 items-center gap-3 rounded-xl px-3 py-1.5", (x.excluded || !x.readable) && "opacity-50")}>
            <span className="w-5 shrink-0 text-end text-body-2-medium text-text-secondary tabular-nums">{x.pos}</span>
            <SiteLogo domain={x.url} size={18} />
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-regular text-text-primary" title={x.title}>{x.title}</span><span className="truncate text-body-2-regular text-text-tertiary">{x.url.replace(/^https?:\/\//, "")}</span></span>
            <span className="hidden w-16 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums @sm:inline" title={t("Words")}>{x.readable ? num(x.words) : t("not read")}</span>
            {can && x.readable && <Quiet onClick={() => act.excludeSerp(p.id, x.url)}>{x.excluded ? t("Include") : t("Exclude")}</Quiet>}
          </div>
        ))}
        {r.serp.length > 5 && <button type="button" onClick={() => setAll(!all)} className="min-h-11 rounded-xl px-3 text-start text-body-2-medium text-accent-600 hover:bg-background-tertiary-default lg:min-h-9">{all ? t("Show 5") : t("Show all {value1}", { value1: r.serp.length })}</button>}
      </div>
      {/* Which data tools these results and their price came from (SPEC decision 1), with any backup. */}
      <DataTools src={p.sources} label={t("The top 10")} />
    </PanelSection>
  );
}

/** Review 2 in short: the Content Score against the top pages, checks to fix, comments. The editor has everything. */
function DraftSummary({ p }: { p: Page }) {
  const s = useStore();
  const v = helpers.current(p);
  const facts = isLive() ? [] : demoFacts(p.keyword, pageKind(p.keyword, p.action, p.url));
  const L = liveScore(p, v.blocks, facts, p.basisTop ?? 5, isLive() ? undefined : demoSitePages().find((x) => x.keyword === p.keyword)?.topAvg);
  const reds = mustFix(p, s.competitors.map((c) => c.domain)).total;
  const open = p.flags.filter((f) => f.state === "open").length;
  const missing = L?.terms.filter((t) => t.state === "missing").slice(0, 5) ?? [];
  const comments = p.notes.filter((x) => !["ok", "nochange", "declined"].includes(x.status)).length;
  return (
    <PanelSection title={t("Draft · version {value1}", { value1: v.v })} action={<span className="text-body-2-regular text-text-tertiary tabular-nums">{L ? tn(L.words, "{count} word", "{count} words") : ""}</span>}>
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
        {L && (
          <div className="flex flex-col gap-1.5">
            <div className="flex items-baseline justify-between gap-2"><span className="text-body-medium text-text-secondary" title={t("Aim above the top pages' score, not 100")}>{t("Content Score")}</span>{L.topAvg > 0 && <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("top pages average {value1}", { value1: L.topAvg })}</span>}</div>
            <span className="text-headline-medium text-text-primary tabular-nums">{L.total}</span>
            <ProgressTrack percentage={Math.min(100, L.total)} />
          </div>
        )}
        <div className="flex flex-col">
          <Figure label={t("Checks to fix")} value={reds ? <Status size="sm" tone="red">{t("{reds} required", { reds })}</Status> : open ? `${open} open` : <Status size="sm" tone="good">{t("None")}</Status>} />
          <Figure label={t("Comments open")} value={comments} />
          {missing.length > 0 && <Figure label={t("Terms missing")} value={missing.map((t) => t.term).slice(0, 3).join(", ")} hint={missing.map((t) => t.term).join(", ")} />}
        </div>
      </div>
    </PanelSection>
  );
}

/** Publishing an approved page: the same blocks as the page today (pull request, WordPress, Webflow, or download). */
function PublishBlock({ p }: { p: Page }) {
  const s = useStore();
  const live = isLive();
  const block = p.kind === "case study" && !p.customerOk ? <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("Publishing waits for the customer's yes. Tick it once they've approved this case study.")}</p>
    : p.publish?.kind === "export" && !p.publish.checking ? (toSite(s, p) ? <SiteConnected p={p} /> : p.publish?.chose ? <ExportChecklist p={p} /> : <PublishFirst p={p} />)
    : live && (!p.publish || ["github", "webflow", "wordpress"].includes(p.publish.kind)) && isSiteKind(s.connections.publish?.kind) ? <div className="rounded-2xl bg-background-secondary-default p-3"><LivePublish p={p} /></div>
    : p.publish?.kind === "export" ? <LiveLink p={p} />
    : p.publish?.itemId ? <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3"><p className="text-body-regular text-text-primary">{p.publish.kind === "wordpress" ? t("Saved as a draft in WordPress. Publish it there, then check it's live.") : t("Published to Webflow. Check it's live on your site.")}</p><LiveLink p={p} /></div>
    : <p className="text-body-2-regular text-text-tertiary">{nextStep(s, p).text}</p>;
  return <PanelSection title={t("Publish")}>{block}</PanelSection>;
}

function Results({ p }: { p: Page }) {
  const w = p.results?.weeks ?? [];
  const last = w.at(-1);
  const { openArtifact } = useFrame();
  if (!w.length) return (
    <PanelSection title={t("Results")}>
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default px-4 py-3">
        <p className="text-body-regular text-text-secondary">{t("Position, clicks and impressions show after Monday's first check.")}</p>
        <Primary label={t("See all your rankings")} variant="secondary" onClick={() => openArtifact("rankings")} />
      </div>
    </PanelSection>
  );
  return (
    <PanelSection title={t("Results")} action={<span className="text-body-2-regular text-text-tertiary">{t("from Search Console")}</span>}>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-2">
        <Figure label={t("Position this week")} value={last?.position ? `#${last.position}` : "–"} />
        <Figure label={t("Clicks this week")} value={last ? num(last.clicks) : "–"} />
        <Figure label={t("Impressions this week")} value={last ? num(last.impressions) : "–"} />
        <Figure label={t("Weeks live")} value={w.length} />
      </div>
    </PanelSection>
  );
}

/* ======================================================================================================================
 * Review 1, the brief, in the same Ghost-style layout as the editor: one calm document
 * column (title, description, angle, the outline as plain headings), a quiet top bar, the research in a slide-in
 * sidebar (open on first view, closable). No cards-in-cards, no stat boxes.
 * ==================================================================================================================== */
export function BriefGhost({ p }: { p: Page }) {
  const s = useStore(); const me = useMyEmail(); const { setExpanded } = useFrame();
  const o = p.outline!; const r = p.research;
  const waits = outlineWaits(s, p);
  const editable = ["queued", "researching", "waiting_claude", "paused"].includes(p.state);
  const [side, setSide] = useState(() => typeof window === "undefined" || window.innerWidth >= 1024);
  const [tab, setTab] = useState<"top" | "headings" | "theirs" | "questions" | "terms">("headings");
  const [asking, setAsking] = useState(false);
  const [edit, setEdit] = useState<number | null>(null); const [text, setText] = useState(""); const [add, setAdd] = useState("");
  const named = namedCompetitors(p, s.competitors.map((c) => c.domain));
  const b = r ? basis(r, p.basisTop ?? 5) : null;
  const rows = o.sections.map((x, i) => ({ ...x, i })).filter((x) => x.block !== ("skip" as string));
  const read = r ? r.serp.filter((x) => x.readable && !x.excluded).length : 0;
  const inOutline = (h: string) => o.sections.some((x) => x.h.toLowerCase() === h.toLowerCase());
  // Proof is "Added" only when a real customer result is attached (QA: it said "Yes · on target" over "Needs your input").
  const proofOk = o.sections.some((x) => x.tag === "ours" && !!x.proofId && s.proof.some((q) => q.id === x.proofId));
  const hasFaq = o.sections.some((x) => x.h === "FAQ");
  const status = waits ? t("Brief · Needs your OK") : p.state === "researching" ? t("Brief · Reading the top 10…") : p.state === "waiting_claude" ? t("Brief · Approved, waiting for your AI") : t("Brief");
  const words = b ? (b.words[0] === b.words[1] ? num(b.words[0]) : `${num(b.words[0])}–${num(b.words[1])}`) : "—";
  const field = "w-full min-w-0 resize-none bg-transparent outline-none placeholder:text-text-tertiary focus:bg-background-secondary-default/60 rounded-lg";
  const Row2 = ({ label, value, hint }: { label: string; value: ReactNode; hint?: string }) => (
    <div className="flex min-h-10 items-center gap-3 border-b border-separator-border py-2 last:border-b-0" title={hint ? tx(hint) : undefined}><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{tx(label)}</span><span className="text-body-medium text-text-primary tabular-nums">{value}</span></div>
  );
  const addBtn = (h: string, q: string) => editable && !inOutline(h) ? <button type="button" className="shrink-0 rounded-lg px-2 py-1 text-body-2-medium text-accent-600 hover:bg-accent-500/10" onClick={() => act.outlineAdd(p.id, h, q)}>{t("Add")}</button> : inOutline(h) ? <RiCheckLine className="size-4 shrink-0 text-text-secondary" aria-label={t("In your outline")} /> : null;
  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl bg-background-primary-default">
      <div className="flex min-h-14 flex-none items-center justify-between gap-3 px-4 py-2 lg:ps-5">
        <div className="flex min-w-0 items-center gap-4">
          <button type="button" onClick={() => setExpanded(false)} className="rounded-lg px-1 py-1.5 text-body-medium whitespace-nowrap text-text-primary hover:bg-background-tertiary-default">{t("‹ Search")}</button>
          <span className="truncate text-body-regular text-text-tertiary max-sm:hidden">{tx(status)}</span>
        </div>
        <div className="flex items-center gap-2">
          {waits && !(p.ask?.what === "outline" && !p.ask.error) && <Button size="small" variant="secondary" onClick={() => setAsking(!asking)} className="max-sm:hidden">{t("Ask a teammate")}</Button>}
          {waits && <Button size="small" title={t("Your AI writes the draft from this outline")} onClick={() => act.approveBrief(p.id, me || undefined)}>{t("Approve the outline")}</Button>}
          <button type="button" aria-label={t("Research")} aria-expanded={side} title={t("The top pages, their headings, questions and terms")} onClick={() => setSide(!side)} className={cx("flex size-9 items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-tertiary-default", side && "bg-background-secondary-default text-foreground-icon-primary")}><RiLayoutRightLine className="size-4" aria-hidden /></button>
        </div>
      </div>
      {asking && <div className="mx-4 mb-2"><AskTeammate p={p} what="outline" onSent={() => setAsking(false)} onCancel={() => setAsking(false)} /></div>}
      <div className="flex min-h-0 flex-1">
        <div className="min-w-0 flex-1 overflow-y-auto">
          <div className="mx-auto w-full max-w-[720px] px-5 pt-10 pb-24 lg:px-16 lg:pt-14">
            <AutoTextarea aria-label={t("Title")} rows={1} value={o.title} disabled={!editable} onChange={(e) => act.setTitle(p.id, e.target.value)}
              className={cx(field, "text-[2.25rem] leading-tight font-bold tracking-tight text-text-primary resize-none max-sm:text-[1.75rem]")} />
            <AutoTextarea aria-label={t("Description")} rows={1} value={o.meta} disabled={!editable} onChange={(e) => act.setMeta(p.id, e.target.value)} placeholder={t("The description Google shows under the title")}
              className={cx(field, "mt-3 resize-none text-body-regular text-text-secondary")} />
            <p className="mt-4 text-body-regular text-text-tertiary"><span className="text-text-secondary">{"Angle:"}</span> {o.angle}</p>
            {named.length > 0 && (
              <div className="mt-5 flex flex-col items-start gap-1 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular sm:flex-row sm:items-center sm:gap-3">
                <span className="min-w-0 flex-1">{t("Names a competitor ({value1}) · needs your yes before publishing", { value1: named.join(", ") })}</span>
                <Button size="small" variant="secondary" onClick={() => act.okCompetitors(p.id, named)}>{t("Yes, OK to name {value1}", { value1: named.join(" and ") })}</Button>
              </div>
            )}
            <div className="mt-8 flex flex-col">
              {rows.map((x, k) => (
                <div key={x.i} className="group relative -mx-3 flex flex-col rounded-xl px-3 py-2.5 focus-within:bg-background-secondary-default/60 hover:bg-background-tertiary-default/60">
                  <div className="flex items-start gap-3">
                    {edit === x.i ? (
                      <input autoFocus aria-label={t("Heading")} value={text} onChange={(e) => setText(e.target.value)} onFocus={(e) => e.currentTarget.select()}
                        onBlur={() => { if (text.trim() && text.trim() !== x.h) act.outlineRename(p.id, x.i, text.trim()); setEdit(null); }}
                        onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setEdit(null); }}
                        className="min-w-0 flex-1 bg-transparent text-[1.375rem] leading-snug font-semibold text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring" />
                    ) : (
                      <button type="button" disabled={!editable} onClick={() => { setEdit(x.i); setText(x.h); }} title={editable ? t("Click to rename") : undefined}
                        className="min-w-0 flex-1 text-start text-[1.375rem] leading-snug font-semibold text-text-primary disabled:cursor-default">{x.h}</button>
                    )}
                    {editable && edit !== x.i && (
                      <span className="flex shrink-0 items-center opacity-100 lg:opacity-0 lg:group-hover:opacity-100 lg:group-focus-within:opacity-100">
                        <IconBtn label={t("Move up")} disabled={k === 0} onClick={() => act.outlineMove(p.id, x.i, -1)}><RiArrowUpLine className="size-4" /></IconBtn>
                        <IconBtn label={t("Move down")} disabled={k === rows.length - 1 /* not-a-count: last section */} onClick={() => act.outlineMove(p.id, x.i, 1)}><RiArrowDownLine className="size-4" /></IconBtn>
                        <IconBtn label={t("Remove")} onClick={() => act.outlineRemove(p.id, x.i)}><RiCloseLine className="size-4" /></IconBtn>
                      </span>
                    )}
                  </div>
                  {x.question && x.question !== x.h && <p className="mt-0.5 text-body-regular text-text-tertiary">{t("answers: {value1}", { value1: x.question })}</p>}
                  {(x.tag === "needs" || (!proofOk && /in practice|customer|case stud|result/i.test(x.h))) && <p className="mt-1 text-body-2-regular text-text-secondary">{t("Needs your input: a real customer result (we never make one up)")}</p>}
                  {x.terms.length > 0 && <div className="mt-1.5 hidden flex-wrap gap-1 group-focus-within:flex group-hover:flex">{x.terms.map((t) => <span key={t} className="rounded-full bg-background-tertiary-default px-2 py-0.5 text-caption-1-regular text-text-secondary">{t}</span>)}</div>}
                </div>
              ))}
              {editable && (
                <form className="-mx-3 mt-2 flex items-center gap-2 rounded-xl px-3 py-2" onSubmit={(e) => { e.preventDefault(); if (add.trim()) { act.outlineAdd(p.id, add.trim(), ""); setAdd(""); } }}>
                  <RiAddLine className="size-5 shrink-0 text-foreground-icon-tertiary" aria-hidden />
                  <input aria-label={t("Add a heading")} placeholder={t("Add a heading")} value={add} onChange={(e) => setAdd(e.target.value)} className="min-w-0 flex-1 bg-transparent text-[1.125rem] font-medium text-text-primary outline-none rounded focus-visible:ring-2 focus-visible:ring-border-focus-ring placeholder:text-text-tertiary" />
                  {add.trim() && <Button size="small" variant="secondary" type="submit">{t("Add")}</Button>}
                </form>
              )}
            </div>
          </div>
        </div>
        {side && r && (
          <aside aria-label={t("Research")} className="flex min-h-0 w-[360px] flex-none flex-col border-s border-separator-border bg-background-primary-default max-lg:fixed max-lg:inset-x-0 max-lg:bottom-0 max-lg:z-50 max-lg:h-[72dvh] max-lg:w-auto max-lg:rounded-t-2xl max-lg:border-s-0 max-lg:shadow-dropdown">
            <div className="flex min-h-14 flex-none items-center justify-between ps-5 pe-3"><b className="text-headline-medium text-text-primary">{t("Research")}</b><button type="button" aria-label={t("Close")} onClick={() => setSide(false)} className="flex size-9 items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-tertiary-default"><RiCloseLine className="size-4" aria-hidden /></button></div>
            <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-5 pb-6">
              <div className="flex flex-col">
                <Row2 label={t("Words")} value={words} hint={t("From the top {value1} results", { value1: p.basisTop ?? 5 })} />
                <Row2 label={t("Sections")} value={`${rows.length /* not-a-count: sections of the draft */} · top pages ${Math.max(4, r.headings.length - 1)}–${r.headings.length + 2}`} />
                <Row2 label={"FAQ"} value={hasFaq ? t("Yes") : t("No")} hint={t("On {value1} of the {read} top pages", { value1: r.headings.find((h) => h.h === "FAQ")?.share ?? 5, read })} />
                <Row2 label={t("Your proof")} value={proofOk ? t("Added") : <span className="text-text-secondary">{t("Needed")}</span>} hint={t("A real result from one of your customers")} />
              </div>
              {/* The data tools behind this research and their costs (SPEC decision 1), reachable at any stage. */}
              <DataTools src={p.sources} label={t("This brief")} />
              <CalmTabs label={t("Research")} items={[["headings", t("Headings")], ["top", t("Top 10")], ["questions", t("Questions")], ["theirs", t("Their outlines")], ["terms", t("Terms")]] as const} value={tab} onChange={(k) => setTab(k as typeof tab)} />
              <div className="flex flex-col">
                {tab === "top" && r.serp.map((x) => (
                  <div key={x.url} className={cx("flex items-center gap-3 border-b border-separator-border py-2 last:border-b-0", (x.excluded || !x.readable) && "opacity-50")}>
                    <span className="w-5 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums">{x.pos}</span><SiteLogo domain={x.url} size={16} />
                    <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-2-regular text-text-primary" title={x.title}>{x.title}</span><span className="text-caption-1-regular text-text-tertiary tabular-nums">{x.readable ? tn(x.words, "{count} word", "{count} words") : t("not read")}</span></span>
                    {editable && x.readable && <button type="button" className="text-body-2-medium text-text-tertiary hover:text-text-primary" onClick={() => act.excludeSerp(p.id, x.url)}>{x.excluded ? t("Include") : t("Exclude")}</button>}
                  </div>
                ))}
                {tab === "headings" && r.headings.map((h) => (
                  <div key={h.h} className="flex items-center gap-3 border-b border-separator-border py-2 last:border-b-0">
                    <span className="flex min-w-0 flex-1 flex-col gap-1"><span className="text-body-2-regular text-text-primary">{h.h}</span><span className="h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><i className="block h-full rounded-full bg-accent-500/60" style={{ width: `${(Math.min(h.share, read) / Math.max(read, 1)) * 100}%` }} /></span><span className="text-caption-1-regular text-text-tertiary">{t("on {value1} of {read}", { value1: Math.min(h.share, read), read })}</span></span>
                    {addBtn(h.h, t("What does a reader need from “{value1}”?", { value1: h.h }))}
                  </div>
                ))}
                {tab === "theirs" && r.serp.filter((x) => x.readable && !x.mine).slice(0, 5).map((x, i) => (
                  <details key={x.url} open={i === 0} className="border-b border-separator-border py-2 last:border-b-0">
                    <summary className="flex cursor-pointer items-center gap-2 text-body-2-medium text-text-primary"><SiteLogo domain={x.url} size={16} />#{x.pos} {x.url.split("/")[2]} <span className="font-normal text-text-tertiary">{tn(x.words, "· {count} word", "· {count} words")}</span></summary>
                    {r.headings.filter((_, j) => (j + i) % 3 !== 0).map((h) => <div key={h.h} className="flex items-center gap-2 py-1 ps-6"><span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{h.h}</span>{addBtn(h.h, t("What does a reader need from “{value1}”?", { value1: h.h }))}</div>)}
                  </details>
                ))}
                {tab === "questions" && r.questions.map((q) => (
                  <div key={q} className="flex items-center gap-3 border-b border-separator-border py-2 last:border-b-0"><span className="min-w-0 flex-1 text-body-2-regular text-text-primary">{q}</span>{o.sections.some((x) => x.question === q) ? <RiCheckLine className="size-4 text-text-secondary" aria-label={t("Answered")} /> : editable ? <button type="button" className="shrink-0 rounded-lg px-2 py-1 text-body-2-medium text-accent-600 hover:bg-accent-500/10" onClick={() => act.outlineAdd(p.id, q, q)}>{t("Add")}</button> : null}</div>
                ))}
                {tab === "terms" && r.terms.map((textValue) => (
                  <div key={textValue.term} className="flex items-center gap-3 border-b border-separator-border py-2 last:border-b-0"><span className="min-w-0 flex-1 text-body-2-regular text-text-primary">{textValue.term}</span><span className="text-caption-1-regular text-text-tertiary tabular-nums">{textValue.min}–{textValue.max}×</span>{o.sections.some((x) => x.terms.includes(textValue.term)) ? <RiCheckLine className="size-4 text-text-secondary" aria-label={t("Planned")} /> : <span className="w-4" />}</div>
                ))}
              </div>
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
