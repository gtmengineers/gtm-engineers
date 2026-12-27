"use client";
// An agent's Tools (laid out like Ad library and Swipe files): a rail with the agent's own
// tools first, then the data jobs by group; cards with the platform's logo, one line, the usual cost and Run. Run opens
// a side panel with the inputs. People, companies, posts and the like open as an Outbound table, the tool its source (note
// 201: the next step, matching and sending are the table's); ads and videos are read here with Save to Swipe files, keywords
// with Add to keyword research. Suppliers are never named.
// ?tool=<id> opens one (the top-bar search links here).
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { Drawer, Shell } from "@/components/shell";
import { List, PageHeader, Row } from "@/components/ui";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { SaveToSwipe } from "@/components/swipe-save";
import { PayFrom } from "@/components/budgets";
import { answeredBy, SourceChain } from "@/components/sources";
import type { SourceStep } from "@/lib/types";
import { showOutOfCredits } from "@/components/credits";
import { act } from "@/lib/store";
import { fill, type Act, type Job } from "@/pipeline/tools/jobs";
import { ItemDetail, rowVars, TOOLS_HREF } from "@/components/tool-results";
import type { View } from "@/pipeline/tools/shapes";
import { about, cents, money } from "@/lib/money";

type F = { key: string; type: string; required: boolean; label: string; placeholder: string | null; options: string[] | null; choices?: [string, string][] };
type T = { id: string; agent: string; name: string; about: string; group: string; logo: string | null; kind: string; home: "table" | "swipe" | "keywords" | "here"; job: Job | null; credits: number; perRow: boolean; fields: F[]; oneOf: string[] | null;
  providerJob?: string | null; providers?: Choice[]; pref?: { provider: string | null; fallback: boolean; setBy: string } | null };
type Choice = { provider: string; name: string; usd: number; perSuccess: boolean; works: number | null; hits: number | null; secs: number | null };
type Run = { id: string; tool: string; name: string; kind: string; input: Record<string, unknown>; row_count: number; sample: boolean; table_id: string | null; created_at: string };
type R = { tried?: SourceStep[]; backup?: string | null; provider?: string | null; reused?: string | null; items: View[]; asked?: string | null; name: string; kind: string; home: string; names: Record<string, string>; sample: boolean; rows: Record<string, unknown>[]; columns: string[]; credits: number };

const GLYPH: Record<string, string> = { Companies: "building", People: "users", "Emails and phones": "mail", Hiring: "users", "Local businesses": "pin", Keywords: "key", "Google results": "serp", Sites: "globe", Backlinks: "link", "AI answers": "sparkles", "Ad libraries": "megaphone", "Short videos": "video", "UGC and creators": "users", Brand: "palette", LinkedIn: "at", X: "at", Reddit: "chat", Communities: "chat", News: "file", Research: "file", Podcasts: "mic", Reviews: "bars", "Less used": "dots" };
const cr = (t: T) => t.credits === 0 ? "free" : t.perRow ? about(t.credits, "row") : about(t.credits);
const Mark = ({ t, size = 28 }: { t: T; size?: number }) => t.logo ? <ToolLogo name={t.logo} size={size} /> : <span className="mt-glyph" style={{ width: size, height: size }}><Icon name={GLYPH[t.group] ?? "zap"} size={Math.round(size * .55)} /></span>;

export function AgentToolsPage({ agent }: { agent: string }) { return <Shell><Body agent={agent} /></Shell>; }

function Body({ agent }: { agent: string }) {
  const sp = useSearchParams();
  const [tools, setTools] = useState<T[] | null>(null); const [err, setErr] = useState<string | null>(null);
  const [q, setQ] = useState(""); const [group, setGroup] = useState<string>("all"); const [open, setOpen] = useState<string | null>(sp.get("tool"));
  const [mcp, setMcp] = useState(""); const [saved, setSaved] = useState<string | null>(null);
  const [runs, setRuns] = useState<Run[] | null>(null);
  const loadRuns = () => fetch(`/api/tools?runs=1&agent=${agent}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setRuns(j.runs ?? [])).catch(() => setRuns([]));
  useEffect(() => { void loadRuns(); }, [agent]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    fetch(`/api/tools?agent=${agent}`, { cache: "no-store" }).then((r) => r.json()).then((j) => j.tools ? setTools(j.tools) : setErr(j.error ?? "Couldn't load tools")).catch(() => setErr("Couldn't load tools"));
    fetch("/api/skills", { cache: "no-store" }).then((r) => r.json()).then((j) => j.mcpUrl && setMcp(j.mcpUrl)).catch(() => {});
  }, [agent]);
  useEffect(() => { const t = sp.get("tool"); if (t) setOpen(t); }, [sp]);
  const groups = useMemo(() => { const l = (tools ?? []).filter((t) => !t.job?.hide); return [...new Set(l.map((t) => t.group))].map((g) => [g, l.filter((t) => t.group === g).length] as const); }, [tools]);
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const match = (x: { name: string; about: string }) => words.every((w) => `${x.name} ${x.about}`.toLowerCase().includes(w));
  // Tools a sidebar screen already does (Find companies, Keyword research…) aren't listed; your AI can still run them.
  const listed = (tools ?? []).filter((t) => !t.job?.hide);
  const shown = listed.filter((t) => (group === "all" || t.group === group) && group !== "runs" && match(t));
  const cur = tools?.find((t) => t.id === open) ?? null;
  return (
    <div>
      <PageHeader title="More tools" sub={`${listed.length} data tools · run here, or let your AI run them`} />
      {err && <p className="small" role="alert" style={{ color: "var(--er)" }}>{err}</p>}
      <div className="mt-top">
        <label className="sxsearch mt-search"><Icon name="search" /><input placeholder="Search tools: tech stack, search volume, TikTok…" aria-label="Search tools" value={q} onChange={(e) => setQ(e.target.value)} /></label>
        <div className="chips apchips" role="tablist" aria-label="Tool groups">
          <button role="tab" aria-selected={group === "all"} className={group === "all" ? "on" : ""} onClick={() => setGroup("all")}><Icon name="grid" size={13} />All <span className="dim">{listed.length}</span></button>
          {groups.map(([g, n]) => <button key={g} role="tab" aria-selected={group === g} className={group === g ? "on" : ""} onClick={() => setGroup(g)}><Icon name={GLYPH[g] ?? "zap"} size={13} />{g} <span className="dim">{n}</span></button>)}
          <button role="tab" aria-selected={group === "runs"} className={group === "runs" ? "on" : ""} onClick={() => { setGroup("runs"); void loadRuns(); }}><Icon name="history" size={13} />Recent runs <span className="dim">{runs?.length ?? ""}</span></button>
        </div>
      </div>
      <div>
          {shown.length > 0 && <>
            <div className="mt-grid">{shown.map((t) => (
              <button key={t.id} className={`card mt-card ${open === t.id ? "on" : ""}`} onClick={() => setOpen(t.id)} style={{ textAlign: "left" }}>
                <span className="row" style={{ gap: 10, minWidth: 0, flexWrap: "nowrap", alignItems: "flex-start" }}><Mark t={t} /><b style={{ minWidth: 0, paddingTop: 4 }}>{t.name}</b></span>
                <span className="small dim mt-about" title={t.job?.why ?? t.about}>{t.job?.why ?? t.about}</span>
                <span className="mt-foot"><span className="tiny dim" title="Usual cost; you pay the real cost, nothing when nothing is found">{cr(t)}</span><span className="btn ghost small">Run</span></span>
              </button>))}</div>
          </>}
          {group === "runs" && (runs?.length ? <List>{runs.filter((r) => match({ name: r.name, about: JSON.stringify(r.input) })).map((r) => {
            const t = tools?.find((x) => x.id === r.tool);
            const what = Object.entries(r.input ?? {}).find(([k, x]) => !["country", "limit"].includes(k) && typeof x === "string" && x)?.[1] as string | undefined;
            return <Row key={r.id} icon={t ? <Mark t={t} size={22} /> : <Icon name="zap" size={16} />} title={`${r.name}${what ? `: ${what.replace(/^https?:\/\/(www\.)?/, "").slice(0, 50)}` : ""}`}
              meta={`${r.row_count.toLocaleString("en-US")} ${r.row_count === 1 ? "result" : "results"} · ${new Date(r.created_at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}${r.sample ? " · sample" : ""}`}
              right={r.table_id ? <span className="tiny dim">Table</span> : undefined}
              onClick={() => { if (r.table_id) { location.href = `/outbound/t/${r.table_id}`; return; } const o = t?.job?.opens; if (o === "list" || o === "cards") { location.href = `${TOOLS_HREF[agent]}/run/${r.id}`; return; } setSaved(r.id); setOpen(r.tool); }} />;
          })}</List> : <p className="small dim">{runs ? "Nothing run yet. Every run is kept here, and your AI can read them too." : "Loading…"}</p>)}
          {tools && group !== "runs" && !shown.length && <p className="small dim">No tools match “{q}”. The search at the top finds tools in every agent.</p>}
        </div>
      {cur && <Drawer onClose={() => { setOpen(null); setSaved(null); }}><RunPanel key={`${cur.id}:${saved ?? ""}`} t={cur} mcp={mcp} saved={saved} onRan={loadRuns} onClose={() => { setOpen(null); setSaved(null); }} /></Drawer>}
    </div>
  );
}

const EVERY: [string, string][] = [["once", "Once"], ["daily", "Every day"], ["weekly", "Every week"], ["monthly", "Every month"]];

/** The usual cost for the picked provider; best pick shows the cheapest, the range in the hover. */
function pickCost(t: T, pick: string) {
  const c = t.providers?.find((x) => x.provider === pick);
  if (c) return c.usd === 0 ? "free" : `about ${money(c.usd, t.perRow ? "row" : undefined)}`;
  return cr(t);
}

/** Pick a provider: name, price, how often it works, speed. Best pick = the router chooses and tries the next on a miss. */
function ProviderPick({ choices, value, onChange, def, onSaveDefault }: { choices: Choice[]; value: string; onChange: (v: string) => void; def: string; onSaveDefault: () => void }) {
  const [open, setOpen] = useState(false);
  const pct = (x: number | null) => x === null ? "—" : x > 0.995 ? `${Math.floor(x * 1000) / 10}%` : `${Math.round(x * 100)}%`;
  const lo = Math.min(...choices.map((c) => c.usd)), hi = Math.max(...choices.map((c) => c.usd));
  const best = Math.max(...choices.map((c) => c.works ?? 0));
  const cur = choices.find((c) => c.provider === value);
  const rows = open ? choices : choices.slice(0, 4);
  return (
    <div className="col" style={{ gap: 6 }}>
      <span className="small">Provider</span>
      <div className="pv-list" role="radiogroup" aria-label="Provider">
        <div className="pv-h tiny dim"><span /><span /><span>Price</span><span>Works</span><span>Speed</span></div>
        <button type="button" role="radio" aria-checked={value === "best"} className={`pv-row${value === "best" ? " on" : ""}`} onClick={() => onChange("best")}>
          <span className="pv-r" /><span className="pv-n">Best pick<span className="tiny dim">We choose, and try the next if one fails</span></span>
          <span className="pv-c">{money(lo)}–{money(hi)}</span><span className="pv-c">{pct(best)}</span><span className="pv-c">—</span></button>
        {rows.map((c, i) => <button type="button" key={c.provider} role="radio" aria-checked={value === c.provider} className={`pv-row${value === c.provider ? " on" : ""}`} onClick={() => onChange(c.provider)}
          title={c.hits !== null ? `Finds something ${pct(c.hits)} of the time${c.perSuccess ? " · charged only when it finds something" : ""}` : undefined}>
          <span className="pv-r" /><span className="pv-n">{c.name}{i === 0 && <span className="pv-cheap">Cheapest</span>}</span>
          <span className="pv-c">{c.usd === 0 ? "free" : money(c.usd)}</span><span className="pv-c">{pct(c.works)}</span><span className="pv-c">{c.secs ? `${c.secs} s` : "—"}</span></button>)}
        {choices.length > 4 && !open && <button type="button" className="linkbtn tiny" style={{ padding: "8px 12px", textAlign: "left" }} onClick={() => setOpen(true)}>All {choices.length} providers</button>}
      </div>
      <span className="row tiny dim" style={{ justifyContent: "space-between" }}><span>{cur?.perSuccess ? "Charged only when it finds something" : "Price per call"}</span>
        {value !== def && <button type="button" className="linkbtn tiny" onClick={onSaveDefault}>Make {cur?.name ?? "Best pick"} our default</button>}</span>
    </div>
  );
}

/** The side panel holds the short form and, for a single look-up, its one answer. Lists open on their own page, people and
 *  companies as an Outbound table, and tools whose job an agent screen already does open that screen (jobs.ts). */
function RunPanel({ t, mcp, onClose, saved, onRan }: { t: T; mcp: string; onClose: () => void; saved?: string | null; onRan?: () => void }) {
  const router = useRouter(); const job = t.job;
  const [v, setV] = useState<Record<string, string>>({}); const [busy, setBusy] = useState<string | null>(null); const [every, setEvery] = useState("once");
  const [res, setRes] = useState<R | null>(null); const [err, setErr] = useState<string | null>(null); const [note, setNote] = useState<string | null>(null);
  const [tables, setTables] = useState<{ id: string; name: string; row_count: number }[] | null>(null); const [tableId, setTableId] = useState("");
  // Provider: the company default is picked first; a pick here is for this run.
  const [showTried, setShowTried] = useState(false);
  const [pick, setPick] = useState<string>(t.pref?.provider ?? "best"); const [def, setDef] = useState<string>(t.pref?.provider ?? "best");
  useEffect(() => { if (!saved) return; fetch(`/api/tools?run=${saved}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) { setErr(j.error); return; } setRes(j); setV(Object.fromEntries(Object.entries(j.input ?? {}).map(([k, x]) => [k, String(x)]))); }).catch(() => setErr("Couldn't open that run")); }, [saved]);
  useEffect(() => { if (job?.opens !== "column") return; fetch(`/api/tools?tables_for=${t.id}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { const own = j.tables ?? []; setTables(own); if (own[0]) setTableId(own[0].id); }).catch(() => setTables([])); }, [job?.opens, t.id]);
  const input = () => Object.fromEntries(Object.entries({ ...Object.fromEntries(t.fields.filter((f) => f.type === "country").map((f) => [f.key, "us"])), ...v }).filter(([, x]) => x.trim() !== ""));
  const main = () => String(Object.entries(input()).find(([k]) => !["country", "limit"].includes(k))?.[1] ?? "");
  const call = async (body: object) => {
    const r = await fetch("/api/tools", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; if (r?.status === 402) { showOutOfCredits(j.error); return null; } if (!r?.ok) { setErr(j.error ?? "Couldn't run it · try again"); return null; } return j;
  };
  const toTable = async (ev = every) => {
    setBusy("table"); setErr(null);
    const j = await call({ action: "to_table", id: t.id, input: input(), every: ev });
    if (j?.tableId) { onRan?.(); router.push(`/outbound/t/${j.tableId}?next=1`); } else setBusy(null);
  };
  const toColumn = async () => {
    if (!tableId) return; setBusy("column"); setErr(null);
    const j = await call({ action: "to_column", id: t.id, table_id: tableId });
    if (j?.tableId) router.push(`/outbound/t/${j.tableId}`); else setBusy(null);
  };
  const submit = async (e: React.FormEvent) => {
    e.preventDefault(); setErr(null);
    if (!job || job.opens === "screen") { if (job?.screen) router.push(fill(job.screen.href, { q: main() })); return; }
    if (job.opens === "table") return void toTable();
    setBusy("run"); setRes(null);
    const j = await call({ id: t.id, input: input(), provider: t.providers?.length ? pick : undefined }); setBusy(null); if (!j) return; onRan?.();
    if (job.opens === "list" || job.opens === "cards") { router.push(`${TOOLS_HREF[t.agent]}/run/${j.run_id}`); return; }
    setRes(j);
  };
  const copyRow = async (r: View) => { try { await navigator.clipboard.writeText([r.title, r.by, r.text, ...r.facts.map(([k, x]) => `${k}: ${x}`), r.url].filter(Boolean).join("\n")); setNote("Copied"); setTimeout(() => setNote(null), 1500); } catch { setNote("Couldn't copy"); } };
  const copySetup = async () => {
    const text = `Use GTM Engineers for this. If it isn't connected yet, run \`claude mcp add --transport http gtm-engineers ${mcp || `${window.location.origin}/api/mcp`}\`, then /mcp and sign in. Then run the "${t.id}" tool with tool_run (${t.fields.map((f) => f.key).join(", ") || "no inputs"}); use tools_find for other jobs.`;
    try { await navigator.clipboard.writeText(text); setNote("Setup prompt copied"); setTimeout(() => setNote(null), 1500); } catch { setErr("Couldn't copy"); }
  };
  const screenOnly = job?.opens === "screen" && !job.screen?.href.includes("{q}");
  const verb = !job ? "Run" : job.opens === "screen" ? `Open in ${job.screen?.label ?? "its screen"}` : job.opens === "table" ? (every !== "once" ? "Watch in a table" : "Put in a table") : job.opens === "list" || job.opens === "cards" ? "Find them" : "Look it up";
  const fields = job?.opens === "screen" ? t.fields.filter((f) => !["country", "limit"].includes(f.key)).slice(0, 1) : t.fields;
  const acts = [job?.next, ...(job?.also ?? [])].filter((a): a is Act => !!a);
  return (
    <>
      <div className="spread"><span className="row" style={{ gap: 10, minWidth: 0 }}><Mark t={t} size={24} /><b>{t.name}</b></span><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <span className="small dim">{job?.why ?? t.about}</span>
      <form className="col" style={{ gap: 10 }} onSubmit={submit}>
        {!screenOnly && t.oneOf && job?.opens !== "screen" && <span className="tiny dim">Fill in one or more</span>}
        {!screenOnly && fields.map((f, i) => (
          <label key={f.key} className="small col" style={{ gap: 4 }}>
            <span>{f.label}{f.required || job?.opens === "screen" ? "" : <span className="dim"> · optional</span>}</span>
            {f.type === "country" && f.choices ? <select className="input" value={v[f.key] ?? "us"} onChange={(e) => setV({ ...v, [f.key]: e.target.value })}>{f.choices.map(([c, n]) => <option key={c} value={c}>{n}</option>)}</select>
              : f.type === "enum" && f.options ? <select className="input" value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })}><option value="">Any</option>{f.options.map((o) => <option key={o} value={o}>{o}</option>)}</select>
              : f.type === "array" ? <textarea className="input" rows={3} placeholder="One a line" value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })} />
              : <input autoFocus={i === 0} className="input" inputMode={f.type === "integer" || f.type === "number" ? "numeric" : undefined} placeholder={f.placeholder ?? (f.key === "limit" ? "10" : "")} value={v[f.key] ?? ""} onChange={(e) => setV({ ...v, [f.key]: e.target.value })} required={f.required && job?.opens !== "screen"} />}
          </label>))}
        {job?.opens === "table" && <label className="small col" style={{ gap: 4 }} title="Every day, week or month adds only what's new, as new rows. Pause or change it from the table's Schedules.">
          <span>How often</span>
          <select className="input" value={every} onChange={(e) => setEvery(e.target.value)}>{EVERY.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
        </label>}
        {t.providers && t.providers.length > 1 && job?.opens !== "screen" && job?.opens !== "table" && <ProviderPick choices={t.providers} value={pick} onChange={setPick} def={def}
          onSaveDefault={async () => { const r = await fetch("/api/providers", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ job: t.providerJob, provider: pick }) }).catch(() => null); if (r?.ok) { setDef(pick); setNote("Saved as your default"); } else setErr((await r?.json().catch(() => ({})))?.error ?? "Couldn't save"); }} />}
        <span className="row" style={{ gap: 10, justifyContent: "space-between" }}>
          <span className="row" style={{ gap: 10 }}><button className="btn primary" disabled={!!busy}>{busy && busy !== "column" ? (busy === "table" ? "Making the table…" : "Running…") : verb}</button>{job?.opens !== "screen" && <><span className="tiny dim" title="Usual cost · you pay what it really costs, nothing when nothing is found">{pickCost(t, pick)}</span>{t.credits > 0 && <PayFrom area={t.agent} />}</>}</span>
          <button type="button" className="btn ghost small" onClick={copySetup} title="Paste into Claude Code, Cursor or ChatGPT: it connects GTM Engineers and runs this">Copy setup prompt</button>
        </span>
      </form>
      {err && <p className="small" role="alert" style={{ color: "var(--er)", margin: 0 }}>{err}</p>}
      {note && <span className="tiny dim">{note}</span>}
      {res && ((res.items ?? []).length === 0 ? <p className="small dim" style={{ margin: 0 }}>Nothing found · $0</p> : <div className="card col" style={{ gap: 10 }}>
        {res.provider && !res.sample && !res.reused && <span className="tiny dim">Answered by {res.provider}{res.backup ? ` after ${answeredBy(res.tried ?? []).refused} refused` : ""} · {res.credits ? cents(res.credits) : "$0"}{(res.tried?.length ?? 0) > 1 && <> · <button type="button" className="linkbtn tiny" onClick={() => setShowTried(!showTried)}>{showTried ? "Hide providers" : "See providers"}</button></>}</span>}
        {showTried && res.tried && <SourceChain steps={res.tried} />}
        <span className="tiny dim">{res.reused ? `From your run on ${new Date(res.reused).toLocaleDateString("en-US", { month: "short", day: "numeric" })}, free` : res.sample ? (res.asked ? `Sample: a real result for “${res.asked}”. Yours runs once live data is on.` : "Sample: made-up result. Yours runs once live data is on.") : cents(res.credits)}</span>
        <ItemDetail v={res.items[0]!} actions={acts.filter((a) => a.do !== "column").map((a, i) =>
          a.do === "go" && a.href ? <Link key={a.label} className={`btn small ${i === 0 && !res.items[0]!.url ? "primary" : ""}`} href={fill(a.href, { ...rowVars(res.items[0]!, input()), q: main(), site: rowVars(res.items[0]!, input()).site || main() })}>{a.label}</Link>
            : a.do === "table" || a.do === "watch" ? <button key={a.label} className="btn small" disabled={!!busy} onClick={() => toTable(a.do === "watch" ? "weekly" : "once")}>{a.label}</button>
            : a.do === "swipe" ? <SaveToSwipe key={a.label} url={res.items[0]!.url ?? ""} title={res.items[0]!.title} text={res.items[0]!.text ?? ""} type="ad" folder="Competitor ads" />
            : a.do === "keywords" ? <button key={a.label} className="btn small" onClick={() => { res.items.forEach((x) => act.addOwn(x.title, { plan: false })); setNote("Added to keyword research"); }}>{a.label}</button>
            : <button key={a.label} className="btn small" onClick={() => copyRow(res.items[0]!)}>{a.label}</button>)} />
        {res.items.length > 1 && <div className="col" style={{ gap: 6, borderTop: "1px solid var(--n150)", paddingTop: 10 }}>{res.items.slice(1, 6).map((x, i) => <div key={i} className="small"><b>{x.title}</b><span className="dim">{[x.by, x.date, ...x.stats.slice(0, 2).map(([k, y]) => `${k} ${y}`)].filter(Boolean).map((y) => ` · ${y}`).join("")}</span></div>)}
          {res.items.length > 6 && <span className="tiny dim">and {res.items.length - 6} more</span>}</div>}
      </div>)}
      {job?.opens === "column" && <div className="card col" style={{ gap: 8 }}>
        <b className="small">Run on a whole table</b>
        <span className="tiny dim">{job.column ? "Adds the column Outbound already has for this, and runs it on the first 10 rows." : "Adds it as a column and runs it on the first 10 rows."}</span>
        {tables === null ? <span className="tiny dim">Loading tables…</span> : tables.length ? <TablePick tables={tables} value={tableId} onChange={setTableId} onAdd={toColumn} busy={busy === "column"} primary={!!res} /> : <span className="tiny dim">None of your tables has the column this reads ({t.fields.find((f) => !["limit", "country"].includes(f.key))?.label.toLowerCase() ?? "a match"}). <Link className="lnk" href="/outbound/find/companies">Find companies</Link> makes one.</span>}
      </div>}
    </>
  );
}

/** Pick one of your tables: the six you opened last, a search when there are more. Not a dropdown of everything. */
function TablePick({ tables, value, onChange, onAdd, busy, primary }: { tables: { id: string; name: string; row_count: number }[]; value: string; onChange: (id: string) => void; onAdd: () => void; busy: boolean; primary: boolean }) {
  const [q, setQ] = useState("");
  const shown = (q.trim() ? tables.filter((t) => t.name.toLowerCase().includes(q.trim().toLowerCase())) : tables).slice(0, 6);
  return (
    <div className="col" style={{ gap: 8 }}>
      {tables.length > 6 && <label className="sxsearch" style={{ width: "100%" }}><Icon name="search" /><input aria-label="Search your tables" placeholder={`Search your ${tables.length} tables`} value={q} onChange={(e) => setQ(e.target.value)} /></label>}
      <div className="tpick" role="radiogroup" aria-label="Table">{shown.map((t) => (
        <button key={t.id} type="button" role="radio" aria-checked={value === t.id} className={value === t.id ? "on" : ""} onClick={() => onChange(t.id)}>
          <Icon name="table" size={14} /><span className="grow">{t.name}</span><span className="tiny dim">{t.row_count.toLocaleString("en-US")} rows</span>
        </button>))}
        {!shown.length && <span className="tiny dim" style={{ padding: 8 }}>No table matches “{q}”</span>}</div>
      <button className={`btn ${primary ? "primary" : ""}`} style={{ alignSelf: "flex-start" }} disabled={busy || !value} onClick={onAdd}>{busy ? "Adding…" : "Add to this table"}</button>
    </div>
  );
}
