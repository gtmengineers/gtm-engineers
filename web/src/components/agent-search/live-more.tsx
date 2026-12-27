"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// Search panels that used to show an old screen whole: Repurpose with no page named (app/repurpose), AI answers › Details (components/ai-visibility.tsx: Sources,
// Competitors, Prompts) and the Topical map (app/topical-map). Same data and steps as those screens (useStore, the
// search act, /api/search/ai-visibility through useVis); the panel look is LinkedIn's set-up (PanelTitle, Group, Row).
import { Fragment, useMemo, useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { useStore } from "@/lib/store";
import { useVis } from "@/lib/use-vis";
import { isLive } from "@/lib/mode";
import { nameOf } from "@/lib/competitors";
import { downloadCsv } from "@/lib/csv";
import { demoResearch, demoSitePages, TOPIC_OF } from "@/lib/demo-lazy";
import { yourKd } from "@/lib/search-kit";
import { planFailLine } from "@/components/plan-status";
import { repurposed } from "@/components/content-page/repurpose";
import type { Page } from "@/lib/types";
import { Group, PanelTitle, Primary, Row } from "@/app/agent/linkedin/_shared/panels";
import { Line } from "@/app/agent/linkedin/_shared/cards";
import { act } from "./workspace";
import { CalmTabs } from "./ui";
import { EngineMark, SiteLogo } from "./logos";
import { num, plural } from "./model";

const pill = (on: boolean) => cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-secondary-default");
const sel = "h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring";
const EmptyBox = ({ title, line, action }: { title: string; line?: string; action?: React.ReactNode }) => (
  <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
    <p className="text-body-medium text-text-primary">{title}</p>
    {line && <Line>{line}</Line>}
    {action}
  </div>
);

/* ================================================================ Repurpose: every approved or live page */

const ready = (p: Page) => ["approved", "pr", "published"].includes(p.state);
const titleOf = (p: Page) => p.outline?.title ?? p.planTitle ?? p.keyword;

export function RepurposeList() {
  const s = useStore(); const { openArtifact } = useFrame();
  const posts = s.pages.filter(ready).sort((a, b) => Number(b.state === "published") - Number(a.state === "published") || String(b.due ?? "").localeCompare(String(a.due ?? "")));
  const open = (p: Page) => { if (!p.repurpose?.length) act.startRepurpose(p.id); openArtifact(`repurpose:${p.id}`); };
  const done = posts.filter((p) => repurposed(p)).length;
  if (!posts.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Repurpose")} right={<Primary label={t("Open the plan")} variant="secondary" onClick={() => openArtifact("plan")} />} /><EmptyBox title={t("Nothing to repurpose yet")} line={t("Pages show here once you approve them.")} /></div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Repurpose")} sub={tn(posts.length, "{count} page · {done} repurposed", "{count} pages · {done} repurposed", { done })} />
      <Group>
        {posts.map((p) => <Row key={p.id} label={titleOf(p)} sub={t("{value1} · {value2}", { value1: p.state === "published" ? t("Live") : t("Approved"), value2: repurposed(p) ? t("{value1} sent", { value1: repurposed(p) }) : t("Not repurposed yet") })}
          value={<Primary label={repurposed(p) ? t("Open") : t("Repurpose it")} variant="ghost" onClick={() => open(p)} />} />)}
      </Group>
    </div>
  );
}

/* ================================================================ AI answers › Details */

/** Details: Sources, Competitors, Prompts (the old screen's tabs; "Searches AI ran" and Volatility fold into Prompts). */
export function AiDetails({ tab: first }: { tab?: string }) {
  const s = useStore(); const v = useVis(s); const { openArtifact } = useFrame();
  const start = first === "competitors" ? "competitors" : first === "prompts" || first === "questions" || first === "fanout" || first === "volatility" ? "prompts" : "sources";
  const [tab, setTab] = useState(start);
  const company = s.context?.company ?? (isLive() ? msg("You") : "Fernway");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Details")} sub={t("{value1} · {value2} read", { value1: tn(s.prompts.length, "{count} prompt", "{count} prompts"), value2: tn(v.answers.length, "{count} answer", "{count} answers") })}
        right={<Primary label={t("Edit prompts")} variant="secondary" onClick={() => openArtifact("prompts", { expand: true })} />} />
      <CalmTabs label={t("Details")} items={[["sources", t("Sources")], ["competitors", t("Competitors")], ["prompts", t("Prompts")]]} value={tab} onChange={setTab} />
      {!v.answers.length ? <EmptyBox title={t("Not checked yet")} line={t("The first check runs Monday.")} /> : <>
        {tab === "sources" && <AiSources v={v} company={company} />}
        {tab === "competitors" && <Group>
          <Row label={<span className="flex items-center gap-2"><SiteLogo domain={s.context?.site ?? ""} size={18} />{t("{company} · you", { company })}</span>} sub={t("Named in {value1}% · average position {value2}", { value1: v.you.mention, value2: v.you.position ?? "–" })} value={v.you.visibility} />
          {v.brands.map((b) => <Row key={b.name} label={<span className="flex items-center gap-2"><SiteLogo domain={b.domain} size={18} />{b.name}</span>} sub={t("Named in {value1}% · average position {value2}", { value1: b.mention, value2: b.position })} value={b.visibility} onClick={() => openArtifact(`thing:${b.domain}`)} />)}
        </Group>}
        {tab === "prompts" && <AiPrompts v={v} />}
      </>}
    </div>
  );
}

type V = ReturnType<typeof useVis>;
function AiSources({ v, company }: { v: V; company: string }) {
  return <>
    {v.gap.length > 0 && <Group title={t("Name competitors, not you")}>
      {v.gap.slice(0, 6).map((g) => <Row key={g.domain} label={<span className="flex items-center gap-2"><SiteLogo domain={g.domain} size={18} />{g.domain}</span>} sub={t("Names {value1}", { value1: g.brand })} value={`Cited ${g.times}×`} />)}
    </Group>}
    <Group title={t("All sources · {value1}", { value1: v.sources.length })}>
      {v.sources.length === 0 && <Row label={t("No sources yet")} />}
      {v.sources.map((x) => <Row key={x.domain} label={<span className="flex items-center gap-2"><SiteLogo domain={x.domain} size={18} />{x.domain}</span>}
        sub={[x.mentionsYou ? t("Names {company}", { company }) : "", x.brands.filter((b) => b !== company).slice(0, 3).join(", "), x.sentiment !== "neutral" ? x.sentiment : ""].filter(Boolean).join(" · ") || undefined}
        value={`Cited ${x.times}×`} />)}
    </Group>
  </>;
}

function AiPrompts({ v }: { v: V }) {
  const [open, setOpen] = useState<string | null>(null);
  const engines = useMemo(() => [...new Set(v.answers.map((a) => a.engine))], [v.answers]);
  return <>
    {v.volatility.length > 0 && <p className="px-1 text-body-2-regular text-text-tertiary" title={t("0–100: how much each assistant's answers changed versus last week")}>{t("Changed this week: {value1}", { value1: v.volatility.map((x) => `${x.engine} ${x.band.toLowerCase()}`).join(" · ") })}</p>}
    {v.topics.map((textValue) => {
      const ids = [...new Set(v.answers.filter((a) => a.topic === textValue.topic).map((a) => a.promptId))];
      return (
        <Group key={textValue.topic} title={<span className="flex items-center gap-2">{textValue.topic}<span className="text-text-tertiary tabular-nums">{t("{value1}% name you", { value1: textValue.mention })}</span></span>}>
          {ids.map((pid) => {
            const rows = v.answers.filter((a) => a.promptId === pid);
            return (
              <Fragment key={pid}>
                <Row label={rows[0]!.question} onClick={() => setOpen(open === pid ? null : pid)}
                  sub={<span className="flex flex-wrap gap-x-3 gap-y-1">{engines.map((e) => { const a = rows.find((x) => x.engine === e); return <span key={e} className="inline-flex items-center gap-1"><EngineMark engine={e} size={14} />{!a ? "–" : a.youAt ? t("#{value1}", { value1: a.youAt }) : a.brands[0] ?? t("No brand")}</span>; })}</span>} />
                {open === pid && <div className="flex flex-col gap-3 border-b border-separator-border py-3 pe-3">
                  {rows.map((a) => (
                    <div key={a.engine} className="flex flex-col gap-1">
                      <span className="flex items-center gap-2 text-body-2-medium text-text-primary"><EngineMark engine={a.engine} size={16} />{a.engine}{a.youAt ? <Status size="sm" tone="good">{t("You #{value1}", { value1: a.youAt })}</Status> : <Status size="sm">{t("Not named")}</Status>}</span>
                      <p className="text-body-2-regular whitespace-pre-line text-text-secondary">{a.text}</p>
                      {a.sources.length > 0 && <p className="text-caption-1-regular text-text-tertiary">{t("Cites {value1}", { value1: a.sources.map((x) => x.domain).join(" · ") })}</p>}
                    </div>
                  ))}
                </div>}
              </Fragment>
            );
          })}
        </Group>
      );
    })}
  </>;
}

/* ================================================================ Topical map */

// Live: terms only from pages researched for real; the demo derives them per keyword (same as the old screen).
type Art = { keyword: string; ranks?: Record<string, number | null>; research?: { terms: { term: string; min: number; max: number }[] } };
const terms = (arts: Art[]) => { const m = new Map<string, { term: string; min: number; max: number }>(); arts.slice(0, 3).forEach((a) => (isLive() ? a.research?.terms ?? [] : demoResearch(a.keyword, a.ranks).terms).slice(1).forEach((t) => { if (!m.has(t.term)) m.set(t.term, t); })); return [...m.values()].slice(0, 12); };
const topicOfPage = (k: string) => (isLive() || /pricing|security/.test(k) ? "" : /nda/.test(k) ? "t-templates" : TOPIC_OF(k));
const STATE: Record<string, [string, "good" | "blue" | "neutral"]> = { covered: [msg("Covered"), "good"], partly: [msg("Partly covered"), "blue"], not: [msg("Not covered"), "neutral"] };

export function TopicalMapView() {
  const s = useStore(); const { openArtifact } = useFrame();
  const [open, setOpen] = useState<string | null>(null); const [comp, setComp] = useState(""); const [gaps, setGaps] = useState(false);
  const site = isLive() ? s.audit?.pages ?? [] : demoSitePages();
  const plan = s.pages.filter((p) => p.state !== "stopped" && p.state !== "proposed");
  const ideas = [...s.candidates.filter((c) => c.section !== "notfor"), ...plan];
  const clusters = s.topics.filter((t) => t.on).map((t) => {
    const arts = ideas.filter((c) => c.topic === t.id).filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i);
    const pages = site.filter((p) => topicOfPage(p.keyword) === t.id);
    const covered = arts.filter((a) => (a.ranks?.you ?? 99) <= 10 || plan.some((p) => p.keyword === a.keyword && p.state === "published")).length;
    const state = arts.length && covered / arts.length >= 0.5 ? "covered" : covered || pages.length ? "partly" : "not";
    const kd = arts.length ? Math.round(arts.reduce((n, a) => n + a.kd, 0) / arts.length) : 0;
    const tops = new Map<string, number>(); arts.forEach((a) => Object.entries(a.ranks ?? {}).forEach(([d, r]) => { if (d !== "you" && r != null && r <= 10) tops.set(d, (tops.get(d) ?? 0) + 1); }));
    const [top, topN] = [...tops.entries()].sort((x, y) => y[1] - x[1])[0] ?? ["", 0];
    return { t, arts, pages, covered, state, n: arts.length, sv: arts.reduce((n, a) => n + a.volume, 0), kd, ykd: yourKd(kd, pages.length), top, topN, vs: comp ? arts.filter((a) => (a.ranks?.[comp] ?? 99) <= 10).length : 0 };
  }).sort((a, b) => b.sv - a.sv);

  if (!s.topics.length) {
    const running = s.discovery === "running";
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Topical map")} right={running ? undefined : <Primary label={s.planError ? t("Build it again") : t("Build my topic map")} onClick={() => act.findKeywordIdeas()} />} />
        <EmptyBox title={running ? t("Building your map") : s.planError ? t("Your topic map didn't build") : t("No topics yet")}
          line={running ? t("Grouping your buyers' searches into topics · a few minutes") : s.planError ? planFailLine(s.planError) : t("Your buyers' searches, grouped by topic, and which ones your site already answers")} />
      </div>
    );
  }
  if (s.discovery !== "done") return <EmptyBox title={t("Building your map")} line={t("Grouping your keywords into topics · a few minutes")} />;

  const status = (k: string, you?: number | null): [string, "good" | "blue" | "neutral"] => { const p = plan.find((x) => x.keyword === k); return p ? (p.state === "published" ? [t("Published"), "good"] : [t("In your plan"), "blue"]) : (you ?? 99) <= 10 ? [t("Covered"), "good"] : [t("Not covered"), "neutral"]; };
  const write = (k: string) => { const p = plan.find((x) => x.keyword === k); openArtifact(p ? `page:${p.id}` : `new:${encodeURIComponent(k)}`); };
  const twins = isLive() ? site.filter((p, _, a) => p.keyword && a.filter((x) => x.keyword === p.keyword).length > 1).sort((a, b) => a.keyword.localeCompare(b.keyword)) : null;
  const cannibal = () => downloadCsv("cannibalization-report", [msg("Keyword"), "URL", msg("Position"), msg("Impressions")], twins ? twins.map((p) => [p.keyword, p.url, p.position ?? "", p.impressions]) : [[msg("contract management software for small business"), "/", 14, 4100], [msg("contract management software for small business"), "/blog/saas-contracts", 41, 380]]);
  const uncovered = clusters.filter((c) => c.state === "not").map((c) => [...c.arts].sort((a, b) => b.volume - a.volume)[0]).filter((a): a is NonNullable<typeof a> => !!a && s.candidates.some((x) => x.id === a.id) && !plan.some((p) => p.keyword === a.keyword)).map((a) => a.id);
  const shown = clusters.filter((c) => !gaps || c.state !== "covered");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Topical map")} sub={tn(clusters.length, "{count} topic · you answer {value2}", "{count} topics · you answer {value2}", { value2: clusters.filter((c) => c.state === "covered").length })}
        right={uncovered.length > 0 ? <Primary label={tn(uncovered.length, "Plan {count} uncovered topic", "Plan {count} uncovered topics")} title={t("Adds the top keyword of each uncovered topic to your plan")} onClick={() => act.planKeywords(uncovered)} /> : undefined} />
      <div className="flex flex-wrap items-center gap-1 px-1">
        <button type="button" aria-pressed={!gaps} onClick={() => setGaps(false)} className={pill(!gaps)}>{t("All")}</button>
        <button type="button" aria-pressed={gaps} onClick={() => setGaps(true)} className={pill(gaps)}>{t("Not covered")}</button>
        <span className="flex-1" />
        <select aria-label={t("Compare with")} value={comp} onChange={(e) => setComp(e.target.value)} className={sel}><option value="">{t("Compare with…")}</option>{s.competitors.filter((c) => c.on).map((c) => <option key={c.domain} value={c.domain}>{nameOf(c.domain)}</option>)}</select>
        {(!twins || twins.length > 0) && <Primary label={t("Download competing pages")} variant="ghost" title={t("A CSV of keywords where two of your pages compete with each other")} onClick={cannibal} />}
      </div>
      {shown.length === 0 && <EmptyBox title={t("Every topic covered")} action={<Primary label={t("Show all topics")} variant="secondary" onClick={() => setGaps(false)} />} />}
      {shown.length > 0 && <Group>
        {shown.map((c) => (
          <Fragment key={c.t.id}>
            <Row label={c.t.name} onClick={() => setOpen(open === c.t.id ? null : c.t.id)}
              sub={[`${c.covered}/${c.n} covered`, `${num(c.sv)} SV`, `KD ${c.ykd}`, c.top ? t("{value1} in top 10 for {value2}", { value1: nameOf(c.top), value2: c.topN }) : "", c.pages.length ? tn(c.pages.length, "{count} page", "{count} pages") : "", comp ? t("{value1} top 10: {value2}", { value1: nameOf(comp), value2: c.vs }) : ""].filter(Boolean).join(" · ")}
              value={<Status size="sm" tone={STATE[c.state]![1]}>{tx(STATE[c.state]![0])}</Status>} />
            {open === c.t.id && <div className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3">
              {terms(c.arts).length > 0 && <p className="text-body-2-regular text-text-tertiary" title={t("Words and phrases the top pages for this topic use (LSI)")}>{t("Related terms: {value1}", { value1: terms(c.arts).map((t) => `${t.term} ${t.min}–${t.max}×`).join(" · ") })}</p>}
              {c.arts.filter((a) => !gaps || status(a.keyword, a.ranks?.you)[0] === "Not covered").map((a) => {
                const [st, tone] = status(a.keyword, a.ranks?.you);
                const best = Object.entries(a.ranks ?? {}).filter(([d, r]) => d !== "you" && r != null).sort((x, y) => x[1]! - y[1]!)[0];
                return (
                  <div key={a.keyword} className="flex flex-wrap items-center gap-x-3 gap-y-1">
                    <span className="flex min-w-[12rem] flex-1 flex-col">
                      <span className="text-body-regular text-text-primary">{a.keyword}</span>
                      <span className="text-body-2-regular text-text-tertiary">{[a.ranks?.you ? t("You #{value1}", { value1: a.ranks.you }) : "", `${num(a.volume)} SV`, `KD ${yourKd(a.kd, c.pages.length, a.ranks?.you)}`, best ? `${nameOf(best[0])} #${best[1]}` : "", comp && a.ranks?.[comp] ? `${nameOf(comp)} #${a.ranks[comp]}` : ""].filter(Boolean).join(" · ")}</span>
                    </span>
                    <Status size="sm" tone={tone}>{tx(st)}</Status>
                    <Primary label={st === "In your plan" || st === "Published" ? t("Open page") : t("Write page")} variant="ghost" onClick={() => write(a.keyword)} />
                  </div>
                );
              })}
            </div>}
          </Fragment>
        ))}
      </Group>}
    </div>
  );
}
