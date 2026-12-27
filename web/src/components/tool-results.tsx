"use client";
// A More-tools run on its own page: lists, cards and AI answers never sit in the side panel. The page reads the
// saved run (free to reopen) as readable rows (pipeline/tools/shapes.ts): each row says what it is, who it's from and its
// numbers with their names, and opens into the whole item (the full text, every detail, the original link). AI answers
// show the full answer, the brands it names and the sources it cites. Samples say so: a real result for a named search,
// or made-up rows. The tool's own next steps (jobs.ts) sit on the run and on each row.
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useEffect, useState, type ReactNode } from "react";
import { Drawer, Shell } from "@/components/shell";
import { Empty, ErrorLine, List, PageHeader, Row } from "@/components/ui";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { SaveToSwipe } from "@/components/swipe-save";
import { act } from "@/lib/store";
import { downloadCsv } from "@/lib/csv";
import { fill, type Act, type Job } from "@/pipeline/tools/jobs";
import type { View } from "@/pipeline/tools/shapes";

type Run = { tool: string; name: string; kind: string; sample: boolean; asked?: string | null; items: View[]; rows: Record<string, unknown>[]; columns: string[]; input: Record<string, unknown>; created_at: string; run_id: string };
type Tool = { id: string; agent: string; logo: string | null; job: Job | null };
export const TOOLS_HREF: Record<string, string> = { outbound: "/outbound/tools", search: "/tools/more", creatives: "/creatives/tools", social: "/social/tools", pr: "/pr/tools" };
const what = (input: Record<string, unknown>) => String(Object.entries(input ?? {}).find(([k, v]) => !["country", "limit"].includes(k) && typeof v === "string" && v)?.[1] ?? "").replace(/^https?:\/\/(www\.)?/, "");
const host = (u?: string) => (u ?? "").replace(/^https?:\/\/(www\.)?/, "").split("/")[0];
/** What a row fills into a screen's address: its title, link, source and website (the landing page's for an ad). */
export function rowVars(v: View, input: Record<string, unknown> = {}) {
  const landing = v.facts.find(([k]) => /landing page|website/i.test(k))?.[1];
  const site = host(landing ?? (v.url && !/facebook\.com|linkedin\.com|google\.com/.test(v.url) ? v.url : "")) || (/^[a-z0-9-]+(\.[a-z0-9-]+)+$/i.test(v.title) ? v.title : "") || String(Object.values(input).find((x) => typeof x === "string" && /\./.test(x)) ?? "");
  return { ...input, q: v.title, keyword: v.title, title: v.title, url: v.url ?? "", by: v.by ?? "", site };
}
/** AI answers: the answer tools show the answer itself, side by side. */
const ANSWER_TOOLS = ["ai-search-chatgpt-scrape", "ai-search-perplexity-answer", "ai-search-gemini-answer", "google-serp-ai-overview", "google-serp-ai-mode", "web-answer"];

/** Inline text: **bold** (brands highlighted), [links](https://…) and bare addresses as links. */
function inline(t: string, marks: string[], key: string): ReactNode[] {
  const out: ReactNode[] = []; let last = 0; let i = 0;
  const re = /\*\*([^*\n]+)\*\*|\[([^\]\n]+)\]\((https?:\/\/[^)\s]+)\)/g; let m: RegExpExecArray | null;
  while ((m = re.exec(t))) {
    out.push(t.slice(last, m.index));
    if (m[1]) out.push(marks.some((x) => x.toLowerCase() === m![1]!.toLowerCase()) ? <mark key={`${key}${i++}`} className="tr-mark">{m[1]}</mark> : <b key={`${key}${i++}`}>{m[1]}</b>);
    else out.push(<a key={`${key}${i++}`} className="lnk" href={m[3]} target="_blank" rel="noreferrer">{m[2]}</a>);
    last = m.index + m[0].length;
  }
  out.push(t.slice(last)); return out;
}
/** An answer as people read it: headings, lists, tables and links from its Markdown; brands it names highlighted. */
export function Rich({ text, marks = [] }: { text: string; marks?: string[] }) {
  const lines = text.replace(/\r/g, "").split("\n"); const blocks: ReactNode[] = [];
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i]!;
    if (/^\s*\|/.test(l)) {   // a table: consecutive | rows, the --- row dropped
      const rows: string[][] = [];
      while (i < lines.length && /^\s*\|/.test(lines[i]!)) { const r = lines[i]!.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim()); if (!r.every((c) => /^:?-{2,}:?$/.test(c))) rows.push(r); i++; }
      i--;
      blocks.push(<div key={`t${i}`} style={{ overflowX: "auto" }}><table className="dt tr-table"><thead><tr>{rows[0]!.map((c, j) => <th key={j}>{inline(c, marks, `h${i}${j}`)}</th>)}</tr></thead><tbody>{rows.slice(1).map((r, k) => <tr key={k}>{r.map((c, j) => <td key={j}>{inline(c, marks, `c${i}${k}${j}`)}</td>)}</tr>)}</tbody></table></div>);
    } else if (/^#{1,6}\s/.test(l)) blocks.push(<b key={i} style={{ display: "block", marginTop: 6 }}>{inline(l.replace(/^#{1,6}\s+/, ""), marks, `g${i}`)}</b>);
    else if (/^\s*([-*•]|\d+\.)\s+/.test(l)) blocks.push(<div key={i} style={{ paddingLeft: 14, textIndent: -10 }}>• {inline(l.replace(/^\s*([-*•]|\d+\.)\s+/, ""), marks, `l${i}`)}</div>);
    else if (!l.trim()) blocks.push(<div key={i} style={{ height: 8 }} />);
    else blocks.push(<div key={i}>{inline(l, marks, `p${i}`)}</div>);
  }
  return <div className="small" style={{ lineHeight: 1.6 }}>{blocks}</div>;
}

/** One item in full: the side panel's one-item view, used for a clicked row and for single look-ups. */
export function ItemDetail({ v, actions }: { v: View; actions?: ReactNode }) {
  return (
    <div className="col" style={{ gap: 12 }}>
      {v.image && /* eslint-disable-next-line @next/next/no-img-element */ <img src={v.image} alt="" onError={(e) => { e.currentTarget.style.display = "none"; }} style={{ width: "100%", maxHeight: 260, objectFit: "cover", borderRadius: 8, background: "var(--n100)" }} />}
      <div className="col" style={{ gap: 2 }}><b>{v.title}</b>{(v.by || v.date) && <span className="small dim">{[v.by, v.date].filter(Boolean).join(" · ")}</span>}</div>
      {v.stats.length > 0 && <div className="row" style={{ gap: 14, flexWrap: "wrap" }}>{v.stats.map(([k, x]) => <span key={k} className="col" style={{ gap: 0 }}><b>{x}</b><span className="tiny dim">{k}</span></span>)}</div>}
      {v.brands && v.brands.length > 0 && <div className="col" style={{ gap: 6 }}><span className="tiny dim">Brands named, in order</span><div className="row" style={{ gap: 6, flexWrap: "wrap" }}>{v.brands.map((b) => <span key={b} className="tag">{b}</span>)}</div></div>}
      {v.text && <Rich text={v.text} marks={v.brands} />}
      {v.facts.length > 0 && <dl className="wdl">{v.facts.map(([k, x]) => <div key={k}><dt>{k}</dt><dd style={{ textAlign: "right", maxWidth: "65%", overflowWrap: "anywhere" }}>{/^https?:\/\//.test(x) ? <a className="lnk" href={x} target="_blank" rel="noreferrer">{host(x)}</a> : x}</dd></div>)}</dl>}
      {v.sources && v.sources.length > 0 && <div className="col" style={{ gap: 4 }}><span className="tiny dim">Sources it cites</span>{v.sources.map((s) => <a key={s.url} className="small lnk" href={s.url} target="_blank" rel="noreferrer">{s.title || host(s.url)} <span className="dim">· {host(s.url)}</span></a>)}</div>}
      <span className="row" style={{ gap: 8, flexWrap: "wrap" }}>{v.url && <a className="btn small primary" href={v.url} target="_blank" rel="noreferrer"><Icon name="out" size={12} />Open the original</a>}{actions}</span>
    </div>
  );
}

/** AI answers side by side: the full answer with the brands it names highlighted, then its sources. */
export function AnswerGrid({ items }: { items: View[] }) {
  return <div className="cgrid" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(320px, 1fr))", alignItems: "start" }}>{items.map((v, i) => (
    <div key={i} className="ccard" style={{ padding: 16, gap: 10 }}>
      <span className="spread"><b>{v.title}</b>{v.stats.length > 0 && <span className="tiny dim">{v.stats.map(([k, x]) => `${x} ${k.toLowerCase()}`).join(" · ")}</span>}</span>
      {v.by && <span className="tiny dim">{v.by}</span>}
      {v.brands && v.brands.length > 0 && <div className="row" style={{ gap: 6, flexWrap: "wrap" }}><span className="tiny dim">Names:</span>{v.brands.map((b) => <span key={b} className="tag">{b}</span>)}</div>}
      {v.text && <Rich text={v.text} marks={v.brands} />}
      {v.sources && v.sources.length > 0 && <div className="col" style={{ gap: 3, borderTop: "1px solid var(--n150)", paddingTop: 8 }}><span className="tiny dim">Sources</span>{v.sources.slice(0, 10).map((s) => <a key={s.url} className="tiny lnk" href={s.url} target="_blank" rel="noreferrer">{s.title || host(s.url)} · {host(s.url)}</a>)}</div>}
    </div>))}</div>;
}

export function ToolResultsPage() { return <Shell><Body /></Shell>; }

function Body() {
  const { id } = useParams<{ id: string }>(); const router = useRouter();
  const [run, setRun] = useState<Run | null>(null); const [tool, setTool] = useState<Tool | null>(null); const [err, setErr] = useState("");
  const [busy, setBusy] = useState<string | null>(null); const [picked, setPicked] = useState<Set<number>>(new Set()); const [note, setNote] = useState<string | null>(null);
  const [open, setOpen] = useState<number | null>(null); const [answers, setAnswers] = useState<View[] | null>(null);
  useEffect(() => {
    fetch(`/api/tools?run=${id}`, { cache: "no-store" }).then((r) => r.json()).then(async (j) => {
      if (j.error) return setErr(j.error); setRun(j);
      const t = await fetch(`/api/tools?q=`, { cache: "no-store" }).then((r) => r.json()).catch(() => ({ tools: [] }));
      setTool((t.tools ?? []).find((x: Tool) => x.id === j.tool) ?? null);
    }).catch(() => setErr("Couldn't open that run"));
  }, [id]);
  if (err && !run) return <ErrorLine>{err}</ErrorLine>;
  if (!run) return <p className="small dim">Loading…</p>;
  const job = tool?.job; const items = run.items ?? [];
  const post = async (body: object) => {
    const r = await fetch("/api/tools", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; if (!r?.ok) { setErr(j.error ?? "That didn't work · try again"); return null; } return j;
  };
  const toTable = async (every: "once" | "weekly") => { setBusy(every); const j = await post({ action: "to_table", id: run.tool, input: run.input, every }); if (j?.tableId) router.push(`/outbound/t/${j.tableId}?next=1`); else setBusy(null); };
  const again = async () => { setBusy("again"); const j = await post({ id: run.tool, input: run.input, fresh: true }); setBusy(null); if (j?.run_id) router.replace(`${TOOLS_HREF[tool?.agent ?? "search"]}/run/${j.run_id}`); };
  // "Brands AI recommends": the counts come back alone, so the answers behind them are fetched on request.
  const seeAnswers = async () => {
    setBusy("answers"); setErr("");
    const topic = what(run.input); const out: View[] = [];
    for (const t of ["ai-search-chatgpt-scrape", "ai-search-perplexity-answer", "ai-search-gemini-answer"]) {
      const j = await post({ id: t, input: t === "ai-search-chatgpt-scrape" ? { q: topic } : { user_prompt: topic } }); if (j?.items) out.push(...j.items);
    }
    setAnswers(out); setBusy(null);
  };
  const ask = tool?.id === "linkedin-user-posts";   // a prospect or a voice you admire: asked once, below
  const runActs = [job?.next, ...(job?.also ?? [])].filter((a): a is Act => !!a && (a.do === "watch" || (a.do === "table" && !ask)));
  const rowActs = [job?.next, ...(job?.also ?? [])].filter((a): a is Act => !!a && ["swipe", "go", "copy"].includes(a.do));
  const pickKeywords = [job?.next, ...(job?.also ?? [])].some((a) => a?.do === "keywords");
  const isAnswer = ANSWER_TOOLS.includes(run.tool);
  const brandsTool = run.tool === "ai-search-mentions-top-brands" || run.tool === "ai-search-mentions-top-pages";
  const copy = async (v: View) => { try { await navigator.clipboard.writeText([v.title, v.by, v.text, v.url].filter(Boolean).join("\n")); setNote("Copied"); setTimeout(() => setNote(null), 1500); } catch { setNote("Couldn't copy"); } };
  const RowAct = ({ a, v }: { a: Act; v: View }) =>
    a.do === "swipe" ? <SaveToSwipe url={v.url ?? ""} title={v.title} text={v.text ?? ""} type={run.kind === "video" ? "video" : run.kind === "ad" ? "ad" : "post"} folder={run.kind === "video" ? "Videos" : run.kind === "ad" ? "Competitor ads" : "From More tools"} />
      : a.do === "go" && a.href ? <Link className="btn small ghost" href={fill(a.href, rowVars(v, run.input))}>{a.label}</Link>
      : <button className="btn small ghost" onClick={() => copy(v)}>{a.label}</button>;
  const addKeywords = () => { const vs = items.filter((_, i) => picked.has(i)); vs.forEach((v) => act.addOwn(v.title, { plan: false })); setNote(`${vs.length} added to keyword research`); setPicked(new Set()); };
  const sampleLine = run.sample ? (run.asked ? <>Sample: a real result for “{run.asked}”. Your search runs once live data is on.</> : <>Sample: made-up results. Your search runs once live data is on.</>) : null;
  const meta = (v: View) => [v.by, v.date, ...v.stats.slice(0, 4).map(([k, x]) => `${k} ${x}`)].filter(Boolean).join(" · ");
  const cur = open !== null ? items[open] : null;
  return (
    <div>
      <PageHeader back={[TOOLS_HREF[tool?.agent ?? "search"] ?? "/tools/more", "More tools"]} icon={tool?.logo ? <ToolLogo name={tool.logo} size={32} /> : undefined}
        title={`${run.name}${what(run.input) ? `: ${what(run.input)}` : ""}`} sub={job?.why}
        actions={<>
          {runActs.map((a) => <button key={a.label} className={`btn ${a === job?.next ? "primary" : ""}`} disabled={!!busy} onClick={() => toTable(a.do === "watch" ? "weekly" : "once")}>{busy === (a.do === "watch" ? "weekly" : "once") ? "Opening…" : a.label}</button>)}
          <button className="btn ghost" onClick={() => downloadCsv(run.tool, run.columns, run.rows.map((r) => run.columns.map((c) => String(r[c] ?? ""))))}>Download CSV</button>
        </>} />
      <div className="row small" style={{ gap: 8, marginBottom: 6, flexWrap: "wrap" }}>
        <span><b>{items.length.toLocaleString("en-US")}</b> {items.length === 1 ? "result" : "results"}</span>
        <span className="dim">· {new Date(run.created_at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}</span>
        <button className="linkbtn" disabled={!!busy} onClick={again}>{busy === "again" ? "Running…" : "Run again"}</button>
        {note && <span className="dim">· {note}</span>}
      </div>
      {sampleLine && <p className="tiny dim" style={{ margin: "0 0 14px" }}>{sampleLine}</p>}
      {err && <ErrorLine>{err}</ErrorLine>}
      {ask && <div className="nudge" style={{ marginBottom: 14 }}><span className="small"><b>Who is this person?</b> A prospect: the people who engage with their posts are your leads. A voice you admire: their best posts are ideas for yours.</span>
        <span className="row" style={{ gap: 8 }}><button className="btn small primary" disabled={!!busy} onClick={() => toTable("once")}>A prospect: get who engaged</button><Link className="btn small" href="/social/write">A voice I admire: write my own</Link></span></div>}
      {brandsTool && <div className="nudge" style={{ marginBottom: 14 }}><span className="small"><b>See what the answers say.</b> These are counts. Ask ChatGPT, Perplexity and Gemini “{what(run.input) || "this topic"}” to read each answer, the brands it names and the sources it cites.</span>
        <button className="btn small primary" disabled={!!busy} onClick={seeAnswers}>{busy === "answers" ? "Asking…" : "See the answers · about $0.03"}</button></div>}
      {pickKeywords && <div className="row" style={{ gap: 8, marginBottom: 10 }}><button className="btn small primary" disabled={!picked.size} onClick={addKeywords}>{picked.size ? `Add ${picked.size} to keyword research` : "Tick keywords to add them to keyword research"}</button>{note?.includes("added") && <Link className="tiny lnk" href="/tools/keywords">Open keyword research</Link>}</div>}

      {items.length === 0 ? <Empty title="Nothing found" text="Nothing charged. Try other words." />
        : isAnswer ? <AnswerGrid items={items} />
        : job?.opens === "cards" ? <div className="cgrid">{items.map((v, i) => (
          <div key={i} className="ccard" style={{ padding: 0, gap: 0, overflow: "hidden" }}>
            <button className="tr-cardbody" onClick={() => setOpen(i)} aria-label={`Open ${v.title}`}>
              {v.image && /* eslint-disable-next-line @next/next/no-img-element */ <img src={v.image} alt="" onError={(e) => { e.currentTarget.style.display = "none"; }} style={{ width: "100%", aspectRatio: "4 / 3", objectFit: "cover", background: "var(--n100)" }} />}
              <span className="col" style={{ gap: 6, padding: 12, textAlign: "left" }}>
                {v.by && <span className="tiny dim">{v.by}{v.date ? ` · ${v.date}` : ""}</span>}
                <b className="small" style={{ display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>{v.title}</b>
                {!v.image && v.text ? <span className="small dim" style={{ display: "-webkit-box", WebkitLineClamp: 4, WebkitBoxOrient: "vertical", overflow: "hidden" }}>{v.text}</span> : null}
                {v.stats.length > 0 && <span className="tiny dim">{v.stats.slice(0, 3).map(([k, x]) => `${x} ${k.toLowerCase()}`).join(" · ")}</span>}
              </span>
            </button>
            <span className="row" style={{ gap: 6, padding: "0 12px 12px", flexWrap: "wrap" }}>{rowActs.map((a) => <RowAct key={a.label} a={a} v={v} />)}</span>
          </div>))}</div>
        : <List>{items.map((v, i) => (
          <Row key={i} onClick={() => setOpen(i)}
            icon={pickKeywords ? <input type="checkbox" aria-label={`Pick ${v.title}`} checked={picked.has(i)} onChange={() => setPicked((p) => { const n = new Set(p); if (n.has(i)) n.delete(i); else n.add(i); return n; })} onClick={(e) => e.stopPropagation()} /> : undefined}
            title={v.title} meta={<>{meta(v)}{v.text && <span className="tr-snip">{v.text}</span>}</>}
            right={<span className="row" style={{ gap: 6 }}>{rowActs.map((a) => <RowAct key={a.label} a={a} v={v} />)}{v.url && <a className="btn small ghost" href={v.url} target="_blank" rel="noreferrer" aria-label="Open the original" title="Open the original"><Icon name="out" size={12} /></a>}</span>} />))}</List>}

      {answers && <div style={{ marginTop: 24 }}><h3 style={{ margin: "0 0 10px" }}>The answers</h3>{answers.length ? <AnswerGrid items={answers} /> : <p className="small dim">No answers came back.</p>}</div>}
      {cur && <Drawer onClose={() => setOpen(null)}>
        <div className="spread"><span className="small dim">{run.name}</span><button className="btn ghost small" aria-label="Close" onClick={() => setOpen(null)}><Icon name="x" size={14} /></button></div>
        <ItemDetail v={cur} actions={rowActs.map((a) => <RowAct key={a.label} a={a} v={cur} />)} />
      </Drawer>}
    </div>
  );
}
