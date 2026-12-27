"use client";
import { t, msg, tn } from "@/lib/i18n";

// PR & Media's header-menu views: Ideas, Journalists, Pitches, Coverage.
// Journalists are people you follow, so they're cards (face, outlet, beat, latest article, pitched, follow switch) with
// the table one click away; pitches and coverage are worked through as rows, so they're tables. Each view opens with
// one quiet line of facts worked out from what's shown, one primary action, the rest quiet.
import { RiArticleLine, RiFileList3Line, RiLightbulbLine, RiMailLine, RiMailSendLine, RiMegaphoneLine, RiNewspaperLine, RiTeamLine } from "@remixicon/react";
import { useState } from "react";
import { addViews, ClayTable, EntityCards, goView, Loaded, peekView, useAction, useFrame, useView, ViewFocus, type Entity, type Intent, type TableSpec } from "@/components/agent-ui/kit";
import type { PrCoverageView, PrIdeasView, PrJournalistCard, PrJournalistsView, PrPitchesView } from "@/contracts/pr";
import { Quiet } from "@/components/agent-search/ui";
import { col, runFlow, table } from "../../linkedin/_shared/patterns";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { livePrView } from "./live-resolve";

const K = "pr";
const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11 bg-linear-to-b from-accent-500 to-accent-600 text-white";
const pricePart = (p: string) => <span className="text-[12px] font-normal opacity-80 tabular-nums">{p}</span>;
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;

/* ---------------------------------------------------------------- Ideas */

function IdeasFocus() {
  return <Loaded q={useView("pr.ideas")}>{(d) => <IdeasBody d={d} />}</Loaded>;
}
function IdeasBody({ d }: { d: PrIdeasView }) {
  const { openArtifact } = useFrame();
  const dismiss = useAction("pr.dismissIdea"), restore = useAction("pr.restoreIdea");
  const s = d.summary;
  return <>
    <ViewFocus facts={[t("{value1} today", { value1: tn(s.shown, "{count} story idea", "{count} story ideas") }), s.freshest && t("freshest {value1}", { value1: s.freshest }), t("from {value1}", { value1: tn(s.outlets, "{count} outlet", "{count} outlets") }), s.topics]}
      actions={<><button type="button" className={btn} onClick={() => openArtifact("pitch:writing")}>{t("Draft a pitch")}</button><Quiet onClick={runFlow(K, "ideas")}>{t("Find more ideas · {value1}", { value1: s.findPrice })}</Quiet></>} />
    <ul className="flex flex-col divide-y divide-separator-border rounded-2xl bg-background-primary-default px-4 shadow-xs ring-1 ring-inset ring-black/5" data-ideas>
      {d.rows.map((i) => i.dismissed ? (
        <li key={i.id} className="flex items-center gap-2 py-3 text-body-2-regular text-text-tertiary">{"Dismissed:"} {i.headline}<Quiet onClick={() => { void restore.run({ id: i.id }); }}>{t("Undo")}</Quiet></li>
      ) : (
        <li key={i.id} className="flex flex-col gap-1.5 py-4">
          <p className="text-[13px] leading-[18px] text-text-tertiary">{i.outlet} · {i.fresh}</p>
          <p className="text-[15px] leading-5 font-medium text-text-primary">{i.headline}</p>
          <p className="text-[14px] leading-5 text-text-secondary"><span className="text-text-primary">{"Angle:"} </span>{i.angle}</p>
          <p className="text-[14px] leading-5 text-text-secondary"><span className="text-text-primary">{t("Why it fits:")} </span>{i.why}</p>
          <div className="flex flex-wrap items-center gap-1 pt-1">
            <Quiet onClick={() => openArtifact("pitch:writing")}>{t("Draft a pitch")}</Quiet>
            <Quiet onClick={() => { void dismiss.run({ id: i.id }); }}>{t("Dismiss")}</Quiet>
          </div>
        </li>
      ))}
    </ul>
  </>;
}

/* ---------------------------------------------------------------- Journalists */

const FACT_ICON: Record<string, Entity["facts"][number]["icon"]> = { Latest: RiArticleLine, Email: RiMailLine, Pitched: RiMailSendLine, Coverage: RiMegaphoneLine };
function journalistEntity(j: PrJournalistCard): Entity {
  return {
    id: j.id, name: j.name, sub: `${j.outlet} · ${j.beat}`, on: j.lists.length > 0,
    // eslint-disable-next-line @next/next/no-img-element
    mark: <img src={j.photo} alt="" className="size-9 shrink-0 rounded-full object-cover" />,
    facts: j.facts.map((f) => ({ icon: FACT_ICON[f.label] ?? RiArticleLine, label: f.label, text: f.text })),
    menu: [{ label: t("Add to a list") }, { label: t("Don't pitch") }],
  };
}

function JournalistsFocus() {
  return <Loaded q={useView("pr.journalists")}>{(d) => <JournalistsBody d={d} />}</Loaded>;
}
function JournalistsBody({ d }: { d: PrJournalistsView }) {
  const { openArtifact } = useFrame();
  const [asTable, setAsTable] = useState(false);
  const JOURNALISTS = d.rows, s = d.summary;
  const items = JOURNALISTS.map(journalistEntity);
  const spec = table(t("Journalists"), ["journalist", "journalists"], [col("name", t("Journalist"), "person", 160), col("outlet", t("Outlet"), "text", 150), col("beat", t("Beat"), "text", 190), col("latest", t("Latest article"), "text", 260), col("email", t("Email"), "pick", 110)],
    JOURNALISTS.map((j) => ({ name: j.name, outlet: j.outlet, beat: j.beat, latest: `${j.latest} · ${j.latestDate}`, email: j.email === "found" ? "Found" : j.email === "none" ? "None" : "Not looked" })),
    { onRecord: (r) => openArtifact(`journalist:${JOURNALISTS[Number(r.id.slice(1)) - 1]?.id ?? "j1"}`), addMany: { noun: [msg("journalist"), msg("journalists")], column: "name", price: s.emailPrice } });
  return <>
    <ViewFocus facts={[tn(s.total, "{count} journalist", "{count} journalists"), t("{value1} with an email", { value1: s.emails }), t("{value1} in the EU AI Act pitch", { value1: s.inPitch }), t("{value1} on a list", { value1: s.following })]}
      actions={<><button type="button" className={btn} onClick={runFlow(K, "journalists")}>{t("Find journalists")}{pricePart(s.findPrice)}</button><Quiet onClick={() => openArtifact("pitch")}>{t("Open the pitch")}</Quiet>{asTable && <Quiet onClick={() => setAsTable(false)}>{t("Show as cards")}</Quiet>}</>} />
    {asTable ? box(spec) : <EntityCards items={items} noun={[msg("journalist"), msg("journalists")]} switchLabel={t("Follow")} onOpen={(e) => openArtifact(`journalist:${e.id}`)} onTable={() => setAsTable(true)} />}
  </>;
}

/* ---------------------------------------------------------------- Pitches */

function PitchesFocus() {
  return <Loaded q={useView("pr.pitches")}>{(d) => <PitchesBody d={d} />}</Loaded>;
}
function PitchesBody({ d }: { d: PrPitchesView }) {
  const { openArtifact } = useFrame();
  const PITCHES = d.rows, s = d.summary;
  const spec = table(t("Pitches"), ["pitch", "pitches"], [col("title", t("Pitch"), "text", 220), col("list", t("List"), "pick", 120), col("sent", t("Sent"), "text", 80), col("n", t("To"), "number", 50, true), col("opened", t("Opened"), "number", 70, true), col("replied", t("Replied"), "number", 70, true), col("next", t("Next"), "text", 150)],
    PITCHES.map((p) => ({ title: p.title, list: p.list, sent: p.sent, n: p.n, opened: p.opened, replied: p.replied, next: p.next })),
    { onRecord: (r) => openArtifact(r.id === "r1" ? "pitch" : "pitch:sent") });
  return <>
    <ViewFocus facts={[tn(s.total, "{count} pitch", "{count} pitches"), t("{value1} sent to {value2} people", { value1: s.sent, value2: s.to }), t("{value1} opened", { value1: s.opened }), t("{value1} replied", { value1: s.replied }), s.waiting > 0 && t("{value1} waiting for you", { value1: s.waiting })]}
      actions={<>{s.draftTitle && <button type="button" className={btn} onClick={() => openArtifact("pitch")}>{t("Review “{value1}”", { value1: s.draftTitle })}</button>}<Quiet onClick={runFlow(K, "pitch")}>{t("Draft a pitch")}</Quiet></>} />
    {box(spec)}
  </>;
}

/* ---------------------------------------------------------------- Coverage */

function CoverageFocus() {
  return <Loaded q={useView("pr.coverage")}>{(d) => <CoverageBody d={d} />}</Loaded>;
}
function CoverageBody({ d }: { d: PrCoverageView }) {
  const { openArtifact } = useFrame();
  const check = useAction("pr.checkCoverage");
  const COVERAGE = d.rows, s = d.summary;
  const spec = table(t("Coverage"), ["mention", "mentions"], [col("t", t("Headline"), "text", 280), col("outlet", t("Outlet"), "text", 150), col("date", t("Date"), "date", 70), col("pitch", t("From pitch"), "text", 220)],
    COVERAGE.map((c) => ({ t: c.t, outlet: c.outlet, date: c.date, pitch: c.pitch })),
    { onRecord: () => openArtifact("coverage") });
  return <>
    <ViewFocus facts={[tn(s.total, "{count} mention", "{count} mentions"), t("{value1} articles, {value2} podcast", { value1: s.articles, value2: s.podcasts }), t("latest {value1} · {value2}", { value1: s.latestOutlet, value2: s.latestDate }), t("checked Mondays")]}
      actions={<>{check.result ? <span className="px-1 text-body-regular text-text-secondary">{t("Checking for mentions · {value1}", { value1: check.result.readyIn })}</span> : <button type="button" className={btn} onClick={() => { void check.run({}); }}>{t("Check now")}{pricePart(s.checkPrice)}</button>}<Quiet onClick={() => openArtifact("coverage:shared")}>{t("Share the latest")}</Quiet></>} />
    {box(spec)}
  </>;
}

addViews(K, [
  { id: "ideas", label: msg("Ideas"), open: "ideas", contract: "pr.ideas", icon: RiLightbulbLine, count: () => (liveCompany() ? undefined : peekView("pr.ideas")?.summary.total), placeholder: msg("Ask about today's story ideas…"), render: () => (liveCompany() ? livePrView("ideas") : <IdeasFocus />) },
  { id: "journalists", label: msg("Journalists"), open: "journalists", contract: "pr.journalists", icon: RiTeamLine, count: () => (liveCompany() ? undefined : peekView("pr.journalists")?.summary.total), placeholder: msg("Ask about your journalists…"), render: () => (liveCompany() ? livePrView("journalists") : <JournalistsFocus />) },
  { id: "pitches", label: msg("Pitches"), open: "pitches", contract: "pr.pitches", icon: RiFileList3Line, placeholder: msg("Ask about your pitches…"), render: () => (liveCompany() ? livePrView("pitches") : <PitchesFocus />) },
  { id: "coverage", label: msg("Coverage"), open: "coverage", contract: "pr.coverage", icon: RiNewspaperLine, placeholder: msg("Ask about coverage…"), render: () => (liveCompany() ? livePrView("coverage") : <CoverageFocus />) },
]);

/** Typed asks that open each view (the flows that share these words drop them, so the view wins). */
export const PR_VIEW_INTENTS: Intent[] = [ // data-ok: typed-ask config (phrases), not data
  { id: `${K}:view:ideas`, label: msg("Ideas"), agent: K, sub: msg("PR & Media › Ideas"), phrases: ["ideas", "story ideas", "show ideas", "today's ideas"], go: () => goView(K, "ideas") },
  { id: `${K}:view:journalists`, label: msg("Journalists"), agent: K, sub: msg("PR & Media › Journalists"), phrases: ["journalists", "my journalists", "show journalists", "reporters i follow"], go: () => goView(K, "journalists") },
  { id: `${K}:view:pitches`, label: msg("Pitches"), agent: K, sub: msg("PR & Media › Pitches"), phrases: ["pitches", "my pitches", "show pitches", "sent pitches"], go: () => goView(K, "pitches") },
  { id: `${K}:view:coverage`, label: msg("Coverage"), agent: K, sub: msg("PR & Media › Coverage"), phrases: ["coverage", "mentions", "show coverage", "press coverage"], go: () => goView(K, "coverage") },
];

const norm = (t: string) => t.toLowerCase().trim().replace(/[?.!]+$/, "").replace(/^(show|open|see|go to)( me)? /, "").replace(/^(the|my) /, "").trim();
/** A typed ask that names one of these views exactly ("journalists", "show the pitches"): checked before the chat's own words. */
export const viewAskOf = (list: Intent[]) => (t: string) => { const x = norm(t); return list.find((i) => i.label.toLowerCase() === x || i.phrases.includes(x)); };
export const viewAsk = viewAskOf(PR_VIEW_INTENTS);
