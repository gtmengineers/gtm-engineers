"use client";
import { t, tx } from "@/lib/i18n";

// Rankings and AI answers states Phase A adds: Large rankings (Queries · Pages · Keyword bands · Bing · Goal, Q35 A),
// the Search Console property pick and first days, the AI answers check running / one engine down / one question's
// answers per engine.
import { RiBarChartBoxLine, RiCursorLine, RiEyeLine, RiHashtag, RiLoader4Line } from "@remixicon/react";
import { useState } from "react";
import { ChartCard, DataTable, PanelSection, StatGrid, Status, Delta, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Bar, Done, Group, Row, Skeleton } from "@/components/agent-frame/ui";
import { EngineMark, SiteLogo } from "../logos";
import { CalmTabs, PanelTitle, PosMove, Primary, Quiet } from "../ui";
import { ANSWERS, BANDS, QUERIES, QUESTION, RANK_PAGES } from "./fixtures";

const n = (x: number) => x.toLocaleString("en-US");
const DAYS = ["Nov 9", "Nov 12", "Nov 15", "Nov 18", "Nov 21", "Nov 24", "Nov 27", "Nov 30", "Dec 3", "Dec 6"];
const CLICKS = [31, 28, 34, 30, 26, 29, 27, 25, 28, 26];

/** Rankings in the panel (calm pass, the panel rule): ONE focus (the clicks line and its chart), then BoardUI-style grey
 *  label–value groups. The query table lives only in the full view (RankingsLarge). At most 4 tabs, the rest under More. */
export function RankingsPanel() {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState("overview");
  const max = Math.max(...CLICKS), min = Math.min(...CLICKS) - 4;
  const pts = CLICKS.map((c, i) => `${(i / (CLICKS.length - 1)) * 100},${40 - ((c - min) / (max - min)) * 34}`).join(" ");
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1 px-1">
        <p className="text-body-regular text-text-tertiary">{t("Clicks · last 28 days")}</p>
        <p className="flex items-baseline gap-3"><span className="text-[34px] leading-10 font-medium tracking-tight text-text-primary tabular-nums">812</span><span className="text-body-regular text-text-secondary">{t("5% fewer than the 28 days before")}</span></p>
        <svg viewBox="0 0 100 42" preserveAspectRatio="none" className="mt-2 h-28 w-full text-accent-500" aria-label={t("Clicks per day, Nov 9 to Dec 6")}>
          <polyline points={`0,42 ${pts} 100,42`} fill="currentColor" opacity="0.08" stroke="none" />
          <polyline points={pts} fill="none" stroke="currentColor" strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />
        </svg>
        <div className="flex justify-between text-caption-1-regular text-text-tertiary"><span>{t("Nov 9")}</span><span>{t("Dec 6")}</span></div>
      </div>
      <CalmTabs items={[["overview", t("Overview")], ["pages", t("Pages")], ["moves", t("Moves")], ["more", t("More")]]} value={tab} onChange={(t) => (t === "more" ? openArtifact("rankings:large", { expand: true }) : setTab(t))} />
      {tab === "overview" && <>
        <Group>
          <Row label={t("Impressions")} value="41.2K" />
          <Row label={t("Average position")} value="20.4" sub={t("0.9 worse")} />
          <Row label={t("Click-through rate")} value="2.0%" />
        </Group>
        <Group title={t("Keywords by position")}>
          {BANDS.map(([b, c]) => <Row key={b} label={b} value={c} />)}
        </Group>
      </>}
      {tab === "pages" && <Group>{RANK_PAGES.map((p) => <Row key={p.id} label={p.url.replace("/guides/", "")} value={p.clicks} sub={t("#{value1}", { value1: p.pos.toFixed(0) })} />)}</Group>}
      {tab === "moves" && <Group>{QUERIES.slice(0, 4).map((q) => <Row key={q.id} label={q.q} value={`#${q.pos.toFixed(0)}`} sub={q.d > 0 ? t("{value1} up", { value1: q.d }) : t("{value1} down", { value1: -q.d })} />)}</Group>}
      <div className="px-1"><Primary label={t("Open the full view")} variant="secondary" onClick={() => openArtifact("rankings:large", { expand: true })} /></div>
    </div>
  );
}

/** Large · Rankings: Queries · Pages · Keyword bands · Bing · Goal · Tracked (G35). */
export function RankingsLarge() {
  const [tab, setTab] = useState("queries");
  const { openSettings } = useFrame();
  const [goal, setGoal] = useState(5000);
  const [editGoal, setEditGoal] = useState<string | null>(null);
  const [untracked, setUntracked] = useState<Set<string>>(new Set());
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Rankings")} sub={t("Last 28 days vs the 28 before · from Search Console · 2–3 days behind")} />
      <StatGrid stats={[
        { icon: RiCursorLine, label: t("Clicks"), value: "812", delta: <Delta value={-5} /> },
        { icon: RiEyeLine, label: t("Impressions"), value: "41.2K", delta: <Delta value={8} /> },
        { icon: RiHashtag, label: t("Avg position"), value: "20.4", delta: <Status size="sm" tone="red">{t("0.9 worse")}</Status> },
        { icon: RiBarChartBoxLine, label: "CTR", value: "2.0%", delta: <Delta value={-0.3} suffix=" pts" /> },
      ]} />
      <ChartCard title={t("Clicks per day")} value="812" className="h-[240px]" data={DAYS.map((d, i) => ({ label: d, clicks: CLICKS[i]! }))} series={[{ key: "clicks", label: t("Clicks"), color: "blue" }]} />
      <CalmTabs items={[["queries", t("Queries")], ["pages", t("Pages")], ["bands", t("Keyword bands")], ["bing", "Bing"], ["goal", t("Goal")], ["tracked", t("Tracked · 48")]]} value={tab} onChange={setTab} />
      {tab === "queries" && <DataTable label={t("Queries")} rows={QUERIES} minWidth="min-w-[600px]"
        columns={[{ id: "q", label: t("Query"), cell: (r) => r.q, sort: (r) => r.q }, { id: "c", label: t("Clicks"), cell: (r) => r.clicks, sort: (r) => r.clicks, num: true }, { id: "i", label: t("Impressions"), cell: (r) => n(r.imp), sort: (r) => r.imp, num: true }, { id: "ctr", label: "CTR", cell: (r) => r.ctr, num: true }, { id: "p", label: t("Position"), cell: (r) => r.pos.toFixed(1), sort: (r) => r.pos, num: true }, { id: "d", label: t("Change"), cell: (r) => <PosMove places={r.d} />, className: "gtm-center w-24" }]}
        mobileCard={(r) => <div className="flex items-center gap-3"><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.q}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} clicks · {value2} impressions", { value1: r.clicks, value2: n(r.imp) })}</span></span><span className="text-body-medium tabular-nums">#{r.pos.toFixed(0)}</span><PosMove places={r.d} /></div>} />}
      {tab === "pages" && <DataTable label={t("Pages")} rows={RANK_PAGES} minWidth="min-w-[560px]"
        columns={[{ id: "u", label: t("Page"), cell: (r) => r.url }, { id: "c", label: t("Clicks"), cell: (r) => r.clicks, sort: (r) => r.clicks, num: true }, { id: "i", label: t("Impressions"), cell: (r) => n(r.imp), sort: (r) => r.imp, num: true }, { id: "p", label: t("Position"), cell: (r) => r.pos.toFixed(1), num: true }, { id: "d", label: t("Change"), cell: (r) => <PosMove places={r.d} />, className: "gtm-center w-24" }]}
        mobileCard={(r) => <div className="flex items-center gap-3"><span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{r.url}</span><span className="text-body-medium tabular-nums">{r.clicks}</span><PosMove places={r.d} /></div>} />}
      {tab === "bands" && (
        <Group title={t("Your keywords by position · weekly rank check")}>
          {BANDS.map(([b, c, d]) => (
            <div key={b} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
              <span className="w-16 text-body-regular text-text-primary">{b}</span>
              <span className="flex-1"><Bar value={c} max={20} /></span>
              <span className="w-16 text-end text-body-medium tabular-nums text-text-primary">{c}</span>
              <span className={cx("w-16 text-end text-body-2-regular tabular-nums", d > 0 ? "text-[color:var(--gtm-good-text)]" : d < 0 ? "text-text-error-primary" : "text-text-tertiary")}>{d > 0 ? t("+{d}", { d }) : d < 0 ? d : t("same")}</span>
            </div>
          ))}
        </Group>
      )}
      {tab === "bing" && (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-regular text-text-secondary">{t("Bing clicks and pages come from your own Bing Webmaster Tools. ChatGPT search reads Bing's index, so it's worth a minute.")}</p>
          <Primary label={t("Connect Bing Webmaster Tools")} onClick={() => openSettings("connections")} />
        </div>
      )}
      {tab === "goal" && (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4">
          <div className="flex items-baseline justify-between gap-3"><span className="text-body-medium text-text-primary">{t("3,100 of your {value1}-click goal", { value1: n(goal) })}</span><span className="text-body-2-regular tabular-nums text-text-tertiary">{t("{value1}% · by Mar 31", { value1: Math.round((3100 / goal) * 100) })}</span></div>
          <Bar value={Math.min(100, Math.round((3100 / goal) * 100))} max={100} />
          <p className="text-body-2-regular text-text-tertiary">{t("At this month's pace you reach about 4,300 by Mar 31. The 3 pages losing clicks are the quickest way back.")}</p>
          {editGoal === null ? <div className="flex gap-2"><Primary label={t("Change the goal")} variant="secondary" onClick={() => setEditGoal(String(goal))} /></div>
            : <div className="flex flex-wrap items-center gap-2"><input aria-label={t("Clicks goal")} inputMode="numeric" autoFocus value={editGoal} onChange={(e) => setEditGoal(e.target.value.replace(/\D/g, ""))} className="h-10 w-32 rounded-xl bg-background-primary-default px-3 text-body-regular tabular-nums text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" /><span className="text-body-2-regular text-text-tertiary">{t("clicks by Mar 31")}</span><Primary label={t("Save the goal")} disabled={!Number(editGoal)} onClick={() => { setGoal(Number(editGoal)); setEditGoal(null); }} /><Quiet onClick={() => setEditGoal(null)}>{t("Cancel")}</Quiet></div>}
        </div>
      )}
      {tab === "tracked" && (
        <Group title={t("48 keywords from your plan · rank check Mondays 6:00 · $0.10 a week")}>
          {QUERIES.slice(0, 5).map((q) => <Row key={q.id} label={q.q} sub={untracked.has(q.id) ? t("Not tracked · leaves the next rank check") : t("#{value1} · tracked since Oct 12", { value1: q.pos.toFixed(0) })}>{untracked.has(q.id) ? <Quiet onClick={() => setUntracked(new Set([...untracked].filter((x) => x !== q.id)))}>{t("Track again")}</Quiet> : <Quiet onClick={() => setUntracked(new Set([...untracked, q.id]))}>{t("Stop tracking")}</Quiet>}</Row>)}
        </Group>
      )}
    </div>
  );
}

/** Search Console connected: pick the property (G36) · first days, data not in yet (G37). */
export function RankingsState({ variant }: { variant: string }) {
  const [pick, setPick] = useState("sc-domain:fernway.io");
  const [used, setUsed] = useState<string | null>(null);
  const { openSettings } = useFrame();
  if (variant === "property") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Pick the property for fernway.io")} sub={t("Search Console connected as sarah@fernway.io · 3 properties")} />
      <div role="radiogroup" aria-label={t("Property")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {([["sc-domain:fernway.io", t("Domain · every page on fernway.io"), t("Recommended")], ["https://fernway.io/", t("URL prefix · fernway.io only"), ""], ["https://help.fernway.io/", t("URL prefix · help center"), t("Not your guides")]] as const).map(([p, s, tag]) => (
          <button key={p} type="button" role="radio" aria-checked={pick === p} onClick={() => setPick(p)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", pick === p ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{pick === p && <span className="size-2 rounded-full bg-white" />}</span>
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{p}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
            {tag && <Status size="sm" tone={tag === "Recommended" ? "neutral" : "neutral"}>{tag}</Status>}
          </button>
        ))}
      </div>
      {used ? <Done onUndo={() => setUsed(null)}>{t("Using {used} · first numbers in 2–3 days", { used })}</Done>
        : <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Use this property")} onClick={() => setUsed(pick)} /><Primary label={t("Sign in with another account")} variant="ghost" onClick={() => openSettings("connections")} /></div>}
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Rankings")} sub={t("Search Console connected today · sc-domain:fernway.io")} />
      <div className="flex flex-col items-start gap-3 rounded-2xl bg-background-secondary-default p-4">
        <Skeleton rows={2} className="w-full" />
        <p className="text-body-regular text-text-secondary">{t("Your first numbers arrive in 2–3 days: Search Console is that far behind. Until then, positions come from the weekly rank check.")}</p>
      </div>
      <PanelSection title={t("Positions from the weekly rank check")}>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
          {QUERIES.slice(0, 4).map((q) => <Row key={q.id} label={q.q} value={`#${q.pos.toFixed(0)}`} />)}
        </div>
      </PanelSection>
    </div>
  );
}

/** AI answers: the check running (G38) · one engine didn't answer (G39). */
export function AiState({ variant }: { variant: string }) {
  const [asked, setAsked] = useState(false);
  if (variant === "running") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("AI answers")} sub={t("Asking ChatGPT, Gemini and AI Overview · 3 runs each · started 2 min ago · $0.09 so far")} />
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4">
        <div className="flex items-baseline justify-between"><span className="text-body-medium text-text-primary">{t("Asking 10 questions")}</span><span className="text-body-2-regular tabular-nums text-text-tertiary">{t("41 of 90 answers")}</span></div>
        <Bar value={41} max={90} />
        {(["ChatGPT", "Gemini", "AI Overview"] as const).map((e, i) => <div key={e} className="flex items-center gap-3"><EngineMark engine={e} size={18} /><span className="flex-1 text-body-regular text-text-secondary">{e}</span><span className="text-body-2-regular tabular-nums text-text-tertiary">{t("{value1} of 30", { value1: [30, 11, 0][i] })}</span></div>)}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("AI answers vary from run to run; the share is across runs. Results show up in the chat when it's done.")}</p>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("AI answers")} sub={t("Checked Monday Dec 1 · 10 questions · 3 runs each · $0.16")} />
      <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("Gemini didn't answer this week; the share is from ChatGPT and AI Overview. Nothing was charged for Gemini.")}</p>
      <div className="grid grid-cols-3 gap-2">
        {([[t("Named in"), "17%", t("of answers")], ["ChatGPT", "20%", t("6 of 30")], ["AI Overview", "13%", t("4 of 30")]] as const).map(([l, v, s]) => <div key={l} className="flex flex-col gap-0.5 rounded-2xl bg-background-secondary-default px-3 py-3"><span className="text-body-2-regular text-text-tertiary">{tx(l)}</span><span className="text-title-3-semibold tabular-nums text-text-primary">{v}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></div>)}
      </div>
      <Group title="Gemini"><Row label={t("Didn't answer")} sub={t("Out of capacity at 6:00 and 6:20")}>{asked ? <Status size="sm"><RiLoader4Line className="size-3.5 motion-safe:animate-spin" aria-hidden />{t("Asking Gemini")}</Status> : <Primary label={t("Ask Gemini again")} price="$0.04" variant="secondary" onClick={() => setAsked(true)} />}</Row></Group>
    </div>
  );
}

/** One question's answers per engine, with who AI names and the sites it cites (G40). */
export function AiQuestion() {
  const [engine, setEngine] = useState("all");
  const [note, setNote] = useState<string | null>(null);
  const list = ANSWERS.filter((a) => engine === "all" || a.engine === engine);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={QUESTION} sub={t("From your ICP “Legal ops leads” · checked Dec 1 · 3 runs per engine")} />
      <CalmTabs items={[["all", t("All engines")], ["ChatGPT", "ChatGPT"], ["Gemini", "Gemini"], ["AI Overview", "AI Overview"]]} value={engine} onChange={setEngine} />
      {list.map((a) => (
        <section key={a.engine} className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <div className="flex items-center gap-2"><EngineMark engine={a.engine} size={20} /><span className="flex-1 text-body-medium text-text-primary">{a.engine}</span><Status size="sm" tone={a.named ? "good" : "neutral"}>{a.named ? t("Named you · {value1}", { value1: a.runs }) : t("Not named · {value1}", { value1: a.runs })}</Status></div>
          <blockquote className="border-s-2 border-separator-border ps-3 text-body-regular text-text-secondary">{a.quote}</blockquote>
          <p className="text-body-2-regular text-text-tertiary">{t("Names: {value1}", { value1: a.brands.join(", ") })}</p>
          <div className="flex flex-wrap gap-1.5">{a.cites.map((c) => <span key={c} className="inline-flex items-center gap-1.5 rounded-full bg-background-primary-default px-2.5 py-1 text-body-2-regular text-text-secondary"><SiteLogo domain={c.split("/")[0]!} size={14} />{c}</span>)}</div>
        </section>
      ))}
      {note ? <Done onUndo={() => setNote(null)}>{note}</Done>
        : <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Write the brief that answers it")} price="$0.04" onClick={() => setNote(t("Writing the brief · it shows in your plan when it's ready"))} /><Primary label={t("Pitch g2.com for a mention")} variant="secondary" onClick={() => setNote(t("Your AI is drafting the pitch to g2.com · you send it yourself"))} /></div>}
    </div>
  );
}
