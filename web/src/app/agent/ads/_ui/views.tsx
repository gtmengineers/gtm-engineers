"use client";
import { t, msg, tn } from "@/lib/i18n";

// Ads' header-switcher views: Campaigns are things you manage, so cards
// (platform logo, status, spend, leads, last change, on/off; "Compare in a table" one click away); the keyword plan is
// worked row by row, so the shared table; Results is the analytics view (stat cards, a chart, the breakdown table).
// Every number in a view's line comes from what that view shows.
import { RiBarChart2Line, RiCursorLine, RiHistoryLine, RiKey2Line, RiMegaphoneLine, RiMoneyDollarCircleLine, RiPauseCircleLine, RiUserFollowLine } from "@remixicon/react";
import { useState } from "react";
import {
  addIntents, addViews, ChartCard, ClayTable, EntityCards, goView, Loaded, peekView, ResultsLayout, ToolLogoMark, useAgentView, useFrame, useView, ViewFocus, type Entity, type TableSpec,
} from "@/components/agent-ui/kit";
import { col, runFlow, table } from "../../linkedin/_shared/patterns";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveAdsView } from "./live-resolve";
import { num, pct, usd } from "./format";
import type { AdsCampaignsView, AdsCard, AdsKeywordPlanView, AdsResultsView } from "@/contracts/ads";

const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11";
const primary = `${btn} bg-linear-to-b from-accent-500 to-accent-600 text-white`;
const quiet = "inline-flex h-9 cursor-pointer items-center rounded-lg px-2.5 text-body-medium text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary max-lg:h-11";
const price = (p: string) => <span className="text-[12px] font-normal opacity-80 tabular-nums">{p}</span>;
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;

/** Leave the view for the chat, then start the flow there. */
function useRun() {
  const [view, setView] = useAgentView();
  return (local: string) => { if (view) setView(undefined); window.setTimeout(runFlow("ads", local), 0); }; // ui-timer: start the flow after the view closes
}

/* ---------------------------------------------------------------- campaigns */

const FACT_ICON: Record<string, Entity["facts"][number]["icon"]> = { Status: RiPauseCircleLine, Spend: RiMoneyDollarCircleLine, Conversions: RiUserFollowLine, Leads: RiUserFollowLine, Clicks: RiCursorLine, "Last change": RiHistoryLine };
type Camp = Entity & { platform: AdsCard["platform"]; spend: number; leads: number };
const toEntity = (c: AdsCard): Camp => ({
  id: c.id, name: c.name, sub: c.sub, platform: c.platform, spend: c.spend, leads: c.leads, on: c.on,
  mark: <ToolLogoMark name={c.platform} size={36} />,
  facts: c.facts.map((f) => ({ icon: FACT_ICON[f.label] ?? RiHistoryLine, label: f.label, text: f.text })),
});

function campaignsSpec(list: Camp[]): TableSpec {
  return table(t("Campaigns"), ["campaign", "campaigns"], [col("name", t("Campaign"), "text", 200), col("platform", t("Where"), "pick", 110), col("on", t("Status"), "pick", 90), col("spend", t("Spend"), "number", 110, true), col("leads", t("Conv. or leads"), "number", 120, true), col("each", t("Cost each"), "number", 100, true)],
    list.map((c) => ({ name: c.name, platform: c.platform, on: c.on ? "On" : "Off", spend: usd(c.spend, 0), leads: c.leads, each: c.leads ? usd(c.spend / c.leads) : "—" })));
}

function CampaignsFocus() {
  return <Loaded q={useView("ads.campaigns")}>{(d) => <CampaignsBody d={d} />}</Loaded>;
}
function CampaignsBody({ d }: { d: AdsCampaignsView }) {
  const { openArtifact } = useFrame();
  const run = useRun();
  const [asTable, setAsTable] = useState(false);
  const s = d.summary;
  const list = d.rows.map(toEntity);
  return <>
    <ViewFocus facts={[`${tn(s.google, "{count} Google Ads campaign", "{count} Google Ads campaigns")}, ${tn(s.meta, "{count} Meta ad set", "{count} Meta ad sets")}`, t("{value1} on", { value1: s.on }), t("{value1} spent", { value1: usd(s.spent, 0) }), t("{value1} conversions and leads", { value1: s.results })]}
      actions={<><button type="button" className={primary} onClick={() => run("keywords")}>{t("Plan Google Ads keywords")}{price(s.planPrice)}</button><button type="button" className={quiet} onClick={() => run("buyer")}>{t("Check my Meta ads now")}</button>{asTable && <button type="button" className={quiet} onClick={() => setAsTable(false)}>{t("Show as cards")}</button>}</>} />
    {asTable ? box(campaignsSpec(list)) : <EntityCards items={list} noun={[msg("campaign"), msg("campaigns")]} switchLabel={t("Run")} onOpen={(e) => openArtifact(`campaign:${e.id}`)} onTable={() => setAsTable(true)} />}
  </>;
}

/* ---------------------------------------------------------------- keyword plan */

function PlanFocus() {
  return <Loaded q={useView("ads.keywordPlan")}>{(d) => <PlanBody d={d} />}</Loaded>;
}
function PlanBody({ d }: { d: AdsKeywordPlanView }) {
  const { openArtifact } = useFrame();
  const run = useRun();
  const s = d.summary;
  const spec = table(t("Keyword plan"), ["keyword", "keywords"], [col("kw", t("Keyword"), "text", 260), col("campaign", t("Campaign"), "pick", 200), col("group", t("Ad group"), "text", 180), col("match", t("Match"), "pick", 90), col("page", t("Page"), "pick", 90)],
    d.rows, { addMany: { noun: [msg("keyword"), msg("keywords")], column: "kw", price: s.addPrice } });
  return <>
    <ViewFocus facts={[`${tn(s.campaigns, "{count} campaign", "{count} campaigns")}`, `${tn(s.groups, "{count} ad group", "{count} ad groups")}`, `${tn(s.keywords, "{count} keyword", "{count} keywords")}`, s.draftPages > 0 && t("{value1} still drafts", { value1: tn(s.draftPages, "{count} page", "{count} pages") }), t("forecast {value1} clicks for {value2} a month", { value1: num(s.forecastClicks), value2: usd(s.forecastCost, 0) })]}
      actions={<><button type="button" className={primary} onClick={() => run("create")}>{t("Create paused campaigns")}</button><button type="button" className={quiet} onClick={() => openArtifact("planner")}>{t("Open the planner")}</button><button type="button" className={quiet} onClick={() => openArtifact("plans")}>{t("Past plans")}</button></>} />
    {box(spec)}
  </>;
}

/* ---------------------------------------------------------------- results */

function ResultsFocus() {
  return <Loaded q={useView("ads.results")}>{(d) => <ResultsBody d={d} />}</Loaded>;
}
function ResultsBody({ d }: { d: AdsResultsView }) {
  const s = d.summary, W = s.weeks;
  const spec = table(t("Campaigns · last 30 days"), ["campaign", "campaigns"], [col("name", t("Campaign"), "text", 200), col("status", t("Status"), "pick", 90), col("clicks", t("Clicks"), "number", 80, true), col("ctr", "CTR", "number", 80, true), col("cost", t("Cost"), "number", 100, true), col("conv", t("Conv."), "number", 70, true), col("cpa", t("Cost/conv."), "number", 100, true)],
    d.rows.map((c) => ({ name: c.name, status: c.status, clicks: c.clicks, ctr: pct(c.clicks, c.impr), cost: usd(c.cost), conv: c.conv, cpa: c.conv ? usd(c.cost / c.conv) : "—" })));
  return (
    <ResultsLayout
      stats={[
        { label: t("Cost"), value: usd(s.cost, 0), change: s.costChange, spark: W.map((w) => w.cost), vs: t("last 30 days vs the 30 before") },
        { label: t("Clicks"), value: num(s.clicks), change: s.clicksChange, spark: W.map((w) => w.clicks), vs: `CTR ${pct(s.clicks, s.impr)}` },
        { label: t("Conversions"), value: num(s.conv), change: s.convChange, spark: W.map((w) => w.conv) },
        { label: t("Cost per conversion"), value: usd(s.cost / s.conv), change: s.cpaChange, invert: true, spark: W.map((w) => w.cost / w.conv) },
      ]}
      chart={<ChartCard title={t("Cost a week")} value={usd(W.at(-1)!.cost, 0)} caption="Google Ads · Fernway US · week of Nov 30" money data={W.map((w) => ({ label: w.label, cost: w.cost }))} series={[{ key: "cost", label: t("Cost"), color: "blue" }]} className="h-[260px]" />}>
      {box(spec)}
    </ResultsLayout>
  );
}

/* ---------------------------------------------------------------- register */

addViews("ads", [
  { id: "campaigns", label: msg("Campaigns"), open: "campaigns", contract: "ads.campaigns", icon: RiMegaphoneLine, count: () => (liveCompany() ? undefined : peekView("ads.campaigns")?.summary.total), placeholder: msg("Ask about your campaigns…"), render: () => (liveCompany() ? liveAdsView("campaigns") : <CampaignsFocus />) },
  { id: "keyword-plan", label: msg("Keyword plan"), open: "planner", contract: "ads.keywordPlan", icon: RiKey2Line, placeholder: msg("Ask about the keyword plan…"), render: () => (liveCompany() ? liveAdsView("keyword-plan") : <PlanFocus />) },
  { id: "results", label: msg("Results"), open: "campaigns", contract: "ads.results", icon: RiBarChart2Line, placeholder: msg("Ask about results…"), render: () => (liveCompany() ? liveAdsView("results") : <ResultsFocus />) },
]);
addIntents([
  { id: "ads:view:campaigns", label: msg("Campaigns"), agent: "ads", sub: msg("Ads › Campaigns"), phrases: ["campaigns", "my campaigns", "show campaigns", "ad campaigns"], go: () => goView("ads", "campaigns"), howTo: [msg("Open Ads, pick Campaigns (or type “campaigns”)."), msg("Each card shows status, spend, conversions and the last change; the switch turns it on or off."), msg("Click a card for its ad groups, keywords and search terms; Compare in a table lists them all.")] },
  { id: "ads:view:keyword-plan", label: msg("Keyword plan"), agent: "ads", sub: msg("Ads › Keyword plan"), phrases: ["keyword plan", "the keyword plan", "show the keyword plan", "plan keywords table"], go: () => goView("ads", "keyword-plan"), howTo: [msg("Open Ads, pick Keyword plan (or type “keyword plan”)."), msg("Every keyword with its campaign, ad group, match type and page."), msg("Create paused campaigns when it reads right.")] },
  { id: "ads:view:results", label: msg("Results"), agent: "ads", sub: msg("Ads › Results"), phrases: ["results", "ads results", "how are ads doing", "cost per conversion"], go: () => goView("ads", "results"), howTo: [msg("Open Ads, pick Results (or type “results”)."), msg("Cost, clicks, conversions and cost per conversion against the 30 days before, then cost by week and each campaign.")] },
]);
