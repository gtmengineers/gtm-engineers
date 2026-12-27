"use client";
// Settings › Company context: Sources (where the context came from) and Ideal customers, each a card of label | field
// rows; lists are picked (industries, countries, sizes, titles, tools), not typed. Same data and calls as Outbound's
// AI context (/api/outbound/contexts, /api/outbound/icps); segments and proof from deals stay in Outbound.
import { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { post } from "@/components/outbound-agent";
import { Icon } from "@/components/icons";
import { Section } from "@/components/ui";
import { AddContext, CtxIcon, IcpGenerator, type Ctx } from "@/components/ai-context";
import { ChipToggles, MultiPick } from "@/components/multi-pick";
import { COUNTRIES, INDUSTRIES, NEVER, SIZES, TECH, TITLES } from "@/lib/pick-lists";

type Fields = { offer?: string; industries?: string[]; employees_min?: number; employees_max?: number; countries?: string[]; titles?: string[]; never?: string[]; team_rule?: string; decision_makers?: string[]; reporting_line?: string; tech?: string[]; pains?: string[]; signals?: string[] };
type Icp = { id: string; name: string; fields: Fields; archived: boolean };
const SOURCE: Record<string, string> = { manual: "Written by you", icp: "Generated from your customers", website: "Read from your website" };
const day = (s: string) => new Date(s).toLocaleDateString("en-US", { day: "numeric", month: "short" });

/** Company size ranges ⇄ the stored min/max: ticking ranges keeps the span from the smallest to the largest. */
function sizesOf(f: Fields): string[] {
  if (!f.employees_min && !f.employees_max) return [];
  const lo = f.employees_min ?? 1, hi = f.employees_max ?? Infinity;
  return SIZES.filter(([, a, b]) => a <= hi && (b ?? Infinity) >= lo).map(([l]) => l);
}
function sizeFields(picked: string[]): Partial<Fields> {
  const s = SIZES.filter(([l]) => picked.includes(l));
  if (!s.length) return { employees_min: undefined, employees_max: undefined };
  return { employees_min: s[0]![1], employees_max: s[s.length - 1]![2] ?? undefined };
}

/** Tab labels stay short: the first four words, the full name in the hover. */
const short = (n: string) => { const w = n.trim().split(/\s+/); return w.length > 4 ? `${w.slice(0, 4).join(" ")}…` : n; };

export function CompanyContextSettings() {
  return <><Sources /><IdealCustomers /></>;
}

function Sources() {
  const [list, setList] = useState<Ctx[] | null>(null); const [readCr, setReadCr] = useState(1);
  const [edit, setEdit] = useState<Partial<Ctx> | null>(null); const [tab, setTab] = useState<"generate" | "manual">("generate");
  const [gen, setGen] = useState(false);
  const load = useCallback(() => fetch("/api/outbound/contexts", { cache: "no-store" }).then((r) => r.json()).then((j) => { setList(j.contexts ?? []); setReadCr(j.read_credits ?? 1); }).catch(() => setList([])), []);
  useEffect(() => { load(); }, [load]);
  async function remove(c: Ctx) { if (!confirm(`Remove “${c.title}”? Your agents stop using it.`)) return; await post("/api/outbound/contexts", { action: "delete", id: c.id }); load(); }
  if (gen) return <Section title="Generate from your customers"><IcpGenerator readCredits={readCr} onCancel={() => setGen(false)} onSaved={load} onDone={() => setGen(false)} onUse={() => setGen(false)} /></Section>;
  return (
    <Section title={<span title="What your agents read about your company: your website, your notes, profiles generated from your customers">Sources</span>}
      action={<button className="btn small" onClick={() => { setEdit({}); setTab("generate"); }}><Icon name="plus" size={13} />Add a source</button>}>
      <div className="formbox stctx">
        {!list ? [0, 1].map((i) => <div key={i} className="stsrc"><span className="sp-skel" style={{ width: 28, height: 28, borderRadius: 8 }} /><span className="sp-skel" style={{ width: 260 }} /></div>)
          : !list.length ? <div className="stsrc"><span className="small dim">Nothing yet. Add your website or a note about what you sell.</span></div>
          : list.map((c) => (
            <div key={c.id} className="stsrc">
              <CtxIcon icon={c.icon} size={28} />
              <div className="stsrcmain"><span className="stsrct">{c.title}</span><span className="small dim">{SOURCE[c.source] ?? SOURCE.manual} · {day(c.updated_at)}</span></div>
              <button className="btn ghost small" onClick={() => { setEdit(c); setTab("manual"); }}>Edit</button>
              <button className="btn ghost small" aria-label={`Remove ${c.title}`} title="Remove" onClick={() => remove(c)}><Icon name="x" size={13} /></button>
            </div>))}
      </div>
      {edit && <AddContext start={edit} tab={tab} setTab={setTab} readCredits={readCr} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); load(); }} onIcp={() => { setEdit(null); setGen(true); }} />}
    </Section>
  );
}

function IdealCustomers() {
  const [icps, setIcps] = useState<Icp[] | null>(null);
  const [at, setAt] = useState<string | null>(null);
  const [v, setV] = useState<{ id?: string; name: string; fields: Fields } | null>(null);
  const [saved, setSaved] = useState<string>("");
  const [busy, setBusy] = useState<string | null>(null); const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const countries = useMemo(() => COUNTRIES(), []);
  const load = useCallback(async () => { const j = await fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => r.json()).catch(() => ({ icps: [] })); setIcps(j.icps ?? []); return (j.icps ?? []) as Icp[]; }, []);
  const open = (x: { id?: string; name: string; fields: Fields }) => { setAt(x.id ?? null); setV(x); setSaved(JSON.stringify(x)); setMsg(null); };
  useEffect(() => { load().then((l) => { const f = l.find((x) => !x.archived); if (f) open(f); }); }, [load]);
  const setF = (p: Partial<Fields>) => v && setV({ ...v, fields: { ...v.fields, ...p } });
  const dirty = !!v && JSON.stringify(v) !== saved;
  async function act(body: any, note: string, after?: (j: any) => void) {
    setBusy(body.action); setMsg(null);
    const { ok, j } = await post("/api/outbound/icps", body);
    setBusy(null); if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    setMsg({ text: note }); after?.(j); await load();
  }
  const live = (icps ?? []).filter((x) => !x.archived);
  const lines = (a?: string[]) => (a ?? []).join("\n");
  const unlines = (s: string) => s.split("\n").map((x) => x.trim()).filter(Boolean);
  return (
    <Section title={<span title="Who you sell to. Every agent writes for them; Outbound finds them">ICPs</span>}
      action={<button className="btn small" onClick={() => open({ name: "", fields: {} })}><Icon name="plus" size={13} />New ICP</button>}>
      {live.length > 1 || (v && !v.id) ? <div className="chips sticps">{live.map((x) => <button key={x.id} className={at === x.id ? "on" : ""} title={x.name} onClick={() => open(x)}>{short(x.name)}</button>)}{v && !v.id && <button className="on">New ICP</button>}</div> : null}
      {!icps ? <div className="formbox"><span className="sp-skel" style={{ width: "50%" }} /></div>
        : !v ? <div className="formbox"><div className="sxrow"><span /><span className="small dim">No ICP yet. Add one so every agent knows who you sell to.</span></div></div>
        : <div className="formbox stform">
          <div className="sxrow"><span>Name</span><input className="input" aria-label="Name" placeholder="e.g. Heads of IT at mid-size firms" value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} /></div>
          <div className="sxrow"><span>What you sell them</span><input className="input" aria-label="What you sell them" placeholder="e.g. Managed security for IT teams" value={v.fields.offer ?? ""} onChange={(e) => setF({ offer: e.target.value })} /></div>
          <div className="sxrow"><span>Industries</span><MultiPick label="Industries" placeholder="Pick industries" options={INDUSTRIES} value={v.fields.industries ?? []} onChange={(x) => setF({ industries: x })} /></div>
          <div className="sxrow"><span>Countries</span><MultiPick label="Countries" placeholder="Pick countries" options={countries} value={v.fields.countries ?? []} onChange={(x) => setF({ countries: x })} /></div>
          <div className="sxrow"><span>Company size</span><ChipToggles label="Company size" options={SIZES.map(([l]) => l)} value={sizesOf(v.fields)} onChange={(x) => setF(sizeFields(x))} /></div>
          <div className="sxrow"><span>Who to reach</span><MultiPick label="Who to reach" placeholder="Pick or type job titles" free options={TITLES} value={v.fields.titles ?? []} onChange={(x) => setF({ titles: x })} /></div>
          <div className="sxrow"><span title="Who signs off on the purchase">Decision-makers</span><MultiPick label="Decision-makers" placeholder="Pick or type job titles" free options={TITLES} value={v.fields.decision_makers ?? []} onChange={(x) => setF({ decision_makers: x })} /></div>
          <div className="sxrow"><span title="Tools they already use, which make them a fit">Tools they use</span><MultiPick label="Tools they use" placeholder="Pick or type tools" free options={TECH} value={v.fields.tech ?? []} onChange={(x) => setF({ tech: x })} /></div>
          <div className="sxrow"><span>Their problems</span><textarea className="input" aria-label="Their problems" rows={3} placeholder="One per line" value={lines(v.fields.pains)} onChange={(e) => setF({ pains: unlines(e.target.value) })} /></div>
          <div className="sxrow"><span title="Events that mean they may buy now: a new hire, funding, a new office">Buying signals</span><textarea className="input" aria-label="Buying signals" rows={3} placeholder="One per line, e.g. Hiring a Head of IT" value={lines(v.fields.signals)} onChange={(e) => setF({ signals: unlines(e.target.value) })} /></div>
          <div className="sxrow"><span>Never contact</span><ChipToggles label="Never contact" options={NEVER} value={v.fields.never ?? []} onChange={(x) => setF({ never: x })} /></div>
          <div className="stformfoot">
            {v.id && <button className="btn ghost small" disabled={!!busy} onClick={() => act({ action: "duplicate", id: v.id }, "Duplicated")}>Duplicate</button>}
            {v.id && <button className="btn ghost small" disabled={!!busy} onClick={() => act({ action: "archive", id: v.id, archived: true }, "Archived", () => { setV(null); setAt(null); })}>Archive</button>}
            <span className="grow" />
            {msg && <span className={`small ${msg.bad ? "" : "dim"}`} style={msg.bad ? { color: "var(--er)" } : undefined}>{msg.text}</span>}
            <button className="btn primary" disabled={!!busy || !v.name.trim() || !dirty} onClick={() => act({ action: "save", icp: v }, "Saved", (j) => open({ id: j.id, name: j.name, fields: j.fields }))}>{busy === "save" ? "Saving…" : "Save ideal customer"}</button>
          </div>
        </div>}
      <span className="small dim">Segments and proof from your won deals are in <Link href="/outbound/icps">Outbound › AI context</Link>.</span>
    </Section>
  );
}
