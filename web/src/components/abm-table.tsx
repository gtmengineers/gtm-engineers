"use client";
// ABM › Target accounts and Buying groups on the one table: the same table as Outbound's lists,
// over ABM's records. Stages (accounts) and roles (people) are views across the top; ABM's own columns (stage, latest,
// committee, next step, owner) sit first; a row's number opens the account. ABM keeps its own provider order, and what a
// column finds goes back to the ABM record (live).
import { useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { useSearchParams } from "next/navigation";
import { STAGES, STAGE_LABEL, ROLES, rolesFilled } from "@/lib/abm-flow";
import { heat } from "@/lib/abm-engine";
import { PipelineTable, type Preset } from "@/components/outbound-table";
import { post } from "@/components/outbound-agent";
import { accountIcpIds, usePlanIcps } from "@/components/abm-flow/who-fits";

export function AbmTable({ kind }: { kind: "accounts" | "people" }) {
  const s = useAbmFlow();
  // Links from Home and the Command Center open on a stage (?stage=) or the hot ones (?show=hot).
  const sp = useSearchParams();
  const initial = sp.get("show") === "hot" ? "hot" : sp.get("show") === "roles" ? "roles" : sp.get("stage") ?? undefined;
  const r0 = s.rules;
  // Each account's ICPs by name: its own, else the plan's first.
  const { all, plan } = usePlanIcps();
  const icpNames = (a: { icps?: string[] }) => all && plan ? accountIcpIds(a, plan).map((id) => all.find((r) => r.id === id)?.name).filter(Boolean) as string[] : null;
  const records = useMemo(() => kind === "accounts"
    ? s.accounts.map((a) => ({ id: a.id, name: a.name, ...(icpNames(a) ? { icp: icpNames(a) } : {}), domain: a.domain, industry: a.industry, employees: a.employees, place: a.place, priority: a.priority ?? null, stage: STAGE_LABEL[a.stage] ?? a.stage, owner: a.owner, latest: a.latest ?? null, next: a.next ? `${a.next.who === "sales" ? "Sales · " : ""}${a.next.text}` : null, committee: `${rolesFilled(a)} of 5`, hot: r0 && heat(r0, a).hot ? "Hot" : null }))
    : s.accounts.flatMap((a) => a.people.map((p) => ({ id: p.id, name: p.name, title: p.title, role: p.role ?? null, email: p.email ?? null, linkedin: p.linkedin ?? null, account_id: a.id, company: a.name, domain: a.domain }))), [s.accounts, kind, r0, all, plan]);   // eslint-disable-line react-hooks/exhaustive-deps
  const key = records.map((r: any) => `${r.id}:${r.stage ?? ""}:${r.latest ?? ""}:${r.email ?? ""}:${(r.icp ?? []).join("+")}`).join(",");
  const [t, setT] = useState<{ table_id: string; thread_id: string } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const sent = useRef<string | null>(null);
  useEffect(() => {
    if (!records.length || sent.current === `${kind}:${key}`) return;   // once per set of records (dev mode runs effects twice)
    sent.current = `${kind}:${key}`;
    post("/api/abm/table", { kind, records }).then(({ ok, j }) => (ok ? setT(j) : setErr(j.error ?? "Couldn't open the table")));
  }, [kind, key]); // eslint-disable-line react-hooks/exhaustive-deps
  // Show: All / one chip per ICP of the plan, with its count, when the plan covers more than one.
  const byIcp: Preset[] = kind === "accounts" && plan && plan.length > 1 ? plan.map((r) => ({ id: `icp-${r.id}`, label: r.name, count: records.filter((x: any) => x.icp?.includes(r.name)).length, spec: { filters: [{ col: "icp", op: "contains" as const, value: r.name }] } })) : [];
  const presets: Preset[] = kind === "accounts"
    ? [...byIcp, { id: "hot", label: "Hot this week", count: records.filter((r: any) => r.hot).length, spec: { filters: [{ col: "hot", op: "filled" }] } },
       ...STAGES.map((st) => ({ id: st, label: STAGE_LABEL[st], count: s.accounts.filter((a) => a.stage === st).length, spec: { filters: [{ col: "stage", op: "is" as const, value: STAGE_LABEL[st] }] } })),
       { id: "roles", label: "Missing roles", count: s.accounts.filter((a) => rolesFilled(a) < 5).length, spec: { filters: [{ col: "committee", op: "not" as const, value: "5 of 5" }] } }]
    : ROLES.map((role) => ({ id: role, label: role, count: records.filter((r: any) => r.role === role).length, spec: { filters: [{ col: "role", op: "is" as const, value: role }] } }));
  if (err) return <div className="pl-empty"><div><h2>Couldn&apos;t open the table</h2><p className="small dim">{err}</p></div></div>;
  if (!records.length) return <div className="pl-empty"><div><h2>No {kind === "accounts" ? "target accounts" : "people"} yet</h2><p className="small dim">{kind === "accounts" ? "Pick your list first." : "Buying groups fill in as accounts are picked."}</p>{kind === "accounts" && <Link className="btn primary" style={{ marginTop: 12 }} href="/abm/list">Plan your accounts</Link>}</div></div>;
  if (!t) return <div className="pl-act" style={{ padding: 24 }}><span className="pl-spin" />Opening…</div>;
  return (
    <PipelineTable tableId={t.table_id} threadId={t.thread_id} shell={{
      heading: kind === "accounts"
        ? { title: "Target accounts", sub: `${s.plan.quarter} list · ${s.accounts.filter((a) => a.stage === "opportunity" || a.stage === "won").length}${s.plan.goal.opps ? ` of ${s.plan.goal.opps}` : ""} opportunities${plan && plan.length > 1 ? ` · plan covers ${plan.length} ICPs` : ""}`, actions: <Link className="btn small primary" href="/abm/list">Add accounts</Link> }
        : { title: "Buying groups", sub: `People at ${s.accounts.length} accounts` },
      presets,
      recordHref: (src) => {
        if (!src.abm_id) return null;
        if (kind === "accounts") return `/abm/accounts/${src.abm_id}`;
        return `/abm/people/${src.abm_id}`;
      },
      steps: kind === "accounts" ? "abm_accounts" : "abm_people",
      // Accounts come from Plan your accounts (found, agreed with sales); an empty row would never become one.
      addRows: kind === "accounts" ? { href: "/abm/list", label: "Add accounts" } : undefined,
      initialPreset: initial,
      bulk: kind === "accounts" ? (rows, done) => { const ids = rows.map((r) => (r as any).src?.abm_id).filter(Boolean) as string[]; return <>
        <select className="input ob-select" style={{ width: "auto", padding: "3px 8px" }} value="" aria-label="Change priority" onChange={(e) => { if (e.target.value) { flow.setPriority(ids, e.target.value as "1:1"); done(); } }}><option value="">Change tier…</option><option>1:1</option><option>1:few</option><option>1:many</option></select>
        <select className="input ob-select" style={{ width: "auto", padding: "3px 8px" }} value="" aria-label="Change owner" onChange={(e) => { if (e.target.value) { flow.setOwners(ids, e.target.value); done(); } }}><option value="">Change owner…</option>{s.plan.reps.map((r) => <option key={r}>{r}</option>)}</select>
      </>; } : undefined,
    }} />
  );
}
