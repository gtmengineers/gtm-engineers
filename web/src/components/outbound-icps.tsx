"use client";
// Outbound › ICPs: several ICPs, each with its own fields, segments and counts; the company
// context; and an ICP proposed from closed-won deals (CSV). The first active ICP is the one plays use by default.
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { post } from "@/components/outbound-agent";
import { PageHeader } from "@/components/ui";
import { parseCsv } from "@/lib/csv";
import { AiContexts } from "@/components/ai-context";
import { useSearchParams } from "next/navigation";
import { Icon } from "@/components/icons";
import { ICP_HREF } from "@/lib/company-links";

type Fields = { offer?: string; industries?: string[]; employees_min?: number; employees_max?: number; countries?: string[]; titles?: string[]; never?: string[]; team_rule?: string; decision_makers?: string[]; reporting_line?: string; tech?: string[]; pains?: string[]; signals?: string[] };
type Icp = { id: string; name: string; fields: Fields; archived: boolean; segments: number; picked: number; contacts: number; deals: number };
type Seg = { id: string; name: string; companies: number | null; contacts: number | null; picked: boolean };
type Pattern = { deals: number; industries: { name: string; share: number }[]; size: { min: number; max: number } | null; titles: { name: string; share: number }[]; amount: number | null; summary: string; proposal: Fields };
type Ctx = { intro_video?: string; sells?: string; deal_size?: string; answer_in_5?: boolean; best_seller?: string; highest_margin?: string; eats_margin?: string; clients?: string };
type Data = { icps: Icp[]; context: Ctx; pattern: Pattern | null; segments: { segments: Seg[]; picked: number; contacts: number; per_day_quarter: number; counted: boolean } | null };

const LISTS: [keyof Fields, string, string][] = [
  ["industries", "Industries", "Industries"], ["countries", "Countries", "Countries"], ["titles", "Who to reach", "Job titles"],
  ["decision_makers", "Decision-makers", "Job titles"], ["tech", "Required tech", "Tools"], ["pains", "Pains", "Write their pains"], ["signals", "Signals to watch", "Write the signals"], ["never", "Never contact", "Who to leave out"],
];
const joinL = (a?: string[]) => (a ?? []).join(", ");
const splitL = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);
const fmt = (n: number | null) => (n === null ? "–" : n.toLocaleString("en-US"));

/** AI context: the context pieces, then the ideal customer. One ideal customer for every agent: it's edited in
 *  Company › Ideal customer, so this shows it as cards that link there. The full editor (segments, proof from deals)
 *  still opens with ?edit=1 for our team. */
export function Icps({ embedded }: { embedded?: boolean } = {}) {
  const [gen, setGen] = useState(false);
  const edit = useSearchParams().get("edit") === "1";
  return (
    <div>
      {!embedded && <PageHeader title="AI context" />}
      <AiContexts onMode={setGen} />
      {!gen && <div style={{ marginTop: 32 }}>{edit ? <IcpEditor /> : <IcpCards />}</div>}
    </div>
  );
}

/** The ideal customer, read here and edited in one place. */
export function IcpCards() {
  const [d, setD] = useState<Data | null>(null);
  useEffect(() => { fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => setD({ icps: [], context: {}, pattern: null, segments: null })); }, []);
  const [counts, setCounts] = useState<Record<string, number | null>>({});
  useEffect(() => { fetch("/api/outbound/icps?counts=1", { cache: "no-store" }).then((r) => r.json()).then((j) => setCounts(j.counts ?? {})).catch(() => {}); }, []);
  const icps = (d?.icps ?? []).filter((x) => !x.archived);
  const line = (f: Fields) => [joinL(f.titles), joinL(f.industries), f.employees_min !== undefined || f.employees_max !== undefined ? `${f.employees_min ?? 1}–${f.employees_max && f.employees_max < 100000 ? f.employees_max : "any"} people` : "", joinL(f.countries)].filter(Boolean);
  return (
    <div>
      <div className="sechead spread"><h2>ICP</h2><Link className="btn small" href={ICP_HREF}>Edit ICP</Link></div>
      <div className="small dim" style={{ marginBottom: 12 }}>Each list, play and ABM account says which ICP it's for.</div>
      {!d ? <div className="small dim">Loading…</div> : !icps.length ? <Link className="card row" style={{ gap: 10 }} href={ICP_HREF}><Icon name="target" size={16} /><span className="grow">Set your ICP</span><Icon name="chevron" size={14} /></Link> : (
        <div className="col" style={{ gap: 8 }}>{icps.map((x) => (
          <Link key={x.id} className="card row ob-icpcard" href={ICP_HREF} title="Edit in Company › ICP">
            <Icon name="target" size={16} />
            <span className="col grow" style={{ gap: 2, minWidth: 0 }}><b>{x.name}</b><span className="small dim ob-ellip">{line(x.fields).join(" · ") || "No details yet"}</span></span>
            {counts[x.id] != null && <span className="small dim" title="Companies that match by size, country and industry">about {counts[x.id]!.toLocaleString("en-US")}{counts[x.id]! >= 10000 ? "+" : ""} companies</span>}
            <Icon name="chevron" size={14} />
          </Link>))}</div>
      )}
    </div>
  );
}

function IcpEditor() {
  const [d, setD] = useState<Data | null>(null);
  const [at, setAt] = useState<string | null>(null);
  const [v, setV] = useState<{ id?: string; name: string; fields: Fields } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const load = useCallback(async (icp?: string | null) => {
    const j: Data = await fetch(`/api/outbound/icps${icp ? `?icp=${icp}` : ""}`, { cache: "no-store" }).then((r) => r.json());
    setD(j);
    return j;
  }, []);
  useEffect(() => { load().then((j) => { const first = j.icps.find((x) => !x.archived); if (first) { setAt(first.id); setV(first); load(first.id); } }); }, [load]);
  if (!d) return <div className="small dim">Loading…</div>;
  const cur = d.icps.find((x) => x.id === at);
  const open = (x: Icp) => { setAt(x.id); setV(x); setMsg(null); load(x.id); };
  const setF = (p: Partial<Fields>) => v && setV({ ...v, fields: { ...v.fields, ...p } });
  async function act(body: any, note: string, after?: (j: any) => void) {
    setBusy(body.action); setMsg(null);
    const { ok, j } = await post("/api/outbound/icps", body);
    setBusy(null);
    if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    setMsg({ text: note }); after?.(j);
    await load(at);
  }
  async function deals(file: File) {
    const rows = parseCsv(await file.text());
    const head = rows[0] ?? [];
    const recs = rows.slice(1).filter((r) => r.some(Boolean)).map((r) => Object.fromEntries(head.map((h, i) => [h, r[i] ?? ""])));
    await act({ action: "deals", rows: recs }, `${recs.length} deals read`);
  }
  return (
    <div>
      <div className="sechead"><h2 title="What your agents, recipes and plays know about who you sell to">ICPs <span className="dim" style={{ fontWeight: 400 }}>{d.icps.filter((x) => !x.archived).length}</span></h2></div>
      <div className="chips" style={{ marginBottom: 16 }}>
        {d.icps.filter((x) => !x.archived).map((x) => <button key={x.id} className={at === x.id ? "on" : ""} onClick={() => open(x)} title={`${x.segments} segments · ${x.picked} picked`}>{x.name}</button>)}
        <button className={!v?.id && v ? "on" : ""} onClick={() => { setAt(null); setV({ name: "", fields: {} }); setMsg(null); }}>+ New ICP</button>
        {d.icps.some((x) => x.archived) && <span className="small dim" style={{ marginLeft: 8 }} title={d.icps.filter((x) => x.archived).map((x) => x.name).join(", ")}>{d.icps.filter((x) => x.archived).length} archived</span>}
      </div>
      {v && (
        <div className="col" style={{ gap: 16 }}>
          <div className="card col" style={{ gap: 14 }}>
            <div className="row" style={{ gap: 8 }}>
              <input className="input grow" aria-label="ICP name" placeholder="Name" value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} />
              {v.id && <button className="btn ghost small" disabled={!!busy} onClick={() => act({ action: "duplicate", id: v.id }, "Duplicated")}>Duplicate</button>}
              {v.id && <button className="btn ghost small" disabled={!!busy} onClick={() => act({ action: "archive", id: v.id, archived: true }, "Archived", () => { setV(null); setAt(null); })}>Archive</button>}
            </div>
            <label className="ob-field"><span>What you sell them</span><input className="input" value={v.fields.offer ?? ""} onChange={(e) => setF({ offer: e.target.value })} /></label>
            <div className="ob-icpgrid">
              {LISTS.map(([k, label, ph]) => <label key={k} className="ob-field"><span>{label}</span><input className="input" placeholder={ph} defaultValue={joinL(v.fields[k] as string[])} key={`${v.id}-${k}-${joinL(v.fields[k] as string[])}`} onBlur={(e) => setF({ [k]: splitL(e.target.value) } as any)} /></label>)}
              <label className="ob-field"><span>Company size</span><span className="row" style={{ gap: 6 }}><input className="input" type="number" style={{ width: 90 }} value={v.fields.employees_min ?? ""} onChange={(e) => setF({ employees_min: Number(e.target.value) || undefined })} />to<input className="input" type="number" style={{ width: 90 }} value={v.fields.employees_max ?? ""} onChange={(e) => setF({ employees_max: Number(e.target.value) || undefined })} />people</span></label>
              <label className="ob-field" title="e.g. 3–10 salespeople, or a legal team of 2+"><span>Team size</span><input className="input" placeholder="Team size" value={v.fields.team_rule ?? ""} onChange={(e) => setF({ team_rule: e.target.value })} /></label>
              <label className="ob-field"><span>Reporting line</span><input className="input" placeholder="Reporting line" value={v.fields.reporting_line ?? ""} onChange={(e) => setF({ reporting_line: e.target.value })} /></label>
            </div>
            <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>
              {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`}>{msg.text}</span>}
              <button className="btn primary" disabled={!!busy || !v.name.trim()} onClick={() => act({ action: "save", icp: v }, "Saved", (j) => { setAt(j.id); setV({ id: j.id, name: j.name, fields: j.fields }); })}>{busy === "save" ? "Saving…" : "Save ICP"}</button>
            </div>
          </div>

          <div className="card col" style={{ gap: 10 }}>
            <div className="spread"><strong title="Upload closed-won deals (CSV: company, domain, industry, employees, country, amount, buyer title). We count the pattern">Proof from deals</strong>
              <label className="btn small">{d.pattern ? "Add deals" : "Upload deals CSV"}<input type="file" accept=".csv,text/csv" hidden onChange={(e) => e.target.files?.[0] && deals(e.target.files[0])} /></label></div>
            {d.pattern ? <>
              <span className="small">{d.pattern.summary}</span>
              <div className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}>{d.pattern.industries.map((x) => <span key={x.name} className="tag mute">{x.name} {Math.round(x.share * 100)}%</span>)}{d.pattern.titles.map((x) => <span key={x.name} className="tag acc">{x.name} {Math.round(x.share * 100)}%</span>)}</div>
              <div><button className="btn small" onClick={() => setV({ ...v, fields: { ...v.fields, ...Object.fromEntries(Object.entries(d.pattern!.proposal).filter(([, x]) => x !== undefined && !(Array.isArray(x) && !x.length))) } })} title="Fills industries, size, countries and who to reach from the deals. Save to keep">Use this pattern</button></div>
            </> : <span className="small dim">Your won deals show who to target. Nothing here yet.</span>}
          </div>

          {v.id && cur && d.segments && (
            <div className="card col" style={{ gap: 10 }}>
              <div className="spread"><strong title="This ICP by industry, size and country, with counts. Pick where to start.">Segments</strong>
                <button className="btn small" disabled={!!busy} onClick={() => act({ action: "suggest_segments", icp_id: v.id }, "Segments counted")}>{d.segments.segments.length ? "Suggest again" : "Suggest segments"}</button></div>
              {d.segments.segments.length > 0 ? <>
                <div className="tcard"><table className="dt">
                  <thead><tr><th style={{ width: 40 }} title="Pursue" /><th>Segment</th><th className="num">Companies</th><th className="num">Contacts</th></tr></thead>
                  <tbody>{d.segments.segments.map((s) => <tr key={s.id}>
                    <td><input type="checkbox" aria-label={`Pursue ${s.name}`} checked={s.picked} onChange={(e) => act({ action: "pick", id: s.id, picked: e.target.checked }, e.target.checked ? "Picked" : "Unpicked")} /></td>
                    <td className="small">{s.name}</td><td className="num">{fmt(s.companies)}</td><td className="num">{fmt(s.contacts)}</td>
                  </tr>)}</tbody>
                </table></div>
                {!d.segments.counted && <span className="small dim">Counts arrive once the data connection is on.</span>}
                {d.segments.picked > 0 && <span className="small">{d.segments.picked} picked · {fmt(d.segments.contacts)} contacts · <Link href="/outbound/sending" title="About 63 working days a quarter">{fmt(d.segments.per_day_quarter)} emails a day</Link> covers them every quarter{d.segments.contacts > 100000 ? " · large: test several segments" : ""}</span>}
              </> : <span className="small dim">Save the ICP, then suggest segments.</span>}
            </div>
          )}
          <CompanyContext ctx={d.context} onSave={(c) => act({ action: "context", context: c }, "Saved")} />
        </div>
      )}
    </div>
  );
}

function CompanyContext({ ctx, onSave }: { ctx: Ctx; onSave: (c: Ctx) => void }) {
  const [c, setC] = useState<Ctx>(ctx);
  const [open, setOpen] = useState(false);
  const F: [keyof Ctx, string, string][] = [["sells", "What you sell, to whom", "Contract management for ops teams at services firms"], ["deal_size", "Deal size", "$12k a year"], ["best_seller", "Best seller", "Renewals tracker"], ["highest_margin", "Highest margin", "Annual plans"], ["eats_margin", "What eats margin", "Custom onboarding"], ["clients", "Current clients", "Brightline Legal, Marlow Health"], ["intro_video", "60-second intro video", "https://… (sent with each booking confirmation)"]];
  return (
    <div className="card col" style={{ gap: 10 }}>
      <button className="spread linkbtn" style={{ width: "100%" }} onClick={() => setOpen(!open)}><strong>Company</strong><span className="small dim">{open ? "Hide" : "Questions a sales call asks first"}</span></button>
      {open && <>
        <div className="ob-icpgrid">{F.map(([k, l, ph]) => <label key={k} className="ob-field"><span>{l}</span><input className="input" placeholder={ph} value={String(c[k] ?? "")} onChange={(e) => setC({ ...c, [k]: e.target.value })} /></label>)}</div>
        <label className="row small" style={{ gap: 8 }} title="Leads go cold fast; replies are answered best within 5 minutes"><input type="checkbox" checked={!!c.answer_in_5} onChange={(e) => setC({ ...c, answer_in_5: e.target.checked })} />Someone can answer a reply within 5 minutes</label>
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => onSave(c)}>Save company</button></div>
      </>}
    </div>
  );
}
