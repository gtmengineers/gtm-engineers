"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// Search on the shared patterns.
// Every table is the kit's ClayTable (Find · Filter · Sort · Columns · Add many · Export CSV · Share), a competitor or
// an AI prompt is the kit's ThingPage, and Search's Library items, data tools and typed asks are registered here once,
// at module load (moved out of agent-frame/patterns-seed.ts). Phase A: demo data for Fernway; Track adds for real
// within the session.
import dynamic from "next/dynamic";
import { EmptyState, ViewSkeleton } from "@/components/agent-ui/kit";
import { RiAdvertisementLine, RiBarChart2Line, RiCalendarLine, RiHistoryLine, RiKey2Line, RiPagesLine, RiFileTextLine as RiFileTextLineV, RiFocus3Line, RiTimeLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import {
  addHowTo, addIntents, addViews, useAgentView, Loaded, peekView, preloadArea, runAction, tableSpecOf, useAction, useList, useThing, useView, ChartCard, EntityCards, goView, ResultsLayout, SchedulesView, useFrame, ViewFocus, type Entity, addLibraryItems, addTools, ClayTable, Logo, ThingLine, ThingPage, ThingSection, type FrameArtifact, type TableSpec, type TRow,
} from "@/components/agent-ui/kit";
import { RiBarChartBoxLine, RiFileSearchLine, RiSparkling2Line, RiUserSearchLine } from "@remixicon/react";
import { Group, Row } from "@/components/agent-frame/ui";
import { Quiet } from "./ui";
import { liveToolArtifact } from "./scenes/live-resolve";
import { useStore } from "@/lib/store";
import type { CompetitorRow, SearchAiView, SearchCompetitorsView, SearchCompetitorThing, SearchPagesView, SearchPlanView, SearchPromptThing, SearchRankingsDetail, SearchRankingsView, TablePart } from "@/contracts/search";
import type { TablePage } from "@/contracts/shape";

/* ================================================================ helpers */

// Search's own views open in Search (from another page: /agent/search?open=…); frame-level ones (flows:tool:…) anywhere.
const go = (artifact: string) => () => (artifact.startsWith("flows:") || window.location.pathname.startsWith("/agent/search") ? window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact })) : window.location.assign(`/agent/search?open=${encodeURIComponent(artifact)}`));
// A Search flow: started in this chat on /agent/search, else Search opens with it (?run=).
const flow = (local: string) => () => (window.location.pathname.startsWith("/agent/search") ? window.dispatchEvent(new CustomEvent("agent:run-flow", { detail: { agent: "search", local } })) : window.location.assign(`/agent/search?run=${local}`));
// A table part from a response, as the shared table's spec (UI extras are added by each screen).
const specOf = (p: TablePart, extra: Partial<TableSpec> = {}): TableSpec => ({ ...tableSpecOf({ summary: p.summary, rows: p.rows } as TablePage), ...extra });
const n = (c: TRow["cells"][string]) => Number(typeof c === "object" ? c?.v : c) || 0;

/* ================================================================ 1 · tracked keywords (rank tracking) */

const COUNTRY = <span className="text-body-2-regular text-text-tertiary">{t("Country: United States · change it per keyword after adding")}</span>;
/** The tracked keywords table's UI on top of the endpoint's columns and rows: tabs, Add many, its schedule. */
function trackedExtras(suggestions: string[], onAdd?: (items: string[]) => unknown, onRemove?: (items: string[]) => unknown): Partial<TableSpec> {
  return {
    views: [{ id: "all", label: t("All keywords") }, { id: "top10", label: t("Top 10"), test: (r) => n(r.cells.pos) > 0 && n(r.cells.pos) <= 10 }, { id: "down", label: t("Down this week"), test: (r) => n(r.cells.change) < 0 }],
    addMany: { noun: ["keyword", "keywords"], column: "kw", price: t("$0.01 a keyword a week"), options: COUNTRY, suggestions, onAdd, onRemove },
    sources: [{ name: t("Rank check"), when: t("Mondays 6:00"), price: t("$0.08 a run"), on: true }],
  };
}
/** Track (pattern: one add for tracked keywords): on ideas, the plan and rankings. Says "Tracked" once it is. */
export function TrackButton({ keywords, label = msg("Track") }: { keywords: string[]; label?: string }) {
  const have = useList("search.tracked").data?.summary.keywords ?? [];
  const track = useAction("search.track");
  const done = keywords.length > 0 && keywords.every((k) => have.includes(k.trim().toLowerCase()));
  return <Quiet onClick={() => { if (!done) void track.run({ keywords }); }} title={done ? t("In Tracked keywords") : t("Adds it to Tracked keywords · $0.01 a keyword a week")}>{done ? t("Tracked") : label}</Quiet>;
}
/** "Removed 2 keywords · Undo" above a list kept on the server: the table redraws when its count changes (and loses its
 *  own Undo), so the way back lives here. Undo adds them again, with their history. */
function useRemovedBar(noun: [string, string], remove: (items: string[]) => Promise<unknown>, add: (items: string[]) => Promise<unknown>) {
  const [gone, setGone] = useState<string[]>([]);
  const onRemove = async (items: string[]) => { await remove(items); setGone(items); };
  const above = gone.length ? <div className="flex items-center gap-3 px-1 pb-2 text-body-2-regular text-text-secondary" role="status">
    <span>{t("Removed {value1} · not checked or charged from Monday", { value1: gone.length === 1 ? `“${gone[0]}”` : `${gone.length} ${noun[1]}` })}</span>
    <Quiet onClick={() => { const back = gone; setGone([]); void add(back); }}>{t("Undo")}</Quiet>
  </div> : undefined;
  return { onRemove, above };
}
function TrackedView() {
  const q = useList("search.tracked"); const track = useAction("search.track"); const untrack = useAction("search.untrack");
  const bar = useRemovedBar(["keyword", "keywords"], (keywords) => untrack.run({ keywords }), (keywords) => track.run({ keywords }));
  return <div className="min-h-[420px]"><Loaded q={q}>{(d) => <ClayTable key={d.summary.total} spec={specOf(d, { total: d.summary.total, above: bar.above, ...trackedExtras(d.summary.suggestions, (keywords) => track.run({ keywords }), bar.onRemove) })} />}</Loaded></div>;
}

/* ================================================================ 2 · AI prompts */

const ENGINES = <span className="text-body-2-regular text-text-tertiary">{t("Checked on ChatGPT, Gemini and AI Overview · 3 runs each, every Monday")}</span>;
function promptsExtras(topics: string[], suggestions: string[], onAdd?: (items: string[]) => unknown, onRemove?: (items: string[]) => unknown): Partial<TableSpec> {
  return {
    views: [{ id: "all", label: t("All prompts") }, { id: "missing", label: t("Not named anywhere"), test: (r) => ["chatgpt", "gemini", "overview"].every((c) => /Not named/.test(String(r.cells[c]))) }, ...topics.map((tp) => ({ id: `topic:${tp}`, label: tp, test: (r: TRow) => r.cells.topic === tp }))],
    addMany: { noun: ["prompt", "prompts"], column: "p", price: t("$0.03 a prompt a week"), options: ENGINES, suggestions, onAdd, onRemove },
    onRecord: (r) => go(`prompt:${r.id}`)(),
    sources: [{ name: t("AI answers check"), when: t("Mondays 7:00"), price: t("$0.24 a run"), on: true }],
  };
}
function PromptsView({ add }: { add?: boolean }) {
  const q = useList("search.prompts"); const save = useAction("search.addPrompts"); const drop = useAction("search.removePrompts");
  const bar = useRemovedBar(["prompt", "prompts"], (prompts) => drop.run({ prompts }), (prompts) => save.run({ prompts }));
  return <div className="min-h-[420px]"><Loaded q={q}>{(d) => <ClayTable key={d.summary.total} spec={{ ...specOf(d, { above: bar.above, ...promptsExtras(d.summary.topics, d.summary.suggestions, (prompts) => save.run({ prompts }), bar.onRemove) }), ...(add ? { initialPanel: "addmany" } : {}) }} />}</Loaded></div>;
}

function PromptThing({ id, tab }: { id: string; tab?: string }) {
  const q = useThing("search.prompt", id);
  return <Loaded q={q}>{(d) => <PromptThingBody s={d.summary} tab={tab} />}</Loaded>;
}
/** The AI prompt last opened (its topic seeds "write a brief from that AI answer"). */
let lastPromptTopic: string | undefined;
function PromptThingBody({ s, tab }: { s: SearchPromptThing["summary"]; tab?: string }) {
  lastPromptTopic = s.sub.split(" · ")[1];
  return (
    <ThingPage title={s.p} sub={s.sub} initialTab={tab} mark={<span className="flex size-10 items-center justify-center rounded-xl bg-background-secondary-default"><RiSparkling2Line className="size-5 text-foreground-icon-secondary" aria-hidden /></span>}
      tabs={[
        ...s.answers.map((a) => ({ id: a.engine, label: a.engine, content: (
          <Group>
            <Row label={t("Names you")} value={a.named} sub={a.runs} />
            <Row label={t("Brands it names")} value={a.brands} />
            <Row label={t("Sites it cites")} value={a.cites} />
            <Row label={t("What it said")} sub={a.quote} />
          </Group>
        ) })),
        { id: "fanout", label: t("Searches it ran"), content: <div className="min-h-[300px]"><ClayTable spec={specOf(s.fanout)} /></div> },
        { id: "volatility", label: t("Volatility"), content: <div className="min-h-[300px]"><ClayTable spec={specOf(s.volatility)} /></div> },
      ]} />
  );
}

/* ================================================================ 3 · competitor rankings (my keywords × competitors) */

function compRankingsExtras(p: TablePart): Partial<TableSpec> {
  const comps = p.summary.columns.slice(3).map((c) => c.id); // after Keyword · SV · You: one column per watched competitor
  const best = (r: TRow) => Math.min(...comps.map((c) => n(r.cells[c]) || 999));
  return {
    views: [{ id: "all", label: t("All keywords") }, { id: "gaps", label: t("Gaps: they rank, you don't"), test: (r) => !n(r.cells.you) && best(r) <= 10 }, { id: "behind", label: t("They beat you"), test: (r) => n(r.cells.you) > 0 && best(r) < n(r.cells.you) }],
    bulk: [{ label: t("Track") }, { label: t("Add to plan") }],
  };
}
function CompRankingsView() {
  const q = useList("search.compRankings"); const { openArtifact } = useFrame();
  // No competitor columns yet: say what fills them instead of an empty table.
  return <div className="min-h-[420px]"><Loaded q={q}>{(d) => d.summary.columns.length <= 3
    ? <div className="flex flex-col items-start gap-3 px-1 pt-2"><p className="text-body-regular text-text-secondary">{t("Add the sites you lose deals to; their rankings for your keywords show here.")}</p><button type="button" onClick={() => openArtifact("competitors")} className="min-h-9 cursor-pointer rounded-full bg-background-secondary-default px-4 text-body-2-medium text-text-primary hover:bg-background-secondary-hover">{t("Add competitors")}</button></div>
    : <ClayTable spec={specOf(d, compRankingsExtras(d))} />}</Loaded></div>;
}

/* ================================================================ 4 · rankings detail */

function RankingsDetail({ tab }: { tab?: string }) {
  const q = useView("search.rankingsDetail");
  return <Loaded q={q}>{(d) => <RankingsDetailBody s={d.summary} tab={tab} />}</Loaded>;
}
function RankingsDetailBody({ s, tab }: { s: SearchRankingsDetail["summary"]; tab?: string }) {
  return (
    <ThingPage title={t("Rankings")} sub={t("Search Console · last 28 days")} initialTab={tab}
      tabs={[
        { id: "queries", label: t("Queries"), content: <div className="min-h-[360px]"><ClayTable spec={specOf(s.queries, { bulk: [{ label: t("Track") }] })} /></div> },
        { id: "pages", label: t("Pages"), content: <div className="min-h-[300px]"><ClayTable spec={specOf(s.pages)} /></div> },
        { id: "tracked", label: t("Tracked keywords"), content: <TrackedView /> },
        { id: "bands", label: t("Keyword bands"), content: <div className="min-h-[260px]"><ClayTable spec={specOf(s.bands)} /></div> },
        { id: "goal", label: t("Goal"), content: <Group><Row label={t("Goal")} value={s.goal.goal} /><Row label={t("Now")} value={s.goal.now} sub={s.goal.nowSub} /><Row label={t("What gets you there")} sub={s.goal.path} /></Group> },
        { id: "bing", label: t("Bing"), content: <Group><Row label={t("Bing Webmaster")} sub={s.bing} /></Group> },
      ]} />
  );
}

/* ================================================================ 5 · content audit */

const auditExtras: Partial<TableSpec> = {
  views: [{ id: "all", label: msg("All pages") }, ...([msg("Needs work"), msg("Ranking on page 2"), msg("Good as is")] as const).map((x) => ({ id: x, label: x, test: (r: TRow) => r.cells.group === x }))],
  bulk: [{ label: msg("Refresh") }], bulkPrimary: (k) => ({ label: t("Refresh {k}", { k }), price: `$${(k * 0.04).toFixed(2)}` }),
};
function AuditView() {
  const q = useList("search.audit");
  return <div className="min-h-[420px]"><Loaded q={q}>{(d) => <ClayTable spec={specOf(d, auditExtras)} />}</Loaded></div>;
}

/* ================================================================ 6 · a competitor's page */

function CompetitorThing({ domain, tab }: { domain: string; tab?: string }) {
  const q = useThing("search.competitor", domain);
  return <Loaded q={q}>{(d) => <CompetitorThingBody s={d.summary} tab={tab} />}</Loaded>;
}
function CompetitorThingBody({ s, tab }: { s: SearchCompetitorThing["summary"]; tab?: string }) {
  const box = (p: TablePart) => <ClayTable spec={specOf(p, { fit: true })} />;
  const sec = s.sections;
  const lines = (list: { id: string; text: string; value?: string }[]) => list.map((l) => <ThingLine key={l.id} value={l.value}>{l.text}</ThingLine>);
  const overview = (to: (tab: string) => void) => (
    <div className="@container"><div className="grid grid-cols-1 gap-x-3 gap-y-4 @2xl:grid-cols-2">
      <ThingSection title={t("Keywords")} count={sec.keywords.count} onAll={() => to("keywords")} note={sec.keywords.note ?? undefined}>{lines(sec.keywords.lines)}</ThingSection>
      <ThingSection title={t("Pages")} count={sec.pages.count} onAll={() => to("pages")}>{lines(sec.pages.lines)}</ThingSection>
      <ThingSection title={t("Changes")} count={sec.changes.count} onAll={() => to("changes")}>{lines(sec.changes.lines)}</ThingSection>
      <ThingSection title={t("Ads")} count={sec.ads.count} onAll={() => to("ads")}>{lines(sec.ads.lines)}</ThingSection>
      <ThingSection title={t("AI answers")} count={sec.ai.count} onAll={() => to("ai")}>{lines(sec.ai.lines)}</ThingSection>
      <ThingSection title={t("Backlinks")} count={sec.backlinks.count} onAll={() => to("backlinks")}>{lines(sec.backlinks.lines)}</ThingSection>
    </div></div>
  );
  return (
    <ThingPage title={tx(s.name)} sub={t("{value1} · competitor{value2}", { value1: s.domain, value2: s.read ? t(" · read {value1}", { value1: s.read }) : "" })} mark={<Logo name={s.name} domain={s.domain} size="lg" />} initialTab={tab}
      tabs={[
        { id: "overview", label: t("Overview"), content: overview },
        { id: "keywords", label: t("Keywords"), content: <ClayTable spec={specOf(s.tabs.keywords, { fit: true, views: [{ id: "all", label: t("All keywords") }, { id: "gaps", label: t("Gaps"), test: (r) => !n(r.cells.you) }], bulk: [{ label: t("Track") }, { label: t("Add to plan") }] })} /> },
        { id: "pages", label: t("Pages"), content: box(s.tabs.pages) },
        { id: "changes", label: t("Changes"), content: box(s.tabs.changes) },
        { id: "ads", label: t("Ads"), content: box(s.tabs.ads) },
        { id: "ai", label: t("AI answers"), content: <ClayTable spec={specOf(s.tabs.ai, { fit: true, onRecord: (r) => go(`prompt:${r.id}`)() })} /> },
        { id: "backlinks", label: t("Backlinks"), content: box(s.tabs.backlinks) },
        { id: "structure", label: t("Site structure"), content: box(s.tabs.structure) },
      ]} />
  );
}

/* ================================================================ artifacts */

const TopicalMapView = dynamic(() => import("./live-more").then((m) => m.TopicalMapView), { loading: () => <ViewSkeleton /> });

/** Search's pattern views by id: tracked · prompts · comp-rankings · rankings-detail[:tab] · content-audit · thing:<domain> · prompt:<id>. */
export function resolvePatternArtifact(id: string): FrameArtifact | null {
  const [kind = "", ...rest] = id.split(":"); const a = rest.join(":");
  const wide = (label: string, icon: FrameArtifact["icon"], content: ReactNode): FrameArtifact => ({ id, label, icon, content, wide: true });
  switch (kind) {
    // The topic clusters and how much of each the site answers (live-more.tsx); Flows › Tools › Topical map makes a new one.
    case "topical-map": return wide(t("Topical map"), RiFileSearchLine, <TopicalMapView key={id} />);
    case "tracked": return wide(t("Tracked keywords"), RiBarChartBoxLine, <TrackedView />);
    case "prompts": return wide(t("AI prompts"), RiSparkling2Line, <PromptsView key={id} add={a === "add"} />);
    case "prompt": { const [pid = "", tab] = a.split(":"); return wide(t("AI prompt"), RiSparkling2Line, <PromptThing key={id} id={pid} tab={tab} />); }
    case "comp-rankings": return wide(t("Competitor rankings"), RiUserSearchLine, <CompRankingsView />);
    case "rankings-detail": return wide(t("Rankings"), RiBarChartBoxLine, <RankingsDetail key={id} tab={a || undefined} />);
    // A real company gets its own audit (scenes/live-resolve.tsx); the demo keeps the shared table.
    case "content-audit": return liveToolArtifact(id) ?? wide(t("Content audit"), RiFileSearchLine, <AuditView />);
    // A real company's competitor page reads its own data (scenes/live-resolve.tsx).
    case "thing": { const [dom = "", tab] = a.split(":"); const real = liveToolArtifact(id); if (real) return real; return dom.includes(".") ? wide(peekView("frame.library")?.summary.competitors.find((c) => c.domain === dom)?.name ?? dom, RiUserSearchLine, <CompetitorThing key={id} domain={dom} tab={tab} />) : null; }
    default: return null;
  }
}

/* ================================================================ registries (Library · Tools · typed asks) */

// Registry entries (what the Library lists and the router knows): names and the endpoint each reads. The rows come
// from the endpoints. Phase B: the Library's own endpoint lists these, with live counts.
const decorate = (extra: (s: TableSpec) => Partial<TableSpec>) => (s: TableSpec) => ({ ...s, ...extra(s) });
addLibraryItems([
  { id: "kw-tracked", kind: "Keywords", name: msg("Tracked keywords"), by: msg("Search & AI answers"), rows: 10, updated: msg("Mon"), list: "search.tracked",
    decorate: decorate(() => trackedExtras(peekView("search.rankings")?.summary.suggestions ?? [])),
    // Still read as a spec by the frame's patterns demo: the cached copy of the same rows.
    table: () => { const d = peekView("search.rankings"); return d ? { ...tableSpecOf({ summary: d.summary.table, rows: d.rows } as TablePage), ...trackedExtras(d.summary.suggestions) } : { name: t("Tracked keywords"), noun: ["keyword", "keywords"], total: 0, columns: [], rows: [], views: [{ id: "all", label: t("All keywords") }], title: () => ({ title: "" }) }; } },
  // Library › Competitors: the rankings table, then each watched
  // competitor, which opens its own page.
  { id: "kw-competitors", kind: "Competitors", name: msg("Competitor rankings"), by: msg("Search & AI answers"), rows: 8, updated: msg("Dec 4"), list: "search.compRankings", decorate: decorate((s) => compRankingsExtras({ summary: { name: s.name, noun: s.noun ?? ["keyword", "keywords"], total: s.total, columns: s.columns }, rows: s.rows })) },
  { id: "ai-prompts", kind: "AI prompts", name: msg("Prompts we track"), by: msg("Search & AI answers"), rows: 6, updated: msg("Mon"), list: "search.prompts", decorate: decorate(() => { const d = peekView("search.ai"); return promptsExtras(d?.summary.table.topics ?? [], d?.summary.suggestions ?? []); }) },
  { id: "pages-site", kind: "Pages", name: msg("Your site's pages"), by: msg("Search & AI answers"), rows: 52, updated: msg("Sun"), list: "search.audit", decorate: decorate(() => auditExtras) },
]);

addTools([
  { id: "search.keywords", agent: "search", name: msg("Keyword research"), line: msg("Volume, difficulty and ideas for a seed keyword"), price: msg("$0.02 a keyword"), action: "search.tool.keywords", panel: "tool:keywords",
    inputs: [{ id: "seed", label: msg("Seed keyword"), placeholder: msg("Topic") }, { id: "country", label: msg("Country"), options: ["United States", msg("United Kingdom"), msg("Canada")] }] },
  { id: "search.serp", agent: "search", name: msg("SERP check"), line: msg("Today's top 10 for a keyword, with who ranks"), price: msg("$0.01 a check"), action: "search.tool.serp", panel: "tool:serp",
    inputs: [{ id: "kw", label: msg("Keyword"), placeholder: msg("Keyword") }] },
  { id: "search.topical-map", agent: "search", name: msg("Topical map"), line: msg("Your keywords grouped into topics, with what's covered"), price: msg("$0.10 a map"), action: "search.tool.topicalMap",
    inputs: [{ id: "site", label: msg("Site"), placeholder: "yoursite.com" }] },
  { id: "search.cannibalisation", agent: "search", name: msg("Cannibalisation check"), line: msg("Keywords where two of your pages compete"), price: msg("$0.05 a check"), action: "search.tool.cannibalisation",
    inputs: [{ id: "site", label: msg("Site"), placeholder: "yoursite.com" }] },
]);

addIntents([
  { id: "search:tracked", label: msg("Tracked keywords"), agent: "search", sub: msg("Rank tracking"), phrases: ["rank tracker", "tracked keywords", "rank tracking", "keyword positions", "export rankings", "rankings csv", "download rankings"], go: go("tracked") },
  { id: "search:rankings-detail", label: msg("Rankings detail"), agent: "search", sub: msg("Queries, pages, bands, goal, Bing"), phrases: ["queries", "top pages", "keyword bands", "rankings goal", "bing"], go: go("rankings-detail") },
  { id: "search:prompts", label: msg("AI prompts"), agent: "search", sub: msg("Prompts we track"), phrases: ["ai prompts", "add prompts", "add ai prompt", "prompts we track", "add these prompts"], go: go("prompts") },
  { id: "search:comp-rankings", label: msg("Competitor rankings"), agent: "search", sub: msg("Your keywords × competitors"), phrases: ["competitor rankings", "competitor positions", "where competitors rank", "keywords vs competitors", "compare competitors"], go: go("comp-rankings") },
  { id: "search:audit", label: msg("Content audit"), agent: "search", sub: msg("Every page's score and fixes"), phrases: ["content audit", "audit my pages", "audit my site", "page audit"], go: go("content-audit") },
  { id: "tool:search.keywords", label: msg("Keyword research"), agent: "search", sub: msg("Tool"), phrases: ["keyword research", "keyword ideas", "find keywords", "search volume"], go: go("flows:tool:search.keywords") },
  { id: "tool:search.serp", label: msg("SERP check"), agent: "search", sub: msg("Tool"), phrases: ["serp", "serp analysis", "top 10 for", "who ranks for"], go: go("flows:tool:search.serp") },
  { id: "tool:search.topical-map", label: msg("Topical map"), agent: "search", sub: msg("Tool"), phrases: ["topical map", "topic clusters", "topic map"], go: go("flows:tool:search.topical-map") },
  { id: "tool:search.cannibalisation", label: msg("Cannibalisation check"), agent: "search", sub: msg("Tool"), phrases: ["cannibalisation", "cannibalization", "pages competing"], go: go("flows:tool:search.cannibalisation") },
  { id: "search:flow:article", label: msg("Write an article"), agent: "search", sub: msg("Flow"), phrases: ["write an article", "new article", "blog post"], go: flow("article") },
  { id: "search:flow:keywords", label: msg("Keyword plan"), agent: "search", sub: msg("Flow"), phrases: ["keyword plan", "what should i write"], go: flow("keywords") },
  { id: "search:flow:refresh", label: msg("Refresh a page"), agent: "search", sub: msg("Flow"), phrases: ["refresh a page", "losing clicks"], go: flow("refresh") },
  { id: "search:flow:competitors", label: msg("Check competitors"), agent: "search", sub: msg("Flow"), phrases: ["competitor gaps", "keyword gaps"], go: flow("competitors") },
  { id: "search:flow:ai", label: msg("AI answers check"), agent: "search", sub: msg("Flow"), phrases: ["ai answers check", "are we named"], go: flow("ai") },
  { id: "search:flow:repurpose", label: msg("Repurpose"), agent: "search", sub: msg("Flow"), phrases: ["repurpose"], go: flow("repurpose") },
  { id: "search:flow:import", label: msg("Bring in an article"), agent: "search", sub: msg("Flow"), phrases: ["bring in an article"], go: flow("import") },
  { id: "search:upload", label: msg("Upload a plan"), agent: "search", sub: msg("Plan"), phrases: ["upload a plan", "upload my plan", "import a spreadsheet"], go: go("upload") },
  { id: "search:plan", label: msg("Plan"), agent: "search", sub: msg("What gets written"), phrases: ["content plan", "content calendar", "editorial calendar"], go: go("plan") },
]);

/** Typed asks that carry their own words: "track the keyword X", "add ai prompt: X". Returns what it did, or null. */
export function quickPattern(text: string): { say: string; open: string } | null {
  const tr = text.match(/^\s*track\s+(?:the\s+)?(?:keywords?\s+)?["“]?(.+?)["”]?\s*$/i);
  if (tr && !/\b(rank|ranking|position)s?\b$/i.test(tr[1]!)) {
    const list = tr[1]!.split(/\s*[,;]\s*|\s+and\s+/).filter(Boolean);
    // What's new is known before the add (the cached tracked list), so the answer reads at once.
    const have = new Set(peekView("search.rankings")?.rows.map((r) => String(r.cells.kw).toLowerCase()) ?? []); // not-a-count: membership, not a number shown
    const added = new Set(list.map((k) => k.trim().toLowerCase()).filter((k) => k && !have.has(k))).size;
    void runAction("search.track", { keywords: list });
    return { say: added ? t("Tracking {value1}. First positions on Monday's rank check.", { value1: list.length === 1 ? `“${list[0]}”` : t("{added} keywords", { added }) }) : t("Already tracked."), open: "tracked" };
  }
  const ap = text.match(/^\s*add\s+(?:these\s+)?(?:ai\s+)?prompts?\s*:?\s*(.+)$/i);
  if (ap) return { say: t("Paste or pick the prompts; new ones are shown before anything is added."), open: "prompts" };
  return null;
}

// The Help chat's steps for Search's places and tools, naming the real buttons. Flows get theirs from
// the frame (Flows › Search › the flow, or typing its ask).
addHowTo({
  "search:tracked": [msg("Open Library › Keywords › Tracked keywords (or Search › Rankings)."), msg("Press Add › Add keywords to paste more, one per line."), msg("Click a keyword for its history; ⋯ › Export CSV downloads the table.")],
  "search:rankings-detail": [msg("Open Search, then Rankings in its panel."), msg("Use the tabs: Queries, Pages, Position bands, Goal, Bing.")],
  "search:prompts": [msg("Open Library › AI prompts › Prompts we track."), msg("Press Add › Add prompts to paste many and pick the AI engines."), msg("Click a prompt to see each engine's answer.")],
  "search:comp-rankings": [msg("Open Library › Competitors › Competitor rankings."), msg("Each competitor is a column next to your position."), msg("Click a competitor's name for its own page.")],
  "search:audit": [msg("Open Library › Pages (the content audit)."), msg("Sort by Content Score to see the weakest pages."), msg("Click a page to see what to fix, then Refresh it.")],
  "tool:search.keywords": [msg("Open Flows (the store button) › Tools › Keyword research."), msg("Type a seed keyword and pick a country."), msg("Press Run: volume, difficulty and ideas land in a table.")],
  "tool:search.serp": [msg("Open Flows › Tools › SERP check."), msg("Type the keyword and press Run."), msg("Today's top 10 lands in a table, with who ranks.")],
  "tool:search.topical-map": [msg("Open Flows › Tools › Topical map."), msg("Type your main topic and press Run."), msg("Clusters and the pages to write land in a table.")],
  "tool:search.cannibalisation": [msg("Open Flows › Tools › Cannibalisation check."), msg("Press Run on your site."), msg("Pages fighting for the same keyword land in a table, with which to keep.")],
  "search:upload": [msg("Open Search, press + in the chat box › Upload a plan."), msg("Drop a spreadsheet, a document or paste a link."), msg("Check the rows it read, then add them to the plan.")],
  "search:plan": [msg("Open Search, then Plan in its panel (or type “show the plan”)."), msg("Drag ideas between Ideas, Planned, Writing and Your turn."), msg("Click one to write its brief.")],
});



/* ================================================================ the header switcher's views */
// Each view reads well at 1512 wide: one line of what it is, the numbers that matter, the main actions in one row,
// then its shared table at the readable width. No second title (the pill says where you are).

const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11";
const primary = `${btn} bg-linear-to-b from-accent-500 to-accent-600 text-white`;
const pricePart = (p: string) => <span className="text-[12px] font-normal opacity-80 tabular-nums">{p}</span>;
// The table is as tall as its rows; the view scrolls above the composer.
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;

/** A competitor's card (pattern: things you watch are cards): what we track, each with the latest. */
function competitorEntity(c: CompetitorRow, perSite: string, go: (tab: string) => void = () => {}): Entity {
  const last = c.latestChange;
  return {
    id: c.domain, name: c.name, domain: c.domain, on: c.watch,
    facts: [
      { icon: RiKey2Line, label: t("Keywords"), text: tn(c.gaps, "ranks for {count} keyword you don't", "ranks for {count} keywords you don't"), open: () => go("keywords") },
      { icon: RiPagesLine, label: t("Pages"), text: t("{value1}{value2}", { value1: c.pages.toLocaleString("en-US"), value2: c.newPages ? t(" · {value1} new this week", { value1: c.newPages }) : "" }), open: () => go("pages") },
      { icon: RiHistoryLine, label: t("Changes"), text: last ? `${last.kind === "removed" ? t("removed ") : last.kind === "new" ? t("new: ") : ""}${last.title.toLowerCase().startsWith("pricing") ? t("pricing page") : last.title} · ${last.when}` : t("none since the last read"), open: () => go("changes") },
      { icon: RiAdvertisementLine, label: t("Ads"), text: c.ads ? t("{value1} running", { value1: c.ads }) : t("none running"), open: () => go("ads") },
      { icon: RiSparkling2Line, label: t("AI answers"), text: t("named in {value1} of {value2}", { value1: c.ai, value2: c.prompts }), open: () => go("ai") },
    ],
    problem: c.failed ? { text: t("Last read failed"), action: "Try again", price: perSite } : undefined,
  };
}

function CompetitorsFocus() {
  const q = useView("search.competitors");
  return <Loaded q={q}>{(d) => <CompetitorsBody d={d} />}</Loaded>;
}
function CompetitorsBody({ d }: { d: SearchCompetitorsView }) {
  const { openArtifact } = useFrame();
  const read = useAction("search.readCompetitors");
  const [, setView] = useAgentView();
  const [asTable, setAsTable] = useState(false);
  const s = d.summary;
  const items = d.rows.map((c) => competitorEntity(c, s.readPerSite, (tab) => openArtifact(`thing:${c.domain}:${tab}`)));
  return <>
    <ViewFocus facts={[t("{value1} of {value2} watched", { value1: s.watched, value2: tn(s.total, "{count} competitor", "{count} competitors") }), t("they rank for {value1} you don't", { value1: tn(s.gaps, "{count} keyword", "{count} keywords") }), s.readOn && t("read {value1}", { value1: s.readOn })]}
      actions={<>{read.result ? <span className="px-1 text-body-regular text-text-secondary">{tn(read.result.reading, "Reading {count} site · ready in {value2}, keeps going if you leave", "Reading {count} sites · ready in {value2}, keeps going if you leave", { value2: read.result.readyIn })}</span> : <button type="button" className={primary} onClick={() => { void read.run({}); }}>{t("Read them now")}{pricePart(s.readPrice)}</button>}<Quiet onClick={() => openArtifact("comp-rankings")}>{t("Compare rankings")}</Quiet><Quiet onClick={() => { setView(undefined); window.dispatchEvent(new CustomEvent("agent-search:gaps")); }}>{t("Find their keyword gaps")}</Quiet>{asTable && <Quiet onClick={() => setAsTable(false)}>{t("Show as cards")}</Quiet>}</>} />
    {asTable ? box(specOf({ summary: s.table, rows: s.tableRows }, { onRecord: (r) => openArtifact(`thing:${r.id}`), addMany: { noun: ["competitor", "competitors"], column: "name", suggestions: ["linksquares.com", "docusign.com", "conga.com"] } })) : <EntityCards items={items} noun={["competitor", "competitors"]} onOpen={(e) => openArtifact(`thing:${e.id}`)} onTable={() => setAsTable(true)} />}
  </>;
}

function RankingsFocus() {
  const q = useView("search.rankings");
  return <Loaded q={q}>{(d) => <RankingsBody d={d} />}</Loaded>;
}
function RankingsBody({ d }: { d: SearchRankingsView }) {
  const s = d.summary;
  const { openArtifact } = useFrame();
  // Nothing measured yet ("-0 · 0% · 0 of 0 · 0.0 · week of —"): say what fills it, then the keywords
  // table to add some. A company that has numbers sees them.
  if (s.connected === false && !s.ranking) return (
    <div className="flex flex-col gap-4">
      <EmptyState icon={RiBarChart2Line} title={t("Connect Search Console to see your rankings")} hint={t("Clicks, positions and what moved each week, from Google. Track keywords below to follow where you rank.")}
        action={<button type="button" className={primary} onClick={() => openArtifact("connections")}>{t("Connect Search Console")}</button>} />
      {box(specOf({ summary: s.table, rows: d.rows }, { total: s.table.total, ...trackedExtras(s.suggestions) }))}
    </div>
  );
  return (
    <ResultsLayout
      stats={[
        { label: t("Clicks, last 4 weeks"), value: s.clicksMonth, change: s.clicksChange, spark: s.clicksSpark, vs: t("vs the 4 weeks before") },
        { label: t("On page one"), value: s.onPageOne, spark: s.onPageOneSpark },
        { label: t("Average position"), value: s.avgPosition, spark: s.avgSpark, vs: t("{value1} keywords that rank", { value1: s.ranking }) },
        { label: t("Moved this week"), value: s.moved },
      ]}
      chart={<ChartCard title={t("Clicks a week")} value={s.lastWeekClicks} caption={s.chartCaption} data={s.weeks} series={[{ key: "clicks", label: t("Clicks"), color: "blue" }]} className="h-[260px]" />}>
      {box(specOf({ summary: s.table, rows: d.rows }, { total: s.table.total, ...trackedExtras(s.suggestions) }))}
    </ResultsLayout>
  );
}

function AnswersFocus() {
  const q = useView("search.ai");
  return <Loaded q={q}>{(d) => <AnswersBody d={d} />}</Loaded>;
}
function AnswersBody({ d }: { d: SearchAiView }) {
  const s = d.summary;
  const { openArtifact } = useFrame();
  return (<>
    {/* Adding prompts is one click from the view: paste, CSV or suggestions. */}
    <div className="flex flex-wrap items-center gap-1 pb-3"><button type="button" className={primary} onClick={() => openArtifact("prompts:add")}>{t("Add prompts")}</button></div>
    <ResultsLayout
      stats={[
        { label: t("Answers that name you"), value: s.named, change: s.namedChange, suffix: "", spark: s.namedSpark, vs: t("vs last week") },
        ...s.engines.map((e) => ({ label: e.label, value: e.value, change: e.change, suffix: "", spark: e.spark })),
      ]}
      chart={<ChartCard title={t("Answers that name you, each week")} value={s.nowTotal} caption={s.chartCaption} data={s.weeks} series={[{ key: "gemini", label: "Gemini", color: "blue" }, { key: "chatgpt", label: "ChatGPT", color: "sky" }, { key: "overview", label: t("AI Overview"), color: "indigo" }]} className="h-[260px]" />}>
      {box(specOf({ summary: s.table, rows: d.rows }, promptsExtras(s.table.topics, s.suggestions)))}
    </ResultsLayout>
  </>);
}

function PagesFocus() {
  const q = useView("search.pages");
  return <Loaded q={q}>{(d) => <PagesBody d={d} />}</Loaded>;
}
function PagesBody({ d }: { d: SearchPagesView }) {
  const ws = useStore();
  const { openArtifact: openPage } = useFrame();
  // A row opens that page when it's one of yours (refresh, draft), else the content audit.
  const openRow = (url: string) => { const p = ws.pages.find((x) => x.url && url.endsWith(x.url.replace(/^https?:\/\/[^/]+/, ""))); openPage(p ? `page:${p.id}` : "content-audit"); };
  const s = d.summary;
  return <>
    <ViewFocus facts={[s.pages, t("{value1} to optimize", { value1: s.toOptimize }), t("average Content Score {value1}", { value1: s.avgScore })]} />
    {box(specOf({ summary: s.table, rows: d.rows }, { total: s.table.total, ...auditExtras, onRecord: (r) => openRow(String(r.cells.url ?? "")) }))}
  </>;
}

function PlanFocus() {
  const q = useView("search.plan");
  return <Loaded q={q}>{(d) => <PlanBody d={d} />}</Loaded>;
}
function PlanBody({ d }: { d: SearchPlanView }) {
  const { openArtifact } = useFrame();
  const ws = useStore();
  const s = d.summary;
  // A row opens its page (brief, draft or review) when it has one, else the plan board.
  const open = (id: string, title: string) => { const t = title.toLowerCase(); const p = ws.pages.find((x) => x.id === id) ?? ws.pages.find((x) => x.keyword.toLowerCase() === t || t.startsWith(x.keyword.toLowerCase()) || t.includes(x.keyword.toLowerCase())); openArtifact(p ? `page:${p.id}` : "plan"); };
  return <>
    <ViewFocus facts={[s.planned, t("{value1} writing", { value1: s.writing }), t("{value1} waiting for you", { value1: s.yours }), s.nextDue && t("next due {value1}", { value1: s.nextDue })]}
      actions={<><button type="button" className={primary} onClick={() => openArtifact("plan")}>{t("Open the board")}</button><Quiet onClick={() => openArtifact("ideas")}>{t("See ideas")}</Quiet></>} />
    {box(specOf({ summary: s.table, rows: d.rows }, { onRecord: (r) => open(r.id, String(r.cells.title ?? "")) }))}
  </>;
}

// One request: the same schedules list SchedulesView shows (frame.schedules for Search), its counts in the summary.
const SEARCH_AGENT_NAME = msg("Search & AI answers");
function SchedulesFocus() {
  const q = useView("frame.schedules", { agent: SEARCH_AGENT_NAME });
  return <Loaded q={q}>{(d) => <SchedulesBody total={d.summary.total} on={d.summary.on} />}</Loaded>;
}
function SchedulesBody({ total, on }: { total: number; on: number }) {
  return <>
    <ViewFocus facts={[tn(total, "{count} schedule", "{count} schedules"), t("{on} on", { on }), t("click one to change it")]} />
    <SchedulesView agent="Search & AI answers" />
  </>;
}

addViews("search", [
  { id: "competitors", label: msg("Competitors"), open: "competitors", contract: "search.competitors", icon: RiFocus3Line, placeholder: msg("Ask about your competitors…"), render: () => <CompetitorsFocus /> },
  { id: "rankings", label: msg("Rankings"), open: "rankings", contract: "search.rankings", icon: RiBarChart2Line, placeholder: msg("Ask about your rankings…"), render: () => <RankingsFocus /> },
  { id: "ai-answers", label: msg("AI answers"), open: "ai", contract: "search.ai", icon: RiSparkling2Line, placeholder: msg("Ask about AI answers…"), render: () => <AnswersFocus /> },
  { id: "plan", label: msg("Plan"), open: "plan", contract: "search.plan", icon: RiCalendarLine, placeholder: msg("Ask about the plan…"), render: () => <PlanFocus /> },
  { id: "pages", label: msg("Pages"), open: "content-audit", contract: "search.pages", icon: RiFileTextLineV, placeholder: msg("Ask about your pages…"), render: () => <PagesFocus /> },
  { id: "schedules", label: msg("Schedules"), open: "schedules:Search & AI answers", contract: "frame.schedules", icon: RiTimeLine, count: () => peekView("frame.schedules", { agent: SEARCH_AGENT_NAME })?.summary.total || undefined, placeholder: msg("Ask about schedules…"), render: () => <SchedulesFocus /> },
]);

// Typing where you want to go takes you there: the chat, Help and ⌘K all route through these.
addIntents([
  { id: "search:view:competitors", label: msg("Competitors"), agent: "search", sub: msg("Search view"), phrases: ["competitors", "my competitors", "show competitors", "open competitors", "show me competitors"], go: () => goView("search", "competitors"), howTo: [msg("Click Search & AI answers at the top of the chat › Competitors.")] },
  { id: "search:view:rankings", label: msg("Rankings"), agent: "search", sub: msg("Search view"), phrases: ["rankings", "show rankings", "my rankings", "where do we rank", "positions"], go: () => goView("search", "rankings"), howTo: [msg("Click Search & AI answers at the top of the chat › Rankings.")] },
  { id: "search:view:ai", label: msg("AI answers"), agent: "search", sub: msg("Search view"), phrases: ["ai answers", "my ai answers", "show ai answers", "are we in chatgpt"], go: () => goView("search", "ai-answers"), howTo: [msg("Click Search & AI answers at the top of the chat › AI answers.")] },
  { id: "search:view:schedules", label: msg("Search schedules"), agent: "search", sub: msg("Search view"), phrases: ["schedules", "my schedules", "show schedules", "what runs by itself"], go: () => goView("search", "schedules"), howTo: [msg("Click Search & AI answers at the top of the chat › Schedules.")] },
  { id: "search:view:plan", label: msg("The plan"), agent: "search", sub: msg("Search view"), phrases: ["the plan", "plan", "show the plan", "content plan", "what gets written"], go: () => goView("search", "plan"), howTo: [msg("Click Search & AI answers at the top of the chat › Plan.")] },
  { id: "search:view:pages", label: msg("Pages"), agent: "search", sub: msg("Search view"), phrases: ["pages", "my pages", "show pages", "site pages"], go: () => goView("search", "pages"), howTo: [msg("Click Search & AI answers at the top of the chat › Pages.")] },
  { id: "search:view:tools", label: msg("Search tools"), agent: "search", sub: msg("Tools"), phrases: ["tools", "search tools", "show tools"], go: () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "flows:tools" })), howTo: [msg("Click Search & AI answers at the top of the chat › Tools….")] },
]);

// A typed ask per watched competitor ("ironclad", "juro.com ads"): the names come from the Library index, which every
// page loads, so they work from any agent without a hard-coded list.
void preloadArea("frame").then(() => {
  addIntents((peekView("frame.library")?.summary.competitors ?? []).flatMap(({ name, domain }) => {
    const n = name.toLowerCase();
    // "Ironclad ads" opens the Ads tab, not the Overview.
    const tab = (textValue: string, label: string, phrases: string[]) => ({ id: `search:thing:${domain}:${textValue}`, label: t("{name} {label}", { name, label }), agent: "search", sub: t("Competitor"), phrases, go: go(`thing:${domain}:${textValue}`) });
    return [
      { id: `search:thing:${domain}`, label: t("{name} deep dive", { name }), agent: "search", sub: t("Competitor"), phrases: [n, domain, `open ${n}`], go: go(`thing:${domain}`) },
      tab("ads", t("ads"), [`${n} ads`, `${domain} ads`]), tab("keywords", t("keywords"), [`${n} keywords`]), tab("backlinks", t("backlinks"), [`backlinks for ${domain}`, `backlinks for ${n}`]),
      tab("changes", t("changes"), [`${n} changes`]), tab("ai", t("AI answers"), [`${n} ai answers`]),
    ];
  }));
});

// Typed asks the click-path audit found going to the wrong place: the draft waiting for review, a
// brief, publishing, the plan board, ideas, outreach, repurpose and the week's moves each open where that job is.
const pageIn = (states: string[], words?: string) => {
  const pages = peekView("search.workspace")?.summary.pages ?? [];
  const w = (words ?? "").toLowerCase();
  // Named in the ask ("the brief for clause library"): that page, whatever step it's at; else the first at these steps.
  return (w ? pages.find((p) => w.includes(p.keyword.toLowerCase())) : undefined) ?? pages.find((p) => states.includes(p.state));
};
const openPage = (states: string[]) => (said?: string) => { const p = pageIn(states, said); window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: p ? `page:${p.id}` : "plan" })); };
addIntents([
  { id: "search:review-draft", label: msg("Review the draft"), agent: "search", sub: msg("The draft waiting for you"), phrases: ["review the draft", "open the draft", "the draft", "request changes on the draft", "share the draft for comments", "share the draft", "content score", "edit the draft"], go: openPage(["review", "changes"]), howTo: [msg("On Search's home, press Review the draft (or open the plan and click the page)."), msg("Read it with its Content Score, ask for changes in plain words, share it for comments, then approve.")] },
  { id: "search:open-brief", label: msg("Open the brief"), agent: "search", sub: msg("A page's brief and outline"), phrases: ["open the brief", "the brief", "approve the outline", "open the brief for clause library"], go: openPage(["outline", "researching", "queued"]), howTo: [msg("Open the plan and click the page whose brief you want."), msg("Check the top 10 and the outline, then approve it.")] },
  { id: "search:publish", label: msg("Publish a page"), agent: "search", sub: msg("An approved page"), phrases: ["publish it", "publish the page", "publish"], go: openPage(["approved"]), howTo: [msg("Open the approved page from the plan."), msg("Pick where it goes (your site, a PR, a download) and publish.")] },
  { id: "search:plan-board", label: msg("Plan board"), agent: "search", sub: msg("The plan as a board"), phrases: ["show the plan as a board", "plan board", "board"], go: () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "plan" })), howTo: [msg("Open the plan (Plan › Open the board), then Board at the top right.")] },
  { id: "search:ideas", label: msg("Keyword ideas"), agent: "search", sub: msg("Ideas to add to the plan"), phrases: ["add these ideas to the plan", "add ideas to the plan", "ideas", "what should i write next"], go: () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "ideas" })), howTo: [msg("Open the ideas, tick the ones you want, press Add to plan.")] },
  { id: "search:outreach", label: msg("Link outreach"), agent: "search", sub: msg("Sites to ask for a link"), phrases: ["link outreach", "outreach", "backlink outreach"], go: () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "ideas" })), howTo: [msg("Open the ideas, then the Outreach tab: sites that link to competitors, not you.")] },
  { id: "search:moves", label: msg("Biggest moves"), agent: "search", sub: msg("Rankings · this week"), phrases: ["biggest moves this week", "biggest moves", "what moved", "how are rankings"], go: () => goView("search", "rankings"), howTo: [msg("Open Rankings: moved this week, clicks and page one.")] },
  { id: "search:repurpose-last", label: msg("Repurpose my last article"), agent: "search", sub: msg("A published page into posts"), phrases: ["repurpose my last article", "repurpose the last article", "turn my article into posts"], go: () => { const p = pageIn(["published"]); window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: p ? `repurpose:${p.id}` : "plan" })); }, howTo: [msg("Open a published page, press Repurpose, pick the formats.")] },
]);

// Prompts and AI readiness asks that ended in "Did you mean".
addIntents([
  { id: "search:add-prompts", label: msg("Add prompts"), agent: "search", sub: msg("AI answers › Add prompts"), phrases: ["add a prompt", "add many prompts", "add prompts", "track a question"], go: go("prompts:add"), howTo: [msg("Open AI answers › Add prompts."), msg("Paste them, upload a CSV or pick suggestions; new ones show before anything is added.")] },
  { id: "search:fanout", label: msg("Searches the AI ran"), agent: "search", sub: msg("A prompt's page"), phrases: ["searches ai ran", "what did the ai search", "fanout", "volatility"], go: go("prompt:q1:fanout"), howTo: [msg("Open AI answers, click a prompt, then Searches it ran.")] },
  { id: "search:ai-readiness", label: msg("Can AI read my site"), agent: "search", sub: msg("AI readiness"), phrases: ["can ai read my site", "ai readiness", "is my site ready for ai", "llms.txt"], go: go("aisite"), howTo: [msg("Open Flows › AI answers check › AI readiness: which AI bots can read your site and what to fix.")] },
]);

// "Write a brief from that AI answer": Write an article, its keyword from the prompt on screen (or the AI answers
// view's first prompt that names you nowhere), so the brief starts from what buyers ask the AI.
addIntents([{ id: "search:brief-from-answer", label: msg("Write a brief from an AI answer"), agent: "search", sub: msg("Write an article"), phrases: ["write a brief from that ai answer", "write a brief from this ai answer", "brief from the ai answer", "write a brief from that answer"],
  go: () => {
    const rows = peekView("search.ai")?.rows ?? [];
    const nowhere = rows.find((r) => ["chatgpt", "gemini", "overview"].every((k) => /Not named/.test(String(r.cells[k] ?? ""))));
    const keyword = (lastPromptTopic ?? String((nowhere ?? rows[0])?.cells.topic ?? "")).toLowerCase();
    window.dispatchEvent(new CustomEvent("agent-search:write", { detail: keyword }));
  },
  howTo: [msg("Open AI answers and click a prompt."), msg("Type “write a brief from that AI answer”: Write an article starts with that topic as the keyword.")] }]);
