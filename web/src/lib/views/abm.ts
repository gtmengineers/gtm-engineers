// ABM's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the pattern).
// Moved from lib/data/demo/abm.ts unchanged: the demo passes the fixtures (components/agent-abm/data.ts), the server
// passes the company's warehouse records of the same names (pipeline/views/areas.ts).
import type * as AbmData from "@/components/agent-abm/data";
import type { AbmWork, Account, Person, Role, WorkGroup } from "@/components/agent-abm/data";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { AbmAccountRow, AbmGroupRow, AbmPlayRow } from "@/contracts/abm";
import type { TablePage } from "@/contracts/shape";
import type { AreaDef, Toolkit } from "./toolkit";

export type AbmFixtures = Pick<typeof AbmData, "ABM_CONNECTIONS" | "ABM_WORK" | "ACCOUNTS" | "AD_LIBRARY" | "ADS_BY_ACCOUNT" | "bigList" | "CANDS" | "CHANGES" | "ENGAGEMENT" | "FERNWAY_ADS" | "ICPS" | "ME" | "NEEDS_EXTRA" | "PEOPLE" | "PLAY_SPOTS" | "PLAY_STEPS_BY_CHANNEL" | "POINTS" | "ROLES" | "SIGNALS" | "SPEND_ROWS" | "STAGE_RULES" | "STAGES" | "TAILORED" | "VERSIONS" | "WHAT_WORKED" | "WILLOW" | "WORK_EXTRA"> & { ABM_PROFILE: ProfileSpec };

export function buildAbm(F: AbmFixtures, { page, pageOf }: Toolkit): AreaDef {
  const { ABM_CONNECTIONS, ABM_WORK, ACCOUNTS, AD_LIBRARY, ADS_BY_ACCOUNT, bigList, CANDS, CHANGES, ENGAGEMENT, FERNWAY_ADS, ICPS, ME, NEEDS_EXTRA, PEOPLE, PLAY_SPOTS, PLAY_STEPS_BY_CHANNEL, POINTS, ROLES, SIGNALS, SPEND_ROWS, STAGE_RULES, STAGES, TAILORED, VERSIONS, WHAT_WORKED, WILLOW, WORK_EXTRA, ABM_PROFILE } = F;
const PER_PERSON = 0.4;
const usd = (n: number) => `$${n.toFixed(2)}`;
const count = <T,>(list: T[], f: (x: T) => boolean) => list.filter(f).length;
const peopleAt = (id: string) => PEOPLE.filter((p) => p.account === id);
const acct = (id: string) => ACCOUNTS.find((a) => a.id === id) ?? ACCOUNTS[0]!;
const missingAt = (id: string): Role[] => ROLES.filter((r) => !peopleAt(id).some((p) => p.role === r));

/* ------------------------------------------------------------------ table endpoints (Library, tools) */

const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, num = false): TCol => ({ id, label, kind, width, num });
function tablePage(name: string, noun: [string, string], columns: TCol[], rows: Record<string, string | number>[]): TablePage {
  const r: TRow[] = rows.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return pageOf({ name, noun, total: r.length, columns }, r);
}
const ACC_COLS = [col("name", "Account", "text", 220), col("tier", "Tier", "pick", 90), col("stage", "Stage", "pick", 130), col("score", "Score", "number", 90, true), col("owner", "Owner", "person", 110)];
const accRows = (tier?: number) => ACCOUNTS.filter((a) => !tier || a.tier === tier).map((a) => ({ name: a.name, tier: `Tier ${a.tier}`, stage: a.stage, score: a.score, owner: a.owner }));
const groupTable = (id: string, name: string) => tablePage(name, ["person", "people"], [col("name", "Person", "person", 180), col("title", "Title", "text", 240), col("role", "Role", "pick", 150)],
  [...peopleAt(id).map((p) => ({ name: p.name, title: p.title, role: p.role })), ...ROLES.filter((r) => !peopleAt(id).some((p) => p.role === r)).map((r) => ({ name: "Not found yet", title: "—", role: r }))]);

/* ------------------------------------------------------------------ views */

const plays = (): AbmPlayRow[] => WHAT_WORKED.map((p) => ({ ...p }));
function work(variant?: string): AbmWork[] {
  let rows: AbmWork[] = variant === "empty" ? ABM_WORK.filter((w) => w.group !== "needs") : ABM_WORK;
  if (variant && WORK_EXTRA[variant]) { const ex = WORK_EXTRA[variant]!; const ownNeeds = ex.some((w) => w.group === "needs"); rows = [...ex, ...ABM_WORK.filter((w) => !ownNeeds || w.group !== "needs")]; }
  if (variant === "huge") rows = [{ id: "h1", group: "needs", title: "15 accounts are Sales ready", sub: "Marcus 8 · Priya 7", primary: "Send all briefs" }, { id: "h2", group: "needs", title: "60 emails ready", sub: "52 without flags · 8 flagged", primary: "Approve 52" }, ...ABM_WORK];
  return rows;
}
const groupCount = (rows: AbmWork[], g: WorkGroup) => count(rows, (w) => w.group === g);
function groups(): AbmGroupRow[] {
  return ACCOUNTS.filter((a) => peopleAt(a.id).length > 0).map((a) => {
    const ppl = peopleAt(a.id);
    const roles = new Set(ppl.map((p) => p.role));
    const missing = ROLES.filter((r) => !roles.has(r));
    const engaged = ppl.filter((p) => p.engaged);
    const latest = engaged[0];
    return {
      id: a.id, name: a.name, domain: a.domain, found: ppl.length, engaged: engaged.length, missing: missing.length,
      rolesFound: roles.size, rolesTotal: ROLES.length, missingRoles: missing,
      latest: latest ? { name: latest.name, what: latest.engaged!.split(" · ")[0]! } : null,
      verified: count(ppl, (p) => p.email === "verified"), findPrice: usd(missing.length * PER_PERSON),
    };
  });
}
function playAccounts(p: AbmPlayRow) {
  const i = WHAT_WORKED.findIndex((x) => x.id === p.id);
  const start = PLAY_SPOTS[i] ?? 0;
  const list = [...ACCOUNTS.slice(start), ...ACCOUNTS.slice(0, start)].slice(0, p.reached);
  const each = p.reached ? Math.round(p.spend / p.reached) : 0;
  return list.map((a, k) => ({ id: a.id, name: a.name, tier: a.tier, stage: a.stage, moved: k < p.moved, spend: each }));
}


  const def: AreaDef = {
  views: {
    "abm.home": () => page({ me: { ...ME }, needs: groupCount(ABM_WORK, "needs"), running: groupCount(ABM_WORK, "running"), profile: ABM_PROFILE }),
    "abm.accounts": () => {
      const rows: AbmAccountRow[] = ACCOUNTS.map((a) => ({ ...a, missingRoles: missingAt(a.id) }));
      const gaps = ACCOUNTS.reduce((n, a) => n + missingAt(a.id).length, 0);
      return page({
        total: rows.length, salesReady: count(rows, (a) => a.stage === "Sales ready"), opportunity: count(rows, (a) => a.stage === "Opportunity"), warmer: count(rows, (a) => a.week > 0),
        byTier: ([1, 2, 3] as const).map((tier) => ({ tier, count: count(rows, (a) => a.tier === tier) })),
        byStage: STAGES.map((stage) => ({ stage, count: count(rows, (a) => a.stage === stage) })),
        gaps, gapAccounts: count(ACCOUNTS, (a) => missingAt(a.id).length > 0),
        findPrice: "$0.76", findGapsPrice: usd(gaps * PER_PERSON), findAllPrice: usd(rows.length * PER_PERSON),
      }, rows);
    },
    "abm.people": () => page({ total: PEOPLE.length, byRole: ROLES.map((role) => ({ role, count: count(PEOPLE, (p) => p.role === role) })) }, PEOPLE),
    "abm.willow": () => page({
      total: WILLOW.length, picked: count(WILLOW, (p) => !!p.picked),
      byDivision: ["Finance", "Legal", "Cardiology", "IT"].map((division) => { const ps = WILLOW.filter((p) => p.division === division); return { division, people: ps.length, roles: new Set(ps.filter((p) => p.picked).map((p) => p.role)).size, picked: count(ps, (p) => !!p.picked), engaged: count(ps, (p) => !!p.engaged) }; }),
    }, WILLOW),
    "abm.signals": () => page({ total: SIGNALS.length }, SIGNALS),
    "abm.stageChanges": () => page({ total: CHANGES.length }, CHANGES),
    "abm.work": (params) => { const rows = work(typeof params.variant === "string" ? params.variant : undefined); return page({ needs: groupCount(rows, "needs"), running: groupCount(rows, "running"), waiting: groupCount(rows, "waiting"), scheduled: groupCount(rows, "scheduled"), done: groupCount(rows, "done") }, rows); },
    "abm.needs": () => {
      const mine = ABM_WORK.filter((w) => w.group === "needs").map((w) => ({ id: w.id, title: w.title, sub: w.sub, primary: w.primary ?? "Open", price: w.price, go: w.state }));
      return page({ total: mine.length }, [...mine, ...NEEDS_EXTRA.map(([id, x]) => ({ id, ...x }))]);
    },
    "abm.plays": () => { const rows = plays(); const best = [...rows].filter((p) => p.spend).sort((a, b) => a.per - b.per)[0]; return page({ plays: rows.length, moved: rows.reduce((s, p) => s + p.moved, 0), spend: rows.reduce((s, p) => s + p.spend, 0), cheapest: best ? best.play.toLowerCase() : null }, rows); },
    "abm.buyingGroups": () => { const rows = groups(); const missing = rows.reduce((s, g) => s + g.missing, 0); return page({ groups: rows.length, people: rows.reduce((s, g) => s + g.found, 0), engaged: rows.reduce((s, g) => s + g.engaged, 0), missing, findPrice: usd(missing * PER_PERSON) }, rows); },
    "abm.results": () => {
      // A new company has no weeks yet: zeros, never a division by nothing.
      const none = { target: 0, others: 0 }, pct = (a: number, b: number) => (b ? Math.round(((a - b) / b) * 100) : 0);
      const [prev, last] = [ENGAGEMENT.at(-2) ?? none, ENGAGEMENT.at(-1) ?? none];
      return page({
        worked: plays(),
        last: last.target, change: pct(last.target, prev.target), lift: pct(last.target, last.others),
        moved: WHAT_WORKED.reduce((s, p) => s + p.moved, 0), plays: WHAT_WORKED.length,
        salesReady: count(ACCOUNTS, (a) => a.stage === "Sales ready"), opportunity: count(ACCOUNTS, (a) => a.stage === "Opportunity"),
        spent: SPEND_ROWS.reduce((s, r) => s + r.spent, 0), committed: SPEND_ROWS.reduce((s, r) => s + r.committed, 0), signals: SIGNALS.length,
      }, ENGAGEMENT);
    },
    "abm.spend": () => page({ spent: SPEND_ROWS.reduce((s, r) => s + r.spent, 0), committed: SPEND_ROWS.reduce((s, r) => s + r.committed, 0) }, SPEND_ROWS),
    "abm.icps": () => page({ total: ICPS.length }, ICPS.map((i) => ({ ...i, samples: ACCOUNTS.filter((a) => a.icp === i.name).slice(0, 10).map((a) => a.name) }))),
    "abm.candidates": (params) => {
      const v = params.variant;
      const rows = v === "huge" ? bigList(50).map((b) => ({ id: b.id, name: b.name, domain: b.domain, icp: b.icp, fit: b.fit, why: b.size, signals: "—" })) : v === "live" ? CANDS.slice(0, 18) : CANDS;
      return page({ total: rows.length, kept: count(CANDS.filter((c) => !c.flag).slice(0, 21), () => true) }, rows);
    },
    "abm.adLibrary": () => page({ total: AD_LIBRARY.length }, AD_LIBRARY),
    "abm.ourAds": () => page({ total: FERNWAY_ADS.length }, FERNWAY_ADS),
    "abm.adsByAccount": () => page({ total: ADS_BY_ACCOUNT.length }, ADS_BY_ACCOUNT.map((r) => ({ ...r, name: acct(r.id).name }))),
    "abm.tailored": () => page({ total: TAILORED.length }, TAILORED.map(([fact, source]) => ({ fact, source }))),
    "abm.scoring": () => page({ rules: STAGE_RULES.map(([stage, rule]) => ({ stage, rule })), versions: VERSIONS.map(([v, what, by]) => ({ v, what, by })) }, POINTS),
    "abm.connections": () => page({ total: ABM_CONNECTIONS.length, on: count([...ABM_CONNECTIONS], (c) => c.state === "on") }, ABM_CONNECTIONS.map((c) => ({ ...c }))),
  },
  things: {
    "abm.play": (id) => {
      const p = plays().find((x) => x.id === id) ?? plays()[0]!;
      return page({ play: p, steps: PLAY_STEPS_BY_CHANNEL[p.channel] ?? PLAY_STEPS_BY_CHANNEL["LinkedIn Ads"]!, movedShare: Math.round((p.moved / Math.max(1, p.reached)) * 100), perReached: Math.round(p.spend / Math.max(1, p.reached)) }, playAccounts(p));
    },
    "abm.group": (id) => {
      const a: Account = ACCOUNTS.find((x) => x.id === id) ?? ACCOUNTS[0]!;
      const ppl: Person[] = peopleAt(a.id);
      const roles = new Set(ppl.map((p) => p.role));
      const missing = ROLES.filter((r) => !roles.has(r));
      return page({ account: a, people: ppl.length, rolesFound: roles.size, rolesTotal: ROLES.length, missing, engaged: count(ppl, (p) => !!p.engaged), verified: count(ppl, (p) => p.email === "verified"), touched: count(ppl, (p) => p.touch !== "—"), findPrice: usd(missing.length * PER_PERSON) }, ppl);
    },
  },
  lists: {
    "abm.list.accounts": (q) => { const tier = Number(q.params?.tier) || undefined; return tablePage(tier ? `Tier ${tier} accounts` : "All target accounts", ["account", "accounts"], ACC_COLS, accRows(tier)); },
    "abm.list.people": () => tablePage("Every buying group", ["person", "people"], [col("name", "Person", "person", 180), col("account", "Account", "text", 200), col("role", "Role", "pick", 160), col("title", "Title", "text", 220)], PEOPLE.map((p) => ({ name: p.name, account: acct(p.account).name, role: p.role, title: p.title }))),
    "abm.list.group": (q) => { const a = acct(String(q.params?.account ?? "brightwell")); return a ? groupTable(a.id, `${a.name} buying group`) : groupTable("", "Buying group"); },
  },
  actions: {
    "abm.tool.group": (v) => { const t = groupTable("brightwell", `Buying group · ${v.account}`); return { ...t, rows: t.rows.slice(0, peopleAt("brightwell").length), summary: { ...t.summary, total: peopleAt("brightwell").length } }; },
    "abm.tool.research": (v) => tablePage(`Research · ${v.account}`, ["finding", "findings"], [col("what", "Finding", "text", 300), col("source", "Source", "url", 220)], [{ what: "Hiring a Head of Procurement (posted Dec 2)", source: "linkedin.com/jobs" }, { what: "Opened 3 branches this quarter", source: `${v.account}/news` }, { what: "Runs Coupa for purchasing", source: "BuiltWith" }]),
    "abm.tool.visits": () => tablePage("Visiting companies", ["company", "companies"], [col("name", "Company", "text", 220), col("pages", "Pages", "number", 90, true), col("last", "Last visit", "date", 120)], ACCOUNTS.slice(0, 8).map((a, i) => ({ name: a.name, pages: 3 + i, last: `Dec ${6 - (i % 5)}` }))),
    "abm.findBuyingGroup": () => ({ found: ACCOUNTS.reduce((s, a) => s + missingAt(a.id).length, 0) }),
  },
};
  return def;
}
