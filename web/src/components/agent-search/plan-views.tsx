"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

import { AddMoneyButton } from "./add-money";
import { TrackButton } from "./patterns";
import { SiteLogo } from "./logos";
import { useSearchNumbers } from "./numbers";
// Plan (list / board / calendar) and Ideas (Write next / Optimize / Gaps) as artifacts. Same store and the
// same actions as Content and Recommendations today.
import { RiArrowRightSLine } from "@remixicon/react";
import { useMemo, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { byOrder, fmtDate, stageLabel, stageOf, STAGES } from "./page-model";
import { outlineCheckOn } from "@/lib/page-review";
import { auditGain } from "@/lib/search-kit";
import { auditVerb, NOT_RELEVANT, useStore } from "@/lib/store";
import { act } from "./workspace";
import { useVis } from "@/lib/use-vis";
import type { Page } from "@/lib/types";
import { BRIEF_HOVER, BRIEF_PRICE, num, plural, titleOf, kwLine } from "./model";
import { PanelTitle, Primary, usePrice, Quiet } from "./ui";
import { keywordKey } from "@/lib/keyword-title";
import { ideaGroups, similarLine } from "./ideas";
import { DataTools } from "./data-tools";

const toneOf = (p: Page) => (p.state === "published" ? "good" : p.state === "review" || (p.state === "researching" && p.outline && !p.briefOk) ? "neutral" : p.state === "paused" || p.state === "waiting_claude" ? "amber" : "neutral");

export function PlanView() {
  const s = useStore(); const { openArtifact, state } = useFrame();
  const [view, setView] = useState<"list" | "board" | "calendar">("list");
  const [stage, setStage] = useState<string>(msg("All"));
  const [own, setOwn] = useState("");
  const plan = byOrder(s.pages.filter((p) => p.state !== "stopped"));
  // Planned pages in date order (uploaded plans keep their own dates); everything else in plan order.
  const dateOf = (p: Page) => (p.state === "queued" || p.state === "paused" ? p.startOn ?? p.due ?? "9999" : "");
  const shown = plan.filter((p) => stage === "All" || stageOf(p) === stage).sort((a, b) => (dateOf(a) && dateOf(b) ? dateOf(a).localeCompare(dateOf(b)) : 0));
  const count = (st: string) => plan.filter((p) => stageOf(p) === st).length;
  const when = (p: Page) => p.state === "published" ? (p.publish?.publishedAt?.split(",")[0] ?? msg("Live")) : p.startOn ? fmtDate(p.startOn) : p.due && p.state === "queued" ? `${fmtDate(p.due)}${p.dueFixed ? t(" · your date") : ""}` : "";
  const add = () => { if (own.trim()) { act.addOwn(own, { plan: true }); setOwn(""); } };
  // The board uses the whole width; the list and calendar read best at a page width (Ghost-like), centred.
  return (
    <div className={state.expanded && view !== "board" ? "mx-auto flex w-full max-w-[1040px] flex-col gap-4" : "contents"}>
      <PanelTitle title={t("Content plan")} sub={<>{tn(plan.length, "{count} page · {value2} new a month", "{count} pages · {value2} new a month", { value2: s.cadence })} <TrackButton keywords={plan.map((p) => p.keyword)} label={t("Track all keywords")} /> <button type="button" onClick={() => openArtifact("upload")} className="ms-1 cursor-pointer text-body-2-medium text-text-secondary hover:text-text-primary hover:underline">{t("Upload a plan")}</button></>}
        right={<SegmentedControl aria-label={t("View")} selectedKeys={new Set([view])} onSelectionChange={(k) => setView(String([...k][0] ?? "list") as typeof view)}>
          <SegmentedControlItem id="list">{t("List")}</SegmentedControlItem><SegmentedControlItem id="board">{t("Board")}</SegmentedControlItem><SegmentedControlItem id="calendar">{t("Calendar")}</SegmentedControlItem>
        </SegmentedControl>} />
      {view !== "board" && (
        <div className="flex flex-wrap gap-1.5 px-1">
          {[msg("All"), msg("Suggested"), ...STAGES].map((st) => { const n = st === "All" ? plan.length : count(st); if (st !== "All" && !n) return null; return (
            <button key={st} type="button" onClick={() => setStage(st)} aria-pressed={stage === st}
              className={cx("min-h-11 rounded-full px-3 text-body-2-medium ring-1 ring-inset lg:min-h-8", stage === st ? "bg-accent-500/12 text-accent-600 ring-accent-500/30" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-primary-hover")}>
              {tx(st)} <span className="tabular-nums text-text-tertiary">{n}</span></button>); })}
        </div>
      )}
      {view === "list" && (
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {shown.map((p) => (
            <button key={p.id} type="button" onClick={() => openArtifact(`page:${p.id}`)} className="flex min-h-12 cursor-pointer items-center gap-3 rounded-xl px-3 py-1.5 text-start hover:bg-background-tertiary-default">
              <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{titleOf(p)}</span><span className="truncate text-body-2-regular text-text-tertiary tabular-nums">{kwLine(p)}</span></span>
              <span className="hidden w-24 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums @md:inline">{when(p)}</span>
              <Status size="sm" tone={toneOf(p)} className="shrink-0">{tx(stageLabel(s, p) || t("Suggested"))}</Status>
              <RiArrowRightSLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
            </button>
          ))}
          {!shown.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("Nothing here yet.")}</p>}
        </div>
      )}
      {view === "board" && (
        <div className={cx("grid gap-2", state.expanded ? (count("Suggested") ? "grid-cols-1 lg:grid-cols-7" : "grid-cols-1 lg:grid-cols-6") : "grid-cols-1 @2xl:grid-cols-3")}>
          {[...(count("Suggested") ? [msg("Suggested")] : []), ...STAGES].map((st) => (
            <section key={st} className="flex min-w-0 flex-col gap-1.5 rounded-2xl bg-background-secondary-default p-2">
              <h3 className="px-1 text-body-medium text-text-secondary">{tx(st)} <span className="text-text-tertiary tabular-nums">{count(st)}</span></h3>
              {plan.filter((p) => stageOf(p) === st).map((p) => (
                <button key={p.id} type="button" onClick={() => openArtifact(`page:${p.id}`)} className="flex min-h-11 cursor-pointer flex-col items-start rounded-xl bg-background-secondary-default p-2.5 text-start hover:bg-background-primary-hover">
                  <span className="line-clamp-2 text-body-2-medium text-text-primary">{titleOf(p)}</span>
                  <span className="text-caption-1-regular text-text-tertiary tabular-nums">{[p.volume ? `${num(p.volume)} SV` : "", when(p)].filter(Boolean).join(" · ")}</span>
                </button>
              ))}
            </section>
          ))}
        </div>
      )}
      {view === "calendar" && <CalendarList pages={shown} onOpen={(id) => openArtifact(`page:${id}`)} />}
      <form className="flex items-center gap-2 px-1" onSubmit={(e) => { e.preventDefault(); add(); }}>
        <input aria-label={t("Add your own: a keyword or title")} placeholder={t("Add your own: a keyword or title")} value={own} onChange={(e) => setOwn(e.target.value)}
          className="h-11 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
        <Button size="small" variant="secondary" type="submit" disabled={!own.trim()} className="max-lg:h-11">{t("Add to plan")}</Button>
      </form>
      <label className="flex min-h-11 items-center justify-between gap-3 px-1">
        <span className="text-body-regular text-text-secondary" title={t("Your AI waits for your OK on each outline before writing")}>{t("Approve outlines before writing")}</span>
        <Switch aria-label={t("Approve outlines before writing")} isSelected={outlineCheckOn(s)} onChange={(v) => act.setCheck("outline", v)} />
      </label>
    </div>
  );
}

/** Calendar: by week, from each page's start day, due date or publish date. */
function CalendarList({ pages, onOpen }: { pages: Page[]; onOpen: (id: string) => void }) {
  const weeks = useMemo(() => {
    const m = new Map<string, Page[]>();
    for (const p of pages) {
      const day = (x: string) => { const [y, mo, dd] = x.split("-").map(Number); return y && mo && dd ? new Date(y, mo - 1, dd) : new Date(x); };
      // In progress (a brief, a draft, a review) is this week's work, whatever date it was first planned for.
      const going = ["researching", "writing", "waiting_claude", "review", "changes", "approved", "pr"].includes(p.state);
      const d = p.state === "published" ? (p.publish?.publishedAt ? new Date(p.publish.publishedAt) : null) : going ? new Date() : p.startOn ? day(p.startOn) : p.due ? day(p.due) : p.state === "proposed" ? new Date() : null;
      if (!d || Number.isNaN(d.getTime())) continue;
      const mon = new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7));
      const k = `${mon.getFullYear()}-${String(mon.getMonth() + 1).padStart(2, "0")}-${String(mon.getDate()).padStart(2, "0")}`; m.set(k, [...(m.get(k) ?? []), p]);
    }
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  }, [pages]);
  if (!weeks.length) return <p className="px-1 text-body-regular text-text-tertiary">{t("No dates yet. Pages get a start day when you plan them.")}</p>;
  return (
    <div className="flex flex-col gap-3">
      {weeks.map(([wk, ps]) => (
        <section key={wk} className="flex flex-col gap-1">
          <h3 className="px-1 text-body-2-medium text-text-tertiary">{t("Week of {value1}", { value1: new Date(Number(wk.slice(0, 4)), Number(wk.slice(5, 7)) - 1, Number(wk.slice(8, 10))).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) })}</h3>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
            {ps.map((p) => (
              <button key={p.id} type="button" onClick={() => onOpen(p.id)} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-xl px-3 py-1.5 text-start hover:bg-background-tertiary-default">
                <span className="min-w-0 flex-1 truncate text-body-regular text-text-primary">{titleOf(p)}</span>
                <Status size="sm" tone={toneOf(p)}>{stageOf(p) ?? ""}</Status>
              </button>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}

/** Ideas: Write next (add / write / hide), Optimize (pages to rewrite from the audit), Gaps (sites AI cites that skip you). */
export function IdeasView() {
  const s = useStore(); const vis = useVis(s); const { openArtifact } = useFrame();
  const planPrice = usePrice("search.plan");
  const auditPrice = usePrice("search.content_audit");
  const [tab, setTab] = useState<"next" | "optimize" | "gaps" | "outreach">("next");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [undo, setUndo] = useState<string[] | null>(null);
  const [added, setAdded] = useState(0);
  const planned = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => keywordKey(p.keyword)));
  const inPlan = (k: string) => planned.has(keywordKey(k));
  // Regrouped like Recommendations (main): one row per page, +N similar, Plan/Hide take the group.
  const g = ideaGroups(s, act);
  const ideas = g.ideas;
  const hidden = s.candidates.filter((c) => c.section === "notfor" && c.notForReason === NOT_RELEVANT);
  const plan = s.pages.filter((p) => p.state !== "stopped");
  const fixes = (s.audit?.pages ?? []).filter((p) => auditGain(p) > 0 && !plan.some((x) => x.url === p.url)).sort((a, b) => auditGain(b) - auditGain(a));
  // Keyword gaps: searches a competitor ranks top 10 for and you don't.
  const gaps = s.candidates.filter((c) => !inPlan(c.keyword) && c.section !== "notfor" && (c.ranks?.you ?? null) === null && Object.entries(c.ranks ?? {}).some(([k, v]) => k !== "you" && typeof v === "number" && v <= 10)).sort((a, b) => b.volume - a.volume);
  const write = (id: string) => { const ids = g.ideas.some((x) => x.id === id) ? g.plan([id]) : act.planKeywords([id]); if (ids[0]) { act.startPage(ids[0]); openArtifact(`page:${ids[0]}`); } };
  const nums = useSearchNumbers(s);
  const hide = (ids: string[]) => { setUndo(g.hide(ids)); setSel(new Set()); };
  return (
    <>
      <PanelTitle title={t("Ideas")} sub={s.discovery === "running" ? t("Finding ideas · {value1} so far", { value1: num(s.candidates.length) }) : t("Ranked by traffic you can win")}
        right={<Primary label={s.discovery === "running" ? t("Running") : t("Run the keyword plan")} variant="secondary" price={planPrice} disabled={s.discovery === "running"} onClick={() => act.findKeywordIdeas()} />} />
      {s.planError && s.discovery !== "running" && <div className="mx-1 flex flex-wrap items-center gap-2 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular"><span className="min-w-0 flex-1">{/search console/i.test(s.planError) ? t("The last keyword plan stopped. It doesn't need Search Console: run it again.") : t("The last keyword plan stopped: {value1}", { value1: s.planError.replace(/\s*·\s*Add money in Settings › Plan & usage$/, ".") })}</span>{/wallet|credit|not enough/i.test(s.planError) && <AddMoneyButton variant="secondary" />}</div>}
      {tab === "optimize" && !s.connections.searchConsole && <p className="mx-1 text-body-2-regular text-text-tertiary">{t("Optional: connect Search Console and Optimize also shows your pages close to page one.")} <a className="font-medium text-accent-600 hover:underline" href="/agent?open=connections">{t("Connect Search Console")}</a></p>}
      {/* Which data tools the keyword plan ran on and what each cost (SPEC decision 1), with any backup. */}
      {s.discovery !== "running" && <div className="mx-1"><DataTools src={s.planSources} label={t("Your keyword plan")} /></div>}
      {/* Its own scroll row on a phone, so picking the last tab never slides the whole panel sideways. */}
      <div className="-mx-1 overflow-x-auto px-1 [scrollbar-width:none]">
      <SegmentedControl aria-label={t("Ideas")} className="w-max" selectedKeys={new Set([tab])} onSelectionChange={(k) => { setTab(String([...k][0] ?? "next") as typeof tab); setSel(new Set()); }}>
        <SegmentedControlItem id="next">{t("Write next {value1}", { value1: ideas.length || "" })}</SegmentedControlItem>
        <SegmentedControlItem id="optimize">{t("Optimize {value1}", { value1: fixes.length + nums.losing.length || "" })}</SegmentedControlItem>
        <SegmentedControlItem id="gaps">{t("Gaps {value1}", { value1: gaps.length || "" })}</SegmentedControlItem>
        <SegmentedControlItem id="outreach">{t("Link outreach {value1}", { value1: vis.gap.length || "" })}</SegmentedControlItem>
      </SegmentedControl>
      </div>
      {added > 0 && <div className="mx-1 flex items-center gap-2 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular">{tn(added, "Added {count} page to the plan", "Added {count} pages to the plan")}<button type="button" className="ms-auto font-medium hover:underline" onClick={() => openArtifact("plan")}>{t("Open the plan")}</button></div>}
      {undo && <div className="mx-1 flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{tn(undo.length, "Hid {count} idea", "Hid {count} ideas")}<button type="button" className="ms-auto font-medium text-accent-600 hover:underline" onClick={() => { undo.forEach((k) => act.relevantAgain(k)); setUndo(null); }}>{t("Undo")}</button></div>}
      {tab === "next" && <>
        {sel.size > 0 && (
          <div className="sticky top-0 z-10 mx-1 flex flex-wrap items-center gap-2 rounded-xl bg-background-primary-default px-3 py-2 shadow-dropdown">
            <span className="text-body-medium text-text-primary">{t("{value1} selected", { value1: sel.size })}</span>
            <Quiet onClick={() => hide([...sel])}>{t("Hide")}</Quiet>
            <span className="ms-auto"><Primary label={t("Add {value1} to plan", { value1: sel.size })} onClick={() => { const n = g.plan([...sel]).length; setSel(new Set()); setAdded(n); }} /></span>
          </div>
        )}
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {ideas.slice(0, 60).map((c) => (
            <div key={c.id} className="group/row flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <Checkbox aria-label={t("Select {value1}", { value1: c.keyword })} isSelected={sel.has(c.id)} onChange={(v) => setSel((x) => { const n = new Set(x); if (v) n.add(c.id); else n.delete(c.id); return n; })} />
                <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary [overflow-wrap:anywhere]" title={tx(c.why)}>{c.keyword}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{num(c.volume)}{" SV · KD "}{c.kd}{c.position ? ` · #${c.position}` : ""}{similarLine(c.related) && <span title={similarLine(c.related)!.hover}> · {similarLine(c.related)!.text}</span>}</span></span>
              </div>
              <div className="flex items-center gap-2 ps-8 @md:ps-0">
                {/* The bar: one visible action per row; Hide and Add to plan show on hover. */}
                <span className="flex items-center gap-1 opacity-100 transition-opacity @md:opacity-0 @md:group-hover/row:opacity-100 @md:group-focus-within/row:opacity-100 [@media(hover:none)]:opacity-100"><Quiet onClick={() => hide([c.id])}>{t("Hide")}</Quiet><TrackButton keywords={[c.keyword]} /><Quiet onClick={() => g.plan([c.id])}>{t("Add to plan")}</Quiet></span>
                <span className="flex items-center gap-1.5"><Button size="small" variant="secondary" title={BRIEF_HOVER} onClick={() => write(c.id)}>{t("Write brief")}<span className="ms-1.5 text-[12px] font-normal tabular-nums opacity-70">{BRIEF_PRICE}</span></Button></span>
              </div>
            </div>
          ))}
          {!ideas.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{s.discovery === "running" ? t("Ideas land here as the plan finds them.") : t("No ideas waiting. Run the keyword plan to find more.")}</p>}
        </div>
        {hidden.length > 0 && <details className="px-1"><summary className="min-h-11 cursor-pointer text-body-2-medium text-text-tertiary lg:min-h-0">{tn(hidden.length, "{count} idea hidden by you", "{count} ideas hidden by you")}</summary>
          <div className="mt-2 flex flex-col">{hidden.map((c) => <div key={c.id} className="flex min-h-11 items-center gap-2"><span className="min-w-0 flex-1 truncate text-body-regular text-text-secondary">{c.keyword}</span><Quiet onClick={() => act.relevantAgain(c.id)}>{t("Bring back")}</Quiet></div>)}</div></details>}
      </>}
      {tab === "optimize" && (!s.audit ? (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-regular text-text-secondary">{t("Score every page on your site against the top 10, then rewrite the ones close to page one.")}</p>
          <Primary label={t("Audit my pages")} price={s.context?.countryGuessed ? auditPrice : t("{auditPrice} a page", { auditPrice })} onClick={() => act.runAudit()} />
        </div>
      ) : (<>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {s.audit.state === "running" && <p className="px-3 py-3 text-body-regular text-text-secondary">{t("Checking your pages…")}</p>}
          {/* Pages losing clicks are Optimize work too (QA2: "Nothing to fix" while the chat listed pages losing clicks). */}
          {nums.losing.map((p) => (
            <div key={`l-${p.url}`} className="flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{p.url === "/" ? t("Home page (/)") : p.url}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{t("Losing clicks · {value1} fewer · {value2}{value3}", { value1: num(Math.abs(p.change)), value2: nums.losingLabel.toLowerCase(), value3: p.pos ? ` · #${p.pos}` : "" })}</span></span>
              <Primary label={t("See what changed")} variant="secondary" onClick={() => openArtifact(`refresh:${p.url}`)} />
            </div>
          ))}
          {fixes.slice(0, 30).map((p) => (
            <div key={p.url} className="flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{p.title || p.url}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{t("{value1} · #{value2} · Content Score {value3} vs {value4} · +{value5}/mo", { value1: p.url, value2: p.position, value3: p.score, value4: p.topAvg, value5: num(auditGain(p)) })}</span></span>
              <Primary label={auditVerb(s, p.url)} variant="secondary" price={BRIEF_PRICE} title={BRIEF_HOVER} onClick={() => { const id = act.improveFromAudit(p.url, true); if (id) openArtifact(`page:${id}`); }} />
            </div>
          ))}
          {s.audit.state === "done" && !fixes.length && !nums.losing.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("Nothing to fix right now.")}</p>}
        </div>
        <button type="button" onClick={() => openArtifact("audit", { expand: true })} className="mx-1 inline-flex min-h-11 items-center self-start text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Every page's score in the content audit")}</button>
      </>))}
      {tab === "gaps" && (
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {gaps.slice(0, 30).map((c) => (
            <div key={c.id} className="group/row flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary" title={c.keyword}>{c.keyword}</span><span className="flex flex-wrap items-center gap-x-1.5 text-body-2-regular text-text-tertiary tabular-nums">{num(c.volume)}{" SV · KD "}{c.kd} ·{Object.entries(c.ranks ?? {}).filter(([k, v]) => k !== "you" && v && v <= 10).slice(0, 2).map(([k, v]) => <span key={k} className="inline-flex items-center gap-1"><SiteLogo domain={k} size={14} />{k} #{v}</span>)}</span></span>
              <span className="flex items-center gap-2"><span className="flex items-center gap-1 opacity-100 transition-opacity @md:opacity-0 @md:group-hover/row:opacity-100 @md:group-focus-within/row:opacity-100 [@media(hover:none)]:opacity-100"><Quiet onClick={() => hide([c.id])}>{t("Hide")}</Quiet><TrackButton keywords={[c.keyword]} /><Quiet onClick={() => act.planKeywords([c.id])}>{t("Add to plan")}</Quiet></span><span className="flex items-center gap-1.5"><Button size="small" variant="secondary" title={BRIEF_HOVER} onClick={() => write(c.id)}>{t("Write brief")}<span className="ms-1.5 text-[12px] font-normal tabular-nums opacity-70">{BRIEF_PRICE}</span></Button></span></span>
            </div>
          ))}
          {!gaps.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("No keyword gaps yet. Read your competitors to find what they rank for that you don't.")}</p>}
        </div>
      )}
      {tab === "outreach" && (
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          <p className="px-3 pt-2 text-body-2-regular text-text-tertiary">{t("Sites AI answers cite that name a competitor, not you. Your AI drafts a pitch; you send it.")}</p>
          {vis.gap.slice(0, 20).map((g) => { const o = (s.outreach ?? []).find((x) => x.domain === g.domain); return (
            <div key={g.domain} className="flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 items-center gap-2.5"><SiteLogo domain={g.domain} size={20} /><span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{g.domain}</span><span className="text-body-2-regular text-text-tertiary">{t("AI answers cite it {value1}× · names {value2}, not you", { value1: g.times, value2: g.brand })}</span></span></span>
              {o ? <Status size="sm" tone={o.state === "sent" ? "good" : "neutral"}>{o.state === "writing" ? t("Drafting") : o.state === "sent" ? t("Sent") : t("Draft ready")}</Status>
                : <Primary label={t("Draft the pitch")} variant="secondary" title={t("Your AI drafts it; you send it yourself")} onClick={() => act.draftOutreach(g.domain, g.brand)} />}
            </div>); })}
          {!vis.gap.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("No gaps: every site AI cites names you, or AI answers aren't checked yet.")}</p>}
        </div>
      )}
    </>
  );
}
