"use client";
// Accounts and People: segments on the left, records with every field plays wrote back. Filter, save a segment, send
// records into a play, export; click a record for its page. ABM lives in the same list: a "Targets" segment with ABM's
// columns, and a selection bar (Add to ABM · Start 1:1 program · Add to ads · Make page versions).
import { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { addToAbm, startPrograms, useAbmRows, reloadAbmRows, type AbmRow } from "@/lib/abm-rows";
import { industryOf } from "@/lib/abm-kit";
import { abm } from "@/lib/abm";
import { isLive } from "@/lib/mode";
import { Spark, Delta } from "@/components/datatable";
import { StartProgram, STAGE_LABEL, STAGE_TONE } from "@/components/abm-account";
import { AddToAdsDialog } from "@/components/account-ads-slot";
import { PageVersionsDialog } from "@/components/account-assets-slot";
import type { SlotAccount } from "@/components/account-slot-types";
import { downloadCsv } from "@/lib/csv";
import { post } from "@/components/outbound-agent";
import { Empty, Status } from "@/components/ui";
import { Favicon } from "@/components/datatable";
import { Icon } from "@/components/icons";
import { day, dates } from "@/components/outbound-pages";

type Kind = "company" | "person";
type Filter = { field: string; op: string; value?: string };
type Segment = { id: string; kind: Kind; name: string; filters: Filter[]; count: number };
type Rec = { id: string; key: string; name: string | null; attrs: Record<string, any>; updated_at: string };

const OPS: [string, string][] = [["is", "is"], ["is_not", "is not"], ["contains", "contains"], ["gte", "at least"], ["lte", "at most"], ["exists", "has a value"], ["missing", "is empty"]];
const label = (k: string) => (k === "last_play_at" ? "Last run" : k === "fit_score" ? "Score" : k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase()));
const fitTone = (v: string) => (/keep|good|strong|yes/i.test(v) ? "good" : /drop|poor|bad|no/i.test(v) ? "bad" : "warn");
/** One cell, in words: dates as "9 Oct", scores to 2 places, fit as a dot. */
function cell(f: string, v: any) {
  if (v == null || v === "") return "";
  if (f === "fit") return <Status tone={fitTone(String(v))}>{String(v)[0]!.toUpperCase() + String(v).slice(1)}</Status>;
  if (f.endsWith("_score")) return Number(v).toFixed(2);
  if (f.endsWith("_at")) return day(String(v));
  return dates(String(v));
}
/** A company only known by its domain ("novapartners") reads as a name ("Novapartners"). */
const nice = (n: string) => (n && n === n.toLowerCase() && !n.includes(" ") && !n.includes("@") ? n.replace(/\.[a-z.]+$/, "").replace(/^./, (c) => c.toUpperCase()) : n);
const HIDDEN = new Set(["email", "email_status", "email_sources", "domain", "company", "full_name", "list", "customer", "dnc"]);

export function Audiences({ kind }: { kind: Kind }) {
  const router = useRouter(); const qs = useSearchParams();
  const [segment, setSegment] = useState<string | null>(kind === "company" ? qs.get("segment") : null);
  const abmRows = useAbmRows();
  const targetsView = kind === "company" && segment === "targets";
  const [picked, setPicked] = useState<string[]>([]);
  const [upTo, setUpTo] = useState(200);
  const [dialog, setDialog] = useState<null | "program" | "ads" | "pages">(null);
  const [filters, setFilters] = useState<Filter[]>([]);
  const [data, setData] = useState<{ segments: Segment[]; total: number; rows: Rec[] } | null>(null);
  const [plays, setPlays] = useState<any[]>([]);
  const [sendTo, setSendTo] = useState("");
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(async () => {
    const u = new URLSearchParams({ kind, filters: JSON.stringify(filters) });
    if (segment && segment !== "targets") u.set("segment", segment);
    const r = await fetch(`/api/outbound/audiences?${u}`, { cache: "no-store" });
    if (r.ok) setData(await r.json());
  }, [kind, segment, filters]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { fetch("/api/outbound/plays", { cache: "no-store" }).then((r) => r.json()).then(setPlays).catch(() => {}); }, []);

  const segs = (data?.segments ?? []).filter((s) => s.kind === kind);
  // Records with only a name or domain go last, so the table opens on rows that say something.
  const filled = (r: Rec) => Object.values(r.attrs ?? {}).filter((v) => v != null && v !== "").length;
  const rows = useMemo(() => {
    const all = [...(data?.rows ?? [])];
    if (targetsView) return all.filter((r) => abmRows.byEntity.has(r.id)).sort((a, b) => (abmRows.byEntity.get(a.id)!.tier - abmRows.byEntity.get(b.id)!.tier) || (abmRows.byEntity.get(b.id)!.score - abmRows.byEntity.get(a.id)!.score));
    return all.sort((a, b) => Number(filled(a) < 3) - Number(filled(b) < 3));
  }, [data, targetsView, abmRows.byEntity]);
  const fields = useMemo(() => {
    const count = new Map<string, number>();
    for (const r of rows) for (const k of Object.keys(r.attrs ?? {})) if (!HIDDEN.has(k)) count.set(k, (count.get(k) ?? 0) + 1);
    const first = kind === "company" ? ["employees", "country", "fit", "fit_score", "tier", "route", "last_play", "last_play_at"] : ["title", "company", "route", "last_play", "last_play_at"];
    return [...first.filter((k) => count.has(k)), ...[...count.keys()].filter((k) => !first.includes(k)).sort()].filter((k) => !(targetsView && ["tier", "fit_score", "route", "last_play_at", "about"].includes(k))).slice(0, targetsView ? 3 : 9);
  }, [rows, kind, targetsView]);
  const sel = rows.filter((r) => picked.includes(r.id));
  const slotOf = (r: Rec): SlotAccount => { const ab = abmRows.byEntity.get(r.id); const name = nice(r.name ?? r.attrs.company ?? r.key); return { entityId: r.id, abmAccountId: ab?.accountId ?? null, name, domain: r.attrs.domain ?? r.key, tier: ab?.tier ?? null, industry: isLive() ? (r.attrs.industry ?? null) : industryOf(name, r.attrs.industry), employees: Number(r.attrs.employees) || null }; };
  const lite = (r: Rec) => ({ id: r.id, name: nice(r.name ?? r.attrs.company ?? r.key), domain: r.attrs.domain ?? r.key, employees: Number(r.attrs.employees) || null, country: r.attrs.country ?? null });
  const allPicked = rows.length > 0 && rows.every((r) => picked.includes(r.id));
  async function addSel(tier: 1 | 2 | 3) { setMsg(null); try { setMsg(await addToAbm(sel.map(lite), tier)); setPicked([]); } catch (e) { setMsg((e as Error).message); } }
  async function removeSel() {
    setMsg(null);
    try {
      if (!isLive()) abm.unpick(sel.map((r) => r.id));
      else for (const r of sel) { const ab = abmRows.byEntity.get(r.id); if (ab) await fetch(`/api/abm/accounts/${ab.accountId}`, { method: "DELETE" }); }
      reloadAbmRows(); setPicked([]);
    } catch (e) { setMsg((e as Error).message); }
  }
  // Plays that start from records (not a search) and match this kind can take these records.
  const targets = plays.filter((p) => p.status === "live" && p.entity === kind && ["Signals", "Outbound", "Scoring", "CRM hygiene", "Find contacts", "Meeting prep"].includes(p.job));

  const [naming, setNaming] = useState<string | null>(null);  // the segment name, typed in place (no browser prompt)
  async function saveSegment() {
    const name = (naming ?? "").trim();
    if (!name) return setNaming("");
    setNaming(null);
    const { ok, j } = await post("/api/outbound/audiences", { kind, name, filters });
    if (!ok) return setMsg(j.error);
    setFilters([]); setSegment(j.id); load();
  }
  async function send() {
    const p = plays.find((x) => x.id === sendTo);
    if (!p) return;
    const records = rows.map((r) => kind === "company"
      ? { company: r.name ?? r.attrs.company, domain: r.attrs.domain ?? r.key, employees: r.attrs.employees, country: r.attrs.country }
      : { full_name: r.name ?? r.attrs.full_name, title: r.attrs.title, company: r.attrs.company, domain: r.attrs.domain, email: r.attrs.email, linkedin: r.attrs.linkedin });
    const { ok, j } = await post(`/api/outbound/plays/${p.id}`, { action: "run", rows: records });
    if (!ok) return setMsg(j.error);
    router.push(`/outbound/plays/${p.id}`);
  }

  return (
    <div className="pl-full">
      <section className="pl-main">
        <div className="pl-top">
          <h1>{targetsView ? "ABM targets" : segment ? segs.find((s) => s.id === segment)?.name : kind === "company" ? "Accounts" : "People"}</h1>
          <span className="small dim">{(targetsView ? rows.length : data?.total ?? 0).toLocaleString("en-US")}</span>
          <span className="grow" />
          {targets.length > 0 && rows.length > 0 && (
            <span className="row" style={{ gap: 4 }}>
              <select aria-label="Send to" className="input" style={{ width: 220, padding: "4px 8px" }} value={sendTo} onChange={(e) => setSendTo(e.target.value)}>
                <option value="">Send to a play…</option>
                {targets.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
              </select>
              <button className="btn small primary" disabled={!sendTo} onClick={send}>Send {rows.length}</button>
            </span>
          )}
          <button className="btn small" disabled={!rows.length} onClick={() => downloadCsv(kind === "company" ? "companies" : "people", ["Name", kind === "company" ? "Domain" : "Email", ...fields.map(label)], rows.map((r) => [r.name, kind === "company" ? r.attrs.domain ?? r.key : r.attrs.email ?? "", ...fields.map((f) => r.attrs[f])]))}>Export CSV</button>
        </div>
        <div className="pl-segchips" role="tablist" aria-label="Segments">
          <button role="tab" aria-selected={!segment} className={!segment ? "on" : ""} onClick={() => { setSegment(null); setPicked([]); }}>All {kind === "company" ? "accounts" : "people"}{!segment && data ? <span className="dim">{data.total.toLocaleString("en-US")}</span> : null}</button>
          {kind === "company" && <button role="tab" aria-selected={targetsView} className={targetsView ? "on" : ""} title="ABM target accounts: tier, stage, score, buying group, program" onClick={() => { setSegment("targets"); setFilters([]); setPicked([]); }}>ABM targets<span className="dim">{abmRows.rows.length}</span></button>}
          {segs.map((s) => <button key={s.id} role="tab" aria-selected={segment === s.id} className={segment === s.id ? "on" : ""} onClick={() => { setSegment(s.id); setFilters([]); setPicked([]); }}>{s.name}<span className="dim">{s.count}</span></button>)}
          <button className="pl-segnew" title="Add a filter below, then save it as a segment" onClick={() => { setSegment(null); if (!filters.length) setFilters([{ field: fields[0] ?? "", op: "is", value: "" }]); }}>+ New segment</button>
        </div>
        {!segment && (
          <div className="pl-bar">
            {filters.map((f, i) => (
              <span key={i} className="row" style={{ gap: 4 }}>
                <input aria-label="Field" className="input" style={{ width: 130 }} list="pl-fields" value={f.field} placeholder="Field" onChange={(e) => setFilters(filters.map((x, j) => (j === i ? { ...x, field: e.target.value } : x)))} />
                <select aria-label="Condition" className="input" style={{ width: 120, padding: "4px 8px" }} value={f.op} onChange={(e) => setFilters(filters.map((x, j) => (j === i ? { ...x, op: e.target.value } : x)))}>{OPS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
                {!["exists", "missing"].includes(f.op) && <input aria-label="Value" className="input" style={{ width: 120 }} value={f.value ?? ""} placeholder="Value" onChange={(e) => setFilters(filters.map((x, j) => (j === i ? { ...x, value: e.target.value } : x)))} />}
                <button className="btn ghost small" title="Remove" onClick={() => setFilters(filters.filter((_, j) => j !== i))}><Icon name="x" size={14} /></button>
              </span>
            ))}
            <datalist id="pl-fields">{fields.map((f) => <option key={f} value={f}>{label(f)}</option>)}</datalist>
            <button className="btn small" onClick={() => setFilters([...filters, { field: fields[0] ?? "", op: "is", value: "" }])}><Icon name="filter" size={14} />Filter</button>
            {filters.length > 0 && (naming === null
              ? <button className="btn small primary" onClick={() => setNaming("")}>Save segment</button>
              : <span className="row" style={{ gap: 4 }}><input className="input" style={{ width: 180 }} autoFocus aria-label="Segment name" placeholder="Name this segment" value={naming} onChange={(e) => setNaming(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") saveSegment(); if (e.key === "Escape") setNaming(null); }} /><button className="btn small primary" disabled={!naming.trim()} onClick={saveSegment}>Save</button><button className="btn ghost small" onClick={() => setNaming(null)}>Cancel</button></span>)}
            {msg && <span className="small" style={{ color: "var(--bad)" }}>{msg}</span>}
          </div>
        )}
        {kind === "company" && sel.length > 0 && (
          <div className="pl-bar selbar" role="toolbar" aria-label="Selected accounts">
            <b>{sel.length} selected</b>
            <select aria-label="Add to ABM" className="input" style={{ width: 150 }} value="" onChange={(e) => e.target.value && addSel(Number(e.target.value) as 1 | 2 | 3)}>
              <option value="">Add to ABM…</option>{[1, 2, 3].map((t) => <option key={t} value={t}>Add as tier {t}</option>)}
            </select>
            <button className="btn small" onClick={() => setDialog("program")}>Start 1:1 program</button>
            <button className="btn small" onClick={() => setDialog("ads")}>Add to LinkedIn ads</button>
            <button className="btn small" onClick={() => setDialog("pages")}>Make 1:1 pages</button>
            {targetsView && <button className="btn ghost small" onClick={removeSel}>Remove from ABM</button>}
            <span className="grow" />
            <button className="btn ghost small" onClick={() => setPicked([])}>Clear</button>
          </div>
        )}
        {msg && kind === "company" && segment && <div className="pl-bar"><span className="small">{msg}</span></div>}
        <div className="pl-gridwrap">
          {!rows.length ? (
            <div className="pl-empty"><Empty icon={kind === "company" ? "building" : "users"} title={`No ${kind === "company" ? "accounts" : "people"} yet`} action={<span className="row"><Link className="btn primary" href="/outbound/plays?new=1">New play</Link><Link className="btn" href="/outbound/settings?tab=lists">Import customers</Link></span>} /></div>
          ) : (
            <table className="pl-list">
              <thead><tr>{kind === "company" && <th style={{ width: 28 }}><input type="checkbox" aria-label="Select all" checked={allPicked} onChange={() => setPicked(allPicked ? [] : rows.map((r) => r.id))} /></th>}<th>{kind === "company" ? "Company" : "Name"}</th><th>{kind === "company" ? "Domain" : "Email"}</th>{kind === "person" && <th>Email check</th>}
                {targetsView && <><th title="Tier 1: 1:1 · Tier 2: 1:few · Tier 3: on signals">Tier</th><th title="Unknown → Aware → Engaged → Opportunity, and days in it">Stage</th><th className="num" title="0–100 from signals, with decay; the line is 14 days">Score</th><th title="Buying roles with someone you can reach, of 5">Buying group</th><th>Program</th><th>Owner</th></>}
                {fields.map((f) => <th key={f} className={f === "employees" || f.endsWith("_score") ? "num" : ""}>{label(f)}</th>)}</tr></thead>
              <tbody>{rows.slice(0, upTo).map((r) => (
                <tr key={r.id} className={picked.includes(r.id) ? "picked" : ""}>
                  {kind === "company" && <td><input type="checkbox" aria-label={`Select ${nice(r.name ?? r.attrs.company ?? r.key)}`} checked={picked.includes(r.id)} onChange={() => setPicked(picked.includes(r.id) ? picked.filter((x) => x !== r.id) : [...picked, r.id])} /></td>}
                  <td style={{ fontWeight: 500 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{kind === "company" && <Favicon domain={r.attrs.domain ?? r.key} name={nice(r.name ?? r.attrs.company ?? r.key)} size={16} />}<Link href={`/outbound/${kind === "company" ? "accounts" : "people"}/${r.id}`}>{nice(r.name ?? r.attrs.company ?? r.key)}</Link>{!targetsView && abmRows.byEntity.get(r.id) && <span className={`tag ${abmRows.byEntity.get(r.id)!.tier === 1 ? "acc" : "mute"}`} title="ABM target" style={{ marginLeft: 4 }}>T{abmRows.byEntity.get(r.id)!.tier}</span>}</span>{r.attrs.customer === "yes" && <span className="tag good" style={{ marginLeft: 8 }}>Customer</span>}{r.attrs.dnc === "yes" && <span className="tag bad" style={{ marginLeft: 8 }}>Never contact</span>}</td>
                  <td className="small dim">{kind === "company" ? r.attrs.domain ?? r.key : r.attrs.email ?? ""}</td>
                  {kind === "person" && <td className="nowrap">{r.attrs.email ? <EmailBadge s={r.attrs.email_status} n={r.attrs.email_sources} /> : <span className="sub">—</span>}</td>}
                  {targetsView && <AbmCells x={abmRows.byEntity.get(r.id)!} />}
                  {fields.map((f) => <td key={f} title={typeof r.attrs[f] === "string" && r.attrs[f].length > 30 ? r.attrs[f] : undefined} className={`small ${f === "employees" || f.endsWith("_score") ? "num" : ""}`}>{cell(f, r.attrs[f])}</td>)}
                </tr>
              ))}</tbody>
            </table>
          )}
          {rows.length > upTo && <button className="btn ghost small" onClick={() => setUpTo(upTo + 200)}>Show {Math.min(200, rows.length - upTo)} more of {rows.length.toLocaleString("en-US")}</button>}
          {!targetsView && data && data.total > (data.rows?.length ?? 0) && rows.length <= upTo && <span className="small dim">The {data.rows.length.toLocaleString("en-US")} newest of {data.total.toLocaleString("en-US")}. Filter to see the others.</span>}
        </div>
      </section>
      {dialog === "program" && <StartProgram name={sel.length === 1 ? lite(sel[0]!).name : `${sel.length} accounts`} onClose={() => setDialog(null)} onStart={async (t) => { setDialog(null); try { await startPrograms(sel.map(lite), t); setPicked([]); if (sel.length === 1) router.push(`/outbound/accounts/${sel[0]!.id}?tab=plan`); else setMsg(`Filling ${sel.length} plans · each waits for your approval on its account`); } catch (e) { setMsg((e as Error).message); } }} />}
      {dialog === "ads" && <AddToAdsDialog accounts={sel.map(slotOf)} onClose={() => setDialog(null)} />}
      {dialog === "pages" && <PageVersionsDialog accounts={sel.map(slotOf)} onClose={() => setDialog(null)} />}
    </div>
  );
}

/** ABM's columns on a target row: tier, stage and days, score with its 14-day line, committee coverage, program, owner. */
function AbmCells({ x }: { x: AbmRow }) {
  const n = x.coverage.filled.length;
  return <>
    <td><span className={`tag ${x.tier === 1 ? "acc" : "mute"}`}>T{x.tier}</span></td>
    <td title={`${STAGE_LABEL[x.stage]} for ${x.daysInStage} days`}><Status tone={STAGE_TONE[x.stage]}>{STAGE_LABEL[x.stage]}</Status><span className="dim"> · {x.daysInStage >= 119 ? "120+" : x.daysInStage} d</span></td>
    <td className="num"><span className="row" style={{ gap: 6, flexWrap: "nowrap", justifyContent: "flex-end" }}><b>{x.score}</b>{x.line && <Spark data={x.line} w={40} h={14} tone="var(--ag-outbound)" />}<Delta n={x.delta} /></span></td>
    <td title={x.coverage.missing.length ? `Missing: ${x.coverage.missing.join(", ")}` : "Every role covered"}><span className="covbar small">{[0, 1, 2, 3, 4].map((i) => <i key={i} className={i < n ? "on" : ""} />)}</span> <span className={n < 3 ? "warnt" : "dim"}>{n}/5</span></td>
    <td>{x.program ? <span className="tag acc">{x.program.chip}</span> : <span className="dim">–</span>}</td>
    <td className="dim">{x.owner || "–"}</td>
  </>;
}

/** How sure we are of an email: verified, risky (the server accepts all mail) or found but not verified. */
export function EmailBadge({ s, n, chain }: { s?: string; n?: number; chain?: string }) {
  const [l, tone] = s === "verified" ? ["Verified", "good"] : s === "risky" ? ["May bounce", "warn"] : s === "found" ? ["Not verified", "acc"] : ["Not checked", "mute"];
  // The hover names each source that tried, found and checked it, in order.
  return <span className={`status ${tone}`} title={chain || (n ? `${n} source${n > 1 ? "s" : ""} tried` : "Imported; not checked by a play yet")}><i />{l}</span>;
}
