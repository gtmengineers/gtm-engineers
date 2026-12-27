"use client";
// Outbound setup: who you sell to (pre-filled from the site read), then the
// first list. Offer, tools, lists and plays are asked for when first needed; their panels live on in Settings.
import { useCallback, useEffect, useRef, useState } from "react";
import { AgentMark } from "./agent-mark";
import { isLive } from "@/lib/mode";
import { useRouter } from "next/navigation";
import { useStore } from "@/lib/store";
import { parseCsv } from "@/lib/csv";
import { post } from "@/components/outbound-agent";
import { CheckChips, Glyph, List, PageHeader, Row, Stat, Stats, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";
import { MultiPick } from "@/components/pick";
import { COUNTRIES, INDUSTRIES, SIZES as SIZE_BANDS, TITLES } from "@/lib/outbound-filters";
import { cents } from "@/lib/money";

export type Icp = { offer?: string; industries?: string[]; employees_min?: number; employees_max?: number; countries?: string[]; titles?: string[]; never?: string[] };
type Setup = { icp: Icp; connections: Record<string, boolean>; setup: { step?: number; done?: boolean; plays?: string[]; first_list?: string | null }; lists: { customers: number; contacts: number; dnc: number; targets: number }; recommended: { template: string; why: string }[]; plays: { id: string; name: string; status: string; version: number; test_status: string | null; records_in: number | null; summary: any }[] };

// The same lists as Find, so what's picked here is exactly what the first list searches for.
export const SIZES: [string, number, number][] = SIZE_BANDS.map((x) => { const [a, b] = x.replace(/,/g, "").split(/-|\+/).map(Number); return [x.replace("-", "–"), a!, b || 1000000]; });
// Older setups saved our own industry names; they become Find's.
const OLD_INDUSTRY: Record<string, string> = { "Professional services": "Professional and Business Services", Healthcare: "Health and Pharmaceuticals", "Financial services": "Finance and Banking", "Real estate": "Real Estate", Ecommerce: "Retail", "DTC brands": "Retail", Agencies: "Marketing & Advertising" };
export const fixIndustries = (x: string[] = []) => [...new Set(x.map((i) => OLD_INDUSTRY[i] ?? i))];
/** Size bands covered by a min–max, snapped to whole bands ("10–200" → 11–50 and 51–200). */
export const bandsFor = (min = 11, max = 200) => SIZES.filter(([, a, b]) => b > min && a <= max).map((x) => x[0]);
export const NEVER = ["Agencies", "Competitors", "Existing customers", "Students and personal emails"];

export const useSetup = () => {
  const [d, setD] = useState<Setup | null>(null);
  const load = useCallback(async () => { const r = await fetch("/api/outbound/setup", { cache: "no-store" }); if (r.ok) setD(await r.json()); }, []);
  useEffect(() => { load(); }, [load]);
  return { d, load };
};

/** First guess at the ICP from Search's Brand Kit ("Operations and legal leads at 10–200 person companies …"). */
export function fromBrandKit(ctx: any): Icp {
  const buyers = String(ctx?.buyers ?? "");
  const n = (buyers.replace(/,/g, "").match(/\d+/g) ?? []).map(Number);
  const titles = ([[/operation/i, "Head of Operations"], [/legal/i, "General Counsel"], [/marketing/i, "Head of Marketing"], [/growth/i, "Head of Growth"], [/sales/i, "VP Sales"], [/founder|ceo/i, "Founder"], [/financ/i, "CFO"], [/engineer|technical|cto/i, "CTO"]] as [RegExp, string][]).filter(([re]) => re.test(buyers)).map((x) => x[1]);
  const [lo, hi] = n.length >= 2 ? [Math.min(n[0]!, n[1]!), Math.max(n[0]!, n[1]!)] : [11, 200];
  const bands = SIZES.filter((x) => bandsFor(lo, hi).includes(x[0]));
  const country = String(ctx?.country ?? "");
  return {
    offer: ctx?.offerings?.[0] ?? "", industries: [],   // "Any": industries are never guessed
    employees_min: bands[0]?.[1] ?? 11, employees_max: bands[bands.length - 1]?.[2] ?? 200,
    countries: [COUNTRIES.find((c) => country && c.toLowerCase() === country.toLowerCase()) ?? "United States"],
    titles, never: ["Competitors", "Existing customers"],
  };
}

const Chips = ({ all, on, set, multi = true, label }: { all: string[]; on: string[]; set: (v: string[]) => void; multi?: boolean; label?: string }) => multi
  ? <CheckChips label={label} value={on} onChange={set} options={all.map((x) => ({ value: x, label: x }))} />
  : <div className="chips" role="radiogroup" aria-label={label}>{all.map((x) => <button key={x} type="button" role="radio" aria-checked={on.includes(x)} className={on.includes(x) ? "on" : ""} onClick={() => set([x])}>{x}</button>)}</div>;
const Field = ({ label, title, children }: { label: string; title?: string; children: React.ReactNode }) => <div className="ob-field" role="group" aria-label={label}><span title={title}>{label}</span>{children}</div>;

export function IcpForm({ icp, onSave, saveLabel = "Save", autosave }: { icp: Icp; onSave: (icp: Icp) => Promise<void>; saveLabel?: string; autosave?: boolean }) {
  const s = useStore();
  // A saved ICP shows its own fields, never a guess (B1: a guess overwrote ICP A); industry may be "Any".
  // Only a workspace with no ICP at all starts from the site read.
  const [v, setV] = useState<Icp>(() => { const x = icp && Object.keys(icp).length ? icp : fromBrandKit(s.context); return { ...x, industries: fixIndustries(x.industries) }; });
  const [busy, setBusy] = useState(false);
  const valid = !!(v.titles?.length && v.countries?.length);   // industry optional: "Any"
  // Settings save on change like the rest of Settings, with a quiet "Saved"; setup keeps its button.
  const [saved, setSaved] = useState<"" | "saving" | "saved">("");
  const first = useRef(true);
  useEffect(() => {
    if (!autosave) return;
    if (first.current) { first.current = false; return; }
    if (!valid) return;
    setSaved("saving");
    const t = setTimeout(async () => { await onSave(v); setSaved("saved"); }, 600);
    return () => clearTimeout(t);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [v, autosave]);
  const sizes = bandsFor(v.employees_min, v.employees_max);
  // Bands are picked like Find's; the range is from the smallest picked to the largest.
  const setSizes = (x: string[]) => { const on = SIZES.filter((y) => x.includes(y[0])); if (on.length) setV({ ...v, employees_min: on[0]![1], employees_max: on[on.length - 1]![2] }); };
  return (
    <div className="col" style={{ gap: 20 }}>
      <Field label="What you sell"><input className="input" aria-label="What you sell" placeholder="e.g. Contract review software for legal teams" value={v.offer ?? ""} onChange={(e) => setV({ ...v, offer: e.target.value })} /></Field>
      <Field label="Job titles to reach" title="Type any title; similar titles are found too"><MultiPick label="Job titles to reach" value={v.titles ?? []} onChange={(x) => setV({ ...v, titles: x })} options={TITLES} allowCustom placeholder="Search or type a title…" /></Field>
      <Field label="Industries"><MultiPick label="Industries" value={v.industries ?? []} onChange={(x) => setV({ ...v, industries: x })} options={INDUSTRIES} placeholder={(v.industries ?? []).length ? "Search industries…" : "Any industry · search to narrow it"} /></Field>
      <Field label="Company size (employees)" title="Pick one or more next to each other"><Chips all={SIZES.map((x) => x[0])} on={sizes} set={setSizes} /></Field>
      <Field label="Countries"><MultiPick label="Countries" value={v.countries ?? []} onChange={(x) => setV({ ...v, countries: x })} options={COUNTRIES} placeholder="Search countries…" /></Field>
      <Field label="Never contact"><Chips all={NEVER} on={v.never ?? []} set={(x) => setV({ ...v, never: x })} /></Field>
      {autosave
        ? <span className="small dim" role="status">{!valid ? "Pick at least one job title and country" : saved === "saving" ? "Saving…" : saved === "saved" ? "Saved" : "Changes save as you go"}</span>
        : <div className="row" style={{ gap: 12 }}><button className="btn primary" disabled={busy || !valid} onClick={async () => { setBusy(true); await onSave(v); setBusy(false); }}>{saveLabel}</button>{!valid && <span className="small dim">Pick at least one job title and country</span>}</div>}
    </div>
  );
}

const TOOLS: [string, string, string][] = [["claude", "Claude", "Writes your messages"], ["chatgpt", "ChatGPT", "Writes your messages"], ["instantly", "Instantly", "Sends what you approve"], ["smartlead", "Smartlead", "Sends what you approve"], ["hubspot", "HubSpot", "Where new leads go"], ["salesforce", "Salesforce", "Or there"], ["slack", "Slack", "Alerts for hot leads"]];
// Instantly connects with the customer's own API key; the key is checked, saved and never shown again.
const KEYED = new Set(["instantly"]);
export function Connections({ connections, onChange, hideAi }: { connections: Record<string, boolean>; onChange: () => void; hideAi?: string }) {
  const [busy, setBusy] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [key, setKey] = useState("");
  const [note, setNote] = useState<{ k: string; text: string; bad?: boolean } | null>(null);
  const set = async (k: string, on: boolean) => {
    if (KEYED.has(k) && on) { setAsking(k); setKey(""); setNote(null); return; }
    setBusy(k);
    if (KEYED.has(k)) await post("/api/outbound/sender", { action: "disconnect", app: k });
    else await post("/api/outbound/setup", { action: "connect", app: k, on });
    setBusy(null); onChange();
  };
  const connectKey = async (k: string, name: string) => {
    setBusy(k); setNote(null);
    const { ok, j } = await post("/api/outbound/sender", { app: k, api_key: key });
    setBusy(null);
    if (!ok) { setNote({ k, text: j.error ?? `${name} didn't connect`, bad: true }); return; }
    setAsking(null); setKey("");
    setNote({ k, text: `Connected · ${j.mailboxes} mailbox${j.mailboxes === 1 ? "" : "es"} · ${j.campaigns} campaign${j.campaigns === 1 ? "" : "s"}` });
    onChange();
  };
  return (
    <List>
      {hideAi && <Row icon={<ToolLogo name={hideAi} size={28} />} title={hideAi} meta="Writes your messages" right={<Status tone="good">Connected</Status>} />}
      {TOOLS.filter(([k]) => !hideAi || (k !== "claude" && k !== "chatgpt")).map(([k, name, what]) => (
        <Row key={k} icon={<ToolLogo name={name} size={28} />} title={name} meta={note?.k === k ? <span className={note.bad ? "bad" : undefined}>{note.text}</span> : what}
          right={connections[k] ? <><Status tone="good">Connected</Status><button className="btn ghost small" disabled={!!busy} onClick={() => set(k, false)}>Disconnect</button></>
            : asking === k ? <span className="row" style={{ gap: 8 }}>
                <input className="input" type="password" autoComplete="off" aria-label={`${name} API key`} placeholder={`Paste your ${name} API key`} value={key} onChange={(e) => setKey(e.target.value)} style={{ width: 260 }}
                  title={`In ${name}: Settings › Integrations › API › Create API key, all scopes. We check it before saving and never show it again.`} />
                <button className="btn small primary" disabled={!!busy || !key.trim()} onClick={() => connectKey(k, name)}>{busy === k ? "Checking…" : `Connect ${name}`}</button>
                <button className="btn ghost small" disabled={!!busy} onClick={() => setAsking(null)}>Cancel</button>
              </span>
            : <button className="btn small" disabled={!!busy} onClick={() => set(k, true)}>{busy === k ? "Connecting…" : `Connect ${name}`}</button>} />
      ))}
      <Row icon={<Glyph icon="layers" tint="var(--n500)" />} title="Your data tools" meta={<span title="Apollo, ZoomInfo and others you already pay for are used first. We connect these for you.">Apollo, ZoomInfo and others</span>} right={<span className="small dim">Ask us</span>} />
    </List>
  );
}

export function Lists({ lists, onChange }: { lists: Setup["lists"]; onChange: () => void }) {
  const [dnc, setDnc] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const ref = useRef<HTMLInputElement>(null);
  const [fileErr, setFileErr] = useState<string | null>(null);
  async function upload(f: File) {
    setFileErr(null);
    const [header, ...lines] = parseCsv(await f.text()).filter((r) => r.some((x) => x.trim()));
    if (!header || !lines.length) return setFileErr(`${f.name} has no rows`);
    setBusy("csv");
    await post("/api/outbound/setup", { action: "customers", rows: lines.map((l) => Object.fromEntries(header.map((h, i) => [h, l[i] ?? ""]))) });
    setBusy(null); onChange();
  }
  return (
    <div className="col" style={{ gap: 20 }}>
      <Stats><Stat label="Customers" value={lists.customers} /><Stat label="Customer contacts" value={lists.contacts} /><Stat label="Target accounts" value={lists.targets} /><Stat label="Never contact" value={lists.dnc} /></Stats>
      <List>
        <Row icon={<Glyph icon="building" tint="var(--ag-outbound)" />} title="Your customers" meta={<span title="They're never cold-emailed, and Champion plays watch their contacts for job moves">Never cold-emailed</span>}
          right={<>
            <input ref={ref} type="file" accept=".csv" hidden onChange={(e) => e.target.files?.[0] && upload(e.target.files[0])} />
            <button className="btn small" disabled={!!busy} onClick={() => ref.current?.click()}>Upload CSV</button>{fileErr && <span className="small" role="alert" style={{ color: "var(--er)" }}>{fileErr}</span>}
            {!isLive() && <button className="btn small" disabled={!!busy} title="Demo data" onClick={async () => { setBusy("crm"); await post("/api/outbound/setup", { action: "demo_lists" }); setBusy(null); onChange(); }}>{busy === "crm" ? "Importing…" : "Import from HubSpot"}</button>}
          </>} />
        <div className="lrow" style={{ alignItems: "flex-start" }}>
          <span className="lic"><Glyph icon="x" tint="var(--er)" /></span>
          <span className="lmain" style={{ gap: 8 }}><span className="ltitle">Never contact</span>
            <textarea aria-label="competitor.com\nceo@partner.com" className="input" rows={3} value={dnc} placeholder={"competitor.com\nceo@partner.com"} title="Websites or emails, one per line" onChange={(e) => setDnc(e.target.value)} /></span>
          <span className="lright"><button className="btn small" disabled={!dnc.trim() || !!busy} onClick={async () => { setBusy("dnc"); await post("/api/outbound/setup", { action: "dnc", entries: dnc.split(/\n|,/) }); setDnc(""); setBusy(null); onChange(); }}>Add</button></span>
        </div>
      </List>
    </div>
  );
}

// Setup is leads only; the offer is asked when they first write messages (Set your offer), tools when first needed.
const STEPS = ["Your ICP", "Your first list"];

function Step({ n, title, at, done, hint, onOpen, skipped, children }: { n: number; title: string; at: number; done: boolean; hint?: string; onOpen?: () => void; skipped?: boolean; children?: React.ReactNode }) {
  const open = n === at;
  return (
    <section className={`step ${!open && !done ? "off" : ""}`}>
      <div className="stephd" style={{ cursor: done && !open ? "pointer" : undefined }} onClick={done && !open ? onOpen : undefined}><span className={`stepno ${done && !open && !skipped ? "done" : ""}`}>{done && !open ? (skipped ? "–" : "✓") : n}</span><b className="grow">{title}</b>{hint && !open && <span className="small dim">{hint}</span>}{done && !open && <span className="small dim">Edit</span>}</div>
      {open && children && <div className="stepbd">{children}</div>}
    </section>
  );
}

/** "Head of Operations, General Counsel · 11–200 employees · United States": the setup summary. */
const icpLine = (icp: Icp) => { const b = bandsFor(icp.employees_min, icp.employees_max); const lo = b[0]?.split("–")[0]; const hi = b[b.length - 1]?.split("–")[1]; const size = !lo ? "" : hi ? `${lo}–${hi}` : `${lo.replace("+", "")}+`; return [icp.titles?.slice(0, 3).join(", ") + ((icp.titles?.length ?? 0) > 3 ? ` +${icp.titles!.length - 3}` : ""), size && `${size} employees`, icp.countries?.slice(0, 2).join(", ")].filter(Boolean).join(" · "); };

/** The ICP as Find companies filters: the first list at the end of setup. */
/** Industry "Any": the search describes the BUYER (who works there, how big), never "companies that would buy <offer>",
 *  which found sellers of the same thing (M5). `exclude`: domains to leave out (your own, your competitors). */
export const icpFilters = (icp: Icp = {}, exclude: string[] = []) => {
  const size = icp.employees_min === undefined ? "" : icp.employees_max && icp.employees_max < 1000000 ? `${icp.employees_min}–${icp.employees_max} employee ` : `${icp.employees_min}+ employee `;
  const titles = (icp.titles ?? []).slice(0, 4);
  // Industry "Any": filters only (size, country). Describing the buyer in words found vendors and law firms (// 3 Dec: "companies that employ Legal ops" → legal-tech sellers); the Fit column judges each company instead.
  void size; void titles; const describe = "";
  const ex = [...new Set(exclude.map((d) => d.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "")).filter(Boolean))];
  return { kind: "companies", industries: icp.industries ?? [], locations: icp.countries ?? [], size_min: icp.employees_min, size_max: icp.employees_max,
    ...(describe ? { describe } : {}), ...(ex.length ? { exclude_list: ex } : {}) };
};
/** Enough to search: an industry, job titles, or what you sell. */
export const searchable = (icp?: Icp | null) => !!(icp?.industries?.length || icp?.countries?.length || icp?.employees_min || icp?.employees_max);

type IcpRowLite = { id: string; name: string; fields: Icp; archived: boolean };
/** Setup step 1 edits the ICP rows: the first ICP by default, the others one click away, "+ Another ICP". */
function IcpRows({ fallback, onSaved }: { fallback: Icp; onSaved: (picked: { id: string; fields: Icp }) => Promise<void> }) {
  const s = useStore();
  const [rows, setRows] = useState<IcpRowLite[] | null>(null);
  const [sel, setSel] = useState<string>("");
  const [name, setName] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    void fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { icps: [] })).then((j) => {
      const live = ((j.icps ?? []) as IcpRowLite[]).filter((x) => !x.archived);
      setRows(live); setSel((v) => v || live[0]?.id || "first");
    }).catch(() => { setRows([]); setSel("first"); });
  }, []);
  if (!rows) return <div className="small dim">Loading…</div>;
  const cur = rows.find((x) => x.id === sel);
  const isNew = sel === "new";
  // A new ICP starts empty (no guessed industries); the market comes from the site read.
  const icp: Icp = isNew ? { titles: [], industries: [], countries: s.context?.country ? [s.context.country] : ["United States"], never: ["Competitors", "Existing customers"] } : cur?.fields ?? fallback;
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="row wrap" style={{ gap: 6 }} role="tablist" aria-label="Your ICPs">
        {rows.map((x) => <button key={x.id} type="button" role="tab" aria-selected={sel === x.id} className={`btn small${sel === x.id ? " primary" : ""}`} onClick={() => { setSel(x.id); setErr(""); }}>{x.name}</button>)}
        <button type="button" className={`btn small${isNew ? " primary" : " ghost"}`} role="tab" aria-selected={isNew} onClick={() => { setSel("new"); setName(""); setErr(""); }}>+ Another ICP</button>
      </div>
      {isNew && <input className="input" aria-label="ICP name" placeholder="Name it, e.g. CFOs at mid-market banks" value={name} onChange={(e) => setName(e.target.value)} />}
      <IcpForm key={sel} icp={icp} saveLabel={isNew ? "Save ICP and continue" : "Save and continue"} onSave={async (v) => {
        setErr("");
        const { ok, j } = await post("/api/outbound/setup", { action: "icp", icp: v, icp_id: cur?.id ?? (isNew ? "new" : null), ...(isNew && name.trim() ? { name: name.trim() } : {}) });
        if (!ok) { setErr(j.error ?? "That didn't save · try again"); return; }
        await onSaved({ id: j.id, fields: { ...(cur?.fields ?? {}), ...v } });
      }} />
      {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{err}</span>}
    </div>
  );
}

export function OutboundSetup() {
  const router = useRouter();
  const st = useStore();
  // Never your own site or your competitors (found or added in setup) in the first list.
  const exclude = [st.context?.site ?? "", ...st.competitors.map((c) => c.domain)].filter(Boolean);
  const { d, load } = useSetup();
  const [step, setStep] = useState(1);
  const [busy, setBusy] = useState(false);
  const [est, setEst] = useState<{ about: number; credits: number } | null>(null);
  const [err, setErr] = useState("");
  // The ICP the first list is built from: the one saved in step 1, else the first ICP, else the Settings copy.
  const [picked, setPicked] = useState<{ id: string | null; fields: Icp } | null>(null);
  // Counted once the ICPs are in, so the count is for the same ICP the list is built from (M14).
  const [icpsIn, setIcpsIn] = useState(false);
  useEffect(() => {
    void fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { icps: [] })).then((j) => {
      const first = ((j.icps ?? []) as IcpRowLite[]).find((x) => !x.archived);
      if (first) setPicked((p) => p ?? { id: first.id, fields: first.fields });
    }).catch(() => {}).finally(() => setIcpsIn(true));
  }, []);
  useEffect(() => { if (d?.setup?.step) setStep(Math.min(d.setup.step, 2)); }, [d?.setup?.step]);
  // Step 1 opens filled in from the site read so they see and confirm the guess.
  // The first list's count and credits, shown before it runs.
  useEffect(() => {
    const icp = picked?.fields ?? d?.icp;
    if (step !== 2 || !icpsIn || !searchable(icp) || est || d?.setup?.first_list) return;
    void post("/api/outbound/search", { action: "count", filters: icpFilters(icp, exclude) }).then(({ ok, j }) => { if (ok) setEst({ about: j.about, credits: j.estimate?.[25] ?? 0 }); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step, d?.icp, d?.setup?.first_list, picked, icpsIn, est]);
  if (!d) return <div className="small dim">Loading…</div>;
  const go = async (n: number) => { setStep(n); await post("/api/outbound/setup", { action: "step", step: n }); };
  const reached = Math.min(2, Math.max(step, d.setup.step ?? 1));
  const done = (n: number) => n < reached;
  // Finish: mark setup done, then build the first list and open it.
  const finish = async (withList: boolean) => {
    setBusy(true); setErr("");
    await post("/api/outbound/setup", { action: "done" });
    if (!withList) { router.push("/outbound"); return; }
    const { ok, j } = await post("/api/outbound/search", { action: "import", filters: icpFilters(picked?.fields ?? d.icp, exclude), limit: 25, name: "My first list", ...(picked?.id ? { icp_id: picked.id } : {}) });
    if (!ok || !j.table_id) { setBusy(false); setErr(j.error ?? "That didn't work · try again"); return; }
    // Remembered, so coming back to setup opens it instead of building another.
    await post("/api/outbound/setup", { action: "first_list", table_id: j.table_id });
    router.push(`/outbound/t/${j.table_id}`);
  };
  return (
    <div className="setup">
      <PageHeader icon={<AgentMark agent="outbound" size={32} />} title="Set up Outbound" sub="About 2 minutes" />
      <Step n={1} title={STEPS[0]!} at={step} done={done(1)} hint={(picked?.fields ?? d.icp)?.titles?.length ? icpLine(picked?.fields ?? d.icp) : "Filled in from your site · check it"} onOpen={() => setStep(1)}>
        <IcpRows fallback={d.icp} onSaved={async (p) => { setPicked(p); setEst(null); await load(); await go(2); }} />
      </Step>
      <Step n={2} title={STEPS[1]!} at={step} done={false}>
        <div className="col" style={{ gap: 16 }}>
          {d.setup.first_list
            ? <div className="ob-next">
              <span className="grow col" style={{ gap: 2 }}><b>My first list</b><span className="small dim">Built · open it to add people and emails</span></span>
              <button className="btn primary" onClick={() => router.push(`/outbound/t/${d.setup.first_list}`)}>Open my first list</button>
            </div>
            : <div className="ob-next">
            <span className="grow col" style={{ gap: 2 }}><b>My first list · 25 companies that fit</b>
              <span className="small dim">{est ? `About ${est.about.toLocaleString("en-US")} match your ICP · about ${cents(est.credits)}` : "Counting who fits…"}</span></span>
            <button className="btn primary" disabled={busy} onClick={() => finish(true)}>{busy ? "Building…" : "Build my first list"}</button>
          </div>}
          {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{err}</span>}
          <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}><span className="small dim" title="Your offer, tools and plays are asked for when you first need them">Offer and messages come next</span><button className="btn ghost" disabled={busy} onClick={() => finish(false)}>Finish without a list</button></div>
        </div>
      </Step>
    </div>
  );
}
