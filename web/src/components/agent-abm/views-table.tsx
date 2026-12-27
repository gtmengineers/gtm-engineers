"use client";
import { msg, t, tx } from "@/lib/i18n";

// ABM accounts and buying groups on the shared Clay-style table (components/agent-ui/kit/table), the same grid as
// Outbound's lists. Accounts: tier tabs (stages under More), bulk Change tier / owner. The buying group is the linked
// People tab with a Role column and a Missing roles view; "Find the buying group" fills missing roles and writes the
// count back to each account's Buying group cell. ABM keeps its own tool order for finds.
import { useState } from "react";
import { useAction, useFrame } from "@/components/agent-ui/kit";
import { ClayTable, type TCol, type TRow } from "@/components/agent-ui/kit/table";
import { Pay } from "@/components/agent-ui/kit/table/bits";
import { ROLES, STAGES } from "./model";
import { useAccounts, useAcct, usePeople } from "./use-abm";

const ACCOUNT_COLS: TCol[] = [ // data-ok: the table's column set (UI config)
  { id: "account", label: msg("Account"), kind: "text", width: 220, frozen: true },
  { id: "stage", label: msg("Stage"), kind: "pick", width: 130, options: [...STAGES] },
  { id: "score", label: msg("Score"), kind: "number", width: 90, num: true },
  { id: "week", label: msg("This week"), kind: "number", width: 100, num: true },
  { id: "tier", label: msg("Tier"), kind: "pick", width: 100, options: ["Tier 1", "Tier 2", "Tier 3"] },
  { id: "owner", label: msg("Owner"), kind: "person", width: 110 },
  { id: "bg", label: msg("Buying group"), kind: "people", width: 150, from: "Find the buying group", price: "$0.40" },
  { id: "missing", label: msg("Missing roles"), kind: "formula", width: 230, from: "Roles not found yet" },
  { id: "signals", label: msg("Signals"), kind: "signal", width: 100, num: true, from: "Signals" },
  { id: "touch", label: msg("Last touch"), kind: "text", width: 160 },
];

const PEOPLE_COLS: TCol[] = [ // data-ok: the table's column set (UI config)
  { id: "name", label: msg("Name"), kind: "person", width: 180, frozen: true },
  { id: "account", label: msg("Account"), kind: "lookup", width: 200, from: "Accounts" },
  { id: "role", label: msg("Role"), kind: "pick", width: 170, options: [...ROLES] },
  { id: "title", label: msg("Title"), kind: "text", width: 220 },
  { id: "email", label: msg("Work email"), kind: "email", width: 140, from: "ABM tool order · 4 tools", price: "$0.03", tools: [{ tool: "Prospeo", found: 31 }, { tool: "Blitz", found: 22 }, { tool: "Findymail", found: 9 }, { tool: "LeadMagic", found: 4 }] },
  { id: "engaged", label: msg("Engaged"), kind: "signal", width: 260 },
  { id: "touch", label: msg("Last activity"), kind: "text", width: 140 },
];

export function AbmTable({ tab: start = "accounts", panel }: { tab?: "accounts" | "people"; panel?: string }) {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState(start);
  const [found, setFound] = useState(false);
  const { rows: ACCOUNTS, summary: s } = useAccounts();
  const { rows: PEOPLE } = usePeople();
  const acct = useAcct();
  const find = useAction("abm.findBuyingGroup");
  const missing = (id: string) => ACCOUNTS.find((a) => a.id === id)?.missingRoles ?? [];
  const accounts: TRow[] = ACCOUNTS.map((a) => {
    const gap = found ? [] : missing(a.id);
    return { id: a.id, cells: {
      account: a.name, stage: a.flag ? `${a.stage} · ${a.flag}` : a.stage, score: String(a.score), week: a.week > 0 ? `+${a.week}` : String(a.week), tier: t("Tier {tier}", { tier: a.tier }), owner: a.owner,
      bg: a.id === "willow" ? { v: "84 found", by: "Find the buying group" } : { v: t("{value} of 5", { value: 5 - gap.length }), by: found ? "Find the buying group · just now" : "Find the buying group", ...(found && gap.length === 0 && missing(a.id).length ? { history: [{ v: t("{value} of 5", { value: 5 - missing(a.id).length }), at: "Before this run" }] } : {}) },
      missing: gap.length ? gap.join(", ") : { v: "None", by: "Roles not found yet" }, signals: String(a.signals), touch: a.lastTouch,
    } };
  });
  const gaps = s?.gaps ?? 0;
  const people: TRow[] = [
    ...PEOPLE.map((p) => ({ id: p.id, cells: { name: p.name, account: acct(p.account).name, role: p.role, title: p.title, email: p.email === "verified" ? { v: "Verified", by: p.source.split(",")[0] } : p.email === "catch-all" ? { v: "Catch-all", state: "risky" as const } : { state: "none" as const }, engaged: p.engaged ?? { state: "none" as const }, touch: p.touch } })),
    ...(found ? [] : ACCOUNTS.filter((a) => a.id !== "willow").flatMap((a) => missing(a.id).map((r) => ({ id: `gap-${a.id}-${r}`, cells: { name: { state: "notrun" as const }, account: a.name, role: r, title: { state: "notrun" as const }, email: { state: "notrun" as const }, engaged: { state: "none" as const }, touch: "—" } })))),
  ];
  const linked = [{ id: "accounts", label: t("Accounts"), count: s?.total, active: tab === "accounts", onOpen: () => setTab("accounts") }, { id: "people", label: t("Buying group"), count: people.length, // not-a-count: rows this table just built (people + gaps)
 active: tab === "people", onOpen: () => setTab("people") }];
  const findBar = !found && gaps > 0 && (
    <div className="flex flex-wrap items-center gap-2 border-b border-border-table px-3 py-2">
      <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("{gaps} roles are missing across {gapAccounts} accounts. Finds use ABM's own tool order and write back to each account.", { gaps: gaps, gapAccounts: s?.gapAccounts })}</span>
      <Pay label={t("Find the buying group")} price={s?.findGapsPrice} hint={t("Charged only for people found and verified")} onClick={() => { void find.run({}).then(() => setFound(true)); }} />
    </div>
  );
  const doneBar = found && <div className="border-b border-border-table px-3 py-2 text-body-regular text-text-secondary">{t("Found {gaps} people · each account's Buying group is updated · earlier counts are in the cell's history.", { gaps: gaps })}</div>;
  if (tab === "people") return (
    <ClayTable key={`people-${found}`} spec={{
      name: "Buying group", noun: ["person", "people"], total: people.length, columns: PEOPLE_COLS.map((c) => ({ ...c, label: tx(c.label), from: c.from ? tx(c.from) : undefined })), rows: people, // not-a-count: the rows this table shows
      views: [
        { id: "all", label: t("Everyone") },
        { id: "missing", label: t("Missing roles"), test: (r) => r.id.startsWith("gap-") },
        { id: "engaged", label: t("Engaged this month"), test: (r) => typeof r.cells.engaged === "string" },
        { id: "champions", label: t("Champions"), test: (r) => r.cells.role === "Champion" },
        ...ROLES.filter((x) => x !== "Champion").map((x) => ({ id: x, label: tx(x), test: (r: TRow) => r.cells.role === x })),
      ],
      linked, above: findBar || doneBar,
      bulk: [{ label: t("Change role"), menu: [...ROLES] }, { label: t("Pick") }, { label: t("Unpick") }, { label: t("Export") }],
      bulkPrimary: (n) => ({ label: t("Find emails for {n}", { n: n }), price: `$${(n * 0.03).toFixed(2)}` }),
      title: (r) => ({ title: typeof r.cells.name === "string" ? r.cells.name : t("Missing · {role}", { role: String(r.cells.role) }), sub: t("{role} · {account}", { role: String(r.cells.role), account: String(r.cells.account) }) }),
      onRecord: () => openArtifact("person"), initialPanel: panel,
    }} />
  );
  return (
    <ClayTable key={`accounts-${found}`} spec={{
      name: "Target accounts", noun: ["account", "accounts"], total: s?.total ?? 0, columns: ACCOUNT_COLS.map((c) => ({ ...c, label: tx(c.label), from: c.from ? tx(c.from) : undefined })), rows: accounts,
      views: [
        { id: "all", label: t("All") },
        { id: "t1", label: t("Tier 1"), test: (r) => r.cells.tier === "Tier 1" },
        { id: "t2", label: t("Tier 2"), test: (r) => r.cells.tier === "Tier 2" },
        { id: "t3", label: t("Tier 3"), test: (r) => r.cells.tier === "Tier 3" },
        ...STAGES.map((s) => ({ id: s, label: tx(s), test: (r: TRow) => String(r.cells.stage).startsWith(s) })),
        { id: "nobg", label: t("Missing roles"), test: (r) => typeof r.cells.missing === "string" },
      ],
      linked, above: findBar || doneBar,
      bulk: [{ label: t("Change tier"), menu: ["Tier 1", "Tier 2", "Tier 3"] }, { label: t("Change owner"), menu: ["Marcus", "Priya", "Jordan"] }, { label: t("Pause") }],
      bulkPrimary: (n) => ({ label: t("Find the buying group at {n}", { n: n }), price: `$${(n * 0.4).toFixed(2)}` }),
      title: (r) => ({ title: String(r.cells.account), sub: t("{stage} · {tier} · {owner}", { stage: String(r.cells.stage), tier: String(r.cells.tier), owner: String(r.cells.owner) }) }),
      onRecord: (r) => openArtifact(`account:${r.id}`), initialPanel: panel,
      runPrices: { empty: s?.findGapsPrice ?? "", ten: "$4.00", all: s?.findAllPrice ?? "", emptyRows: gaps },
    }} />
  );
}
