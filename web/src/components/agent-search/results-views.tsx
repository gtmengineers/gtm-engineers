"use client";
import { t, tx, tn } from "@/lib/i18n";

import { RiCloseLine } from "@remixicon/react";
import { TrackButton } from "./patterns";
import { missingByQuestion } from "./numbers";
import { EngineMark, SiteLogo } from "./logos";
// Rankings check and AI answers check as artifacts: the numbers, one chart, one table. The full
// Performance and AI visibility screens stay one click away.
import { RiBarChartBoxLine, RiCursorLine, RiEyeLine, RiHashtag } from "@remixicon/react";
import { useEffect, useState } from "react";
import { Skeleton } from "@/components/agent-frame/ui";
import { ChartCard, DataTable, Delta, PanelSection, StatGrid, Status, type Column } from "@/components/agent-ui/kit";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { useVis } from "@/lib/use-vis";
import { BRIEF_HOVER, BRIEF_PRICE, num, plural } from "./model";
import { pct, useSearchNumbers, type Move } from "./numbers";
import { PanelTitle, PosChange, PosMove, Primary, Quiet, usePrice } from "./ui";
import { useSearchSchedules } from "./schedules";
import { PromptsPicker, runsLine } from "./prompts";
import { GSC_HOVER } from "./refresh-view";
import { useFrame } from "@/components/agent-ui/kit";

import { live } from "./live";
export function RankingsView() {
  const s = useStore(); const { openArtifact } = useFrame(); const n = useSearchNumbers(s);
  if (!n.ready) return <><PanelTitle title={t("Rankings")} /><Skeleton rows={4} /></>;
  const connectBtn = isLive() ? <Primary label={t("Connect Search Console")} onClick={() => window.location.assign("/agent?open=connections")} /> : <Primary label={t("Connect Search Console")} onClick={() => act.connect("searchConsole", true)} />;
  const connect = (
    <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
      <p className="text-body-regular text-text-secondary">{t("{value1} Connecting is free and takes a minute.", { value1: n.error ? n.error.replace(/\.?$/, ".") : t("Clicks, impressions and CTR come from your own Search Console.") })}</p>
    </div>
  );
  if (!n.connected && !n.moves.length) return <><PanelTitle title={t("Rankings")} sub={t("From your own Search Console")} right={connectBtn} />{connect}</>;
  const cols: Column<Move & { id: string }>[] = [
    { id: "kw", label: t("Keyword"), cell: (r) => r.keyword, sort: (r) => r.keyword },
    { id: "pos", label: t("Position"), cell: (r) => r.pos, sort: (r) => r.pos, num: true },
    { id: "chg", label: t("Change"), cell: (r) => <PosMove places={r.delta} />, sort: (r) => r.delta, className: "gtm-center w-24" },
    ...(isLive() ? [{ id: "imp", label: t("Impressions"), cell: (r: Move) => num(r.impressions ?? 0), sort: (r: Move) => r.impressions ?? 0, num: true }] : [{ id: "sv", label: "SV", cell: (r: Move) => num(r.volume ?? 0), sort: (r: Move) => r.volume ?? 0, num: true }]),
  ];
  const rows = n.moves.map((m) => ({ ...m, id: m.keyword }));
  const d = pct(n.clicks.now, n.clicks.before);
  return (
    <>
      <PanelTitle title={t("Rankings")} sub={<span title={GSC_HOVER}>{n.connected ? t("{value1} · from Search Console", { value1: n.period === "this week" ? t("Last 7 days vs 4 weeks before") : t("Last 28 days vs the 28 before") }) : t("Positions from the weekly rank check")}{isLive() ? "" : t(" · sample data for the demo company")}</span>} right={n.connected ? undefined : connectBtn} />
      {!n.connected && connect}
      {n.connected && <StatGrid cardClassName="bg-background-primary-default shadow-xs" stats={[
        { icon: RiCursorLine, label: t("Clicks"), value: num(n.clicks.now), delta: d ? <Delta value={d} /> : undefined },
        { icon: RiEyeLine, label: t("Impressions"), value: num(n.impressions.now), delta: n.impressions.before ? <Delta value={pct(n.impressions.now, n.impressions.before)} /> : undefined },
        { icon: RiHashtag, label: t("Avg position"), value: n.position.now || "–", delta: n.position.before ? <PosChange now={n.position.now} before={n.position.before} /> : undefined },
        { icon: RiBarChartBoxLine, label: "CTR", value: `${n.ctr}%`, delta: n.ctrBefore && Math.round((n.ctr - n.ctrBefore) * 10) !== 0 ? <Delta value={Math.round((n.ctr - n.ctrBefore) * 10) / 10} suffix=" pts" /> : undefined },
      ]} />}
      {n.connected && n.points.length > 1 && (
        <ChartCard title={n.period === "this week" ? t("Clicks per week") : t("Clicks per day")} value={num(n.clicks.now)} className="h-[260px] bg-background-secondary-default"
          data={n.points.map((p) => ({ label: p.label, clicks: p.clicks }))} series={[{ key: "clicks", label: t("Clicks"), color: "blue" }]} />
      )}
      <PanelSection title={t("Biggest moves")}>
        <DataTable label={t("Biggest moves")} rows={rows} columns={cols} minWidth="min-w-0" empty={t("No moves yet")}
          mobileCard={(r) => (
            <div className="flex items-center gap-3">
              <span className="min-w-0 flex-1 text-body-medium text-text-primary">{r.keyword}</span>
              <span className="text-body-medium text-text-primary tabular-nums">#{r.pos}</span>
              <PosMove places={r.delta} />
            </div>
          )} />
      </PanelSection>
      <span className="flex flex-wrap items-center gap-x-4"><button type="button" onClick={() => openArtifact("rankings-detail", { expand: true })} className="inline-flex min-h-11 items-center text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Queries, pages, tracked keywords, Bing and your goal")}</button><TrackButton keywords={n.moves.map((m) => m.keyword)} label={t("Track these keywords")} /></span>
    </>
  );
}

const BASE_AIS = ["ChatGPT", "Gemini", "AI Overview"];
/** The AIs asked each week: the three by default; Claude and Perplexity can be added. Click one to switch it. */
function WeeklyEngines({ on }: { on?: string[] }) {
  const cur = on?.length ? on : BASE_AIS;
  return <>{["ChatGPT", "Gemini", "AI Overview", "Claude", "Perplexity"].map((e) => { const has = cur.includes(e); return (
    <button key={e} type="button" aria-pressed={has} title={has ? (cur.length > 1 ? t("Stop asking {e} each week", { e }) : t("At least one AI")) : t("Ask {e} each week too (adds to the weekly cost)", { e })}
      disabled={has && cur.length === 1} onClick={() => act.setAiEngines(has ? cur.filter((x) => x !== e) : [...cur, e])}
      className={has ? "inline-flex items-center gap-1" : "inline-flex items-center gap-1 text-text-tertiary opacity-60 hover:opacity-100"}><EngineMark engine={e} size={14} />{has ? e : t("+ {e}", { e })}</button>); })}</>;
}
export function AiView() {
  const s = useStore(); const vis = useVis(s); const { openArtifact } = useFrame();
  const price = usePrice("search.ai_visibility", Math.max(1, s.prompts.length));
  const [prog, setProg] = useState<{ done: number; total: number } | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!isLive()) return; let on = true;
    const load = () => live("search.live.aiVisibility", {}).then(({ body: j }) => { if (on && j?.progress) setProg(j.progress); }).catch(() => {});
    void load(); // once: progress changes arrive as data signals, never by polling
    return () => { on = false; };
  }, []);
  const running = busy || (!!prog && prog.done > 0 && prog.done < prog.total);
  const run = async () => {
    setBusy(true); setErr("");
    const r = await live("search.live.aiVisibilityRun", {}).catch(() => null); const j = r?.body ?? {};
    if (!r?.ok) { setBusy(false); setErr(j?.error ?? t("Couldn't start that. Try again in a minute.")); }
  };
  const missing = missingByQuestion(vis.answers);
  const brief = (q: string) => { const id = act.addOwn(q, { plan: true }); if (id) { act.startPage(id); openArtifact(`page:${id}`); } };
  const lastRun = useSearchSchedules().list?.find((c) => c.key === "search.ai_check")?.last.at ?? null;
  if (!s.prompts.length) return <PromptsPicker panel={{ title: t("AI answers"), sub: t("Start from the questions your buyers ask.") }} />;
  return (
    <>
      <PanelTitle title={t("AI answers")} sub={<span className="flex flex-wrap items-center gap-1.5">{tn(s.prompts.length, "{count} question", "{count} questions")} ·<WeeklyEngines on={s.aiEngines} />{t("· every Monday")}</span>}
        right={isLive() && s.prompts.length ? <Primary label={running ? t("Checking{value1}", { value1: prog ? t(" {value1} of {value2}", { value1: prog.done, value2: prog.total }) : "" }) : t("Run now")} variant="secondary" price={running ? undefined : price} disabled={running || !s.prompts.length} onClick={() => void run()} /> : undefined} />
      {err && <p className="mx-1 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular">{tx(err)}</p>}
      {/* The shared prompts table: add many, by topic, each engine's answer per prompt. */}
      <button type="button" onClick={() => openArtifact("prompts", { expand: true })} className="inline-flex min-h-11 items-center self-start px-1 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("All prompts by topic, each engine's answer · add many")}</button>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-1">
        <div className="flex min-h-11 items-center gap-3 border-b border-separator-border py-2"><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Named in")}</span><span className="text-body-medium text-text-primary tabular-nums">{t("{value1}% of AI answers", { value1: vis.you.mention })}</span></div>
        <div className="flex min-h-11 items-center gap-3 py-2"><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Answers read")}</span><span className="text-body-medium text-text-primary tabular-nums">{num(vis.answers.length)}</span></div>
        {vis.brands[0] && <div className="flex min-h-11 items-center gap-3 border-t border-separator-border py-2"><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Named most")}</span><span className="text-body-medium text-text-primary">{vis.brands[0].name} · {vis.brands[0].mention}%</span></div>}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{runsLine(s.aiEngines?.length || 3)}{lastRun ? t(" Last checked {value1}.", { value1: new Date(lastRun).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) }) : ""}</p>
      <PanelSection title={missing.length ? t("Answers that name competitors, not you") : t("Answers")}>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
          {missing.slice(0, 8).map((a) => (
            <div key={a.question} className="flex flex-col gap-1.5 rounded-xl px-3 py-1.5 @md:flex-row @md:items-center">
              <span className="flex min-w-0 flex-1 flex-col"><span className="line-clamp-2 text-body-medium text-text-primary" title={a.question}>{a.question}</span><span className="flex min-w-0 items-center gap-1.5 text-body-2-regular text-text-tertiary"><span className="flex shrink-0 -space-x-1">{a.engines.map((e) => <EngineMark key={e} engine={e} size={14} />)}</span><span className="truncate">{tn(a.engines.length, "{value1} name {value3}, not you", "{value1} names {value3}, not you", { value1: a.engines.join(", "), value3: a.brands.slice(0, 3).join(", ") })}</span></span></span>
              <Primary label={t("Write brief")} variant="secondary" price={BRIEF_PRICE.replace(t("About "), "")} title={BRIEF_HOVER} onClick={() => brief(a.question)} />
            </div>
          ))}
          {!missing.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{vis.answers.length ? t("You're named wherever competitors are.") : t("Not checked yet. The first check runs Monday.")}</p>}
        </div>
      </PanelSection>
      {vis.brands.length > 0 && (
        <PanelSection title={t("Who AI answers name")}>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-2">
            <div className="flex min-h-9 items-center gap-3"><SiteLogo domain={s.context?.site ?? ""} size={18} /><span className="min-w-0 flex-1 text-body-medium text-text-primary">{s.context?.company ?? t("You")}</span><Status size="sm" tone="neutral">{vis.you.mention}%</Status></div>
            {vis.brands.slice(0, 4).map((b) => <div key={b.name} className="flex min-h-9 items-center gap-3"><SiteLogo domain={b.domain} size={18} /><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{b.name}</span><span className="text-body-medium text-text-primary tabular-nums">{b.mention}%</span></div>)}
          </div>
        </PanelSection>
      )}
      {vis.sources.length > 0 && (
        <PanelSection title={t("Sites AI answers cite")}>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-2">
            {vis.sources.slice(0, 5).map((x) => (
              <div key={x.domain} className="flex min-h-9 items-center gap-3">
                <SiteLogo domain={x.domain} size={18} />
                <span className="min-w-0 flex-1 truncate text-body-regular text-text-secondary">{x.domain}</span>
                {x.mentionsYou ? <Status size="sm" tone="good">{t("Names you")}</Status> : x.brands.length ? <span className="hidden truncate text-body-2-regular text-text-tertiary @sm:inline">{t("names {value1}", { value1: x.brands.slice(0, 2).join(", ") })}</span> : null}
                <span className="w-16 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums">{tn(x.times, "{count} time", "{count} times")}</span>
              </div>
            ))}
          </div>
        </PanelSection>
      )}
      <AddQuestions />
      <button type="button" onClick={() => openArtifact("aisite")} className="inline-flex min-h-11 items-center self-start text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Can AI search read your site?")}</button>
    </>
  );
}

/** Add your own buyer question here, or pick from more suggestions (no trip to another screen). */
/** One buyer question: edit its words in place, or remove it. */
function QuestionRow({ id, text, waiting }: { id: string; text: string; waiting: boolean }) {
  const [v, setV] = useState(text);
  useEffect(() => setV(text), [text]);
  return (
    <div className="group flex min-h-11 items-center gap-2 rounded-xl px-2">
      <input aria-label={t("Question")} value={v} onChange={(e) => setV(e.target.value)} onBlur={() => act.editPrompt(id, v)} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }}
        className="h-9 min-w-0 flex-1 rounded-lg bg-transparent px-2 text-body-regular text-text-primary outline-none hover:bg-background-tertiary-default focus:bg-background-primary-default focus:ring-2 focus:ring-border-focus-ring" />
      {waiting && <span className="shrink-0 text-caption-1-regular text-text-tertiary" title={t("Answered from the next weekly check")}>{t("Next check")}</span>}
      <button type="button" aria-label={t("Remove “{text}”", { text })} title={t("Remove this question")} onClick={() => act.removePrompt(id)} className="flex size-9 shrink-0 items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-tertiary-default hover:text-foreground-icon-primary"><RiCloseLine className="size-4" aria-hidden /></button>
    </div>
  );
}

function AddQuestions() {
  const s = useStore(); const [textValue, setT] = useState(""); const [more, setMore] = useState(false);
  const room = Math.max(0, 25 - s.prompts.length);
  return (
    <PanelSection title={t("Questions · {value1} of 25", { value1: s.prompts.length })}>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
        {s.prompts.map((p) => <QuestionRow key={p.id} id={p.id} text={p.text} waiting={!!p.waiting} />)}
      </div>
      <form className="flex items-center gap-2 px-1" onSubmit={(e) => { e.preventDefault(); if (textValue.trim()) { act.addPrompt(textValue.trim()); setT(""); } }}>
        <input aria-label={t("Add a question your buyers ask")} placeholder={t("Add a question your buyers ask")} value={textValue} onChange={(e) => setT(e.target.value)} disabled={!room}
          className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />
        <Quiet type="submit" disabled={!textValue.trim() || !room} className="lg:min-h-10">{t("Add")}</Quiet>
        {room > 0 && <Quiet onClick={() => setMore(!more)}>{more ? t("Hide suggestions") : t("Suggest more")}</Quiet>}
      </form>
      {more && <PromptsPicker onKept={() => setMore(false)} />}
    </PanelSection>
  );
}
