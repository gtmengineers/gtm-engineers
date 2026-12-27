"use client";
import { t, msg, tn } from "@/lib/i18n";

// ABM's header-switcher views: Accounts is a table (worked row by
// row), Buying groups and Plays are cards (things you build and watch), Results is the results layout (stat cards,
// a chart, the breakdown). Every number in a view's line comes from what that view shows.
import { RiBarChartBoxLine, RiBuilding2Line, RiGroupLine, RiMailCheckLine, RiPulseLine, RiSlideshowLine, RiUserStarLine, RiMoneyDollarCircleLine, RiArrowUpCircleLine, RiTeamLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { addIntents, addViews, ChartCard, ClayTable, EntityCards, goView, peekView, ToolLogoMark, ResultsLayout, useFrame, ViewFocus, type Entity, type TableSpec, type TCol, type TRow } from "@/components/agent-ui/kit";
import type { AbmGroupRow, AbmPlayRow } from "@/contracts/abm";
import { money } from "./model";
import { useAccounts, useGroups, usePlays, useResults } from "./use-abm";
import { liveAbmView } from "./live-resolve";
import { liveCompany } from "@/components/agent-frame/frame-api";

const runFlow = (id: string) => window.dispatchEvent(new CustomEvent("abm:flow", { detail: id }));
const textValue = (id: string, label: string, kind: TCol["kind"] = "text", width = 160, num = false, extra: Partial<TCol> = {}): TCol => ({ id, label, kind, width, num, ...extra });
function table(name: string, noun: [string, string], cols: TCol[], rows: Record<string, string | number>[], extra: Partial<TableSpec> = {}): TableSpec {
  const r: TRow[] = rows.map((x, i) => ({ id: String(x.id ?? `r${i + 1}`), cells: Object.fromEntries(Object.entries(x).filter(([k]) => k !== "id").map(([k, v]) => [k, String(v)])) }));
  return { name, noun, total: r.length, columns: cols, rows: r, views: [{ id: "all", label: t("All {value}", { value: noun[1] }) }], title: (row) => ({ title: String(row.cells[cols[0]!.id] ?? "") }), ...extra };
}
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const cell = (r: TRow, k: string) => String(r.cells[k] ?? "");
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11";
const Primary = ({ children, onClick, price }: { children: ReactNode; onClick: () => void; price?: string }) =>
  <button type="button" className={`${btn} bg-linear-to-b from-accent-500 to-accent-600 text-white`} onClick={onClick}>{children}{price && <span className="text-[12px] font-normal opacity-80 tabular-nums">{price}</span>}</button>;
const Quiet = ({ children, onClick }: { children: ReactNode; onClick: () => void }) =>
  <button type="button" onClick={onClick} className="inline-flex min-h-11 cursor-pointer items-center rounded-lg px-2.5 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-8">{children}</button>;

/* ------------------------------------------------------------------ Accounts (table) */

function AccountsFocus() {
  const { openArtifact } = useFrame();
  const { rows: accounts, summary: s } = useAccounts();
  const spec = table(t("Target accounts"), ["account", "accounts"], [textValue("name", t("Account"), "text", 220, false, { logo: true }), textValue("tier", t("Tier"), "pick", 80), textValue("stage", t("Stage"), "pick", 120), textValue("score", t("Score"), "number", 80, true), textValue("week", t("This week"), "number", 100, true), textValue("signals", t("Signals"), "number", 80, true), textValue("owner", t("Owner"), "person", 100), textValue("last", t("Last touch"), "text", 160)],
    accounts.map((a) => ({ id: a.id, name: a.name, tier: t("Tier {tier}", { tier: a.tier }), stage: a.stage, score: a.score, week: a.week > 0 ? `+${a.week}` : a.week, signals: a.signals, owner: a.owner, last: a.lastTouch })),
    { onRecord: (r) => openArtifact(`account:${r.id}`), views: [{ id: "all", label: t("All accounts") }, ...[1, 2, 3].map((n) => ({ id: `t${n}`, label: t("Tier {n}", { n: n }), test: (r: TRow) => cell(r, "tier") === t("Tier {n}", { n: n }) })), { id: "ready", label: t("Sales ready"), test: (r: TRow) => cell(r, "stage") === "Sales ready" }] });
  return <>
    <ViewFocus facts={s ? [tn(s.total, "{count} account", "{count} accounts"), t("{salesReady} sales ready", { salesReady: s.salesReady }), t("{opportunity} in an opportunity", { opportunity: s.opportunity }), t("{warmer} warmer this week", { warmer: s.warmer })] : []}
      actions={<><Primary onClick={() => runFlow("accounts")} price={s?.findPrice}>{t("Find more accounts")}</Primary><Quiet onClick={() => openArtifact("accounts:tiers")}>{t("Tier board")}</Quiet></>} />
    {box(spec)}
  </>;
}

/* ------------------------------------------------------------------ Buying groups (cards) */

function groupEntity(g: AbmGroupRow): Entity {
  return {
    id: g.id, name: g.name, domain: g.domain,
    facts: [
      { icon: RiTeamLine, label: t("Roles"), text: t("{rolesFound} of {rolesTotal}{value}", { rolesFound: g.rolesFound, rolesTotal: g.rolesTotal, value: g.missingRoles.length ? ` · missing ${g.missingRoles.join(", ").toLowerCase()}` : "" }) },
      { icon: RiUserStarLine, label: t("Engaged"), text: t("{engaged} of {value}", { engaged: g.engaged, value: tn(g.found, "{count} person", "{count} people") }) },
      { icon: RiPulseLine, label: t("Latest"), text: g.latest ? `${g.latest.name} ${g.latest.what}` : "no touches yet" },
      { icon: RiMailCheckLine, label: t("Emails"), text: t("{verified} verified", { verified: g.verified }) },
    ],
    problem: g.missing ? { text: t("{value} missing", { value: tn(g.missing, "{count} role", "{count} roles") }), action: t("Find them"), price: g.findPrice } : undefined,
  };
}
function GroupsFocus() {
  const { openArtifact } = useFrame();
  const [asTable, setAsTable] = useState(false);
  const { rows: groups, summary: s } = useGroups();
  const items = groups.map(groupEntity);
  const spec = table(t("Buying groups"), ["buying group", "buying groups"], [textValue("name", t("Account"), "text", 220), textValue("found", t("People"), "number", 90, true), textValue("engaged", t("Engaged"), "number", 90, true), textValue("missing", t("Roles missing"), "number", 120, true)],
    groups.map((g) => ({ id: g.id, name: g.name, found: g.found, engaged: g.engaged, missing: g.missing })), { onRecord: (r) => openArtifact(`group:${r.id}`) });
  return <>
    <ViewFocus facts={s ? [tn(s.groups, "{count} buying group", "{count} buying groups"), `${tn(s.people, "{count} person", "{count} people")}`, t("{engaged} engaged", { engaged: s.engaged }), t("{value} missing", { value: tn(s.missing, "{count} role", "{count} roles") })] : []}
      actions={<><Primary onClick={() => runFlow("group")} price={s?.findPrice}>{t("Find the missing roles")}</Primary><Quiet onClick={() => openArtifact("people")}>{t("Everyone in a table")}</Quiet>{asTable && <Quiet onClick={() => setAsTable(false)}>{t("Show as cards")}</Quiet>}</>} />
    {asTable ? box(spec) : <EntityCards items={items} noun={["buying group", "buying groups"]} onOpen={(e) => openArtifact(`group:${e.id}`)} onTable={() => setAsTable(true)} />}
  </>;
}

/* ------------------------------------------------------------------ Plays (cards) */

function plays(rows: AbmPlayRow[]): Entity[] {
  return rows.map((p) => ({
    id: p.id, name: p.play, sub: p.channel, on: true,
    mark: <ToolLogoMark name={p.channel === "LinkedIn Ads" ? "LinkedIn" : p.channel} size={36} />,
    facts: [
      { icon: RiBuilding2Line, label: t("Reached"), text: tn(p.reached, "{count} account", "{count} accounts") },
      { icon: RiArrowUpCircleLine, label: t("Moved"), text: t("{moved} moved a stage", { moved: p.moved }) },
      { icon: RiMoneyDollarCircleLine, label: t("Spend"), text: p.spend ? t("{value} · {value2} a moved account", { value: money(p.spend), value2: money(p.per) }) : "no spend" },
    ],
  }));
}
function PlaysFocus() {
  const { openArtifact } = useFrame();
  const [asTable, setAsTable] = useState(false);
  const { rows: list, summary: s } = usePlays();
  const spec = table(t("Plays"), ["play", "plays"], [textValue("play", t("Play"), "text", 220), textValue("channel", t("Channel"), "pick", 120), textValue("reached", t("Reached"), "number", 80, true), textValue("moved", t("Moved"), "number", 80, true), textValue("spend", t("Spend"), "number", 80, true), textValue("per", t("Per moved account"), "number", 140, true)],
    list.map((p) => ({ id: p.id, play: p.play, channel: p.channel, reached: p.reached, moved: p.moved, spend: money(p.spend), per: p.per ? money(p.per) : "—" })), { onRecord: (r) => openArtifact(`playpage:${r.id}`) });
  return <>
    <ViewFocus facts={s ? [tn(s.plays, "{count} play", "{count} plays"), t("{moved} accounts moved a stage", { moved: s.moved }), t("{value} spent", { value: money(s.spend) }), s.cheapest && `cheapest: ${s.cheapest}`] : []}
      actions={<><Primary onClick={() => openArtifact("plays")}>{t("Add a play")}</Primary><Quiet onClick={() => openArtifact("play")}>{t("Edit a play")}</Quiet>{asTable && <Quiet onClick={() => setAsTable(false)}>{t("Show as cards")}</Quiet>}</>} />
    {asTable ? box(spec) : <EntityCards items={plays(list)} noun={["play", "plays"]} switchLabel={t("Run")} onOpen={(e) => openArtifact(`playpage:${e.id}`)} onTable={() => setAsTable(true)} />}
  </>;
}

/* ------------------------------------------------------------------ Results (stat cards, chart, breakdown) */

function ResultsFocus() {
  const { rows: weeks, summary: r } = useResults();
  const list = r?.worked ?? [];
  const spec = table(t("What worked"), ["play", "plays"], [textValue("play", t("Play"), "text", 220), textValue("channel", t("Channel"), "pick", 120), textValue("reached", t("Reached"), "number", 80, true), textValue("moved", t("Moved a stage"), "number", 110, true), textValue("spend", t("Spend"), "number", 80, true), textValue("per", t("Per moved account"), "number", 140, true)],
    list.map((p) => ({ id: p.id, play: p.play, channel: p.channel, reached: p.reached, moved: p.moved, spend: money(p.spend), per: p.per ? money(p.per) : "—" })));
  if (!r) return null;
  return (
    <ResultsLayout
      stats={[
        { label: t("Engagement"), value: r.last, change: r.change, spark: weeks.map((w) => w.target), vs: t("target accounts · {lift}% above others", { lift: r.lift }) },
        { label: t("Moved a stage"), value: r.moved, vs: t("across {value}", { value: tn(r.plays, "{count} play", "{count} plays") }) },
        { label: t("Sales ready"), value: r.salesReady, vs: t("{opportunity} more in an opportunity", { opportunity: r.opportunity }) },
        { label: t("Spent"), value: money(r.spent), vs: t("of {value} committed", { value: money(r.committed) }) },
      ]}
      chart={<ChartCard title={t("Engagement a week")} value={String(r.last)} caption={t("Target accounts vs other accounts · {signals} signals this month", { signals: r.signals })} data={weeks.map((w) => ({ label: w.label, target: w.target, others: w.others }))} series={[{ key: "target", label: t("Target accounts"), color: "blue" }, { key: "others", label: t("Other accounts"), color: "grey" }]} className="h-[260px] max-lg:h-[340px]" />}>
      {box(spec)}
    </ResultsLayout>
  );
}

/* ------------------------------------------------------------------ register */

/** A signed-in company's own panel for a view (live-resolve.tsx), else the view's builder output. */
const own = (id: Parameters<typeof liveAbmView>[0], demo: () => ReactNode) => () => liveAbmView(id) ?? demo();

addViews("abm", [
  { id: "accounts", label: msg("Accounts"), open: "accounts", contract: "abm.accounts", icon: RiBuilding2Line, count: () => (liveCompany() ? undefined : peekView("abm.accounts")?.summary.total), placeholder: msg("Ask about your accounts…"), render: own("accounts", () => <AccountsFocus />) },
  { id: "buying-groups", label: msg("Buying groups"), open: "people", contract: "abm.buyingGroups", icon: RiGroupLine, placeholder: msg("Ask about buying groups…"), render: own("buying-groups", () => <GroupsFocus />) },
  { id: "plays", label: msg("Plays"), open: "plays", contract: "abm.plays", icon: RiSlideshowLine, count: () => (liveCompany() ? undefined : peekView("abm.plays")?.summary.plays), placeholder: msg("Ask about your plays…"), render: own("plays", () => <PlaysFocus />) },
  { id: "results", label: msg("Results"), open: "results", contract: "abm.results", icon: RiBarChartBoxLine, placeholder: msg("Ask about results…"), render: own("results", () => <ResultsFocus />) },
]);
addIntents([ // data-ok: typed asks (router config)
  { id: "abm:view:accounts", label: msg("Accounts"), agent: "abm", sub: msg("ABM › Accounts"), phrases: ["accounts", "show accounts", "my accounts"], go: () => goView("abm", "accounts") },
  { id: "abm:view:buying-groups", label: msg("Buying groups"), agent: "abm", sub: msg("ABM › Buying groups"), phrases: ["buying groups", "show buying groups"], go: () => goView("abm", "buying-groups") },
  { id: "abm:view:plays", label: msg("Plays"), agent: "abm", sub: msg("ABM › Plays"), phrases: ["plays", "my plays", "show plays"], go: () => goView("abm", "plays") },
  { id: "abm:view:results", label: msg("Results"), agent: "abm", sub: msg("ABM › Results"), phrases: ["results", "show results"], go: () => goView("abm", "results") },
]);
