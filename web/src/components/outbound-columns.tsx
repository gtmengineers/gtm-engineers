"use client";
// Columns by hand, in the table's side panel: add an enrichment (inputs mapped to columns, providers, "Only run if",
// auto-run, the credit estimate before running), a waterfall column's provider order, coverage per provider, and run
// settings. Waterfall providers are named; nothing else names a supplier.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { post } from "@/components/outbound-agent";
import { ToolLogo } from "@/components/tool-logo";
import { Icon } from "@/components/icons";
import { SavedTab } from "@/components/table-saved";
import { SchedAt, type Which } from "@/components/table-schedules";
import { RemoteSelect } from "@/components/own-accounts";
import { readable as readableRule } from "@/components/outbound-agent";
import { fmtHour } from "@/lib/dates";
import { cents } from "@/lib/money";

type Inp = { key: string; label: string; optional?: boolean };
type Item = { price?: { usual: number; up: number }; id: string; group: string; label: string; gives: string; inputs: Inp[]; text?: { key: string; label: string; placeholder: string }; merge?: boolean; waterfall?: string; needs?: string; spawn?: boolean; fields?: { key: string; label: string; type: "text" | "long" | "select" | "tables" | "columns" | "column" | "tablecol" | "remote"; options?: [string, string][]; placeholder?: string; when?: [string, string]; of?: string }[]; guess: Record<string, string> };
type Finder = { key: string; name: string; credits_per_100: number; found_rate: number; needs: string; bills_miss?: boolean };
type Prefs = { mode: "automatic" | "custom"; finders?: { key: string; on: boolean }[]; providers?: { key: string; on: boolean }[]; verifier?: string; catch_all?: boolean; drop_role?: boolean; drop_free?: boolean; recheck_days?: number; check?: string | null; mobile_only?: boolean; cap_usd: number };
type Provs = { workspace: Prefs; finders: Finder[]; verifiers?: { key: string; name: string; credits_per_100: number }[]; checks?: { key: string; name: string; credits_per_100: number }[]; cap_credits: number };
type Panel = { present?: string[]; steps?: string[]; rows: number; options: { value: string; label: string }[]; catalog: Item[]; providers: Record<string, Provs>; tables?: { id: string; name: string; columns?: { key: string; name: string }[] }[] };
type Est = { rows: number; up: number; usual: number; free: boolean };
type Cov = { name: string; kind: string; total: number; ran: number; found: number; not_found: number; skipped: number; not_run: number; slices: { name: string; rows: number; pct: number; credits: number; row_ids: string[] }[]; not_found_rows: string[]; not_found_credits: number; credits: number; per_found: number | null; checks: Record<string, number> };
export type ColRef = { key: string; name: string; kind: string; config: any; run_condition: string | null };

const NEEDS: Record<string, string> = { linkedin: "LinkedIn link", name: "Name + domain", either: "LinkedIn or name + domain" };
/** Email keeps its list in `finders`; the other types in `providers`. */
const listOf = (p: Prefs) => p.finders ?? p.providers ?? [];
const withList = (p: Prefs, l: { key: string; on: boolean }[]): Partial<Prefs> => (p.finders ? { finders: l } : { providers: l });
const SLICE = ["var(--c1)", "var(--c2)", "var(--c3)", "var(--c5)", "var(--c4)", "#0b7d55", "#a85c06"];
export const sliceColor = (i: number, name: string) => (name === "Not found" ? "var(--n300)" : SLICE[i % SLICE.length]!);
const fmt = (n: number) => n.toLocaleString("en-US");

// Each enrichment's icon and color in the picker.
type Look = { icon?: string; tone: "blue" | "green" | "violet" | "amber" | "rose" | "teal" | "n"; logo?: string };
const GROUP_LOOK: Record<string, Look> = { Waterfalls: { icon: "layers", tone: "blue" }, "People and company": { icon: "users", tone: "green" }, Web: { icon: "globe", tone: "teal" }, "AI and logic": { icon: "sparkles", tone: "violet" }, "Clean up": { icon: "wand", tone: "n" }, Tables: { icon: "grid", tone: "n" }, Actions: { icon: "send", tone: "amber" } };
const PICK_LOOK: Record<string, Look> = {
  instantly_campaign: { tone: "amber", logo: "Instantly" }, smartlead_campaign: { tone: "amber", logo: "Smartlead" }, instantly_lead: { tone: "amber", logo: "Instantly" }, smartlead_lead: { tone: "amber", logo: "Smartlead" },
  heyreach_campaign: { tone: "amber", logo: "HeyReach" }, heyreach_list: { tone: "amber", logo: "HeyReach" }, heyreach_stop: { tone: "amber", logo: "HeyReach" }, heyreach_remove: { tone: "amber", logo: "HeyReach" }, heyreach_tags: { tone: "amber", logo: "HeyReach" },
  lemlist_campaign: { tone: "amber", logo: "lemlist" }, mixmax_sequence: { tone: "amber", logo: "Mixmax" }, attio_person: { tone: "amber", logo: "Attio" }, hubspot_more: { tone: "amber", logo: "HubSpot" }, luma_status: { tone: "amber", logo: "Luma" },
  http: { icon: "globe", tone: "n" }, verify_email: { icon: "check", tone: "blue" }, person_profile: { icon: "user", tone: "green" }, latest_posts: { tone: "blue", logo: "LinkedIn" }, similar_companies: { icon: "building", tone: "green" },
  work_email: { icon: "mail", tone: "blue" }, phone: { icon: "chat", tone: "blue" }, personal_email: { icon: "at", tone: "blue" }, linkedin: { tone: "blue", logo: "LinkedIn" },
  domain: { icon: "globe", tone: "blue" }, company: { icon: "building", tone: "blue" },
  find_people: { icon: "users", tone: "green" }, decision_maker: { icon: "user", tone: "green" }, job_change: { icon: "arrow", tone: "green" }, hiring: { icon: "megaphone", tone: "green" },
  funding: { icon: "trending", tone: "green" }, news: { icon: "file", tone: "green" }, tech: { icon: "package", tone: "green" },
  research: { icon: "search", tone: "teal" }, ai: { icon: "sparkles", tone: "violet" }, formula: { icon: "wand", tone: "violet" }, merge: { icon: "branch", tone: "violet" },
  link: { icon: "grid", tone: "n" }, crm_push: { tone: "amber", logo: "HubSpot" }, slack: { tone: "amber", logo: "Slack" }, write_table: { icon: "list", tone: "amber" },
  webhook: { icon: "plug", tone: "amber" }, app: { icon: "puzzle", tone: "amber" }, audience: { icon: "target", tone: "amber" },
  headcount: { icon: "users", tone: "green" }, web_traffic: { icon: "trending", tone: "green" }, open_roles: { icon: "megaphone", tone: "green" }, domain_emails: { icon: "mail", tone: "green" }, email_pattern: { icon: "at", tone: "green" },
  scrape_page: { icon: "globe", tone: "teal" }, read_file: { icon: "file", tone: "teal" }, tidy_domain: { icon: "globe", tone: "n" }, tidy_company: { icon: "building", tone: "n" }, tidy_location: { icon: "pin", tone: "n" }, find_pattern: { icon: "search", tone: "n" },
  sig_ads: { icon: "megaphone", tone: "rose" }, sig_traffic: { icon: "trending", tone: "rose" }, sig_site: { icon: "globe", tone: "rose" }, sig_jobs: { icon: "users", tone: "rose" }, sig_tech: { icon: "package", tone: "rose" }, sig_migration: { icon: "refresh", tone: "rose" }, sig_compliance: { icon: "check", tone: "rose" }, sig_complaints: { icon: "chat", tone: "rose" }, sig_sec: { icon: "file", tone: "rose" }, sig_rfp: { icon: "inbox", tone: "rose" },
  social_activity: { tone: "blue", logo: "LinkedIn" }, find_posts: { icon: "search", tone: "blue" }, find_companies_col: { icon: "building", tone: "green" }, new_hires: { icon: "users", tone: "green" }, personality: { icon: "user", tone: "violet" },
  spintax: { icon: "refresh", tone: "violet" }, round_robin: { icon: "users", tone: "violet" }, wait: { icon: "clock", tone: "violet" }, archive_row: { icon: "folder", tone: "violet" },
};

function usePanel(tableId: string) {
  const [p, setP] = useState<Panel | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch(`/api/outbound/columns?table_id=${tableId}`, { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) setErr(j.error); else setP(j); }).catch(() => setErr("Couldn't load")); }, [tableId]);
  return { p, err };
}

function EstimateBox({ est, label }: { est: { first10?: Est; all?: Est } | null; label?: string }) {
  if (!est?.all) return null;
  const a = est.all, t = est.first10;
  // One quiet line; the most it can cost is in the hover.
  if (a.free) return <span className="tiny dim">{label ?? `${fmt(a.rows)} rows`} · free</span>;
  return <span className="tiny dim" title={`At most ${cents(a.up)}${t && t.rows < a.rows ? ` · 10 rows: usually ${cents(t.usual)}` : ""} · most misses are free`}>{label ?? `${fmt(a.rows)} rows`} · usually {cents(a.usual)}</span>;
}

/** The provider list for an email waterfall: Automatic, or your order (move, switch on/off). */
function ProviderList({ p, finders, set, found, noun = "it" }: { p: Prefs; finders: Finder[]; set: (x: Partial<Prefs>) => void; found?: Record<string, number>; noun?: string }) {
  const by = new Map(finders.map((f) => [f.key, f]));
  const list = listOf(p);
  const move = (i: number, d: -1 | 1) => { const j = i + d; if (j < 0 || j >= list.length) return; const l = [...list]; [l[i], l[j]] = [l[j]!, l[i]!]; set(withList(p, l)); };
  let n = 0;
  return (
    <div className="col" style={{ gap: 8 }}>
      <div className="spread"><span className="small dim">Order</span>
        <div className="chips">
          <button className={p.mode === "automatic" ? "on" : ""} onClick={() => set({ mode: "automatic" })} title="We pick the order: cheapest first">Automatic</button>
          <button className={p.mode === "custom" ? "on" : ""} onClick={() => set({ mode: "custom" })} title="Tried in your order, top first, until one finds it">My order</button>
        </div>
      </div>
      {p.mode === "automatic" ? <span className="tiny dim">Cheapest first, across {finders.length} providers, only those this row&apos;s data can feed. Each value shows who found it.</span> : (
        <div className="ob-provwrap"><table className="ob-provs">
          <colgroup><col style={{ width: 46 }} /><col /><col style={{ width: 52 }} /><col style={{ width: 44 }} /><col style={{ width: 26 }} /></colgroup>
          <thead><tr><th /><th>Provider</th><th className="num" title="For 100 found; misses are free">Per 100</th><th className="num" title={found ? "Found in this table so far" : "Found rate across all users"}>{found ? "Here" : "Found"}</th><th /></tr></thead>
          <tbody>{list.map((f, i) => { const x = by.get(f.key); if (!x) return null; return (
            <tr key={f.key} className={f.on ? undefined : "off"}>
              <td className="nowrap"><button className="ob-mv" aria-label={`Move ${x.name} up`} disabled={i === 0} onClick={() => move(i, -1)}>↑</button><button className="ob-mv" aria-label={`Move ${x.name} down`} disabled={i === list.length - 1} onClick={() => move(i, 1)}>↓</button></td>
              <td><div className="ob-pname"><span className="mono tiny dim">{f.on ? ++n : "–"}</span>{x.name}</div><div className="tiny dim">{NEEDS[x.needs] ?? x.needs}{x.bills_miss ? " · misses billed" : ""}</div></td>
              <td className="num mono">{cents(x.credits_per_100)}</td>
              <td className="num mono">{found ? (found[x.name] !== undefined ? `${Math.round(found[x.name]! * 100)}%` : "–") : `${Math.round(x.found_rate * 100)}%`}</td>
              <td><input type="checkbox" aria-label={`${x.name} on`} checked={f.on} onChange={() => set(withList(p, list.map((y, k) => (k === i ? { ...y, on: !y.on } : y))))} /></td>
            </tr>); })}</tbody>
        </table></div>
      )}
      {p.mode === "custom" && <span className="tiny dim">{list.filter((f) => f.on).length} of {list.length} on · top first until one finds {noun}</span>}
    </div>
  );
}

function Checks({ p, set, prov, cap, setCap }: { p: Prefs; set: (x: Partial<Prefs>) => void; prov: Provs; cap: number; setCap: (n: number) => void }) {
  const capRow = <label className="spread small"><span className="dim">Most per row</span><span className="row" style={{ gap: 6 }}><CentsInput cents={cap} onCents={setCap} label="Most per row" /></span></label>;
  if (p.finders && prov.verifiers) return (
    <div className="col" style={{ gap: 8 }}>
      <label className="spread small"><span className="dim">Check with</span>
        <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={p.verifier} onChange={(e) => set({ verifier: e.target.value })}>{prov.verifiers.map((v) => <option key={v.key} value={v.key}>{v.name} · {cents(v.credits_per_100)}/100</option>)}</select>
      </label>
      <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!p.catch_all} onChange={() => set({ catch_all: !p.catch_all })} />Double-check unsure emails</label>
      <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!p.drop_role} onChange={() => set({ drop_role: !p.drop_role })} />Skip info@ and sales@</label>
      {capRow}
    </div>
  );
  return (
    <div className="col" style={{ gap: 8 }}>
      {prov.checks?.length ? <>
        <label className="spread small"><span className="dim">Check each number</span>
          <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={p.check ?? ""} onChange={(e) => set({ check: e.target.value || null })}><option value="">No check</option>{prov.checks.map((c) => <option key={c.key} value={c.key}>{c.name} · {cents(c.credits_per_100)}/100</option>)}</select>
        </label>
        <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!p.mobile_only} onChange={() => set({ mobile_only: !p.mobile_only })} />Mobile numbers only (skip landlines)</label>
      </> : null}
      {capRow}
    </div>
  );
}

type PickOpts = { region?: string; only?: string };
/** Use AI: Generate | Configure; Text/Data or Web Search; a saved agent; outputs as rows; Examples. */
function AiSetup({ item, text, setText, outputs, setOutputs, examples, setExamples, onSwitch, onSaved, children }: { item: Item; text: string; setText: (s: string) => void; outputs: string; setOutputs: (s: string) => void; examples: string; setExamples: (s: string) => void; onSwitch: (id: "ai" | "research") => void; onSaved: () => void; children: ReactNode }) {
  const [tab, setTab] = useState<"generate" | "configure">(text.trim() ? "configure" : "generate");
  const [words, setWords] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null); const [made, setMade] = useState(false);
  const rows = outputs.split(/\n/).map((l) => l.trim()).filter(Boolean).map((l) => { const [n, t] = l.split(":").map((x) => x.trim()); return { name: n ?? "", type: /num/i.test(t ?? "") ? "number" : /yes|bool/i.test(t ?? "") ? "yes/no" : "text" }; });
  const setRows = (r: { name: string; type: string }[]) => setOutputs(r.map((x) => `${x.name}: ${x.type}`).join("\n"));
  const toRows = (o: { name: string; type: string }[]) => setRows(o.map((x) => ({ name: x.name, type: x.type === "yesno" ? "yes/no" : x.type })));
  async function generate() {
    setBusy(true); setErr(null);
    const { ok, j } = made || text.trim()
      ? await post("/api/outbound/saved", { action: "rewrite", change: words, prompt: text, outputs: rows.map((r) => ({ name: r.name, type: r.type === "yes/no" ? "yesno" : r.type })) })
      : await post("/api/outbound/saved", { action: "draft", words });
    setBusy(false); if (!ok) return setErr(j.error);
    setText(j.prompt); if (j.outputs?.length) toRows(j.outputs); if (typeof j.web === "boolean") onSwitch(j.web ? "research" : "ai"); setMade(true); setWords(""); setTab("configure");
  }
  async function fromPrompt() { setBusy(true); const { ok, j } = await post("/api/outbound/saved", { action: "rewrite", change: "Define the outputs this prompt should return; keep the prompt as it is", prompt: text, outputs: [] }); setBusy(false); if (ok && j.outputs?.length) toRows(j.outputs); }
  return <div className="col" style={{ gap: 10 }}>
    <div className="tb-ptabs wf-tabs" role="tablist"><button role="tab" aria-selected={tab === "generate"} className={tab === "generate" ? "on" : ""} onClick={() => setTab("generate")}>Generate</button><button role="tab" aria-selected={tab === "configure"} className={tab === "configure" ? "on" : ""} onClick={() => setTab("configure")}>Configure</button></div>
    {tab === "generate" ? <div className="col" style={{ gap: 6 }}>
      <textarea className="input" rows={4} autoFocus placeholder={text.trim() ? "What should change?" : "E.g., Find the CEO of the company and their LinkedIn profile..."} value={words} onChange={(e) => setWords(e.target.value)} onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter" && words.trim()) generate(); }} />
      <button className="btn small" style={{ alignSelf: "flex-start" }} disabled={busy || !words.trim()} onClick={generate}><Icon name="sparkles" size={12} />{busy ? "Writing…" : made || text.trim() ? "Improve" : "Generate"}</button>
      <span className="tiny dim">Your Claude writes the prompt and outputs. Nothing runs until you add the column.</span>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
    </div> : <>
      <div className="spread small"><span title="Text/Data works from what's in the row; Web Search looks it up and gives the source">Use case <Icon name="info" size={11} /></span><div className="chips"><button className={item.id === "ai" ? "on" : ""} onClick={() => onSwitch("ai")}>Text/Data</button><button className={item.id === "research" ? "on" : ""} onClick={() => onSwitch("research")}>Web Search</button></div></div>
      <span className="tiny dim" style={{ marginTop: -6 }}>{item.id === "ai" ? "Writes, sorts or pulls out from what's in the row." : "Looks it up on the web and gives the source."}</span>
      <div className="tb-agentcard"><Icon name="bookmark" size={14} /><span className="col" style={{ gap: 0, flex: 1 }}><span className="small">Use a saved agent</span><span className="tiny dim">Your team's prompts, tested and versioned</span></span><button className="btn small ghost" onClick={onSaved}>Browse</button></div>
      {children}
      {item.id === "ai" && <div className="col" style={{ gap: 4 }}>
        <div className="spread"><b className="small">Define outputs</b><button className="linkbtn small" disabled={busy || !text.trim()} onClick={fromPrompt}>{busy ? "Working…" : "Generate from prompt"}</button></div>
        {rows.map((r, i) => <div key={i} className="row tb-outrow"><input className="input" aria-label="Output name" placeholder="name" value={r.name} onChange={(e) => setRows(rows.map((x, k) => (k === i ? { ...x, name: e.target.value.replace(/\s+/g, "_") } : x)))} /><select className="input ob-select" aria-label="Output type" value={r.type} onChange={(e) => setRows(rows.map((x, k) => (k === i ? { ...x, type: e.target.value } : x)))}><option value="text">Text</option><option value="number">Number</option><option value="yes/no">Yes / No</option></select><button className="wf-ic" aria-label="Remove output" onClick={() => setRows(rows.filter((_, k) => k !== i))}><Icon name="x" size={12} /></button></div>)}
        <button className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setRows([...rows, { name: "", type: "text" }])}>+ Add output</button>
        <span className="tiny dim">Output format: {rows.length ? "Fields" : "Text"}</span>
      </div>}
      <details className="tb-optin"><summary className="small">Examples</summary><textarea className="input" rows={3} placeholder={"Row: Acme, acme.com\nAnswer: …"} value={examples} onChange={(e) => setExamples(e.target.value)} /><span className="tiny dim">A few right answers help your Claude get the rest right.</span></details>
    </>}
  </div>;
}
function LogoStack({ names }: { names: string[] }) {
  return <span className="wf-stack" title={names.join(", ")}>{names.slice(0, 3).map((n) => <span key={n}><ToolLogo name={n} size={18} /></span>)}{names.length > 3 && <em>+{names.length - 3}</em>}</span>;
}
type At = { hour: number | null; tz: string; which: Which };
const AT0 = (): At => ({ hour: null, tz: (() => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"; } catch { return "UTC"; } })(), which: "all" });
function RunRules({ cond, setCond, auto, setAuto, options, upkeep, tableId }: { cond: string; setCond: (s: string) => void; auto: boolean; setAuto: (b: boolean) => void; options: Panel["options"]; tableId?: string; upkeep?: { days: number; setDays: (n: number) => void; change: boolean; setChange: (b: boolean) => void; at?: At; setAt?: (a: At) => void } }) {
  const presets = useMemo(() => [["", "Always"], ...options.filter((o) => !o.value.includes(".")).slice(0, 12).map((o) => [`!!{{${o.value}}}`, `${o.label} has a value`]), ...options.filter((o) => !o.value.includes(".")).slice(0, 12).map((o) => [`!{{${o.value}}}`, `${o.label} is empty`])], [options]);
  const known = presets.some(([v]) => v === cond);
  const [own, setOwn] = useState(!known);
  // In words, not code: the customer's Claude turns the sentence into the rule,
  // tried on the first rows, and the rule shows back in words.
  const [words, setWords] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function make() {
    if (!tableId) return; setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/columns", { action: "formula_words", table_id: tableId, words: `true when this is so, false otherwise: ${words}` });
    setBusy(false); if (!ok) return setErr(j.error); setCond(String(j.expr ?? ""));
  }
  const days = upkeep ? upkeep.days : 0;
  const next = days > 0 ? [1, 2, 3].map((n) => new Date(Date.now() + n * days * 86_400_000).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })) : [];
  return (
    <div className="col" style={{ gap: 8 }}>
      <label className="spread small"><span className="dim">Only run if</span>
        <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={own ? "__own" : cond} onChange={(e) => { if (e.target.value === "__own") setOwn(true); else { setOwn(false); setCond(e.target.value); } }}>
          {presets.map(([v, l]) => <option key={v} value={v}>{l}</option>)}<option value="__own">Describe it…</option>
        </select>
      </label>
      {own && <div className="col" style={{ gap: 6 }}>
        <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input className="input" aria-label="Only run if, in words" placeholder="Describe when it should run" value={words} onChange={(e) => setWords(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && words.trim()) { e.preventDefault(); make(); } }} /><button type="button" className="btn small" disabled={busy || !words.trim() || !tableId} onClick={make}>{busy ? "Making…" : "Make the rule"}</button></div>
        {cond && <span className="tiny"><span className="dim">Runs only if </span>{readableRule(cond)}</span>}
        {err && <span className="tiny" style={{ color: "var(--er)" }}>{err}</span>}
      </div>}
      <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={auto} onChange={() => setAuto(!auto)} />Run on new rows automatically</label>
      {upkeep && <>
        <label className="spread small"><span className="dim">Re-run on a schedule</span>
          <select className="input ob-select" style={{ width: "auto" }} value={upkeep.days} onChange={(e) => upkeep.setDays(Number(e.target.value))}>{[[0, "Never"], [1, "Every day"], [7, "Every week"], [30, "Every month"], [90, "Every 3 months"]].map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        </label>
        {upkeep.days > 0 && upkeep.at && upkeep.setAt && <SchedAt hour={upkeep.at.hour} tz={upkeep.at.tz} which={upkeep.at.which} onChange={(p) => upkeep.setAt!({ ...upkeep.at!, ...p })} />}
        {next.length > 0 && <span className="tiny dim">Next: {next.join(" · ")}{upkeep.at?.hour !== null && upkeep.at?.hour !== undefined ? ` at ${fmtHour(upkeep.at.hour)}` : ""} · each row re-runs once its value is that old</span>}
        <label className="row small" style={{ gap: 6 }} title="When a column this one uses gets a new value, this one runs again for that row"><input type="checkbox" checked={upkeep.change} onChange={() => upkeep.setChange(!upkeep.change)} />Re-run when an input changes</label>
        {(upkeep.days > 0 || upkeep.change) && <span className="tiny dim">Earlier values are kept; changes are marked.</span>}
      </>}
    </div>
  );
}

// ---- Add a column ------------------------------------------------------------------------------------------------------
// The Send tab in groups.
const SEND_GROUPS: [string, string[]][] = [["Outbound", ["instantly_campaign", "smartlead_campaign", "heyreach_campaign", "heyreach_list", "lemlist_campaign", "mixmax_sequence", "instantly_lead", "smartlead_lead", "heyreach_stop", "heyreach_remove", "heyreach_tags"]], ["CRM", ["crm_push", "hubspot_more", "attio_person"]], ["Notify", ["slack"]], ["Automation", ["webhook", "app"]], ["Events", ["luma_status"]], ["Tables", ["write_table"]], ["Ads", ["audience"]]];
type PanelTab = "for" | "find" | "enrich" | "signals" | "tools" | "saved" | "send";
const TABS: [PanelTab, string][] = [["for", "For you"], ["find", "Import"], ["enrich", "Enrich"], ["signals", "Signals"], ["tools", "Tools"], ["saved", "Recipes"], ["send", "Export"]];
const TAB_OF = (i: Item): PanelTab => i.spawn ? "find" : i.group === "Signals" ? "signals" : i.group === "Actions" ? "send" : i.group === "AI and logic" || i.group === "Clean up" || i.group === "Tables" ? "tools" : "enrich";
// What to suggest first on a table, in order: the next useful column that its data can feed.
const SUGGEST = ["company", "domain", "find_people", "work_email", "linkedin", "phone", "hiring", "funding", "news", "ai", "research"];
const KIND_OF = (i: Item) => (i.waterfall ? "Waterfall" : i.group === "Signals" ? "Signal" : i.group === "Actions" ? "Export" : i.id === "ai" || i.id === "research" ? "AI" : TAB_OF(i) === "tools" ? "Tool" : i.spawn ? "Import" : "Enrichment");
// Packs: a few columns that go together, added in one go.
const PACKS: { id: string; label: string; gives: string; items: string[] }[] = [
  { id: "contact", label: "Contact data", gives: "Work email, mobile phone and LinkedIn", items: ["work_email", "phone", "linkedin"] },
  { id: "company", label: "Company research", gives: "Company details, funding, hiring and tech stack", items: ["company", "funding", "hiring", "tech"] },
  { id: "timing", label: "Buying signals", gives: "Ads, traffic change, job posts and tech changes", items: ["sig_ads", "sig_traffic", "sig_jobs", "sig_tech"] },
  { id: "people", label: "People at these companies", gives: "Decision maker, then their work email", items: ["decision_maker", "work_email"] },
];
// Search synonyms (searching "business email" also finds Work email).
const SYN: Record<string, string[]> = { work_email: ["business email", "professional email", "email address", "mail"], phone: ["mobile", "cell", "phone number", "telephone"], personal_email: ["private email", "gmail"], linkedin: ["linkedin url", "profile url", "li"], domain: ["website", "url", "site"], company: ["firmographics", "company profile", "industry", "employees"], ai: ["gpt", "claude", "prompt", "llm"], research: ["web search", "browse", "google"], formula: ["calculate", "math", "expression"], funding: ["raised", "investors", "series"], hiring: ["jobs", "open roles", "careers"] };
const LANDS = (i: Item) => (i.spawn ? "New linked table" : i.group === "Actions" ? "Sends each row" : "Adds a column");
/** Inputs this table can feed without you mapping anything. */
const ready = (i: Item) => { const req = i.inputs.filter((x) => !x.optional); return req.length ? req.every((x) => i.guess[x.key]) : !i.inputs.length || i.inputs.some((x) => i.guess[x.key]); };
const fmtC = (n: number) => cents(n);

/** A dollar amount a person types for a value kept in cents (caps): "$0.25" in, 25 out. At least a cent. */
export function CentsInput({ cents: c, onCents, label, width = 72 }: { cents: number; onCents: (n: number) => void; label: string; width?: number }) {
  const [v, setV] = useState(String(c / 100));
  useEffect(() => { if (Math.round(Number(v) * 100) !== c) setV(String(c / 100)); }, [c]); // eslint-disable-line react-hooks/exhaustive-deps
  return <span className="row" style={{ gap: 2 }}>$<input className="input" inputMode="decimal" aria-label={label} style={{ width, textAlign: "right" }} value={v}
    onChange={(e) => { const t = e.target.value.replace(/[^0-9.]/g, ""); setV(t); const n = Math.round(Number(t) * 100); if (n >= 1) onCents(n); }}
    onBlur={() => { if (!(Math.round(Number(v) * 100) >= 1)) setV(String(c / 100)); }} /></span>;
}
function PriceTag({ i }: { i: Item }) {
  const pr = i.price;
  if (i.group === "Actions") return <span className="tb-own" title="Runs on your own connected app">Your account</span>;
  if (!pr || pr.up === 0) return <span className="tb-free" title={i.id === "ai" ? "Runs on your own Claude or ChatGPT" : "No cost"}>Free</span>;
  const range = pr.up > pr.usual * 1.2;
  // Quiet: the usual cost only; the range is in the hover.
  return <span className="tb-price" title={`${range ? `Usually ${fmtC(pr.usual)}, at most ${fmtC(pr.up)}` : `${fmtC(pr.up)}`} a row · misses are free`}>{fmtC(pr.usual)}/row</span>;
}

// Starred and recently used items, kept in this browser.
const readIds = (k: string): string[] => { try { const v = JSON.parse(localStorage.getItem(k) ?? "[]"); return Array.isArray(v) ? v.filter((x) => typeof x === "string") : []; } catch { return []; } };
const writeIds = (k: string, ids: string[]) => { try { localStorage.setItem(k, JSON.stringify(ids)); } catch {} };
export function noteRecent(id: string) { writeIds("tb-recent-items", [id, ...readIds("tb-recent-items").filter((x) => x !== id)].slice(0, 6)); }
function ItemList({ p, find, setFind, tab, setTab, describe, setDescribe, enrichBy, setEnrichBy, pick, onAsk, onSources, onExport, saved, onPack }: {
  p: Panel; find: string; setFind: (v: string) => void; tab: PanelTab; setTab: (t: PanelTab) => void; describe: string; setDescribe: (v: string) => void;
  enrichBy: "points" | "providers" | "connected" | "fav"; setEnrichBy: (v: "points" | "providers" | "connected" | "fav") => void; onPack?: (ids: string[]) => void; pick: (i: Item, o?: PickOpts) => void; onAsk: (text?: string) => void; onSources?: () => void; onExport?: (as?: "csv" | "xlsx") => void; saved?: ReactNode;
}) {
  const f = find.trim().toLowerCase();
  const present = new Set(p.present ?? []);
  const [drill, setDrill] = useState<string | null>(null);
  const [forSub, setForSub] = useState<"suggested" | "fav" | "recent" | "packs">("suggested");
  const [prov, setProv] = useState<string | null>(null);
  const [stars, setStars] = useState<string[]>([]); const [recent, setRecent] = useState<string[]>([]);
  useEffect(() => { setStars(readIds("tb-star-items")); setRecent(readIds("tb-recent-items")); }, []);
  const star = (id: string) => { const next = stars.includes(id) ? stars.filter((x) => x !== id) : [id, ...stars]; setStars(next); writeIds("tb-star-items", next); };
  const row = (i: Item) => {
    const pv = i.waterfall ? p.providers[i.waterfall] : undefined; const look = PICK_LOOK[i.id] ?? GROUP_LOOK[i.group] ?? { icon: "zap", tone: "n" };
    const names = pv ? pv.finders.map((x: any) => x.name) : [];
    return <button key={i.id} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(i.id); pick(i); }} title={i.gives}>
      {look.logo ? <ToolLogo name={look.logo} size={28} /> : <span className={`ob-pi t-${look.tone}`}><Icon name={look.icon as any} size={15} /></span>}
      <span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{i.label}</span>
        <span className="tiny dim ob-ellip">{(() => { const from = Object.values(i.guess ?? {}).filter(Boolean).map((v) => p.options.find((o) => o.value === v)?.label ?? v)[0]; const need = !ready(i) && TAB_OF(i) !== "send" ? `Needs ${i.needs ?? i.inputs.filter((x) => !x.optional).map((x) => x.label).join(", ")}` : null; return [KIND_OF(i), pv ? `${names.length} providers` : null, need ?? (from ? `from ${from}` : LANDS(i))].filter(Boolean).join(" · "); })()}</span></span>
      <PriceTag i={i} />
      <span role="button" tabIndex={0} className={`tb-istar ${stars.includes(i.id) ? "on" : ""}`} aria-label={stars.includes(i.id) ? `Unstar ${i.label}` : `Star ${i.label}`} title={stars.includes(i.id) ? "Starred" : "Star it to keep it at the top"} onClick={(e) => { e.stopPropagation(); star(i.id); }} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); star(i.id); } }}>{stars.includes(i.id) ? "★" : "☆"}</span>
    </button>;
  };
  const all = p.catalog as Item[];
  const synHit = f ? all.find((i) => (SYN[i.id] ?? []).some((w) => w.includes(f) || f.includes(w))) : null;
  const searched = f ? all.filter((i) => `${i.label} ${i.gives} ${i.group}`.toLowerCase().includes(f) || (SYN[i.id] ?? []).some((w) => w.includes(f) || f.includes(w)) || (i.waterfall && (p.providers[i.waterfall]?.finders ?? []).some((x: any) => x.name.toLowerCase().includes(f)))) : null;
  const request = <button type="button" className="linkbtn small tb-request" onClick={() => onAsk(`I need an integration or data point we don't have yet: ${find || ""}`)}>Can&apos;t find what you need? Request an integration →</button>;
  const sugg = SUGGEST.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i && !present.has(i.id) && ready(i)).slice(0, 4);
  const needs = all.filter((i) => TAB_OF(i) !== "send" && !ready(i) && !present.has(i.id));
  const cols = p.options.filter((o) => !o.value.includes(".")).slice(0, 4).map((o) => o.label);
  const byGroup = (items: Item[]) => { const m = new Map<string, Item[]>(); for (const i of items) m.set(i.group, [...(m.get(i.group) ?? []), i]); return [...m]; };
  const head = (t: string, right?: ReactNode) => <div className="tb-sec"><span>{t}</span>{right}</div>;
  // Providers view: every waterfall provider, with what it finds and its credits per 100 found.
  const provs = (() => { const m = new Map<string, { name: string; finds: string[]; c100: number }>(); for (const [w, pv] of Object.entries<any>(p.providers)) for (const x of pv.finders ?? []) { const e = m.get(x.name) ?? { name: x.name, finds: [] as string[], c100: x.credits_per_100 }; e.finds.push(all.find((i) => i.waterfall === w)?.label ?? w); m.set(x.name, e); } return [...m.values()].sort((a, b) => a.name.localeCompare(b.name)); })();
  return (
    <>
      <div className="tb-psearch"><Icon name="search" size={14} /><input autoFocus aria-label="Search data points, tools, providers" placeholder="Search data points, tools, providers…" value={find} onChange={(e) => setFind(e.target.value)} />{find && <button className="tb-tagx" aria-label="Clear search" onClick={() => setFind("")}><Icon name="x" size={12} /></button>}</div>
      {!searched && <div className="tb-ptabs" role="tablist">{TABS.map(([t, l]) => <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>{l}</button>)}</div>}
      {searched ? (searched.length ? <div className="col" style={{ gap: 2 }}>
          {synHit && !synHit.label.toLowerCase().includes(f) && <span className="tiny dim" style={{ padding: "0 4px 6px" }}>Matched the data point {synHit.label} (also finds {(SYN[synHit.id] ?? []).slice(0, 3).map((w) => `“${w}”`).join(", ")}). Waterfall or a single provider. One name for all of them.</span>}
          {(["AI", "Tool", "Import", "Waterfall", "Enrichment", "Signal", "Export"] as const).map((k) => { const items = searched.filter((i) => KIND_OF(i) === k); if (!items.length) return null; const h = k === "Waterfall" ? "Enrichments" : k === "Enrichment" ? (searched.some((i) => KIND_OF(i) === "Waterfall") ? "" : "Enrichments") : k === "Tool" ? "Tools" : k === "Signal" ? "Signals" : k; return <div key={k} className="col" style={{ gap: 2 }}>{h && head(h)}{items.map(row)}
            {k === "Waterfall" && items.slice(0, 1).map((d) => { const dv = p.providers[d.waterfall!]; if (!dv) return null; const short = d.label.replace(/ waterfall$/i, ""); return <span key="v" style={{ display: "contents" }}>{REGION_OPTS.filter(([v]) => v && v !== "auto").map(([v, l]) => <button key={v} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(d.id); pick(d, { region: v }); }}><LogoStack names={dv.finders.map((x) => x.name)} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{short} · {l}</span><span className="tiny dim">Waterfall · {l}</span></span><PriceTag i={d} /></button>)}
              {[...dv.finders].sort((a, b) => a.credits_per_100 - b.credits_per_100).slice(0, 4).map((x) => <button key={x.key} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(d.id); pick(d, { only: x.key }); }}><ToolLogo name={x.name} size={28} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{short}</span><span className="tiny dim">Enrichment · {x.name}</span></span><span className="tb-price">{fmtC(x.credits_per_100 / 100)}/row</span></button>)}</span>; })}
          </div>; })}
          {request}</div> : <div className="col small dim" style={{ gap: 6 }}>Nothing matches “{find}”.{request}</div>)
      : tab === "for" ? <>
        <div className="tb-build"><b className="small"><Icon name="wand" size={13} /> Describe a column</b><span className="tiny dim">Your Claude sets it up for you.</span>
          <textarea className="input" rows={2} placeholder="Describe the column you want" value={describe} onChange={(e) => setDescribe(e.target.value)} />
          <button className="btn small" disabled={!describe.trim()} onClick={() => onAsk(describe.trim())}><Icon name="sparkles" size={12} />Build it</button></div>
        <div className="chips tb-sub2">{([["suggested", "Suggested"], ["fav", "Favorites"], ["recent", "Recent"], ["packs", "Packs"]] as const).map(([k, l]) => <button key={k} className={forSub === k ? "on" : ""} onClick={() => setForSub(k)}>{l}</button>)}</div>
        {forSub === "suggested" ? <>
          <span className="tiny dim" style={{ padding: "0 4px" }}>Suggestions for this table: {cols.join(", ")}.</span>
          {(() => { const free = all.filter((i) => ready(i) && !(i.price?.up) && TAB_OF(i) === "enrich" && !present.has(i.id)); const n = free.length; return n > 0 && <div className="col" style={{ gap: 2 }}>{head("Free", <span className="tiny dim">{n} of {all.filter((i) => !(i.price?.up) && TAB_OF(i) === "enrich").length} free lookups ready</span>)}{free.slice(0, 4).map(row)}</div>; })()}
          {sugg.length > 0 && <div className="col" style={{ gap: 2 }}>{head("Suggested")}{sugg.map(row)}</div>}
          {(() => { const more = all.filter((i) => ready(i) && (i.waterfall || i.id === "ai" || i.id === "research") && !sugg.includes(i) && !present.has(i.id)).slice(0, 5); return more.length > 0 && <div className="col" style={{ gap: 2 }}>{head("When you need more")}{more.map(row)}</div>; })()}
          {(() => { const clean = all.filter((i) => i.group === "Clean up" && ready(i)); return clean.length > 0 && <div className="col" style={{ gap: 2 }}>{head("Clean up")}{clean.slice(0, 4).map(row)}</div>; })()}
          {needs.length > 0 && <details className="tb-needs"><summary>Needs another column · {needs.length}</summary>{needs.map((i) => <div key={i.id} className="tb-needrow">{row(i)}</div>)}</details>}
        </> : forSub === "fav" ? (stars.length ? <div className="col" style={{ gap: 2 }}>{stars.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i).map(row)}</div> : <span className="small dim" style={{ padding: 8 }}>Star an item (☆ on hover) to keep it here.</span>)
        : forSub === "recent" ? (recent.length ? <div className="col" style={{ gap: 2 }}>{recent.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i).map(row)}</div> : <span className="small dim" style={{ padding: 8 }}>What you add shows here.</span>)
        : <div className="col" style={{ gap: 2 }}>{PACKS.map((k) => { const items = k.items.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i); return <div key={k.id} className="ob-pick ob-pick2 tb-item tb-pack"><span className="ob-pi t-n"><Icon name="layers" size={15} /></span><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{k.label}</span><span className="tiny dim ob-ellip">{k.gives} · {items.length} columns</span></span>{onPack && <button className="btn small" onClick={() => onPack(items.map((i) => i.id))}>Add pack</button>}</div>; })}</div>}
      </>
      : tab === "find" ? <>
        <span className="tiny dim" style={{ padding: "0 4px 4px" }}>Bring in new records. Each source says where they land: new rows, a new table, or a list in a column. To add data to existing rows, use Enrich.</span>
        {head("Files & feeds")}
        {onSources && ([["file", "Import CSV", "Adds rows · Upload a file"], ["plug", "Webhook & API", "Adds rows · Receive rows from any tool"], ["table", "From Clay", "Adds rows · Send rows from a Clay table"]] as const).map(([ic, l, sub]) => <button key={l} type="button" className="ob-pick ob-pick2 tb-item" onClick={onSources}><span className="ob-pi t-n"><Icon name={ic} size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>{l}</span><span className="tiny dim">{sub}</span></span><span className="tb-free">Free</span></button>)}
        {head("People and companies")}{all.filter((i) => TAB_OF(i) === "find").map(row)}
        {head("Rows in")}
        {onSources && <button type="button" className="ob-pick ob-pick2 tb-item" onClick={onSources}><span className="ob-pi t-n"><Icon name="plug" size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>Add rows</span><span className="tiny dim">Find people or companies, plan a list, import, your tools · Adds rows</span></span></button>}
      </>
      : tab === "enrich" ? <>
        <div className="chips tb-sub2">{([["points", "Data points"], ["providers", "Providers"], ["connected", "Connected"], ["fav", "Favorites"]] as const).map(([k, l]) => <button key={k} className={enrichBy === k ? "on" : ""} onClick={() => { setEnrichBy(k); setProv(null); setDrill(null); }}>{l}</button>)}</div>
        {enrichBy === "connected" && <div className="col" style={{ gap: 2 }}>{head("Runs on your own accounts")}{all.filter((i) => i.group === "Actions" || (i.fields ?? []).some((x) => x.type === "remote")).map(row)}<span className="tiny dim" style={{ padding: 4 }}>Connect more in Settings › Connections.</span></div>}
        {enrichBy === "fav" && (stars.filter((id) => TAB_OF(all.find((i) => i.id === id) ?? ({} as Item)) === "enrich").length ? <div className="col" style={{ gap: 2 }}>{stars.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i && TAB_OF(i) === "enrich").map(row)}</div> : <span className="small dim" style={{ padding: 8 }}>Star a data point to keep it here.</span>)}
        {enrichBy === "points" ? (() => {
          const d = drill ? all.find((i) => i.id === drill) : null; const dv = d?.waterfall ? p.providers[d.waterfall] : null;
          if (d && dv) { const short = d.label.replace(/ waterfall$/i, ""); const names = dv.finders.map((x) => x.name); const cheap = [...dv.finders].sort((a, b) => a.credits_per_100 - b.credits_per_100);
            return <div className="col" style={{ gap: 2 }}>
              <button type="button" className="linkbtn small" style={{ alignSelf: "flex-start", marginBottom: 4 }} onClick={() => setDrill(null)}>← Data points</button>
              <span className="tiny dim" style={{ padding: "0 4px 6px" }}>{cheap[0]?.name} first, then {cheap[1]?.name ?? "the rest"}{cheap.length > 2 ? `, then ${cheap.length - 2} more` : ""}, stopping at the first {NOUN[d.waterfall!] ?? "value"}{dv.verifiers ? " the check accepts" : " found"}.</span>
              {head("Waterfalls")}
              {REGION_OPTS.filter(([v]) => v !== "auto").map(([v, l]) => <button key={v || "all"} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(d.id); pick(d, { region: v }); }}>
                <LogoStack names={names} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{v ? `${short} · ${l}` : `${short} waterfall`}</span><span className="tiny dim ob-ellip">Waterfall · {v ? "the order that finds most here" : "All regions"}</span></span><PriceTag i={d} /></button>)}
              {head("Or pick one provider")}
              {cheap.map((x) => <button key={x.key} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(d.id); pick(d, { only: x.key }); }}>
                <ToolLogo name={x.name} size={28} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{short}</span><span className="tiny dim ob-ellip">Enrichment · {x.name} · needs {(NEEDS[x.needs] ?? x.needs).toLowerCase()}</span></span><span className="tb-price" title={`Charged when it finds one${x.bills_miss ? "; also charged when it finds nothing" : "; finding nothing is free"}`}>{fmtC(x.credits_per_100 / 100)}/row</span></button>)}
            </div>; }
          return byGroup(all.filter((i) => TAB_OF(i) === "enrich")).map(([g, items]) => <div key={g} className="col" style={{ gap: 2 }}>{head(g === "Waterfalls" ? "Data points · waterfall first" : g)}{items.map((i) => { const pv = i.waterfall ? p.providers[i.waterfall] : null; if (!pv) return row(i); const names = pv.finders.map((x) => x.name);
            return <button key={i.id} type="button" className="ob-pick ob-pick2 tb-item" title={i.gives} onClick={() => setDrill(i.id)}>
              <span className={`ob-pi t-blue`}><Icon name={(PICK_LOOK[i.id]?.icon ?? "layers") as any} size={15} /></span>
              <span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{i.label.replace(/ waterfall$/i, "")}</span><span className="tiny dim ob-ellip">{names.length + 1} options · waterfall first</span></span>
              <LogoStack names={names} /><PriceTag i={i} /><Icon name="chevron" size={12} /></button>; })}</div>);
        })()
          : enrichBy === "providers" ? (prov ? (() => { const x = provs.find((y) => y.name === prov); if (!x) return null; const its = all.filter((i) => i.waterfall && (p.providers[i.waterfall]?.finders ?? []).some((fd: any) => fd.name === prov)); return <div className="col" style={{ gap: 6 }}>
              <button type="button" className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setProv(null)}>← Providers</button>
              <div className="tb-provcard"><ToolLogo name={x.name} size={32} /><span className="col" style={{ gap: 1 }}><b>{x.name}</b><span className="tiny dim">from {fmtC(x.c100 / 100)}/row · runs on our account, no key needed</span></span></div>
              {head("Enrich", <span className="tiny dim">{its.length}</span>)}
              {its.map((d) => { const fd = (p.providers[d.waterfall!]?.finders ?? []).find((y: any) => y.name === prov)!; return <button key={d.id} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => { noteRecent(d.id); pick(d, { only: fd.key }); }}><ToolLogo name={x.name} size={28} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{d.label.replace(/ waterfall$/i, "")}</span><span className="tiny dim">Enrichment · {x.name} · needs {(NEEDS[fd.needs] ?? fd.needs).toLowerCase()}</span></span><span className="tb-price">{fmtC(fd.credits_per_100 / 100)}/row</span></button>; })}
            </div>; })()
            : <div className="tb-provaz"><nav className="tb-azrail" aria-label="Jump to a letter">{[...new Set(provs.map((x) => x.name[0]!.toUpperCase()))].map((l) => <a key={l} href={`#prov-${l}`} onClick={(e) => { e.preventDefault(); document.getElementById(`prov-${l}`)?.scrollIntoView({ block: "start" }); }}>{l}</a>)}</nav>
              <div className="col" style={{ gap: 2, flex: 1, minWidth: 0 }}>{head("Providers A to Z", <span className="tiny dim">{provs.length}</span>)}{provs.map((x, k) => <div key={x.name} id={x.name[0]!.toUpperCase() !== provs[k - 1]?.name[0]?.toUpperCase() ? `prov-${x.name[0]!.toUpperCase()}` : undefined} className="tb-prov" role="button" tabIndex={0} title={`What ${x.name} can do`} onClick={() => setProv(x.name)} onKeyDown={(e) => { if (e.key === "Enter") setProv(x.name); }}><ToolLogo name={x.name} size={24} /><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{x.name}</span><span className="tiny dim ob-ellip">{x.finds.length} {x.finds.length === 1 ? "action" : "actions"} · {x.finds.join(", ")}</span></span><span className="tb-price">from {fmtC(x.c100 / 100)}/row</span><Icon name="chevron" size={12} /></div>)}</div></div>) : null}
      </>
      : tab === "signals" ? <div className="col" style={{ gap: 2 }}><div className="tb-sec"><span>Watch your accounts</span><span className="tiny dim">each says Yes when it fires</span></div><span className="tiny dim" style={{ padding: "0 4px 6px" }}>Signals cost per row. They start on 10 rows; run them on your best rows (Only run if, e.g. your top tier) and re-check on a schedule only if you choose one.</span>{all.filter((i) => TAB_OF(i) === "signals").map(row)}<span className="tiny dim" style={{ padding: "8px 4px" }}>Signals that find new companies (ads, hiring, post engagers, exhibitors, directories, website visitors) are in Add rows.</span></div>
      : tab === "tools" ? byGroup(all.filter((i) => TAB_OF(i) === "tools")).map(([g, items]) => <div key={g} className="col" style={{ gap: 2 }}>{head(g)}{items.map(row)}</div>)
      : tab === "saved" ? (saved ?? <div className="small dim">Nothing saved yet.</div>)
      : <>
        {head("Download")}
        {onExport && <button type="button" className="ob-pick ob-pick2 tb-item" onClick={() => onExport("csv")}><span className="ob-pi t-n"><Icon name="file" size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>Download CSV</span><span className="tiny dim">The rows and columns shown</span></span><span className="tb-free">Free</span></button>}
        {onExport && <button type="button" className="ob-pick ob-pick2 tb-item" onClick={() => onExport("xlsx")}><span className="ob-pi t-n"><Icon name="table" size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>Download Excel</span><span className="tiny dim">The rows and columns shown, as .xlsx</span></span><span className="tb-free">Free</span></button>}
        {SEND_GROUPS.map(([g, ids]) => { const items = ids.map((id) => all.find((i) => i.id === id)).filter((i): i is Item => !!i); if (!items.length) return null;
          // The export list: one row per app with its actions folded in.
          const byApp = new Map<string, Item[]>(); for (const i of items) { const a = PICK_LOOK[i.id]?.logo ?? i.label; byApp.set(a, [...(byApp.get(a) ?? []), i]); }
          return <div key={g} className="col" style={{ gap: 2 }}>{head(g)}{[...byApp].map(([app, its]) => its.length === 1 ? row(its[0]!) : <details key={app} className="tb-appfold"><summary className="ob-pick ob-pick2 tb-item"><ToolLogo name={app} size={28} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><span>{app}</span><span className="tiny dim">{its.length} actions · runs on your {app} account</span></span><span className="tb-own">Your account</span><Icon name="down" size={12} /></summary><div className="col" style={{ gap: 2, paddingLeft: 12 }}>{its.map(row)}</div></details>)}</div>; })}
      </>}
    </>
  );
}

/** The "/" column picker: type / or @ (or click) for your columns; type plain text
 *  for a fixed value instead; a record column drills into its fields ("in 3 of 5 rows"); hover a column for its values
 *  on the first rows; Row ID; ↑ ↓ Enter, → open, ← back, Esc. */
export function ColumnPick({ options, value, onChange, sample, samples, label, placeholder }: { options: { value: string; label: string }[]; value: string; onChange: (v: string) => void; sample: Record<string, string>; samples?: Record<string, string[]>; label: string; placeholder?: string }) {
  const [open, setOpen] = useState(false); const [q, setQ] = useState(""); const [hi, setHi] = useState(0); const [inside, setInside] = useState<string | null>(null); const [hover, setHover] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { if (!open) return; const close = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) { setOpen(false); setQ(""); setInside(null); } }; addEventListener("mousedown", close); return () => removeEventListener("mousedown", close); }, [open]);
  const typed = !/^[/@]/.test(q) && q.trim().length > 0;
  const f = q.replace(/^[/@]/, "").trim().toLowerCase();
  const all = [...options, { value: "row_id", label: "Row ID" }];
  const kids = (p: string) => all.filter((o) => o.value.startsWith(`${p}.`));
  const parents = new Set(all.filter((o) => o.value.includes(".")).map((o) => o.value.split(".")[0]!));
  const base = inside ? kids(inside) : all.filter((o) => !o.value.includes("."));
  const list = base.filter((o) => !f || o.label.toLowerCase().includes(f) || o.value.toLowerCase().includes(f));
  const cur = all.find((o) => o.value === value);
  const n = Math.max(1, ...Object.values(samples ?? {}).map((a) => a.length));
  const vals = (k: string) => samples?.[k] ?? (sample[k] ? [sample[k]] : []);
  const choose = (v: string) => { onChange(v); setOpen(false); setQ(""); setInside(null); };
  const lit = value.startsWith("=");
  return (
    <div ref={box} className={`tb-pick ${open ? "open" : ""}`}>
      {(cur || lit) && !open ? <button type="button" className={`tb-tag ${lit ? "lit" : ""}`} onClick={() => { setOpen(true); if (lit) setQ(value.slice(1)); }} title={lit ? "A fixed value · click to change" : "Change the column"}><Icon name={lit ? "pen" : value === "row_id" ? "hash" : "type"} size={12} />{lit ? value.slice(1) : cur!.label.replace(/ › /, " › ")}{!lit && sample[value] ? <span className="dim">{sample[value]}</span> : null}<span className="tb-tagx" role="button" aria-label="Clear" onClick={(e) => { e.stopPropagation(); onChange(""); }}><Icon name="x" size={11} /></span></button>
        : <input className="tb-pickin" aria-label={label} placeholder={placeholder ?? "Type a value, or / for a column"} value={q} autoFocus={open}
            onFocus={() => setOpen(true)} onChange={(e) => { setQ(e.target.value); setOpen(true); setHi(0); }}
            onKeyDown={(e) => {
              const o = list[hi];
              if (e.key === "ArrowDown") { e.preventDefault(); setHi((h) => Math.min(list.length - 1, h + 1)); }
              else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(0, h - 1)); }
              else if (e.key === "ArrowRight" && o && !inside && parents.has(o.value)) { e.preventDefault(); setInside(o.value); setHi(0); setQ(""); }
              else if (e.key === "ArrowLeft" && inside) { e.preventDefault(); setInside(null); setHi(0); }
              else if ((e.key === "Enter" || e.key === "Tab") && typed && !list.length) { e.preventDefault(); choose(`=${q.trim()}`); }
              else if (e.key === "Enter" && o) { e.preventDefault(); if (!inside && parents.has(o.value) && !e.shiftKey) { setInside(o.value); setHi(0); setQ(""); } else choose(o.value); }
              else if (e.key === "Escape") { setOpen(false); setQ(""); setInside(null); }
            }} />}
      {open && <div className="tb-picklist" role="listbox" aria-label={`${label} column`}>
        {inside && <button type="button" className="tb-pickback" onMouseDown={(e) => { e.preventDefault(); setInside(null); setHi(0); }}><Icon name="back" size={12} />{all.find((o) => o.value === inside)?.label ?? inside}<span className="grow" /><span className="tiny dim">{n} {n === 1 ? "row" : "rows"} sampled</span></button>}
        {typed && <button type="button" className="tb-pickval" onMouseDown={(e) => { e.preventDefault(); choose(`=${q.trim()}`); }}><Icon name="pen" size={12} />Use “{q.trim()}” as the value</button>}
        {list.length ? list.map((o, i) => { const has = vals(o.value).filter(Boolean).length; const sub = parents.has(o.value) && !inside ? kids(o.value).length : 0; return <button key={o.value} type="button" role="option" aria-selected={o.value === value} className={i === hi ? "hi" : ""} onMouseEnter={() => { setHi(i); setHover(o.value); }} onMouseLeave={() => setHover(null)}
          onMouseDown={(e) => { e.preventDefault(); if (sub) { setInside(o.value); setHi(0); setQ(""); } else choose(o.value); }}>
          <Icon name={o.value === "row_id" ? "hash" : inside ? "link" : "type"} size={13} /><span className="grow">{inside ? o.label.split(" › ").pop() : o.label}</span>
          {sub ? <span className="tiny dim">{sub} fields ›</span> : inside ? <span className="tiny dim">in {has} of {n} rows</span> : <span className="dim ob-ellip" style={{ maxWidth: 120 }}>{sample[o.value] ?? ""}</span>}</button>; })
          : !typed && <span className="small dim" style={{ padding: 8 }}>No column matches</span>}
        <span className="tiny dim tb-pickhint">/ or @ for a column · → open · ← back · Enter insert · Esc close</span>
        {hover && vals(hover).length > 0 && <div className="tb-pickcard"><b className="small">{all.find((o) => o.value === hover)?.label} · {vals(hover).length} {vals(hover).length === 1 ? "row" : "rows"}</b>
          <table><thead><tr><th>Row</th><th>Value</th></tr></thead><tbody>{vals(hover).map((v, k) => <tr key={k}><td className="dim">{k + 1}</td><td>{v || <span className="dim">empty</span>}</td></tr>)}</tbody></table></div>}
      </div>}
    </div>
  );
}

/** A long text box where / or @ inserts a column as {{key}}; the tags show under it. */
export function TagText({ value, onChange, options, rows = 3, placeholder }: { value: string; onChange: (v: string) => void; options: { value: string; label: string }[]; rows?: number; placeholder?: string }) {
  const ta = useRef<HTMLTextAreaElement>(null); const [at, setAt] = useState<number | null>(null); const [q, setQ] = useState(""); const [hi, setHi] = useState(0); const [big, setBig] = useState(false);
  const list = options.filter((o) => !q || o.label.toLowerCase().includes(q.toLowerCase())).slice(0, 12);
  const insert = (k: string) => { if (at === null) return; const end = ta.current?.selectionStart ?? at + 1 + q.length; const v = value.slice(0, at) + `{{${k}}}` + value.slice(end); onChange(v); setAt(null); setQ(""); setTimeout(() => { ta.current?.focus(); const p = at + k.length + 4; ta.current?.setSelectionRange(p, p); }, 0); };
  const tags = [...new Set([...value.matchAll(/\{\{\s*([\w.]+)\s*\}\}/g)].map((m) => m[1]!))];
  return <div className="tb-tagtext">
    <textarea ref={ta} className="input" rows={big ? 12 : rows} placeholder={placeholder} value={value}
      onChange={(e) => { const v = e.target.value; const p = e.target.selectionStart; onChange(v); const ch = v[p - 1]; if (ch === "/" || ch === "@") { setAt(p - 1); setQ(""); setHi(0); } else if (at !== null) { const typed = v.slice(at + 1, p); if (/\s/.test(typed) || p <= at) setAt(null); else setQ(typed); } }}
      onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key === "Enter") { e.preventDefault(); setBig(!big); return; } if (at === null) return; if (e.key === "ArrowDown") { e.preventDefault(); setHi((h) => Math.min(list.length - 1, h + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(0, h - 1)); } else if ((e.key === "Enter" || e.key === "Tab") && list[hi]) { e.preventDefault(); insert(list[hi]!.value); } else if (e.key === "Escape") setAt(null); }} />
    {at !== null && list.length > 0 && <div className="tb-picklist tb-taglist">{list.map((o, i) => <button key={o.value} type="button" className={i === hi ? "hi" : ""} onMouseDown={(e) => { e.preventDefault(); insert(o.value); }}><Icon name="type" size={12} />{o.label}</button>)}</div>}
    <span className="tiny dim tb-taghint">{tags.length ? <span className="tb-tagrow">{tags.map((t) => <span key={t} className="tb-tok">@{options.find((o) => o.value === t)?.label ?? t}</span>)}</span> : null}/ or @ to tag a column · ⌘⇧Enter to {big ? "shrink" : "enlarge"}</span>
  </div>;
}

export function AddColumnPanel({ tableId, onClose, onAdded, closeLabel, onAsk, preset, onMapped, onSources, onExport, saved, edit, tableAuto, onPreview }: { onPreview?: (p: { name: string; values: Record<string, string> } | null) => void; tableAuto?: boolean; tableId: string; onClose: () => void; onAdded: (msg: string) => void; closeLabel: string; onAsk: (text?: string) => void; preset?: { item: string; text?: string }; onMapped?: (keys: string[]) => void; onSources?: () => void; onExport?: (as?: "csv" | "xlsx") => void; saved?: ReactNode; edit?: { key: string; name: string; form: any } }) {
  const { p, err: loadErr } = usePanel(tableId);
  // Test on row 1: the result shows here; nothing is saved.
  const [tested, setTested] = useState<null | { status: string; display: string; data: any; error: string | null; credits: number }>(null); const [testing, setTesting] = useState(false);
  // First row's values, shown beside each column in the "/" picker.
  const [sample, setSample] = useState<Record<string, string>>({});
  const [samples, setSamples] = useState<Record<string, string[]>>({});
  useEffect(() => { fetch(`/api/outbound/tables/${tableId}?offset=0&limit=5`, { cache: "no-store" }).then((r) => r.json()).then((j) => {
    const rows: any[] = j.rows ?? []; const many: Record<string, string[]> = {};
    rows.forEach((row, i) => { for (const [k, c] of Object.entries<any>(row.cells ?? {})) { const put = (key: string, v: string) => { (many[key] ??= Array(rows.length).fill(""))[i] = v.slice(0, 60); }; if (c?.status !== "done") continue; put(k, String(c.display ?? "")); if (c.data && typeof c.data === "object") for (const [f, v] of Object.entries<any>(c.data)) if (v !== null && typeof v !== "object") put(`${k}.${f}`, String(v)); } });
    setSamples(many); setSample(Object.fromEntries(Object.entries(many).map(([k, a]) => [k, a.find(Boolean) ?? ""]).filter(([, v]) => v)));
  }).catch(() => {}); }, [tableId]);
  const [examples, setExamples] = useState(""); const [testRow, setTestRow] = useState(1);
  const [renaming, setRenaming] = useState(false); const [starred, setStarred] = useState<string[]>([]);
  useEffect(() => { setStarred(readIds("tb-star-items")); }, []);
  const [splitOpen, setSplitOpen] = useState(false);
  // Custom waterfall: pick the data type, start with no providers, add them one by one.
  const [custom, setCustom] = useState(false);
  const emptyList = () => { setOwn(true); setPrefs((x) => (x ? ({ ...x, mode: "custom", ...withList(x, listOf(x).map((f) => ({ ...f, on: false, removed: true }))) } as Prefs) : x)); };
  // The panel: six tabs, one search over all of them, Describe a column, suggestions from your columns.
  const [tab, setTab] = useState<PanelTab>("for");
  const [describe, setDescribe] = useState("");
  const [enrichBy, setEnrichBy] = useState<"points" | "providers" | "connected" | "fav">("points");
  const [item, setItem] = useState<Item | null>(null);
  const [find, setFind] = useState("");
  const [mapping, setMapping] = useState<Record<string, string>>({});
  const [text, setText] = useState(""); const [merge, setMerge] = useState<string[]>(["", ""]); const [name, setName] = useState("");
  const [prefs, setPrefs] = useState<Prefs | null>(null); const [own, setOwn] = useState(false); const [cap, setCap] = useState(6);
  const [cond, setCond] = useState(""); const [auto, setAuto] = useState(false); /* nothing that spends switches on by itself */ const [limit, setLimit] = useState(3); const [fv, setFv] = useState<Record<string, any>>({}); const [days, setDays] = useState(0); const [at, setAt] = useState<At>(AT0); const [region, setRegion] = useState(""); const [onChange, setOnChange] = useState(false); const [more, setMore] = useState(false); const [, setEditInputs] = useState(false); const [peopleTable, setPeopleTable] = useState<string | null>(null);
  const [est, setEst] = useState<{ first10?: Est; all?: Est } | null>(null);
  const [err, setErr] = useState<string | null>(null); const [hint, setHint] = useState<string | null>(null); const [busy, setBusy] = useState(false); const [done, setDone] = useState<string | null>(null);
  function pick(i: Item, o?: PickOpts) { setMore(false); setRegion(o?.region ?? ""); setEditInputs(true); setFv(Object.fromEntries((i.fields ?? []).filter((f) => f.type === "select").map((f) => [f.key, f.options?.[0]?.[0]]))); setItem(i); setMapping(i.guess); setText(""); setMerge(["", ""]); setName(""); setCond(""); setAuto(false); setErr(null); setOwn(false); const pv = i.waterfall ? p?.providers[i.waterfall] : null; if (pv) { setCap(pv.cap_credits); if (o?.only) { const l = listOf(pv.workspace).map((x) => ({ key: x.key, on: x.key === o.only })); const one = l.find((x) => x.key === o.only)!; setPrefs({ ...pv.workspace, mode: "custom", ...withList(pv.workspace, [one, ...l.filter((x) => x.key !== o.only)]) } as Prefs); setOwn(true); setName(`${i.label.replace(/ waterfall$/i, "")} (${pv.finders.find((f) => f.key === o.only)?.name ?? o.only})`); } else setPrefs(pv.workspace); } }
  const body = item ? { test_row: testRow, region, table_id: tableId, item: item.id, mapping, text: examples.trim() && (item.id === "ai" || item.id === "research") ? `${text}\n\nExamples:\n${examples.trim()}` : text, merge: merge.filter(Boolean), name, prefs: own ? prefs : null, cap_credits: own ? cap : undefined, run_condition: cond, auto_run: auto, limit, fields: fv, refresh_days: days, ...(days > 0 ? { refresh_at: at } : {}), rerun_on_change: onChange } : null;
  const bodyKey = JSON.stringify(body);
  const refs = useMemo(() => [...new Set([...text.matchAll(/\{\{\s*([\w.]+)\s*\}\}/g)].map((m) => m[1]!.split(".")[0]!))], [text]);
  useEffect(() => { onMapped?.(item ? [...new Set([...Object.values(mapping).filter((v) => v && !v.startsWith("=")).map((v) => v.split(".")[0]!), ...(item.id === "formula" ? refs : [])])] : []); }, [item?.id, JSON.stringify(mapping), refs.join(",")]); // eslint-disable-line react-hooks/exhaustive-deps
  // Formula: a live Preview column in the grid while you write it.
  useEffect(() => {
    if (item?.id !== "formula" || !text.trim()) { onPreview?.(null); return; }
    const t = setTimeout(async () => { const { ok, j } = await post("/api/outbound/columns", { action: "formula_preview", table_id: tableId, expr: text }); if (ok) onPreview?.({ name: name || "Preview", values: j.values }); }, 400);
    return () => clearTimeout(t);
  }, [item?.id, text, name]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => onPreview?.(null), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => onMapped?.([]), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!body) return; setEst(null); setErr(null);
    const t = setTimeout(async () => { const { ok, j } = await post("/api/outbound/columns", { ...body, action: "estimate" }); if (ok) { setEst(j); setHint(null); } else setHint(j.error); }, 250);
    return () => clearTimeout(t);
  }, [bodyKey]); // eslint-disable-line react-hooks/exhaustive-deps
  async function test() {
    if (!body) return; setTesting(true); setTested(null); setErr(null);
    const { ok, j } = await post("/api/outbound/columns", { ...body, action: "test" });
    setTesting(false); if (!ok) return setErr(j.error); setTested(j);
  }
  async function save(run: "first10" | "all" | "none") {
    if (!body) return; setBusy(true); setErr(null);
    if (edit) {
      const { ok, j } = await post("/api/outbound/columns", { ...body, action: "edit", key: edit.key, rerun: run === "none" ? "none" : "all" });
      setBusy(false); if (!ok) return setErr(j.error);
      const msg = `${j.name} saved${j.ran ? `. Re-running ${j.ran} rows` : ". Found values kept; they show as changed until re-run"}.`;
      setDone(msg); onAdded(msg); return;
    }
    const { ok, j } = await post("/api/outbound/columns", { ...body, action: "add", run });
    setBusy(false);
    if (!ok) return setErr(j.error);
    const msg = `${j.name} added${j.ran ? `. Running ${j.ran} ${j.ran === 1 ? "row" : "rows"}` : ". Nothing run yet"}.`;
    onAdded(msg);
    if (j.people_table) { setDone(msg); setPeopleTable(j.people_table); return; }
    // After adding: a toast, and the panel goes back to the Add column list.
    if (typeof window !== "undefined") window.dispatchEvent(new CustomEvent("tb-toast", { detail: { text: j.ran ? `Running ${j.ran.toLocaleString("en-US")} ${j.ran === 1 ? "row" : "rows"}` : `${j.name} added`, tone: "ok" } }));
    setItem(null); setCustom(false); setName("");
  }
  // Opened from the guided strip: straight to that enrichment, filled in.
  const presetDone = useRef(false);
  // Edit column: reopen with the choices the column was made with.
  useEffect(() => {
    if (!p || !edit || presetDone.current) return; const f = edit.form ?? {}; const i = p.catalog.find((x) => x.id === f.item); if (!i) return;
    presetDone.current = true; pick(i);
    setTimeout(() => { setMapping(f.mapping ?? {}); setText(f.text ?? ""); if (Array.isArray(f.merge) && f.merge.length) setMerge(f.merge); setName(f.name || edit.name); setCond(f.run_condition ?? ""); setAuto(!!f.auto_run); if (f.limit) setLimit(f.limit); setFv(f.fields ?? {}); setDays(Number(f.refresh_days ?? 0)); if (f.refresh_at) setAt({ ...AT0(), ...f.refresh_at }); setOnChange(!!f.rerun_on_change); setRegion(f.region ?? ""); if (f.prefs) { setOwn(true); setPrefs(f.prefs); } }, 0);
  }, [p]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!p || !preset || presetDone.current) return; if (preset.item === "__recipes") { presetDone.current = true; setTab("saved"); return; } if (preset.item === "__tools") { presetDone.current = true; setTab("tools"); return; } const i = p.catalog.find((x) => x.id === preset.item); if (i) { presetDone.current = true; pick(i); if (preset.text === "__custom") setTimeout(() => { setCustom(true); emptyList(); }, 0); else if (preset.text) setTimeout(() => setText(preset.text!), 0); } }, [p]); // eslint-disable-line react-hooks/exhaustive-deps
  const opts = p?.options ?? [];
  return (
    <>
      <header><span className="row" style={{ gap: 6, flexWrap: "nowrap", minWidth: 0 }}>{item && !done && <button className="btn ghost small" aria-label="All enrichments" title="All enrichments" onClick={() => { setItem(null); setCustom(false); }}>←</button>}{item?.waterfall && !custom && p?.providers[item.waterfall] && <LogoStack names={p.providers[item.waterfall]!.finders.map((x) => x.name)} />}{renaming && item ? <input className="input tb-rename" autoFocus aria-label="Column name" placeholder={item.label} value={name} onChange={(e) => setName(e.target.value)} onBlur={() => setRenaming(false)} onKeyDown={(e) => { if (e.key === "Enter" || e.key === "Tab" || e.key === "Escape") { e.preventDefault(); setRenaming(false); } }} />
              : <span className="ob-ellip">{edit ? `Edit ${name || edit.name}` : item ? (name || (custom ? "Custom waterfall" : item.waterfall && !/waterfall/i.test(item.label) ? `${item.label} waterfall` : item.label)) : "Add column"}</span>}
            {item && !done && <><button className="wf-ic" aria-label={starred.includes(item.id) ? "Unstar" : "Star"} title={starred.includes(item.id) ? "Starred" : "Star it to keep it at the top"} onClick={() => { const n = starred.includes(item.id) ? starred.filter((x) => x !== item.id) : [item.id, ...starred]; setStarred(n); writeIds("tb-star-items", n); }}>{starred.includes(item.id) ? "★" : "☆"}</button>
              <button className="wf-ic" aria-label="Rename the column" title="Rename the column" onClick={() => setRenaming(true)}><Icon name="pen" size={12} /></button></>}</span><button className="btn ghost small" aria-label="Close" title={closeLabel} onClick={onClose}>✕</button></header>
      <div className="pl-feed">
        {!p ? (loadErr ? <div className="pl-act err">{loadErr}</div> : <div className="pl-act"><span className="pl-spin" />Loading…</div>) : done ? (
          <div className="col" style={{ gap: 12 }}>
            <div className="pl-report small">{done} {peopleTable ? "Each person found becomes a row in a linked people table, where you can find their emails and phones." : "Cells fill in as they come back; click one to see who found it."}</div>
            {peopleTable && <a className="btn small" style={{ alignSelf: "flex-start" }} href={`/outbound/t/${peopleTable}`}>Open the people table</a>}
            <div className="row"><button className="btn small" onClick={() => { setDone(null); setItem(null); }}>Add another</button><button className="btn ghost small" onClick={onClose}>Done</button></div>
          </div>
        ) : !item ? (
          <ItemList p={p} find={find} setFind={setFind} tab={tab} setTab={setTab} describe={describe} setDescribe={setDescribe} enrichBy={enrichBy} setEnrichBy={setEnrichBy}
            pick={pick} onAsk={onAsk} onSources={onSources} onExport={onExport} onPack={async (ids) => {
              let n = 0; for (const id of ids) { const it = p.catalog.find((x) => x.id === id); if (!it || !ready(it)) continue; const { ok } = await post("/api/outbound/columns", { action: "add", table_id: tableId, item: id, mapping: it.guess, run: "none", auto_run: false }); if (ok) n++; }
              onAdded(`${n} columns added`); if (typeof window !== "undefined") window.dispatchEvent(new CustomEvent("tb-toast", { detail: { text: n ? `Added ${n} ${n === 1 ? "column" : "columns"} · run them when ready` : "This table needs other columns first", tone: n ? "ok" : "info" } }));
            }} saved={saved ?? <SavedTab tableId={tableId} options={opts} sample={sample} onAdded={(m) => { setDone(m); onAdded(m); }} />} />
        ) : (
          <>
            {/* The action and what it does, Column mapping › Setup inputs always open, then the waterfall's providers, cost per row
                and Run settings. */}
            <div className="wf-action"><span className="wf-cap">Action</span><span className="small">{item.waterfall ? "Waterfall" : item.group} › {custom ? "Custom waterfall" : item.label}</span></div>
            <span className="small dim" style={{ marginTop: -6 }}>{item.waterfall ? "Runs providers one after another until one finds an answer it keeps." : item.gives}{item.waterfall && <> <a className="linkbtn small" href="/outbound/settings?tab=providers" target="_blank" rel="noreferrer">Learn more</a></>}</span>
            {custom && <label className="spread small"><span title="What every provider in this waterfall looks for">Data type <Icon name="info" size={11} /></span><select className="input ob-select" style={{ width: "auto" }} value={item.id} onChange={(e) => { const n = p.catalog.find((x) => x.id === e.target.value); if (n) { pick(n); setTimeout(emptyList, 0); } }}>{p.catalog.filter((x) => x.waterfall).map((x) => <option key={x.id} value={x.id}>{x.label.replace(/ waterfall$/i, "")}</option>)}</select></label>}
            {item.inputs.length > 0 && <details className="wf-sec" open><summary>Column mapping</summary>
              <div className="col" style={{ gap: 6, paddingTop: 6 }}>
                <span className="wf-cap">Setup inputs</span>
                {item.inputs.filter((i) => !i.optional || mapping[i.key]).map((i) => (
                  <label key={i.key} className="ob-map small"><span>{i.label}{i.optional ? "" : " *"}</span><span className="dim">←</span>
                    <ColumnPick label={i.label} options={opts} value={mapping[i.key] ?? ""} sample={sample} samples={samples} onChange={(v) => setMapping({ ...mapping, [i.key]: v })} />
                  </label>))}
                {item.inputs.filter((i) => i.optional && !mapping[i.key]).map((i) => (
                  <details key={i.key} className="tb-optin"><summary className="small">{i.label} <span className="dim">— Optional</span></summary>
                    <ColumnPick label={i.label} options={opts} value={mapping[i.key] ?? ""} sample={sample} samples={samples} onChange={(v) => setMapping({ ...mapping, [i.key]: v })} /></details>))}
                <span className="tiny dim">/ or @ to tag a column · Tab to save</span>
                {item.needs && <span className="tiny dim">Needs {item.needs}.</span>}
              </div></details>}
            {item.id === "formula" && <FormulaWords tableId={tableId} onExpr={setText} />}
            {item.id === "formula" && refs.length > 0 && <details className="wf-sec" open><summary>Referenced columns ({refs.length})</summary><div className="row" style={{ gap: 6, flexWrap: "wrap", paddingTop: 6 }}>{refs.map((r) => <span key={r} className="tb-tok">@{opts.find((o) => o.value === r)?.label ?? r}</span>)}</div></details>}
            {(item.id === "ai" || item.id === "research") ? <AiSetup item={item} text={text} setText={setText} outputs={fv.outputs ?? ""} setOutputs={(v) => setFv({ ...fv, outputs: v })} examples={examples} setExamples={setExamples}
                onSwitch={(id) => { if (id === item.id) return; const n = p.catalog.find((x) => x.id === id); if (!n) return; const keep = { text, outputs: fv.outputs }; pick(n); setTimeout(() => { setText(keep.text); setFv((x) => ({ ...x, outputs: keep.outputs })); }, 0); }} onSaved={() => { setItem(null); setTab("saved"); }}>
                {<label className="col small" style={{ gap: 4 }}><b>{item.text?.label ?? "Prompt"}</b><TagText rows={4} placeholder={item.text?.placeholder} value={text} onChange={setText} options={opts} />{item.spawn && <span className="tiny dim">Empty = your ICP titles</span>}</label>}</AiSetup>
              : item.text && <label className="col small" style={{ gap: 4 }}><b>{item.text.label}</b><TagText rows={item.id === "formula" ? 2 : 3} placeholder={item.text.placeholder} value={text} onChange={setText} options={opts} />{item.spawn && <span className="tiny dim">Empty = your ICP titles</span>}</label>}
            {item.fields?.filter((f) => (!f.when || fv[f.when[0]] === f.when[1]) && !(item.id === "ai" && f.key === "outputs")).map((f) => (
              <label key={f.key} className={f.type === "long" || f.type === "columns" ? "col small" : "spread small"} style={{ gap: 4 }}><span className={f.type === "long" || f.type === "columns" ? "" : "dim"}>{f.type === "long" || f.type === "columns" ? <b>{f.label}</b> : f.label}</span>
                {f.type === "remote" ? <RemoteSelect of={f.of ?? ""} value={fv[f.key] ?? ""} onChange={(v, l) => setFv({ ...fv, [f.key]: v, [`${f.key}_name`]: l })} />
                  : f.type === "select" ? <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={fv[f.key] ?? ""} onChange={(e) => setFv({ ...fv, [f.key]: e.target.value })}>{f.options!.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
                  : f.type === "tables" ? <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={fv[f.key] ?? ""} onChange={(e) => setFv({ ...fv, [f.key]: e.target.value })}><option value="">Pick a table</option><option value="new">A new table…</option>{(p.tables ?? []).map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select>
                  : f.type === "tablecol" ? <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={fv[f.key] ?? ""} onChange={(e) => setFv({ ...fv, [f.key]: e.target.value })}><option value="">{fv[f.of ?? ""] ? "Pick a column" : "Pick the table first"}</option>{(f.options ?? []).map(([v, l]) => <option key={v} value={v}>{l}</option>)}{(p.tables ?? []).find((t) => t.id === fv[f.of ?? ""])?.columns?.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}</select>
                  : f.type === "column" ? <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={fv[f.key] ?? ""} onChange={(e) => setFv({ ...fv, [f.key]: e.target.value })}><option value="">{f.placeholder ?? "None"}</option>{opts.filter((o) => !o.value.includes(".")).map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}</select>
                  : f.type === "columns" ? <div className="ob-dedupe">{(() => { const avail = opts.filter((o) => !o.value.includes(".") && ((f as any).only !== "steps" || (p.steps ?? []).includes(o.value))).map((o) => o.value); const cur: string[] = fv[f.key] ?? []; const all = avail.length > 0 && avail.every((v) => cur.includes(v)); return <label className="row small tb-allcols" style={{ gap: 6 }}><input type="checkbox" checked={all} ref={(el) => { if (el) el.indeterminate = !all && cur.length > 0; }} onChange={() => setFv({ ...fv, [f.key]: all ? [] : avail })} /><b>All columns ({cur.length} of {avail.length})</b></label>; })()}{opts.filter((o) => !o.value.includes(".") && ((f as any).only !== "steps" || (p.steps ?? []).includes(o.value))).map((o) => { const on = (fv[f.key] ?? []).includes(o.value); return <label key={o.value} className="row small" style={{ gap: 6 }}><input type="checkbox" checked={on} onChange={() => setFv({ ...fv, [f.key]: on ? (fv[f.key] ?? []).filter((x: string) => x !== o.value) : [...(fv[f.key] ?? []), o.value] })} />{o.label}</label>; })}</div>
                  : f.type === "long" ? <TagText rows={3} placeholder={f.placeholder} value={fv[f.key] ?? ""} onChange={(v) => setFv({ ...fv, [f.key]: v })} options={opts} />
                  : <input className="input" style={{ maxWidth: 240 }} placeholder={f.placeholder} value={fv[f.key] ?? ""} onChange={(e) => setFv({ ...fv, [f.key]: e.target.value })} />}
              </label>))}
            {item.spawn && <label className="spread small"><span className="dim">People per company</span><select className="input ob-select" style={{ width: "auto" }} value={limit} onChange={(e) => setLimit(Number(e.target.value))}>{[...new Set([1, 2, 3, 5, 10, 25, 50, 100, limit])].sort((a, b) => a - b).map((n) => <option key={n} value={n}>{n}</option>)}</select></label>}
            {item.merge && <div className="col" style={{ gap: 6 }}><b className="small">Take the first that has a value</b>
              {merge.map((m, i) => <select key={i} className="input ob-select" aria-label={`Column ${i + 1}`} value={m} onChange={(e) => setMerge(merge.map((x, k) => (k === i ? e.target.value : x)))}><option value="">Pick a column</option>{opts.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}</select>)}
              <button type="button" className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setMerge([...merge, ""])}>+ Another column</button></div>}
            {item.waterfall && prefs && p.providers[item.waterfall] && <WaterfallBlock kind={item.waterfall} prefs={prefs} setPrefs={(x) => { setPrefs(x); setOwn(true); }} pv={p.providers[item.waterfall]!} cap={cap} setCap={(n) => { setCap(n); setOwn(true); }} />}
            {item.waterfall && <RegionPick value={region} onChange={setRegion} />}
            {item.waterfall && <CostLines est={est} />}
            <details className="wf-sec" open={more} onToggle={(e) => setMore((e.currentTarget as HTMLDetailsElement).open)}><summary>Run settings<span className="tiny dim">{[cond ? "has a condition" : null, auto ? "auto-run on" : "manual", days ? `re-runs every ${days} days` : null].filter(Boolean).join(" · ")}</span></summary>
              <div className="col" style={{ gap: 8, paddingTop: 6 }}>
                {tableAuto === false && <span className="tiny dim">Table Auto-run is off. This column will only run manually until table Auto-run is enabled.</span>}
                <RunRules tableId={tableId} cond={cond} setCond={setCond} auto={auto} setAuto={setAuto} options={opts} upkeep={item.group === "Actions" ? undefined : { days, setDays, change: onChange, setChange: setOnChange, at, setAt }} />
                <label className="spread small"><span className="dim">Column name</span><input className="input" style={{ maxWidth: 200 }} placeholder={item.label} value={name} onChange={(e) => setName(e.target.value)} /></label>
              </div></details>
            {tested && <div className={`tb-tested ${tested.status === "done" ? "" : "miss"}`}><span className="tiny dim">Row 1{tested.credits ? ` · ${cents(tested.credits)}` : " · free"} · not saved</span>
              <b className="small">{tested.status === "done" ? tested.display || "(empty)" : tested.status === "error" ? `Error: ${tested.error ?? ""}` : tested.display}</b>
              {tested.data && typeof tested.data === "object" && !Array.isArray(tested.data) && Object.entries(tested.data).filter(([k, v]) => !k.startsWith("_") && v !== null && typeof v !== "object").slice(0, 6).map(([k, v]) => <span key={k} className="tiny"><span className="dim">{k.replace(/_/g, " ")} · </span>{String(v)}</span>)}</div>}
            {!item.waterfall && <EstimateBox est={est} />}
            {err && <div className="pl-act err">{err}</div>}
          </>
        )}
      </div>
      {item && !done && (() => {
        // The footer: what a row costs on the left; "Add column and run N rows" with ▾ for the other ways.
        const a = est?.all; const n = a?.rows ?? p?.rows ?? 0;
        const noProv = !!item.waterfall && !!prefs && !listOf(prefs).some((f) => f.on); const blockMsg = noProv ? "Add a provider before running." : hint && !err ? `${hint.replace(/\.$/, "")} before running.` : null;
        const per = !a ? null : a.free || a.up === 0 ? "Free" : cents(a.usual / Math.max(1, a.rows), "row");
        return <>{blockMsg && <div className="tb-warnbar"><Icon name="info" size={13} />{blockMsg}</div>}<div className="pl-controls tb-addfoot">
          {item.group !== "Actions" && !item.spawn && <button className="btn small" disabled={testing || busy || !!hint || noProv} title="Runs on the first row and shows the answer here; nothing is saved. Paid lookups cost what they cost." onClick={test}>{testing ? "Testing…" : `Test on row ${testRow}`}</button>}
          {item.group !== "Actions" && !item.spawn && <select className="input ob-select tb-testrow" aria-label="Row to test on" value={testRow} onChange={(e) => setTestRow(Number(e.target.value))}>{Array.from({ length: Math.min(10, Math.max(1, p?.rows ?? 1)) }, (_, k) => <option key={k} value={k + 1}>Row {k + 1}</option>)}</select>}
          {per && <span className={`tb-rowcost ${a?.free || a?.up === 0 ? "free" : ""}`} title={a && !a.free ? `${fmt(n)} rows: usually ${cents(a.usual)}, at most ${cents(a.up)}. Misses are free.` : "Runs on your own Claude or the table itself"}>{per}</span>}
          <span className="grow" />
          <span className="tb-split">
            {/* Signals start on 10 rows (they cost per row); every row is a deliberate choice in the menu, with its credits. */}
            {item.group === "Signals" && !edit && n > 10 ? <button className="btn primary" disabled={busy || !!hint || noProv} onClick={() => save("first10")}>{busy ? "Adding…" : "Add column and run 10 rows"}</button>
              : <button className="btn primary" disabled={busy || !!hint || noProv} onClick={() => save(edit ? "none" : n ? "all" : "none")}>{busy ? (edit ? "Saving…" : "Adding…") : edit ? "Save changes" : n ? `Add column and run ${fmt(n)} ${n === 1 ? "row" : "rows"}` : "Add column"}</button>}
            <button className="btn primary tb-splitbtn" aria-label="Other ways to add" disabled={busy || noProv} onClick={() => setSplitOpen(!splitOpen)}><Icon name="down" size={14} /></button>
            {splitOpen && <div className="pl-menu tb-splitmenu" onClick={() => setSplitOpen(false)}>
              {edit ? <button onClick={() => save("all")}>Save and re-run every row</button> : <>
              {n > 10 && item.group !== "Signals" && <button onClick={() => save("first10")}>Add column and run 10 rows</button>}
              {n > 10 && item.group === "Signals" && <button onClick={() => save("all")}>Run all {fmt(n)} rows{a && !a.free ? ` · up to ${cents(a.up)}` : ""}</button>}
              <button onClick={() => save("none")}>Add column without running</button></>}
            </div>}
          </span>
        </div></>; })()}
    </>
  );
}

// ---- Waterfall panel -----------------------------------------------------------------------------------------------------
// Providers in the open: drag to reorder, switch on/off, remove, "+ Add provider", the check on each value, the cost per row.
// Quick setup = our order (cheapest first); any change makes it your own order (Full configuration).
const NOUN: Record<string, string> = { email: "work email", phone: "phone number", personal_email: "personal email", linkedin: "LinkedIn profile", domain: "domain", company: "company" };
export function WaterfallBlock({ kind, prefs, setPrefs, pv, cap, setCap, found }: { kind: string; prefs: Prefs; setPrefs: (p: Prefs) => void; pv: Provs; cap: number; setCap: (n: number) => void; found?: Record<string, number> }) {
  const by = new Map(pv.finders.map((f) => [f.key, f]));
  const full = listOf(prefs) as { key: string; on: boolean; removed?: boolean }[];
  // Quick setup shows our order: cheapest per find first.
  const auto = [...full].sort((a, b) => (by.get(a.key)?.credits_per_100 ?? 0) - (by.get(b.key)?.credits_per_100 ?? 0));
  const list = (prefs.mode === "automatic" ? auto : full).filter((f) => !f.removed && by.has(f.key));
  const hidden = full.filter((f) => f.removed && by.has(f.key));
  const mine = (l: typeof full) => setPrefs({ ...prefs, mode: "custom", ...withList(prefs, l) } as Prefs);
  const base = () => (prefs.mode === "automatic" ? auto : full);
  const [drag, setDrag] = useState<string | null>(null); const [over, setOver] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null); const [adding, setAdding] = useState(false); const [q, setQ] = useState("");
  const move = (from: string, to: string) => { if (from === to) return; const l = base().filter((f) => f.key !== from); const x = base().find((f) => f.key === from)!; const i = l.findIndex((f) => f.key === to); l.splice(i < 0 ? l.length : i, 0, x); mine(l); };
  const noun = NOUN[kind] ?? "value";
  const ver = prefs.finders && pv.verifiers ? pv.verifiers.find((v) => v.key === prefs.verifier) : null;
  let n = 0;
  return (
    <div className="col wf-block" style={{ gap: 10 }}>
      <div className="tb-ptabs wf-tabs" role="tablist">
        <button role="tab" aria-selected={prefs.mode === "automatic"} className={prefs.mode === "automatic" ? "on" : ""} title="Our order: cheapest first, only providers this row's data can feed" onClick={() => setPrefs({ ...prefs, mode: "automatic" })}>Quick setup</button>
        <button role="tab" aria-selected={prefs.mode === "custom"} className={prefs.mode === "custom" ? "on" : ""} title="Your own order and providers" onClick={() => mine(base())}>Full configuration</button>
      </div>
      <div className="wf-head"><span className="wf-cap">Providers</span><span className="tiny dim" title={`Tried top first. Each one runs only if the ones above found nothing.${ver ? ` A ${noun} counts only once ${ver.name} accepts it.` : ""} A provider that finds nothing costs nothing.`}>stops at the first {noun}{ver ? " the check accepts" : " found"} <Icon name="info" size={11} /></span></div>
      <div className="wf-list" role="list">
        {list.map((f) => { const x = by.get(f.key)!; const on = f.on; const num = on ? ++n : null; return (
          <div key={f.key} role="listitem" className={`wf-row ${on ? "" : "off"} ${drag === f.key ? "drag" : ""} ${over === f.key && drag && drag !== f.key ? "over" : ""}`}
            draggable onDragStart={(e) => { setDrag(f.key); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", x.name); }} onDragEnd={() => { setDrag(null); setOver(null); }}
            onDragOver={(e) => { if (!drag) return; e.preventDefault(); if (over !== f.key) setOver(f.key); }} onDrop={(e) => { e.preventDefault(); if (drag) move(drag, f.key); setDrag(null); setOver(null); }}>
            <div className="wf-main">
              <span className="wf-grip" aria-hidden title="Drag to reorder">⋮⋮</span>
              <span className="wf-num mono">{num ?? "–"}</span>
              <ToolLogo name={x.name} size={20} />
              <span className="wf-name ob-ellip" title={x.name}>{x.name}</span>
              <span className="wf-price" title={`Charged when it finds one${x.bills_miss ? "; this one also charges when it finds nothing" : "; finding nothing is free"}`}>{fmtC(x.credits_per_100 / 100)}</span>
              <button type="button" className="wf-ic" aria-label={`${x.name} details`} aria-expanded={open === f.key} onClick={() => setOpen(open === f.key ? null : f.key)}><Icon name={open === f.key ? "down" : "chevron"} size={12} /></button>
              <button type="button" role="switch" aria-checked={on} aria-label={`${x.name} on`} className={`wf-switch ${on ? "on" : ""}`} onClick={() => mine(base().map((y) => (y.key === f.key ? { ...y, on: !y.on } : y)))}><i /></button>
              <button type="button" className="wf-ic" aria-label={`Remove ${x.name}`} title="Remove" onClick={() => mine(base().map((y) => (y.key === f.key ? { ...y, on: false, removed: true } : y)))}><Icon name="x" size={12} /></button>
            </div>
            {open === f.key && <div className="wf-more tiny dim">Needs {NEEDS[x.needs] ?? x.needs} · finds {found?.[x.name] !== undefined ? `${Math.round(found[x.name]! * 100)}% here` : `${Math.round(x.found_rate * 100)}% across all users`}{x.bills_miss ? " · charges when it finds nothing" : ""}</div>}
          </div>); })}
        {list.length === 0 && <div className="small dim" style={{ padding: 10 }}>No providers added yet</div>}
      </div>
      <div className="wf-add">
        <button type="button" className="linkbtn small" disabled={!hidden.length} title={hidden.length ? undefined : "Every provider is in the list"} onClick={() => setAdding(!adding)}><Icon name="plus" size={12} /> Add provider</button>
        {adding && <div className="pl-menu wf-addmenu" onClick={(e) => e.stopPropagation()}>
          <div className="tb-psearch"><Icon name="search" size={13} /><input autoFocus aria-label="Search providers" placeholder="Search providers" value={q} onChange={(e) => setQ(e.target.value)} /></div>
          {hidden.filter((f) => !q || by.get(f.key)!.name.toLowerCase().includes(q.toLowerCase())).map((f) => { const x = by.get(f.key)!; return (
            <button key={f.key} type="button" onClick={() => { mine([...base().filter((y) => y.key !== f.key), { key: f.key, on: true }]); setAdding(false); setQ(""); }}>
              <ToolLogo name={x.name} size={18} /><span className="grow">{x.name}<span className="tiny dim"> · needs {(NEEDS[x.needs] ?? x.needs).toLowerCase()}</span></span><span className="wf-price">{fmtC(x.credits_per_100 / 100)}</span></button>); })}
        </div>}
      </div>
      {prefs.finders && pv.verifiers ? (
        <label className="spread small"><span title="Each email found is checked before it's kept. Every check costs, including one that rejects an address.">Verify each email <Icon name="info" size={11} /></span>
          <span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><select className="input ob-select" style={{ width: "auto", maxWidth: 200 }} value={prefs.verifier} onChange={(e) => setPrefs({ ...prefs, mode: "custom", ...withList(prefs, base()), verifier: e.target.value } as Prefs)}>{pv.verifiers.map((v) => <option key={v.key} value={v.key}>{v.name}</option>)}</select>{ver && <span className="wf-price">{fmtC(ver.credits_per_100 / 100)}/check</span>}</span></label>
      ) : pv.checks?.length ? (
        <label className="spread small"><span>Check each number</span>
          <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={prefs.check ?? ""} onChange={(e) => setPrefs({ ...prefs, mode: "custom", ...withList(prefs, base()), check: e.target.value || null } as Prefs)}><option value="">No check</option>{pv.checks.map((c) => <option key={c.key} value={c.key}>{c.name} · {fmtC(c.credits_per_100 / 100)}/check</option>)}</select></label>
      ) : null}
      {prefs.mode === "custom" && <details className="wf-rules"><summary className="small">Rules</summary>
        <div className="col" style={{ gap: 8, paddingTop: 6 }}>
          {prefs.finders ? <>
            <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!prefs.catch_all} onChange={() => setPrefs({ ...prefs, catch_all: !prefs.catch_all })} />Double-check unsure emails</label>
            <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!prefs.drop_role} onChange={() => setPrefs({ ...prefs, drop_role: !prefs.drop_role })} />Skip info@ and sales@</label>
          </> : pv.checks?.length ? <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!prefs.mobile_only} onChange={() => setPrefs({ ...prefs, mobile_only: !prefs.mobile_only })} />Mobile numbers only (skip landlines)</label> : null}
          <label className="spread small"><span className="dim">Most per row</span><span className="row" style={{ gap: 6 }}><CentsInput cents={cap} onCents={setCap} label="Most per row" /></span></label>
        </div></details>}
    </div>
  );
}

/** "Cost per row ~N (up to M)" and the table total, in quiet gray. */
function CostLines({ est }: { est: { all?: Est } | null }) {
  const a = est?.all; if (!a || !a.rows) return null;
  if (a.free || a.up === 0) return <div className="wf-cost"><span>Cost per row</span><span>Free</span></div>;
  const per = a.usual / a.rows, top = a.up / a.rows;
  return <>
    <div className="wf-cost" title="Usual cost from how often each provider finds one. It stops at the first provider that finds a result; a provider that finds nothing costs nothing. Each check is charged, including one that rejects an address."><span>Cost per row <Icon name="info" size={11} /></span><span>~{fmtC(per)}{top > per * 1.2 ? ` (up to ${fmtC(top)})` : ""}</span></div>
    <div className="wf-cost"><span>All {fmt(a.rows)} rows in this table</span><span>~{cents(a.usual)}</span></div>
  </>;
}

// ---- A waterfall column's providers -------------------------------------------------------------------------------------
export { ProviderList, Checks, type Prefs, type Provs };
export function ProvidersPanel({ tableId, col, onClose, onSaved, closeLabel }: { tableId: string; col: ColRef; onClose: () => void; onSaved: () => void; closeLabel: string }) {
  const { p, err: loadErr } = usePanel(tableId);
  const [prefs, setPrefs] = useState<Prefs | null>(null); const [cap, setCap] = useState(6);
  const [cov, setCov] = useState<Cov | null>(null);
  const [est, setEst] = useState<{ not_found?: Est } | null>(null);
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<string | null>(null);
  const kind = String(col.config?.wtype ?? "email");
  const pv = p?.providers[kind];
  useEffect(() => {
    if (!p || !pv) return;
    const own = col.config?.prefs as Prefs | undefined;
    setPrefs(own ?? pv.workspace); setCap(own ? Math.max(1, Math.round(own.cap_usd * 100)) : pv.cap_credits);
    fetch(`/api/outbound/columns?table_id=${tableId}&coverage=${col.key}`, { cache: "no-store" }).then((r) => r.json()).then(setCov).catch(() => {});
  }, [p, col.key]); // eslint-disable-line react-hooks/exhaustive-deps
  const key = JSON.stringify([prefs, cap]);
  useEffect(() => { if (!prefs) return; const t = setTimeout(async () => { const { ok, j } = await post("/api/outbound/columns", { action: "estimate", table_id: tableId, key: col.key, prefs, cap_credits: cap }); if (ok) setEst(j); }, 250); return () => clearTimeout(t); }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const found = useMemo(() => (cov?.ran ? Object.fromEntries(cov.slices.map((s) => [s.name, s.pct])) : undefined), [cov]);
  async function save(rerun: "not_found" | "none", reset = false) {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/columns", { action: "providers", table_id: tableId, key: col.key, prefs, cap_credits: cap, rerun, reset });
    setBusy(false);
    if (!ok) return setErr(j.error);
    if (reset) { setPrefs(j.prefs); setCap(pv!.cap_credits); }
    setMsg(reset ? "Back to your Settings order." : j.ran ? `Saved. Re-running ${j.ran} ${j.ran === 1 ? "row" : "rows"} not found.` : "Saved for new rows."); onSaved();
  }
  const nf = est?.not_found;
  return (
    <>
      <header><span>{col.name} · providers</span><button className="btn ghost small" onClick={onClose}>{closeLabel}</button></header>
      <div className="pl-feed">
        {!p || !prefs || !pv ? (loadErr ? <div className="pl-act err">{loadErr}</div> : <div className="pl-act"><span className="pl-spin" />Loading…</div>) : (
          <>
            <span className="tiny dim">{col.config?.prefs ? "This column has its own order." : "Uses your order from Settings › Data providers. Changes here apply to this column only."}</span>
            <WaterfallBlock kind={kind} prefs={prefs} setPrefs={(x) => { setPrefs(x); setMsg(null); }} pv={pv} cap={cap} setCap={(n) => { setCap(n); setMsg(null); }} found={found} />
            {nf && nf.rows > 0 && <EstimateBox est={{ all: nf }} label={`${fmt(nf.rows)} ${nf.rows === 1 ? "row" : "rows"} not found yet`} />}
            <span className="tiny dim">Rows already found are never re-run unless you ask.</span>
            {err && <div className="pl-act err">{err}</div>}
            {msg && <div className="small" style={{ color: "var(--ok)" }}>{msg}</div>}
            {col.config?.prefs && <button type="button" className="linkbtn small" style={{ alignSelf: "flex-start" }} disabled={busy} onClick={() => save("none", true)}>Reset to your Settings order</button>}
          </>
        )}
      </div>
      {p && prefs && pv && <div className="pl-controls ob-ctrls">
        {nf && nf.rows > 0 && <button className="btn primary" disabled={busy} onClick={() => save("not_found")}>Save and re-run {fmt(nf.rows)} not found</button>}
        <button className={`btn ${nf && nf.rows > 0 ? "" : "primary"}`} disabled={busy} onClick={() => save("none")}>Save for new rows</button>
      </div>}
    </>
  );
}

// ---- Coverage ------------------------------------------------------------------------------------------------------------
export function CoveragePanel({ tableId, col, onClose, onFilter, onProviders, closeLabel, picked }: { tableId: string; col: ColRef; onClose: () => void; onFilter: (f: { label: string; ids: string[] } | null) => void; onProviders: () => void; closeLabel: string; picked: string | null }) {
  const [c, setC] = useState<Cov | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch(`/api/outbound/columns?table_id=${tableId}&coverage=${col.key}`, { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) setErr(j.error); else setC(j); }); }, [tableId, col.key]);
  const parts = c ? [...c.slices.map((s, i) => ({ name: s.name, rows: s.rows, pct: s.pct, credits: s.credits, ids: s.row_ids, color: sliceColor(i, s.name) })), ...(c.not_found ? [{ name: "Not found", rows: c.not_found, pct: c.ran ? c.not_found / c.ran : 0, credits: c.not_found_credits, ids: c.not_found_rows, color: "var(--n300)" }] : [])] : [];
  const choose = (x: { name: string; ids: string[] }) => onFilter(picked === x.name ? null : { label: x.name, ids: x.ids });
  return (
    <>
      <header><span>{col.name} · coverage</span><button className="btn ghost small" onClick={() => { onFilter(null); onClose(); }}>{closeLabel}</button></header>
      <div className="pl-feed">
        {!c ? (err ? <div className="pl-act err">{err}</div> : <div className="pl-act"><span className="pl-spin" />Loading…</div>) : c.ran === 0 ? <div className="small dim">Not run yet. {c.skipped ? `${c.skipped} rows skipped by "Only run if".` : ""}</div> : (
          <>
            <div className="ob-stack" role="group" aria-label="Coverage">{parts.map((x) => <button key={x.name} type="button" title={`${x.name} ${Math.round(x.pct * 100)}%`} style={{ width: `${x.pct * 100}%`, background: x.color, opacity: picked && picked !== x.name ? 0.3 : 1 }} onClick={() => choose(x)} />)}</div>
            <div className="col" style={{ gap: 2 }}>{parts.map((x, i) => (
              <button key={x.name} type="button" className={`ob-legend ${picked === x.name ? "on" : ""}`} onClick={() => choose(x)}>
                <i style={{ background: x.color }} /><span>{x.name}</span><span className="mono">{i > 0 && x.name !== "Not found" ? "+" : ""}{Math.round(x.pct * 100)}%</span><span className="tiny dim mono">{x.name === "Not found" ? `${fmt(x.rows)} rows` : x.credits ? cents(x.credits) : ""}</span>
              </button>))}</div>
            <div className="pl-report col" style={{ gap: 2 }}>
              <b className="small">{Math.round((c.found / c.ran) * 100)}% found · {cents(c.credits)}{c.per_found ? ` · ${cents(c.per_found)} per value found` : ""}</b>
              <span className="tiny dim">{fmt(c.ran)} of {fmt(c.total)} rows ran{c.skipped ? `, ${fmt(c.skipped)} skipped by "Only run if"` : ""}{c.not_run ? `, ${fmt(c.not_run)} not run yet` : ""}.{Object.keys(c.checks).length ? ` Checks: ${Object.entries(c.checks).map(([k, n]) => `${n} ${k.replace("_", "-")}`).join(", ")}.` : ""} Click a slice to filter the table.</span>
            </div>
            {picked === "Not found" && col.kind === "waterfall" && <div className="pl-report small">{fmt(c.not_found)} rows not found. Add or reorder providers, then re-run just these.</div>}
          </>
        )}
      </div>
      <div className="pl-controls ob-ctrls">
        {col.kind === "waterfall" && <button className="btn" onClick={onProviders}>Edit providers</button>}
        {picked && <button className="btn ghost" onClick={() => onFilter(null)}>Show all rows</button>}
      </div>
    </>
  );
}

// ---- Run settings ----------------------------------------------------------------------------------------------------------
const REGION_OPTS: [string, string][] = [["", "All regions"], ["auto", "Each row's country"], ["na", "North America"], ["eu", "Europe"], ["latam", "Latin America"], ["apac", "Asia Pacific"], ["mea", "Middle East and Africa"]];
/** Regional waterfalls: the order that has found most in the region, from real runs. */
function RegionPick({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return <label className="spread small" title="Providers are tried in the order that has found the most in this region so far, measured from real runs"><span className="dim">Region</span><select className="input ob-select" style={{ width: "auto" }} value={value} onChange={(e) => onChange(e.target.value)}>{REGION_OPTS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></label>;
}

export function RunSettingsPanel({ tableId, col, onClose, onSaved, closeLabel }: { tableId: string; col: ColRef; onClose: () => void; onSaved: () => void; closeLabel: string }) {
  const { p } = usePanel(tableId);
  const [cond, setCond] = useState(col.run_condition ?? ""); const [auto, setAuto] = useState(!!col.config?.auto_run);
  const [days, setDays] = useState(Number(col.config?.refresh_days ?? 0)); const [chg, setChg] = useState(!!col.config?.rerun_on_change);
  const [at, setAt] = useState<At>({ ...AT0(), ...(col.config?.refresh_at ?? {}) });
  const [region, setRegion] = useState(String(col.config?.region ?? ""));
  const [err, setErr] = useState<string | null>(null); const [msg, setMsg] = useState<string | null>(null);
  async function save() {
    const { ok, j } = await post("/api/outbound/columns", { action: "settings", table_id: tableId, key: col.key, run_condition: cond, auto_run: auto, refresh_days: days, refresh_at: days > 0 ? at : null, rerun_on_change: chg, ...(col.kind === "waterfall" ? { region } : {}) });
    if (!ok) return setErr(j.error);
    setErr(null); setMsg(cond !== (col.run_condition ?? "") ? "Saved. Existing values show as out of date until re-run." : "Saved."); onSaved();
  }
  return (
    <>
      <header><span>{col.name} · run settings</span><button className="btn ghost small" onClick={onClose}>{closeLabel}</button></header>
      <div className="pl-feed">
        {!p ? <div className="pl-act"><span className="pl-spin" />Loading…</div> : <RunRules tableId={tableId} cond={cond} setCond={(s) => { setCond(s); setMsg(null); }} auto={auto} setAuto={(b) => { setAuto(b); setMsg(null); }} options={p.options.filter((o) => o.value !== col.key && !o.value.startsWith(`${col.key}.`))} upkeep={col.kind === "action" ? undefined : { days, setDays: (n) => { setDays(n); setMsg(null); }, change: chg, setChange: (b) => { setChg(b); setMsg(null); }, at, setAt: (a) => { setAt(a); setMsg(null); } }} />}
        {err && <div className="pl-act err">{err}</div>}
        {msg && <div className="small" style={{ color: "var(--ok)" }}>{msg}</div>}
      {col.kind === "waterfall" && <RegionPick value={region} onChange={(v) => { setRegion(v); setMsg(null); }} />}
        </div>
      <div className="pl-controls"><button className="btn primary" onClick={save}>Save</button></div>
    </>
  );
}

/** Describe a formula in words; the customer's Claude writes it and it's tried on the first rows. */
function FormulaWords({ tableId, onExpr }: { tableId: string; onExpr: (e: string) => void }) {
  const [w, setW] = useState(""); const [busy, setBusy] = useState(false); const [out, setOut] = useState<{ tried?: string[]; err?: string } | null>(null);
  async function go() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/columns", { action: "formula_words", table_id: tableId, words: w });
    setBusy(false);
    if (!ok) return setOut({ err: j.error });
    onExpr(j.expr); setOut({ tried: j.tried });
  }
  return (
    <div className="col" style={{ gap: 4 }}>
      <b className="small">Describe it</b>
      <div className="ob-keyrow"><input className="input" placeholder="Describe what to work out" value={w} onChange={(e) => setW(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && w.trim()) go(); }} /><button className="btn small" disabled={busy || !w.trim()} onClick={go}>{busy ? "Writing…" : out?.tried ? "Regenerate" : "Generate"}</button></div>
      <span className="tiny dim">Wrong on a row? Say what you expected and Regenerate. The Preview column shows it on every row.</span>
      {out?.err && <span className="small" style={{ color: "var(--bad)" }}>{out.err}</span>}
      {out?.tried && <span className="tiny dim">Written below. On your first rows: {out.tried.map((t) => t || "(empty)").join(" · ")}</span>}
    </div>
  );
}
