"use client";
import { t, msg, tn } from "@/lib/i18n";
// Newsletter's header-switcher views: Issues, Plan and Subscribers
// are tables sized to their rows; Results is the analytics view (stat cards, a chart, the table). Each starts with one
// quiet line of facts worked out from the rows below it, and one primary action.
import { RiBarChart2Line, RiFileList3Line, RiGroupLine, RiListCheck2 } from "@remixicon/react";
import type { ReactNode } from "react";
import { addIntents, addViews, ChartCard, ClayTable, goView, Loaded, peekView, ResultsLayout, routeAsk, useFrame, useView, ViewFocus, type TableSpec } from "@/components/agent-ui/kit";
import type { NewsletterIssueView, NewsletterIssuesView, NewsletterSentIssue, NewsletterSubscribersView } from "@/contracts/newsletter";
import { col, runFlow, table } from "../../linkedin/_shared/patterns";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveNlView } from "./live-resolve";

const KEY = "newsletter";
const primary = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-3.5 text-body-medium text-white max-lg:h-11";
const quiet = "inline-flex min-h-11 cursor-pointer items-center rounded-lg px-2.5 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-8";
const Primary = ({ children, onClick }: { children: ReactNode; onClick: () => void }) => <button type="button" className={primary} onClick={onClick}>{children}</button>;
const Quiet = ({ children, onClick }: { children: ReactNode; onClick: () => void }) => <button type="button" className={quiet} onClick={onClick}>{children}</button>;
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
const fmt = (x: number) => x.toLocaleString("en-US");
function IssuesView() {
  return <Loaded q={useView("newsletter.issues")}>{(d) => <IssuesBody d={d} />}</Loaded>;
}
function IssuesBody({ d }: { d: NewsletterIssuesView }) {
  const { openArtifact } = useFrame();
  const s = d.summary, NEXT = s.next;
  const spec = table(t("Issues"), [t("issue"), t("issues")], [col("n", "#", "number", 60, true), col("t", t("Subject"), "text", 300), col("d", t("Sent"), "text", 110), col("to", t("Sent to"), "number", 100, true), col("clicks", t("Clicks"), "number", 90, true), col("rate", t("Click rate"), "number", 100, true)],
    [{ n: NEXT.n, t: NEXT.t, d: `${NEXT.d} (planned)`, to: "—", clicks: "—", rate: "—" }, ...d.rows.map((x) => ({ n: x.n, t: x.t, d: x.d, to: fmt(x.to), clicks: x.clicks, rate: x.rate }))],
    { onRecord: (r) => openArtifact(String(r.cells.n ?? "") === String(NEXT.n) ? "issue" : "report") });
  return <>
    <ViewFocus facts={[t("{value1} sent", { value1: tn(s.sent, "{count} issue", "{count} issues") }), t("average click rate {value1}%", { value1: s.avgRate }), t("#{value1} planned for {value2}", { value1: NEXT.n, value2: NEXT.d })]}
      actions={<><Primary onClick={() => openArtifact("issue")}>{t("Open issue #{value1}", { value1: NEXT.n })}</Primary><Quiet onClick={() => goView(KEY, "results")}>{t("How the last issue did")}</Quiet></>} />
    {box(spec)}
  </>;
}

function PlanView() {
  return <Loaded q={useView("newsletter.issue")}>{(d) => <PlanBody d={d} />}</Loaded>;
}
function PlanBody({ d }: { d: NewsletterIssueView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Issue #{value1} plan", { value1: s.next.n }), [t("item"), t("items")], [col("t", t("Item"), "text", 340), col("src", t("From"), "text", 260), col("in", t("In the issue"), "pick", 120)],
    d.rows.map((i) => ({ t: i.t, src: i.src, in: i.lead ? t("Lead") : i.on ? t("Yes") : t("No") })), { onRecord: () => openArtifact("plan") });
  return <>
    <ViewFocus facts={[t("Issue #{value1} · {value2}", { value1: s.next.n, value2: s.nl.next }), t("{value1} of {value2} in", { value1: s.itemsIn, value2: tn(s.itemsTotal, "{count} item", "{count} items") }), s.lead && `lead: ${s.lead}`]}
      actions={<><Primary onClick={() => openArtifact("plan")}>{t("Open the plan")}</Primary><Quiet onClick={runFlow(KEY, "plan")}>{t("Plan it again")}</Quiet></>} />
    {box(spec)}
  </>;
}

function SubscribersView() {
  return <Loaded q={useView("newsletter.subscribers")}>{(d) => <SubscribersBody d={d} />}</Loaded>;
}
function SubscribersBody({ d }: { d: NewsletterSubscribersView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Subscribers"), [t("segment"), t("segments")], [col("seg", t("Segment"), "text", 220), col("n", t("Subscribers"), "number", 130, true), col("rule", t("Who"), "text", 220)],
    d.rows.map((x) => ({ seg: x.seg, n: fmt(x.n), rule: x.rule })), { onRecord: () => openArtifact("subscribers") });
  return <>
    <ViewFocus facts={[t("{value1} subscribers", { value1: fmt(s.total) }), t("+{value1} this month", { value1: s.added }), `${tn(s.segments, "{count} segment", "{count} segments")}`, t("in {value1}", { value1: s.tool })]}
      actions={<Primary onClick={() => openArtifact("subscribers")}>{t("Open subscribers")}</Primary>} />
    {box(spec)}
  </>;
}

function ResultsView() {
  return <Loaded q={useView("newsletter.results")}>{(d) => {
    const s = d.summary, last = s.last, prev = s.prev;
    const issues = [...d.rows].reverse();
    const rate = (x: NewsletterSentIssue) => Number(x.rate.replace("%", ""));
    const spec = table(t("Issue results"), [t("issue"), t("issues")], [col("n", "#", "number", 60, true), col("t", t("Subject"), "text", 300), col("d", t("Sent"), "text", 90), col("to", t("Sent to"), "number", 100, true), col("clicks", t("Clicks"), "number", 90, true), col("rate", t("Click rate"), "number", 100, true)],
      d.rows.map((x) => ({ n: x.n, t: x.t, d: x.d, to: fmt(x.to), clicks: x.clicks, rate: x.rate })));
    return (
      <ResultsLayout
        stats={[
          { label: t("Subscribers"), value: fmt(s.subscribers), change: s.subscribersChange, spark: s.months.map(([, n]) => n), vs: t("vs last month") },
          { label: t("Clicks, issue #{value1}", { value1: last.n }), value: fmt(last.clicks), change: s.clicksChange, suffix: "", spark: issues.map((x) => x.clicks), vs: t("vs issue #{value1}", { value1: prev.n }) },
          { label: t("Click rate, issue #{value1}", { value1: last.n }), value: last.rate, change: s.rateChange, suffix: " pts", spark: issues.map(rate), vs: t("vs issue #{value1}", { value1: prev.n }) },
        ]}
        chart={<ChartCard title={t("Clicks an issue")} value={fmt(last.clicks)} caption={t("Last {value1} issues · from {value2}", { value1: issues.length, value2: s.tool })} data={issues.map((x) => ({ label: `#${x.n} ${x.d}`, clicks: x.clicks }))} series={[{ key: "clicks", label: t("Clicks"), color: "blue" }]} className="h-[260px]" />}>
        {box(spec)}
      </ResultsLayout>
    );
  }}</Loaded>;
}

addViews(KEY, [
  { id: "issues", label: msg("Issues"), open: "issues", contract: "newsletter.issues", icon: RiFileList3Line, count: () => (liveCompany() ? undefined : peekView("newsletter.issues")?.summary.total), placeholder: msg("Ask about your issues…"), render: () => (liveCompany() ? liveNlView("issues") : <IssuesView />) },
  { id: "plan", label: msg("Plan"), open: "plan", contract: "newsletter.issue", icon: RiListCheck2, placeholder: msg("Ask about the plan…"), render: () => (liveCompany() ? liveNlView("plan") : <PlanView />) },
  { id: "subscribers", label: msg("Subscribers"), open: "subscribers", contract: "newsletter.subscribers", icon: RiGroupLine, placeholder: msg("Ask about subscribers…"), render: () => (liveCompany() ? liveNlView("subscribers") : <SubscribersView />) },
  { id: "results", label: msg("Results"), open: "report", contract: "newsletter.results", icon: RiBarChart2Line, placeholder: msg("Ask about your results…"), render: () => (liveCompany() ? liveNlView("results") : <ResultsView />) },
]);

const VIEW_ASKS: [string, string, string[]][] = [ // data-ok: typed-ask phrases (UI config)
  ["issues", msg("Issues"), ["issues", msg("my issues"), msg("show issues"), msg("past issues")]],
  ["plan", msg("Plan"), ["plan", msg("the plan"), msg("show the plan")]],
  ["subscribers", msg("Subscribers"), ["subscribers", msg("my subscribers"), msg("show subscribers")]],
  ["results", msg("Results"), ["results", msg("show results"), msg("my results")]],
];
addIntents(VIEW_ASKS.map(([id, label, phrases]) => ({ id: `${KEY}:view:${id}`, label, agent: KEY, sub: t("Newsletter › view"), phrases, go: () => goView(KEY, id) })));

/** A short ask that names a view ("subscribers", "the plan") opens it, before Newsletter's own words start a flow. */
export const isViewAsk = (text: string) => text.trim().split(/\s+/).length <= 3 && !!routeAsk(text, KEY).hit?.id.startsWith(`${KEY}:view:`);
