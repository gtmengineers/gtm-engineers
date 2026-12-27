"use client";
// Outbound › Accounts and People on the one table: the same table as every other list, over the
// records your plays found or you imported. Saved segments are views across the top; select rows to send them into a
// play or add companies to ABM; a row's number opens its record page.
import { useEffect, useMemo, useState } from "react";
import { useRouter } from "next/navigation";
import { PipelineTable, type Preset } from "@/components/outbound-table";
import { post } from "@/components/outbound-agent";
import { addToAbm } from "@/lib/abm-rows";
import type { ViewSpec } from "@/components/outbound-tabletools";

type Kind = "company" | "person";
type Seg = { id: string; name: string; filters: { field: string; op: string; value?: string }[]; count: number };
const OP_TO: Record<string, string> = { is: "is", is_not: "not", contains: "contains", gte: "gt", lte: "lt", exists: "filled", missing: "empty" };
const OP_FROM: Record<string, string> = { is: "is", not: "is_not", contains: "contains", gt: "gte", lt: "lte", filled: "exists", empty: "missing" };
const colOf = (kind: Kind, f: string) => (f === "name" ? (kind === "company" ? "company" : "full_name") : f);
const fieldOf = (kind: Kind, c: string) => (c === (kind === "company" ? "company" : "full_name") ? "name" : c);

export function RecordsTable({ kind }: { kind: Kind }) {
  const router = useRouter();
  const [t, setT] = useState<{ table_id: string; thread_id: string; segments: Seg[] } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [plays, setPlays] = useState<any[]>([]);
  const [msg, setMsg] = useState<string | null>(null);
  const load = () => fetch(`/api/outbound/recordtable?kind=${kind}`, { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) setErr(j.error); else setT(j); }).catch(() => setErr("Couldn't open the table"));
  useEffect(() => { load(); fetch("/api/outbound/plays", { cache: "no-store" }).then((r) => r.json()).then(setPlays).catch(() => {}); }, [kind]); // eslint-disable-line react-hooks/exhaustive-deps
  const presets: Preset[] = useMemo(() => (t?.segments ?? []).map((s) => ({ id: s.id, label: s.name, count: s.count, spec: { filters: s.filters.map((f) => ({ col: colOf(kind, f.field), op: (OP_TO[f.op] ?? "contains") as any, value: f.value })) } })), [t, kind]);
  const live = plays.filter((p) => p.status === "live" && p.entity === kind && ["Signals", "Outbound", "Scoring", "CRM hygiene", "Find contacts", "Meeting prep"].includes(p.job));
  if (err) return <div className="pl-empty"><div><h2>Couldn&apos;t open {kind === "company" ? "Accounts" : "People"}</h2><p className="small dim">{err}</p></div></div>;
  if (!t) return <div className="pl-act" style={{ padding: 24 }}><span className="pl-spin" />Opening…</div>;
  const val = (r: any, k: string) => (r.cells[k]?.status === "done" ? r.cells[k].data ?? r.cells[k].display : null);
  return (
    <PipelineTable tableId={t.table_id} threadId={t.thread_id} shell={{
      heading: { title: kind === "company" ? "Accounts" : "People", sub: msg ?? (kind === "company" ? "Every company your plays found or you saved from a table" : "Everyone your plays found or you saved from a table") },
      presets,
      onSavePreset: async (name: string, spec: ViewSpec) => { const { ok, j } = await post("/api/outbound/audiences", { kind, name, filters: spec.filters.map((f) => ({ field: fieldOf(kind, f.col), op: OP_FROM[f.op] ?? "contains", value: f.value })) }); if (!ok) setMsg(j.error); else load(); },
      // System and ABM fields stay out of sight until shown from the columns menu.
      hidden: ["abm_role", "abm_left", "dnc", "job", "new_domain", "list", "email_sources", "email_status", "fit_score", "last_play_at", "first_line"],
      recordHref: (src) => (src.entity_id ? `/outbound/${kind === "company" ? "accounts" : "people"}/${src.entity_id}` : null),
      steps: kind === "company" ? "company" : "person",
      bulk: (rows, done) => <>
        {live.length > 0 && <select className="input ob-select" style={{ width: "auto", padding: "3px 8px" }} aria-label="Send to a play" value="" onChange={async (e) => {
          const p = live.find((x) => x.id === e.target.value); if (!p) return;
          const records = rows.map((r) => kind === "company" ? { company: val(r, "company"), domain: val(r, "domain"), employees: val(r, "employees"), country: val(r, "country") } : { full_name: val(r, "full_name"), title: val(r, "title"), company: val(r, "company"), domain: val(r, "domain"), email: val(r, "email"), linkedin: val(r, "linkedin") });
          const { ok, j } = await post(`/api/outbound/plays/${p.id}`, { action: "run", rows: records });
          if (!ok) return setMsg(j.error);
          done(); router.push(`/outbound/plays/${p.id}`);
        }}><option value="">Send to a play…</option>{live.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>}
        {kind === "company" && <button className="btn small" title="Add these companies to ABM as tier 2 targets" onClick={async () => {
          try { setMsg(await addToAbm(rows.filter((r) => (r as any).src?.entity_id).map((r) => ({ id: (r as any).src.entity_id, name: String(val(r, "company") ?? ""), domain: String(val(r, "domain") ?? ""), employees: Number(val(r, "employees")) || null, country: val(r, "country") ?? null })), 2)); done(); } catch (e) { setMsg((e as Error).message); }
        }}>Add to ABM</button>}
      </>,
    }} />
  );
}
