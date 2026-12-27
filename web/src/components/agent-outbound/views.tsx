"use client";
import { msg, t, tn } from "@/lib/i18n";
// Outbound's header-switcher views: Lists and Replies are tables
// (worked row by row), Campaigns are cards (things you run and watch), Results is the results layout (stat cards,
// a chart, the breakdown). Every number in a view's line comes from what that view shows.
import { Skeleton } from "@/components/agent-frame/ui";
import { RiBarChartBoxLine, RiChatSmile2Line, RiFolder3Line, RiMailSendLine, RiCalendarLine, RiChat3Line, RiFileEditLine, RiGroupLine, RiPlayList2Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { addIntents, addViews, ChartCard, ClayTable, EntityCards, goView, Loaded, peekView, ResultsLayout, useFrame, useView, ViewFocus, type Entity, type TableSpec, type TCol, type TRow } from "@/components/agent-ui/kit";
import type { CampaignRow, ObCampaignsView, ObListsView, ObRepliesView, ObResultsView } from "@/contracts/outbound";
import { liveOutboundArtifact } from "./live-resolve";

const flow = (id: string) => window.dispatchEvent(new CustomEvent("agent-outbound:flow", { detail: id }));
const textValue = (id: string, label: string, kind: TCol["kind"] = "text", width = 160, num = false): TCol => ({ id, label, kind, width, num });
function table(name: string, noun: [string, string], cols: TCol[], rows: Record<string, string | number>[], extra: Partial<TableSpec> = {}): TableSpec {
  const r: TRow[] = rows.map((x, i) => ({ id: String(x.id ?? `r${i + 1}`), cells: Object.fromEntries(Object.entries(x).filter(([k]) => k !== "id").map(([k, v]) => [k, String(v)])) }));
  return { name, noun, total: r.length, columns: cols, rows: r, views: [{ id: "all", label: t("All {value}", { value: noun[1] }) }], title: (row) => ({ title: String(row.cells[cols[0]!.id] ?? "") }), ...extra };
}
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11";
const Primary = ({ children, onClick, price }: { children: ReactNode; onClick: () => void; price?: string }) =>
  <button type="button" className={`${btn} bg-linear-to-b from-accent-500 to-accent-600 text-white`} onClick={onClick}>{children}{price && <span className="text-[12px] font-normal opacity-80 tabular-nums">{price}</span>}</button>;
const Quiet = ({ children, onClick }: { children: ReactNode; onClick: () => void }) =>
  <button type="button" onClick={onClick} className="inline-flex min-h-11 cursor-pointer items-center rounded-lg px-2.5 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-8">{children}</button>;

/* ------------------------------------------------------------------ Lists (table) */

const listArtifact = (id: string) => (id === "carriers" ? "list:carriers" : id === "webinar" ? "list:huge" : "list");
function ListsFocus() {
  return <Loaded q={useView("outbound.lists")} skeleton={<Skeleton rows={4} />}>{(d) => <ListsBody d={d} />}</Loaded>;
}
function ListsBody({ d }: { d: ObListsView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Lists"), ["list", "lists"], [textValue("name", t("List"), "text", 240), textValue("people", t("People"), "number", 90, true), textValue("cols", t("Columns"), "number", 90, true), textValue("from", t("From"), "text", 130), textValue("owner", t("Owner"), "person", 100), textValue("last", t("Last run"), "date", 110), textValue("spent", t("Spent"), "text", 80, true)],
    d.rows.map((l) => ({ id: l.id, name: l.name, people: l.rows.toLocaleString("en-US"), cols: l.cols, from: l.from ?? "Hand-built", owner: l.owner ?? "", last: l.lastRun, spent: l.spent })),
    { onRecord: (r) => openArtifact(listArtifact(r.id)) });
  return <>
    <ViewFocus facts={[tn(s.lists, "{count} list", "{count} lists"), `${tn(s.people, "{count} person", "{count} people")}`, t("{value1} kept up to date by a play or source", { value1: s.kept })]}
      actions={<><Primary onClick={() => flow("find")}>{t("Find leads")}</Primary><Quiet onClick={() => flow("import")}>{t("Import a list")}</Quiet></>} />
    {box(spec)}
  </>;
}

/* ------------------------------------------------------------------ Campaigns (cards) */

type Campaign = Entity & { art: string; emailed: number; positive: number; waiting: number };
/** A campaign's card: what it shows comes from the Campaigns response (numbers worked out by the data side). */
function campaignEntity(c: CampaignRow): Campaign {
  const base = { id: c.id, name: c.name, sub: c.sub, on: c.on, art: c.art, emailed: c.emailed, positive: c.positive, waiting: c.waiting };
  if (c.id === "carriers-q1") {
    const [a, b] = c.versions ?? [];
    return { ...base, mark: <Mark icon={RiMailSendLine} />, facts: [
      { icon: RiMailSendLine, label: t("Emailed"), text: tn(c.emailed, "{count} person", "{count} people") },
      { icon: RiChat3Line, label: t("Replies"), text: t("{replyRate} · {positive} positive", { replyRate: c.replyRate, positive: c.positive }) },
      { icon: RiCalendarLine, label: t("Meetings"), text: t("{held} held · {booked} booked", { held: c.held, booked: c.booked }) },
      { icon: RiFileEditLine, label: t("Versions"), text: t("A {reply} vs B {reply2} reply", { reply: a?.reply, reply2: b?.reply }) },
    ] };
  }
  if (c.id === "legal-q1") return { ...base, mark: <Mark icon={RiFileEditLine} />, facts: [
    { icon: RiFileEditLine, label: t("Drafts"), text: t("{drafts} written · {ready} ready, {red} need a fix", { drafts: c.drafts, ready: c.ready, red: c.red }) },
    { icon: RiMailSendLine, label: t("Sending"), text: t("waits for your approval") },
    { icon: RiGroupLine, label: t("List"), text: tn(c.listPeople!, "{count} person", "{count} people") },
  ] };
  return { ...base, mark: <Mark icon={RiPlayList2Line} />, facts: [
    { icon: RiPlayList2Line, label: t("Last run"), text: c.last ?? "" },
    { icon: RiFileEditLine, label: t("To review"), text: tn(c.review ?? 0, "{count} email", "{count} emails") },
    { icon: RiFolder3Line, label: t("List"), text: t("{listName} · {listPeople} people", { listName: c.listName, listPeople: c.listPeople }) },
  ] };
}
function Mark({ icon: I }: { icon: typeof RiMailSendLine }) {
  return <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-background-secondary-default ring-1 ring-inset ring-black/5"><I className="size-5 text-foreground-icon-secondary" aria-hidden /></span>;
}
function CampaignsFocus() {
  return <Loaded q={useView("outbound.campaigns")} skeleton={<Skeleton rows={4} />}>{(d) => <CampaignsBody d={d} />}</Loaded>;
}
function CampaignsBody({ d }: { d: ObCampaignsView }) {
  const { openArtifact } = useFrame();
  const [asTable, setAsTable] = useState(false);
  const s = d.summary;
  // Each card's ⋯ has Edit: the campaign editor (steps, offer A/B, spintax), #4.
  const items = d.rows.map(campaignEntity).map((c) => ({ ...c, menu: [{ label: t("Edit campaign"), onSelect: () => openArtifact("campaign") }] }));
  const spec = table(t("Campaigns"), ["campaign", "campaigns"], [textValue("name", t("Campaign"), "text", 220), textValue("sub", t("What"), "text", 220), textValue("emailed", t("Emailed"), "number", 90, true), textValue("positive", t("Positive replies"), "number", 130, true), textValue("waiting", t("Waiting for you"), "number", 130, true)],
    items.map((c) => ({ id: c.id, name: c.name, sub: c.sub ?? "", emailed: c.emailed, positive: c.positive, waiting: c.waiting })), { onRecord: (r) => openArtifact(items.find((c) => c.id === r.id)!.art) });
  return <>
    <ViewFocus facts={[tn(s.campaigns, "{count} campaign", "{count} campaigns"), t("{value1} emailed", { value1: tn(s.emailed, "{count} person", "{count} people") }), t("{value1} positive replies", { value1: s.positive }), t("{value1} emails waiting for you", { value1: s.waiting })]}
      actions={<><Primary onClick={() => openArtifact("drafts")}>{t("Review drafts")}</Primary><Quiet onClick={() => flow("campaign")}>{t("Write a campaign")}</Quiet>{asTable && <Quiet onClick={() => setAsTable(false)}>{t("Show as cards")}</Quiet>}</>} />
    {asTable ? box(spec) : <EntityCards items={items} noun={["campaign", "campaigns"]} switchLabel="Sending" onOpen={(e) => openArtifact(items.find((c) => c.id === e.id)!.art)} onTable={() => setAsTable(true)} />}
  </>;
}

/* ------------------------------------------------------------------ Replies (table) */

function RepliesFocus() {
  return <Loaded q={useView("outbound.replies")} skeleton={<Skeleton rows={4} />}>{(d) => <RepliesBody d={d} />}</Loaded>;
}
function RepliesBody({ d }: { d: ObRepliesView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Replies"), ["reply", "replies"], [textValue("name", t("Person"), "person", 160), textValue("company", t("Company"), "text", 170), textValue("intent", t("Intent"), "pick", 120), textValue("age", t("Waiting"), "text", 90), textValue("owner", t("Owner"), "person", 100), textValue("text", t("Reply"), "text", 360)],
    d.rows.map((r) => ({ id: r.id, name: r.name, company: r.company, intent: r.intent, age: r.age, owner: r.owner ?? "", text: r.text })),
    { onRecord: () => openArtifact("replies"), views: [{ id: "all", label: t("All replies") }, { id: "hot", label: t("Interested"), test: (r) => ["Interested", "Meeting", "More info"].includes(String(r.cells.intent ?? "")) }] });
  const first = s.firstInterested;
  return <>
    <ViewFocus facts={[tn(s.total, "{count} reply", "{count} replies"), first && t("{value1} interested, waiting {value2}", { value1: s.interested, value2: first.age }), s.moreInfo > 0 && t("{value1} asking for more info", { value1: s.moreInfo })]}
      actions={<>{first && <Primary onClick={() => openArtifact("replies")}>{t("Answer {value1}", { value1: first.name })}</Primary>}<Quiet onClick={() => openArtifact("meetings")}>{t("Meetings")}</Quiet></>} />
    {box(spec)}
  </>;
}

/* ------------------------------------------------------------------ Results (stat cards, chart, breakdown) */

function ResultsFocus() {
  return <Loaded q={useView("outbound.results")} skeleton={<Skeleton rows={4} />}>{(d) => <ResultsBody d={d} />}</Loaded>;
}
function ResultsBody({ d }: { d: ObResultsView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Results by segment"), ["segment", "segments"], [textValue("name", t("Segment"), "text", 200), textValue("sent", t("Emailed"), "number", 90, true), textValue("reply", t("Reply rate"), "text", 100, true), textValue("pos", t("Positive"), "number", 90, true), textValue("ppl", t("People per lead"), "number", 130, true), textValue("meet", t("Meetings"), "number", 90, true), textValue("note", t("Note"), "text", 180)],
    d.rows.map((x) => ({ name: x.name, sent: x.sent, reply: x.reply, pos: x.pos, ppl: x.ppl || "—", meet: x.meet, note: x.paused ?? "" })));
  return <>
    <ViewFocus facts={[t("Fix first: {value1}", { value1: s.fix.title.toLowerCase() }), s.fix.line]} actions={<><Primary onClick={() => flow("results")}>{s.fix.action}</Primary><Quiet onClick={() => openArtifact("sending")}>{t("Sending health")}</Quiet></>} />
    <ResultsLayout
      stats={[
        { label: t("Emailed"), value: s.sent.toLocaleString("en-US"), change: s.sentChange, spark: s.cumulativeSent, vs: "this week vs last" },
        { label: t("Reply rate"), value: s.replyRate, change: s.replyRateChange, suffix: " pts", spark: s.weeklyReplyRate, vs: "this week vs last" },
        { label: t("Positive replies"), value: s.positive, vs: t("{value1} people per lead", { value1: s.peoplePerLead }) },
        { label: t("Meetings"), value: s.meetings, vs: t("{value1} more booked", { value1: s.upcomingMeetings }) },
      ]}
      chart={<ChartCard title={t("Replies a week")} value={String(s.lastWeekReplies)} caption={t("{value1} replies from {value2} emailed", { value1: s.replies, value2: s.sent.toLocaleString("en-US") })} data={s.weeks.map((w) => ({ label: w.w, replies: w.rep }))} series={[{ key: "replies", label: t("Replies"), color: "blue" }]} className="h-[240px] max-lg:h-[320px]" />}>
      {box(spec)}
    </ResultsLayout>
  </>;
}

/* ------------------------------------------------------------------ register */

/** A signed-in company's own panel for a view (live-resolve.tsx), else the view's builder output. */
const own = (id: string, demo: () => ReactNode) => () => liveOutboundArtifact(id)?.content ?? demo();

addViews("outbound", [
  { id: "lists", label: msg("Lists"), open: "lists", contract: "outbound.lists", icon: RiFolder3Line, count: () => peekView("outbound.lists")?.summary.lists, placeholder: msg("Ask about your lists…"), render: own("lists", () => <ListsFocus />) },
  // "Plays", the word its own page, ABM and the sidebar use (the tab said Campaigns, the page Plays).
  // The id stays "campaigns" so saved links keep working.
  { id: "campaigns", label: msg("Plays"), open: "campaign", contract: "outbound.campaigns", icon: RiMailSendLine, placeholder: msg("Ask about your plays…"), render: own("plays", () => <CampaignsFocus />) },
  { id: "replies", label: msg("Replies"), open: "replies", contract: "outbound.replies", icon: RiChatSmile2Line, count: () => peekView("outbound.replies")?.summary.total, placeholder: msg("Ask about replies…"), render: own("replies", () => <RepliesFocus />) },
  { id: "results", label: msg("Results"), open: "results", contract: "outbound.results", icon: RiBarChartBoxLine, placeholder: msg("Ask about results…"), render: own("results", () => <ResultsFocus />) },
]);
addIntents([
  { id: "outbound:view:lists", label: msg("Lists"), agent: "outbound", sub: msg("Outbound › Lists"), phrases: ["lists", "show my lists", "all lists"], go: () => goView("outbound", "lists") },
  { id: "outbound:view:campaigns", label: msg("Plays"), agent: "outbound", sub: msg("Outbound › Plays"), phrases: ["plays", "my plays", "campaigns", "my campaigns", "show campaigns"], go: () => goView("outbound", "campaigns") },
  { id: "outbound:view:replies", label: msg("Replies"), agent: "outbound", sub: msg("Outbound › Replies"), phrases: ["replies", "show replies", "my replies"], go: () => goView("outbound", "replies") },
  { id: "outbound:view:results", label: msg("Results"), agent: "outbound", sub: msg("Outbound › Results"), phrases: ["results", "show results", "outbound results"], go: () => goView("outbound", "results") },
]);
