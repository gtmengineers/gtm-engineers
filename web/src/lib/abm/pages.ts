// Personalized pages through the tag (one version per account, industry or tier) and the rep's one-pager and business case.
import { helpers } from "../store";
import { PLACEHOLDER } from "../search-kit";
import { CUSTOMERS } from "../demo-lazy";
import { uid } from "../uid";
import { accOf, claudeOn, now, nowIso, offering, programOf } from "./helpers";
import { proofLine } from "./guard";
import type { AbmState, Account, Asset, AssetKind, PageVersion } from "./types";

// ---- pages and ads per account, inside a set() ---------------------------------------------------------------------
export function makePage(p: AbmState, scope: PageVersion["scope"], key: string, label: string): PageVersion {
  const a = scope === "account" ? accOf(p, key) : undefined; const ind = a?.industry ?? (scope === "industry" ? key : "");
  const v: PageVersion = { id: uid(), scope, key, label, h1: "", sub: "", logos: CUSTOMER_LOGOS(ind), proof: "{proof}", cta: "See it with your contracts", state: claudeOn() ? "writing" : "waiting_claude", views: 0, clicks: 0, updatedAt: nowIso() };
  p.pages.push(v);
  if (claudeOn()) p.jobs.push({ kind: "page", id: v.id, due: now() + 2000 });
  return v;
}
/** The version an account should see: its own for tier 1, its industry's for tier 2, its tier's for tier 3. Made if missing. */
export function pageScopeOf(a: Pick<Account, "id" | "tier" | "industry" | "name">): [PageVersion["scope"], string, string] {
  return a.tier === 1 ? ["account", a.id, a.name] : a.tier === 2 && a.industry ? ["industry", a.industry, `${a.industry} · tier 2`] : ["tier", String(a.tier ?? 3), `All tier ${a.tier ?? 3}`];
}
export const pageOf = (p: AbmState, a: Pick<Account, "id" | "tier" | "industry" | "name">) => { const [sc, key] = pageScopeOf(a); return p.pages.find((v) => v.scope === sc && v.key === key); };
export function pageForAccount(p: AbmState, a: Account): { id: string; note: string; created: boolean } {
  const cur = pageOf(p, a);
  if (cur) return { id: cur.id, created: false, note: cur.state === "live" ? `“${cur.label}” is live for them` : `“${cur.label}” waits for approval in Pages` };
  const [sc, key, label] = pageScopeOf(a);
  const v = makePage(p, sc, key, label);
  return { id: v.id, created: true, note: `Drafting “${v.label}” on your Claude · approve it in Pages` };
}
/** Demo stand-in for their Claude: the one-pager or business case, from the account, its signals and Brain's proof. */
export function assetText(p: AbmState, kind: AssetKind, a: Account): Asset["blocks"] {
  const b = (kind: Asset["blocks"][number]["kind"], text: string, source?: string) => ({ id: uid(), kind, text, ...(source ? { source } : {}) });
  // Sent to the prospect: never mention their visits, ad clicks or anyone we saw (signals stay internal).
  const g = programOf(p, a.id); const off = offering();
  const its = /s$/i.test(a.name) ? `${a.name}'` : `${a.name}'s`; const owner = a.owner.replace(/\.$/, "");
  const proof = proofLine();
  const out = kind === "onepager" ? [
    b("h1", `${a.name} and ${off.toLowerCase()}`),
    b("h2", `Why ${a.name}, why now`),
    b("p", `${a.industry} teams your size usually find out about a renewal after the notice date has passed. With no legal team, nobody owns the dates.`),
    b("h2", `What changes for ${a.name}`),
    b("list", "- Every contract in one place, with an owner on each\n- A reminder before every notice date\n- Renewals decided on purpose, not by default"),
    b("h2", "How it works"),
    b("p", "Upload your contracts; we read the dates and terms. Each owner gets a reminder before anything renews."),
    b("h2", "Next step"),
    b("p", `20 minutes on ${its} own contracts, with ${owner}.`),
  ] : [
    b("h1", `Business case: ${off.toLowerCase()} at ${a.name}`),
    b("h2", `Where ${a.name} is today`),
    b("p", g?.pain || `Contracts sit in inboxes and shared drives; nobody owns the renewal dates.`),
    b("h2", "What it costs them"),
    b("p", "Each missed notice date renews a contract for another term: [their number] contracts a year at [their average value]. Finding a contract takes [their hours] a week."),
    b("h2", `With ${off.toLowerCase()}`),
    b("list", "- Renewals decided before the notice date\n- One place to find any contract\n- An owner and a reminder on each"),
    b("h2", "What it takes"),
    b("p", "A one-hour setup and an upload of current contracts. No legal team needed."),
    b("h2", "Next step"),
    b("p", `A short call to fill in the numbers above with ${its} own.`),
  ];
  if (!proof.includes(PLACEHOLDER)) out.push(b("h2", "A customer like you", "brain"), b("p", proof, "Brain"));
  return out;
}
/** Red checks block Approve: no real customer result, a named competitor without a yes. Amber: numbers not in Brain. */
export function assetChecks(x: Asset): { level: "red" | "amber"; text: string }[] {
  const out: { level: "red" | "amber"; text: string }[] = [];
  if (!x.blocks.some((y) => y.source)) out.push({ level: "red", text: "Needs a real customer result · add one in Brain" });
  const copy = x.blocks.filter((y) => !y.source).map((y) => y.text).join(" ");
  const comp = (helpers.state().competitors ?? []).filter((c: any) => c.on !== false).map((c: any) => String(c.domain).split(".")[0]).find((n: string) => n.length > 2 && new RegExp(`\\b${n}\\b`, "i").test(copy));
  if (comp && !x.competitorOk) out.push({ level: "red", text: `Names ${comp} · needs your yes` });
  const known = proofLine();
  for (const n of new Set(copy.match(/\d[\d,.]*%?/g) ?? [])) { const bare = n.replace(/[.,]+$/, ""); if (bare && !known.includes(bare) && !/^\d{1,2}$/.test(bare)) out.push({ level: "amber", text: `${bare} isn't in your Brain · check it` }); }
  return out;
}

const CUSTOMER_LOGOS = (industry: string) => { const same = CUSTOMERS.filter((c) => c.industry === industry).map((c) => c.name); return (same.length ? same : CUSTOMERS.map((c) => c.name)).slice(0, 3); };
