"use client";
import { adaptivePoll } from "@/lib/poll";
// Plays: Home, the plays list, one play (its steps as a canvas, runs with per-record traces,
// versions, trigger settings) with the AI panel, the template library and signals. No costs or suppliers anywhere.
import { useCallback, useEffect, useRef, useState } from "react";
import { AgentMark } from "./agent-mark";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Modal } from "@/components/shell";
import { Empty, Glyph, List, PageHeader, Row, Section, SkelTable, ErrorLine, Status as Dot } from "@/components/ui";
import { Icon } from "@/components/icons";
import { parseCsv } from "@/lib/csv";
import { AgentPanel, post, readable, type Action } from "@/components/outbound-agent";
import { PipelineTable } from "@/components/outbound-table";
import { PlayCanvas, type CanvasData } from "@/components/outbound-canvas";
import { Spark } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { AskForPlay, PlayRequests, ViewSwitch, usePlayRequests, usePlaysWho } from "@/components/plays-team";
import { cents } from "@/lib/money";

export type TemplateCard = { key: string; name: string; job: string; description: string; trigger: string; needs?: string; uses?: string[] };
type PlayRow = { needs?: string[]; id: string; name: string; template: string; job: string; status: string; trigger_label: string; version: number; next_run_at: string | null; last_run_at: string | null; last_run_status: string | null; last_records: number | null; last_run_test: boolean | null; last_summary: any; last_table_id: string | null; segment_name: string | null; to_review: number; sent: number; replied: number; history: number[]; finder: boolean };

const when = (d: string | null) => (d ? new Date(d).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) : "");
// Plain-words look for each play type: icon, color, what it does.
export const PLAY_LOOK: Record<string, [string, string, string?]> = {
  tam: ["radar", "var(--ag-search)", "Finds companies that fit and the person to contact"],
  researched: ["file", "var(--ag-search)", "A list with a research report and an angle per company"],
  personalised: ["send", "var(--ag-outbound)", "Writes one researched line for each account on your list"],
  crm_jobs: ["check2", "var(--ag-app)", "Keeps your CRM's job titles and companies current"],
  scoring: ["target", "var(--ag-creatives)", "Scores accounts on fit and signals, then routes tier 1"],
  websites: ["globe", "var(--ag-social)", "Finds the decision maker at each website you upload"],
  lookalikes: ["users", "var(--ag-app)", "Finds companies like your best customers"],
  hiring: ["building", "var(--ag-outbound)", "Reaches companies hiring for the roles you help"],
  funding_news: ["zap", "var(--ag-newsletter)", "Reaches accounts that just raised or made news"],
  champions: ["user", "var(--ag-ads)", "Follows customer contacts who change jobs"],
  inbound: ["inbox", "var(--ag-creatives)", "Scores new leads and sends the hot ones on"],
  precall: ["calendar", "var(--ag-ads)", "Researches each booked meeting and posts a brief"],
};
const lookOf = (template: string, job?: string): [string, string, string?] => PLAY_LOOK[template] ?? [...(JOB_LOOK[job ?? ""] ?? ["zap", "var(--n500)"]), undefined] as [string, string, string?];
const EVERY: Record<string, string> = { "Every week": "Weekly", "Every month over a segment": "Monthly", "Every month": "Monthly", "Every day": "Daily", "Run when you start it": "On demand" };
const PlayStatus = ({ s }: { s: string }) => <Dot tone={s === "live" ? "good" : s === "paused" ? "warn" : "mute"}>{s === "live" ? "Live" : s === "paused" ? "Paused" : "Draft"}</Dot>;
const branchText = (sum: any) => (sum?.by_branch ? Object.values(sum.by_branch as Record<string, Record<string, number>>).map((b) => Object.entries(b).map(([k, n]) => `${n} ${k}`).join(", ")).join(" · ") : "");
const reviewWaiting = (sum: any) => (sum?.destinations ?? []).map((d: any) => String(d.text)).find((t: string) => /ready for your review/.test(t)) ?? null;

async function newPlay(router: ReturnType<typeof useRouter>, body: { template?: string; describe?: string; blank?: boolean }) {
  const { ok, j } = await post("/api/outbound/plays", body);
  if (!ok) throw new Error(j.error);
  router.push(`/outbound/plays/${j.play_id}`);
}

function usePlays() {
  const [plays, setPlays] = useState<PlayRow[] | null>(null);
  useEffect(() => { fetch("/api/outbound/plays", { cache: "no-store" }).then((r) => r.json()).then(setPlays).catch(() => setPlays([])); }, []);
  return plays;
}

// ---- Outbound home's "Plays" section (the same rows as the Plays list) ---------------------------------------------
export function YourPlays() {
  const plays = usePlays();
  const rows = (plays ?? []).filter((p) => !p.finder).sort((a, b) => (a.status === "live" ? 0 : 1) - (b.status === "live" ? 0 : 1)).slice(0, 5);
  return (
    <Section title={<>Plays <span className="dim" style={{ fontWeight: 400 }}>{plays ? plays.filter((p) => !p.finder).length || "" : ""}</span></>} action={<Link href="/outbound/plays">All plays</Link>}>
      {plays === null ? <span className="small dim">Loading…</span> : !rows.length ? <Empty icon="zap" title="No plays yet" action={<Link className="btn" href="/outbound/plays?new=1">New play</Link>} /> : (
        <List>{rows.map((p) => { const look = lookOf(p.template, p.job); return (
          <Row key={p.id} href={`/outbound/plays/${p.id}`} icon={<Glyph icon={look[0]} tint={look[1]} />} title={p.name} meta={look[2]}
            right={<>
              <span className="small dim" style={{ width: 84 }} title={p.trigger_label}>{EVERY[p.trigger_label] ?? p.trigger_label}</span>
              {p.last_run_status === "running" ? <span className="small" style={{ width: 104 }}><span className="pl-spin" />Running</span> : <span className="small" style={{ width: 104, textAlign: "right" }}>{p.to_review ? <><b>{p.to_review}</b> <span className="dim">to review</span></> : null}</span>}
              <span style={{ width: 64 }}><PlayStatus s={p.status} /></span>
            </>} />); })}</List>
      )}
    </Section>
  );
}

// ---- Plays list --------------------------------------------------------------------------------------------------
const SIGNAL_JOBS = ["Signals", "Scoring", "CRM hygiene"];
const ago = (d: string | null) => { if (!d) return "—"; const h = (Date.now() - +new Date(d)) / 36e5; return h < 1 ? "Just now" : h < 24 ? `${Math.round(h)}h ago` : `${Math.round(h / 24)}d ago`; };

export function PlaysList({ templates }: { templates: TemplateCard[] }) {
  const router = useRouter();
  const all = usePlays();
  // Account plays live on ABM's canvas: this list is Outbound's own plays.
  const plays: PlayRow[] | null = all === null ? null : all.filter((p) => !p.finder);
  const params = typeof window !== "undefined" ? new URLSearchParams(window.location.search) : null;
  const [filter, setFilter] = useState(params?.get("filter") ?? "all");
  const [gallery, setGallery] = useState(params?.get("new") === "1");
  // Plays are built by our team: customers add ready plays and ask for new ones.
  const builder = !!usePlaysWho()?.builder;
  const [asking, setAsking] = useState(false);
  const reqs = usePlayRequests("outbound");
  const newBtn = builder ? <button className="btn primary" onClick={() => setGallery(true)}>New play</button> : <button className="btn primary" onClick={() => setGallery(true)}>Browse ready plays</button>;
  const FILTERS: [string, string, (p: PlayRow) => boolean][] = [["all", "All", () => true], ["live", "Live", (p) => p.status === "live"], ["draft", "Drafts", (p) => p.status !== "live"], ["signals", "Triggered by signals", (p) => SIGNAL_JOBS.includes(p.job)]];
  const shown = (plays ?? []).filter(FILTERS.find((f) => f[0] === filter)?.[2] ?? (() => true));
  return (
    <div>
      <PageHeader title="Plays" sub={plays ? `${plays.filter((p) => p.status === "live").length} live · ${plays.length} plays` : undefined} actions={<span className="row" style={{ gap: 8 }}>{params?.has("team") && <ViewSwitch />}{!builder && <button className="btn" title="Our team builds it and adds it to Ready plays" onClick={() => setAsking(true)}>Ask for a play</button>}{newBtn}</span>} />
      {plays && plays.length > 0 && <div className="chips" style={{ marginBottom: 16 }}>{FILTERS.map(([k, l, t]) => <button key={k} className={filter === k ? "on" : ""} onClick={() => setFilter(k)}>{l} <span className="dim">{plays.filter(t).length}</span></button>)}</div>}
      {plays === null ? <SkelTable rows={4} cols={6} /> : !plays.length ? <Empty icon="zap" title="No plays yet" text="A play finds the right people and drafts a first line for you to approve." action={newBtn} /> : !shown.length ? <Empty icon="zap" title="None here" action={<button className="btn" onClick={() => setFilter("all")}>Show all</button>} /> : (
        <div className="tcard"><table className="dt ah ob-plays">
          <thead><tr><th>Play</th><th>Runs when</th><th>Last run</th><th className="num" title="Last run: leads found">Found</th><th />{shown.some((p) => p.to_review) && <th className="num">To review</th>}{shown.some((p) => p.sent) && <th className="num">Replies</th>}<th>Status</th></tr></thead>
          <tbody>{shown.map((p) => { const look = lookOf(p.template, p.job); return (
            <tr key={p.id} className="click" onClick={() => router.push(`/outbound/plays/${p.id}`)}>
              <td><span className="row" style={{ gap: 12, flexWrap: "nowrap" }}><Glyph icon={look[0]} tint={look[1]} size={26} /><span className="col" style={{ gap: 0, minWidth: 0 }}><Link className="lnk" href={`/outbound/plays/${p.id}`} onClick={(e) => e.stopPropagation()}>{p.name}</Link><span className="sub">{look[2] ?? templates.find((t) => t.key === p.template)?.description.split(".")[0]}</span></span></span></td>
              <td title={p.trigger_label + (p.segment_name ? ` · ${p.segment_name}` : "")}>{EVERY[p.trigger_label] ?? p.trigger_label.replace(/^When you upload a CSV$/, "On CSV upload")}</td>
              <td className="sub">{p.last_run_status === "running" ? <span><span className="pl-spin" />Running</span> : <>{ago(p.last_run_at)}{p.last_run_test ? " · test" : ""}</>}</td>
              <td className="num">{p.last_records ?? "—"}</td>
              <td style={{ width: 72 }}>{p.history.length >= 3 ? <Spark data={p.history} w={60} h={18} /> : <span className="sub" title="A trend shows after 3 runs">—</span>}</td>
              {shown.some((x) => x.to_review) && <td className="num">{p.to_review ? <Link className="lnk" href="/outbound/review" onClick={(e) => e.stopPropagation()}>{p.to_review}</Link> : <span className="sub">—</span>}</td>}
              {shown.some((x) => x.sent) && <td className="num">{p.sent ? <span title={`${p.sent} sent`}>{p.replied}</span> : <span className="sub">—</span>}</td>}
              <td>{p.status !== "live" && p.last_run_test && p.last_run_status === "done" && !p.needs?.length ? <Link className="btn small" href={`/outbound/plays/${p.id}?publish=1`} onClick={(e) => e.stopPropagation()} title="Its test finished">Publish</Link> : p.needs?.length ? <Link className="ob-needs" href="/connections" onClick={(e) => e.stopPropagation()} title={`Connect ${p.needs.join(" and ")} to run this play live`}><Icon name="plug" size={12} />Needs {p.needs.join(", ")}</Link> : <PlayStatus s={p.status} />}</td>
            </tr>); })}</tbody>
        </table></div>
      )}
      {reqs.rows.length > 0 && <div style={{ marginTop: 28 }}><PlayRequests rows={reqs.rows} /></div>}
      {gallery && <Modal wide onClose={() => setGallery(false)}><NewPlay templates={templates} builder={builder} onAsk={() => { setGallery(false); setAsking(true); }} onClose={() => setGallery(false)} /></Modal>}
      {asking && <AskForPlay agent="outbound" onClose={() => setAsking(false)} onSent={reqs.load} />}
    </div>
  );
}

/** New play: describe it, or start from a template (the gallery, grouped by job). */
const JOB_LOOK: Record<string, [string, string]> = { Signals: ["zap", "var(--ag-newsletter)"], Outbound: ["send", "var(--ag-outbound)"], Scoring: ["target", "var(--ag-creatives)"], "CRM hygiene": ["check2", "var(--ag-app)"], "Find contacts": ["users", "var(--ag-search)"], "Meeting prep": ["calendar", "var(--ag-ads)"] };
function NewPlay({ templates, builder, onAsk, onClose }: { templates: TemplateCard[]; builder: boolean; onAsk: () => void; onClose: () => void }) {
  const router = useRouter();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const jobs = [...new Set(templates.map((t) => t.job))];
  const [conn, setConn] = useState<Record<string, boolean>>({});
  useEffect(() => { fetch("/api/outbound/setup", { cache: "no-store" }).then((r) => r.json()).then((j) => setConn(j?.connections ?? {})).catch(() => {}); }, []);
  const missing = (uses?: string[]) => (uses ?? []).filter((u) => !u.split(/ or |, /i).some((x) => conn[x.trim().toLowerCase()]));
  const start = async (key: string, body: { template?: string; describe?: string; blank?: boolean }) => { setBusy(key); setErr(null); try { await newPlay(router, body); } catch (e) { setErr((e as Error).message); setBusy(null); } };
  return (
    <div className="col" style={{ gap: 20, maxHeight: "76vh", overflow: "auto" }}>
      <div className="spread"><h2 style={{ margin: 0 }}>{builder ? "New play" : "Ready plays"}</h2><button className="btn ghost small" title="Close" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      {builder && <div className="pl-compose">
        <input aria-label="Describe it: who to reach, or what should happen when" className="input" autoFocus placeholder="Describe it: who to reach, or what should happen when…" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && text.trim() && !busy) start("describe", { describe: text }); }} />
        <button className="btn primary" disabled={!text.trim() || !!busy} onClick={() => start("describe", { describe: text })}>{busy === "describe" ? "Setting up…" : "Start"}</button>
      </div>}
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="spread" style={{ marginBottom: -8 }}><b>Outbound plays <span className="dim" style={{ fontWeight: 400 }}>find people and reach them</span></b>{builder ? <button className="btn small ghost" disabled={!!busy} title="An empty play on the canvas: Start, then + Add step" onClick={() => start("blank", { blank: true })}>{busy === "blank" ? "Setting up…" : "Start blank"}</button> : null}</div>
      {jobs.filter((j) => j !== "Custom").map((job) => (
        <Section key={job} title={job}>
          <List>{templates.filter((t) => t.job === job).map((t) => { const look = PLAY_LOOK[t.key] ?? JOB_LOOK[t.job] ?? PLAY_LOOK.tam!; return (
            <Row key={t.key} muted={!!t.needs} icon={<Glyph icon={look[0]} tint={look[1]} />} title={t.name}
              meta={<span title={t.description}>{look[2] ?? t.description.split(".")[0]}{missing(t.uses).length ? <span className="dim" title="Connect these to run it live; a test run works without them"> · Needs {missing(t.uses).join(", ")} · <Link className="linkbtn small" href="/outbound/connections">Connect</Link></span> : null}</span>}
              right={<>
                <span className="small dim" title={t.needs ?? t.trigger}>{t.needs ? "Needs setup" : EVERY[t.trigger] ?? t.trigger}</span>
                <button className="btn small" disabled={!!t.needs || !!busy} onClick={() => start(t.key, { template: t.key })}>{busy === t.key ? "Setting up…" : builder ? "Use" : "Add play"}</button>
              </>} />); })}</List>
        </Section>
      ))}
      {!builder && <div className="spread small" style={{ paddingTop: 4, borderTop: "1px solid var(--n150)" }}><span className="dim">Don&apos;t see the play you want?</span><button className="btn small" title="Our team builds it and adds it here" onClick={onAsk}>Ask for a play</button></div>}
    </div>
  );
}

// ---- One play ------------------------------------------------------------------------------------------------------
type Run = { id: string; version: number; test: boolean; trigger: string; table_id: string | null; status: string; records_in: number; summary: any; created_at: string };
/** The most a 10-row test costs, shown on every button that starts one. */
const testPriceOf = (d: PlayData): number => d.credits?.estimate_test.credits_total || (Object.values((d.canvas as any)?.test_credits ?? {}).reduce((t: number, x: any) => t + (Number(x) || 0), 0) as number) + (Number((d.canvas as any)?.source_test) || 0);
type PlayData = {
  icps?: { id: string; name: string }[]; icp_changed?: boolean;
  play: { id: string; name: string; status: string; version: number; template: string; job: string; description: string; entity: string; inputs: any; trigger: any; next_run_at: string | null; spec: any };
  needs?: { app: string; name: string; why: string; required: boolean; connected: boolean }[];
  canvas?: CanvasData["canvas"];
  trigger_label: string; segment: { id: string; name: string } | null; ready: boolean; changed: boolean; webhook_url: string; thread_id: string | null; runs: Run[]; versions: { version: number; name: string; created_at: string }[];
  // Only for builders (operator signed in): credits before and after.
  credits: null | { balance: { left: number; used: number; granted: number }; estimate_test: Est; estimate_run: Est; by_run: Record<string, { credits_total: number; credits_per_row: number; steps: { key: string; name: string; credits: number }[] }> };
};
type Est = { rows: number; steps: { key: string; credits_per_row: number }[]; credits_per_row: number; credits_total: number };
const cr = (n: number) => cents(n);
type Node = { kind: string; title: string; detail: string; when?: string; config?: any };
/** Icon and tint per step kind, in the kit's icons. */
const NODE_LOOK: Record<string, [string, string]> = {
  trigger: ["clock", "var(--n500)"], source: ["search", "var(--ag-search)"], input: ["list", "var(--n500)"], formula: ["file", "var(--n500)"],
  enrichment: ["layers", "var(--ag-social)"], waterfall: ["layers", "var(--ag-social)"], research: ["globe", "var(--ag-social)"],
  ai: ["sparkles", "var(--ag-app)"], judge: ["sparkles", "var(--ag-app)"], branch: ["branch", "var(--ag-newsletter)"], audiences: ["users", "var(--ag-outbound)"], dest: ["send", "var(--ag-outbound)"],
};

/** Where a play's records come from, named the way the customer knows it. Logo when it's one of their tools, an icon
 *  otherwise. */
const every = (e?: string) => (e === "daily" ? "day" : e === "monthly" ? "month" : "week");
type Source = { logo?: string; icon: string; tint: string; main: string; sub: string; how: string };
/** The Start step in the same words everywhere (list, Steps, Assistant). */
const sourceText = (d: PlayData) => { const s = sourceOf(d, ""); return [s.main, s.sub].filter(Boolean).join(" · "); };
function sourceOf(d: PlayData, who: string): Source {
  const p = d.play, t = p.trigger ?? {}, a = p.inputs ?? {};
  const cadence = t.type === "webhook" ? "each new one" : t.type === "csv" ? "when you upload" : t.type === "manual" ? "when you start it" : `every ${every(t.every)}`;
  const crm = /salesforce/i.test(a.crm ?? "") ? "Salesforce" : /hubspot/i.test(a.crm ?? "") ? "HubSpot" : null;
  const hook = `Send leads to this play's webhook: ${d.webhook_url}`;
  switch (p.template) {
    case "precall": return { logo: crm ? crm.toLowerCase() : undefined, icon: "calendar", tint: "var(--ag-ads)", main: "Meeting booked", sub: crm ? `in ${crm}` : "from your calendar", how: `${crm ? `${crm} sends each booked meeting here.` : "Your calendar or booking tool sends each booked meeting here."} ${hook}` };
    case "inbound": return crm ? { logo: crm.toLowerCase(), icon: "user", tint: "var(--ag-search)", main: `${crm} form`, sub: "Demo request", how: `Each ${crm} form submission comes in. ${hook}` }
      : { icon: "globe", tint: "var(--ag-search)", main: "Form on your site", sub: "each new lead", how: `Your site's form posts each lead here (Typeform, Webflow or any form). ${hook}` };
    case "visitors": return { icon: "globe", tint: "var(--ag-search)", main: "Website visitors", sub: "companies we identify", how: "Companies identified from visits to your site, sent in as they arrive." };
    case "websites": return { icon: "file", tint: "var(--n500)", main: "CSV upload", sub: "websites you upload", how: "You upload a list of websites; each row runs through the steps." };
    case "champions": case "crm_jobs": return { logo: crm ? crm.toLowerCase() : undefined, icon: "users", tint: "var(--ag-outbound)", main: d.segment?.name ?? "Your customer contacts", sub: `checked ${cadence}`, how: `Everyone in ${d.segment?.name ?? "your customer contacts"} (from People${crm ? ` and ${crm}` : ""}) is checked ${cadence}.` };
  }
  if (p.spec?.source?.search) return { icon: "radar", tint: "var(--ag-search)", main: "Find companies", sub: [who, cadence].filter(Boolean).join(" · "), how: `We search for new companies that match ${who || "your ICP"}, ${cadence}.` };
  if (d.segment) return { icon: "users", tint: "var(--ag-outbound)", main: d.segment.name, sub: cadence, how: `Every account in ${d.segment.name}, ${cadence}.` };
  if (t.type === "csv") return { icon: "file", tint: "var(--n500)", main: "CSV upload", sub: "rows you upload", how: "Each row of the CSV you upload runs through the steps." };
  if (t.type === "webhook") return { icon: "globe", tint: "var(--ag-search)", main: "Webhook from your site", sub: "each new one", how: hook };
  return { icon: p.entity === "person" ? "user" : "building", tint: "var(--ag-search)", main: p.entity === "person" ? "People you send in" : "Companies you send in", sub: cadence, how: "Leads you send from People, Accounts or a table." };
}

/** A step's run condition in the customer's words ("Only Keep and Unsure", "Only when a person was found"). */
function whenText(c: string): string {
  const x = c.replace(/\s+/g, " ");
  if (/fit\.verdict\s*!==?\s*'drop'/.test(x)) return "Only Keep and Unsure";
  if (/fit\.verdict\s*===?\s*'keep'/.test(x)) return "Only Keep";
  if (/!!\s*\{\{\s*(contact|decision_maker|person)/.test(x) || /has contact/i.test(readable(c))) return "Only when a person was found";
  if (/!!\s*\{\{\s*(email|work_email)/.test(x)) return "Only when an email was found";
  const r = readable(c);
  return r ? `Only if ${r.replace(/ is not drop/g, " isn't Drop").replace(/ is drop/g, " is Drop")}` : "";
}

function More({ items }: { items: [string, () => void, boolean?][] }) {
  const [open, setOpen] = useState(false);
  if (!items.length) return null;
  return (
    <span className="ob-menu" onMouseLeave={() => setOpen(false)}>
      <button className="btn small ghost" title="More" onClick={() => setOpen(!open)}><Icon name="dots" size={16} /></button>
      {open && <span className="ob-menu-pop">{items.map(([l, f, off]) => <button key={l} className={l.startsWith("Delete") ? "danger" : ""} disabled={off} onClick={() => { setOpen(false); f(); }}>{l}</button>)}</span>}
    </span>
  );
}

export function PlayView({ playId }: { playId: string }) {
  const router = useRouter();
  const [d, setD] = useState<PlayData | null>(null);
  const [tab, setTab] = useState<"overview" | "table" | "steps" | "runs" | "versions">("table");
  const [stepView, setStepView] = useState<"list" | "canvas" | null>(null);
  const [openBlock, setOpenBlock] = useState<string | undefined>(undefined);
  const [side, setSide] = useState<{ node?: Node; trace?: { run: Run; rowId: string; label: string } } | null>(null);
  const [cellSide, setCellSide] = useState<React.ReactNode | null>(null);
  const [prefill, setPrefill] = useState<{ text: string; n: number } | null>(null);
  const [command, setCommand] = useState<{ filter?: string; review?: boolean; n: number } | null>(null);
  const [publish, setPublish] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [openRun, setOpenRun] = useState<string | null>(null);
  const [canvasOpen, setCanvasOpen] = useState(false);
  // Steps shows the whole play across the page; the Assistant opens beside it on request.
  const [chatOnSteps, setChatOnSteps] = useState(false);
  const builder = !!usePlaysWho()?.builder;
  const firstTab = useRef(false);
  const csvRef = useRef<HTMLInputElement>(null);

  const load = useCallback(async () => { const r = await fetch(`/api/outbound/plays/${playId}`, { cache: "no-store" }); if (r.ok) setD(await r.json()); }, [playId]);
  useEffect(() => { load(); }, [load]);
  // A new play (a template or blank) opens on its steps, the canvas; one that has run opens on its records. Trigger
  // links open Steps with Start selected (its settings live in the Start panel).
  useEffect(() => { if (d && !firstTab.current) { firstTab.current = true; const want = new URLSearchParams(window.location.search).get("tab");
    if (want === "trigger" || want === "settings") { setOpenBlock("start"); setTab("steps"); } else if (want === "steps" || (!want && !d.runs.length)) setTab("steps"); else if (want === "overview" || (!want && d.play.status !== "live")) setTab("overview");
    if (new URLSearchParams(window.location.search).get("publish") === "1") setPublish(true); } }, [d]);
  const running = !!d?.runs.some((r) => r.status === "running");
  useEffect(() => adaptivePoll(load, { fast: running ? 1500 : 6000, busy: () => running }).stop, [load, running]);
  const runKey = d?.runs[0] ? `${d.runs[0].id}:${d.runs[0].status}` : null;
  // The records' summary strip: found and fit from the last run's table, ready from
  // Review itself, so the button's number is the one Review shows.
  const [strip, setStrip] = useState<{ found: number; fit: number | null; ready: number } | null>(null);
  const lastTable = d?.runs.find((r) => r.table_id)?.table_id ?? null;
  useEffect(() => {
    if (!lastTable) { setStrip(null); return; }
    let live = true;
    Promise.all([
      fetch(`/api/outbound/tables/${lastTable}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null),
      fetch("/api/outbound/review", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null),
    ]).then(([t, rv]) => {
      if (!live || !t) return;
      const judge = (t.columns ?? []).find((c: any) => c.kind === "judge");
      const rows = (t.rows ?? []).filter((r: any) => !r.archived);
      const fit = judge ? rows.filter((r: any) => r.cells?.[judge.key]?.data?.verdict === "keep").length : null;
      const ready = (rv?.groups ?? []).filter((g: any) => g.play_id === playId).reduce((n: number, g: any) => n + (g.rows?.length ?? 0), 0);
      setStrip({ found: t.total_rows ?? rows.length, fit, ready });
    });
    return () => { live = false; };
  }, [lastTable, runKey, playId]);

  async function act(action: string, extra: any = {}) {
    setErr(null);
    const { ok, j } = await post(`/api/outbound/plays/${playId}`, { action, ...extra });
    if (!ok) setErr(j.error);
    else if (action === "test" || action === "run") setTab("table");
    load();
    return ok;
  }
  function clientAction(a: Action) {
    if (a.id === "publish") setPublish(true);
    else if (a.id === "send") { setTab("table"); setCommand({ review: true, n: Date.now() }); }
    else if (a.id.startsWith("filter:")) { setTab("table"); setCommand({ filter: a.id.split(":")[1], n: Date.now() }); }
  }
  async function uploadCsv(f: File) {
    const [header, ...lines] = parseCsv(await f.text()).filter((r) => r.some((x) => x.trim()));
    if (!header || !lines.length) return setErr("The file has no rows");
    const rows = lines.map((l) => Object.fromEntries(header.map((h, i) => [h, l[i] ?? ""])));
    await act(d?.play.status === "live" ? "run" : "test", { rows });
  }
  async function remove() {
    await fetch(`/api/outbound/plays/${playId}`, { method: "DELETE" });
    router.push("/outbound/plays");
  }


  if (!d) return <div className="small dim">Loading…</div>;
  const p = d.play;
  const canRun = p.status === "live" && ["manual", "schedule", "segment"].includes(p.trigger.type);
  const more: [string, () => void, boolean?][] = [
    ...(canRun ? [["Run now", () => act("run"), running] as [string, () => void, boolean]] : []),
    ...(p.trigger.type === "csv" ? [["Upload CSV", () => csvRef.current?.click()] as [string, () => void]] : []),
    ...(p.status === "live" ? [["Pause", () => act("pause")] as [string, () => void]] : p.status === "paused" ? [["Resume", () => act("resume")] as [string, () => void]] : []),
    ["Delete play", () => setConfirmDelete(true)],
  ];
  const last = d.runs.find((r) => r.table_id);
  const r0 = d.runs[0];
  const waiting = r0 && !r0.test ? reviewWaiting(r0.summary) : null;  // a test sends nothing to Review
  const canPublish = d.ready && (p.status !== "live" || d.changed);
  // A required tool is missing: the honest next step is connecting it, not a Publish that can't publish.
  const blocked = (d.needs ?? []).filter((n) => n.required && !n.connected);
  // The most a 10-row test costs, shown on the buttons that start one.
  const testPrice = testPriceOf(d);
  return (
    <div className="pl-full">
      <section className="pl-main">
        <div className="pl-top">
          <Link className="pl-crumb" href="/outbound/plays">Plays</Link><span className="dim">/</span><h1>{p.name}</h1>
          <PlayStatus s={p.status} />{p.version ? <span className="tiny dim">v{p.version}</span> : null}
          {/* Who it's for: an ICP, or not tied to one; changing it refills the steps' who-fields. */}
          {d.icps && <select className="input" style={{ width: "auto", height: 28, fontSize: 13 }} aria-label="Who this play is for" title="Search, Fit and job titles come from this ICP"
            value={p.inputs?.icp_id ?? ""} onChange={(e) => act("set_icp", { icp_id: e.target.value })}>
            {!p.inputs?.icp_id && <option value="">For: your first ICP</option>}
            {d.icps.map((x) => <option key={x.id} value={x.id}>For: {x.name}</option>)}
            <option value="none">Not tied to an ICP</option>
          </select>}
          {d.icp_changed && <button className="tag warn" title="The ICP was edited after this play took its titles, size, country and industry" onClick={() => act("set_icp", { icp_id: p.inputs?.icp_id })}>ICP changed · update the play</button>}
          {d.changed && <span className="tag warn" title="Your edits run live once you publish">Not live yet</span>}
          <span className="grow" />
          {p.trigger.type === "csv" && <input ref={csvRef} type="file" accept=".csv" hidden onChange={(e) => e.target.files?.[0] && uploadCsv(e.target.files[0])} />}
          {tab === "steps" && d.thread_id && !chatOnSteps && !side && !cellSide && <button className="btn small ghost" onClick={() => setChatOnSteps(true)}><Icon name="sparkles" size={13} />Assistant</button>}
          <More items={more} />
          <button className="btn small" disabled={!d.ready || running} title={d.ready ? "Tests on up to 10 leads. Nothing is sent or saved." : "Answer the Assistant's questions first"} onClick={() => act("test")}>Test on 10{testPrice ? ` · up to ${cr(testPrice)}` : ""}</button>
          {canPublish && <button className={`btn small ${tab === "overview" ? "" : "primary"}`} title={blocked.length ? `Runs now; rows wait at the last step until ${blocked[0]!.name.split(" or ")[0]} is connected` : undefined} onClick={() => setPublish(true)}>{p.version ? "Publish changes" : "Publish"}</button>}
        </div>
        {d.needs && d.needs.some((n) => !n.connected) && <Needs needs={d.needs.filter((n) => !n.connected)} />}
        <div className="pl-bar">
          <div className="tabs pl-tabs" role="tablist">{(["overview", "steps", "table", "runs", "versions"] as const).map((t) => <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>{t === "overview" ? "Overview" : t === "table" ? "Records" : t === "runs" ? <>Runs <span className="dim">{d.runs.length || ""}</span></> : t === "steps" ? "Steps" : "Versions"}</button>)}</div>
          <span className="grow" />
          {d.credits && <span className="tag acc" title={`At most. ${cents(d.credits.estimate_run.credits_per_row)} per row. Skipped rows and misses are free.`}>≈ {cr(d.credits.estimate_test.credits_total)} to test · ≈ {cr(d.credits.estimate_run.credits_total)} per run · {cr(d.credits.balance.left)} left</span>}
          {running ? <span className="small"><span className="pl-spin" />Running</span>
            : <span className="small dim" title={r0 ? `Last ${r0.test ? "test" : "run"} ${when(r0.created_at)}${p.status === "live" && p.next_run_at ? ` · next ${when(p.next_run_at)}` : ""}` : undefined}>{r0 ? `Last ${r0.test ? "test" : "run"} ${when(r0.created_at)}` : "Not run yet"}{p.status === "live" && p.next_run_at ? ` · next ${when(p.next_run_at)}` : ""}</span>}
          {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
        </div>
        {tab === "table" && last && strip && !running && (
          <div className="ob-playstrip">
            <span><b>{strip.found.toLocaleString("en-US")}</b> found{strip.fit !== null && <> · <b>{strip.fit.toLocaleString("en-US")}</b> fit</>} · <b>{strip.ready.toLocaleString("en-US")}</b> ready</span>
            <span className="grow" />
            {strip.ready > 0 ? <Link className={`btn small ${canPublish ? "" : "primary"}`} href="/outbound/review">Review {strip.ready} message{strip.ready === 1 ? "" : "s"}</Link>
              : waiting ? null : <span className="small dim">{r0?.test ? "A test sends nothing to Review" : "Nothing waiting in Review"}</span>}
          </div>
        )}
        {tab === "table" ? (
          last ? <PipelineTable key={last.table_id!} tableId={last.table_id!} embed={{ onAsk: (text) => { setSide(null); setCellSide(null); setPrefill({ text, n: Date.now() }); }, onSide: (n) => { if (n) setSide(null); setCellSide(n); }, command }} />
            : <div className="pl-gridwrap" style={{ display: "grid", placeItems: "center" }}>{!d.ready ? <Empty icon="sparkles" title="Answer a few questions" text="The Assistant on the right sets this play up." /> : <Empty icon="play" title="No leads yet" text="Test it on 10. Nothing is sent or saved." action={<button className="btn primary" disabled={running} onClick={() => act("test")}>Test on 10</button>} />}</div>
        ) : tab === "overview" ? (
          <div className="pl-gridwrap" style={{ padding: 24, background: "var(--n25)" }}><PlayOverview d={d} canPublish={canPublish && !blocked.length} running={running} onPublish={() => setPublish(true)} onTest={() => act("test")} onRecords={() => setTab("table")} /></div>
        ) : tab === "steps" && (stepView ?? (builder ? "canvas" : "list")) === "list" ? (
          <div className="pl-gridwrap" style={{ padding: 24, background: "var(--n25)" }}><div className="spread" style={{ maxWidth: 760, marginBottom: 12 }}><b>Steps</b><button className="linkbtn small" onClick={() => setStepView("canvas")}>Open the canvas</button></div><StepList d={d} /></div>
        ) : tab === "steps" ? (
          <div className="pl-gridwrap">{!builder && <div className="ob-canvasback"><button className="linkbtn small" onClick={() => setStepView("list")}>Back to the list</button></div>}<PlayCanvas d={d} startLabel={sourceText(d)} build={builder} onChanged={load} onSelect={setCanvasOpen} open={openBlock} onAsk={d.thread_id ? (text) => { setSide(null); setCellSide(null); setCanvasOpen(false); setChatOnSteps(true); setPrefill({ text, n: Date.now() }); } : undefined} /></div>
        ) : (
        <div className="pl-gridwrap" style={{ padding: 24, background: "var(--n25)" }}>
          {tab === "runs" && (!d.runs.length ? <Empty icon="play" title="No runs yet" action={<button className="btn primary" disabled={!d.ready || running} onClick={() => act("test")}>Test on 10</button>} /> : (
            <div className="tcard"><table className="dt ah">
              <thead><tr><th>When</th><th>Version</th><th className="num">Leads</th><th>What happened</th><th /></tr></thead>
              <tbody>{d.runs.map((r) => (
                <RunRow key={r.id} r={r} credits={d.credits?.by_run[r.id]} open={openRun === r.id} onToggle={() => setOpenRun(openRun === r.id ? null : r.id)} onTrace={(rowId, label) => { setCellSide(null); setSide({ trace: { run: r, rowId, label } }); }} />
              ))}</tbody>
            </table></div>
          ))}
          {tab === "versions" && (!d.versions.length ? <Empty icon="history" title="Not published yet" text="A play runs live once you publish it." /> : (
            <List>{d.versions.map((v) => <Row key={v.version} icon={<Glyph icon="history" tint="var(--n500)" />} title={v.name || `Version ${v.version}`} meta={`v${v.version} · ${when(v.created_at)}`} right={v.version === p.version ? <Dot tone="good">Live</Dot> : null} />)}</List>
          ))}
        </div>
        )}
      </section>
      {(side || cellSide || d.thread_id) && !(tab === "steps" && (stepView ?? (builder ? "canvas" : "list")) === "canvas" && (canvasOpen || (!chatOnSteps && !side && !cellSide))) && <aside className="pl-side">
        {side?.node ? (
          <>
            <header><span>{side.node.title}</span><button className="btn ghost small" onClick={() => setSide(null)}>Back to Assistant</button></header>
            <div className="pl-feed pl-detail">
              <div className="small">{side.node.detail}</div>
              {side.node.when && <div className="small dim">{whenText(side.node.when)}</div>}
              {side.node.config && d.credits && <pre>{JSON.stringify(side.node.config, (k, v) => (k === "max_cost_usd" ? undefined : v), 2)}</pre>}
              {side.node.kind !== "audiences" && <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => { const t = side.node!.title; setSide(null); setPrefill({ text: side.node!.kind === "trigger" ? "Change when this play runs: " : `Change the ${t} step: `, n: Date.now() }); }}>Change with Assistant</button>}
            </div>
          </>
        ) : side?.trace ? (
          <Trace run={side.trace.run} rowId={side.trace.rowId} label={side.trace.label} onBack={() => setSide(null)} />
        ) : cellSide ? cellSide : d.thread_id ? (
          <AgentPanel threadId={d.thread_id} refreshKey={runKey} prefill={prefill} approveLabel={`Approve and test${testPrice ? ` · up to ${cr(testPrice)}` : ""}`} placeholder={builder ? "Ask for a change to this play" : "Ask our team for a change"} onClientAction={clientAction} onChanged={load} />
        ) : null}
      </aside>}
      {publish && (
        <PublishModal blocked={blocked} name={p.name} trigger={d.trigger_label} version={p.version + 1} onClose={() => setPublish(false)} onPublish={async (name) => { if (await act("publish", { version_name: name })) setPublish(false); }} />
      )}
      {confirmDelete && (
        <Modal onClose={() => setConfirmDelete(false)}>
          <h2 style={{ margin: 0 }}>Delete “{p.name}”?</h2>
          <div className="small dim">Its runs and drafts go. People and accounts it found stay.</div>
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setConfirmDelete(false)}>Cancel</button><button className="btn danger" onClick={remove}>Delete play</button></div>
        </Modal>
      )}
    </div>
  );
}

function RunRow({ r, credits, open, onToggle, onTrace }: { r: Run; credits?: { credits_total: number; credits_per_row: number; steps: { key: string; name: string; credits: number }[] }; open: boolean; onToggle: () => void; onTrace: (rowId: string, label: string) => void }) {
  const [rows, setRows] = useState<{ id: string; label: string; route: string }[] | null>(null);
  useEffect(() => {
    if (!open || !r.table_id) return;
    fetch(`/api/outbound/tables/${r.table_id}`, { cache: "no-store" }).then((x) => x.json()).then((v) => {
      const branch = v.columns.filter((c: any) => c.kind === "branch").map((c: any) => c.key);
      setRows(v.rows.map((row: any) => ({ id: row.id, label: row.cells.company?.display || row.cells.full_name?.display || row.cells.domain?.display || "Record", route: branch.map((k: string) => row.cells[k]?.data?.label).filter(Boolean).join(" · ") || (row.cells.fit?.data?.verdict ?? "") })));
    });
  }, [open, r.table_id]);
  const what = [branchText(r.summary), ...(r.summary?.destinations ?? []).map((x: any) => x.text), r.summary?.written ? `Saved ${r.summary.written.companies + r.summary.written.people} records` : "", r.summary?.note ?? ""].filter(Boolean).join(" · ");
  return (
    <>
      <tr className="click" onClick={onToggle}>
        <td><b>{when(r.created_at)}</b></td>
        <td>{r.test ? <Dot tone="mute">Test</Dot> : <Dot tone="good">v{r.version}{r.trigger !== "test" ? ` · ${r.trigger}` : ""}</Dot>}</td>
        <td className="num">{r.records_in}</td>
        <td className="pl-what" title={what}>{r.status === "running" ? <span><span className="pl-spin" />Running</span> : what}</td>
        <td>{credits && <span className="tag acc" title={credits.steps.filter((x) => x.credits).map((x) => `${x.name}: ${cents(x.credits)}`).join(" · ") || "Nothing charged"}>{cr(credits.credits_total)}</span>} {r.table_id && <Link href={`/outbound/t/${r.table_id}`} onClick={(e) => e.stopPropagation()}>Table</Link>}</td>
      </tr>
      {open && <tr><td colSpan={5} className="wrap" style={{ background: "var(--n25)" }}>
        {credits && <div className="tiny" style={{ marginBottom: 8 }}><b>{cr(credits.credits_total)}</b> · {cr(credits.credits_per_row)} per lead · {credits.steps.map((x) => `${x.name} ${cents(x.credits)}`).join(" · ")}</div>}
        {!rows ? <span className="small dim">Loading…</span> : <div className="row" style={{ gap: 8 }} title="Click a lead to see its path">{rows.map((x) => <button key={x.id} className="chip ob-chip" onClick={() => onTrace(x.id, x.label)}>{x.label}{x.route ? <span className="dim">{x.route}</span> : null}</button>)}</div>}
      </td></tr>}
    </>
  );
}

function Trace({ run, rowId, label, onBack }: { run: Run; rowId: string; label: string; onBack: () => void }) {
  const [t, setT] = useState<{ steps: { step: string; kind: string; result: string; why: string }[]; destinations: { label: string; matched: boolean }[] } | null>(null);
  useEffect(() => { fetch(`/api/outbound/plays/x/trace?table_id=${run.table_id}&row_id=${rowId}`, { cache: "no-store" }).then((r) => r.json()).then(setT); }, [run.table_id, rowId]);
  return (
    <>
      <header><span>{label}</span><button className="btn ghost small" onClick={onBack}>Back to Assistant</button></header>
      <div className="pl-feed">
        <div className="tiny dim">{run.test ? "Test run" : `v${run.version}`} · {when(run.created_at)}</div>
        {!t ? <span className="small dim">Loading…</span> : (
          <>
            {t.steps.map((s, i) => { const [ic, tint] = NODE_LOOK[s.kind] ?? NODE_LOOK.input!; return (
              <div key={i} className="pl-trace">
                <Glyph icon={ic} tint={tint} size={20} />
                <div className="col" style={{ gap: 0 }}><span className="small"><b>{s.step}</b> → {s.result || "—"}</span>{s.why && <span className="tiny dim">{s.why}</span>}</div>
              </div>); })}
            {t.destinations.map((x) => <div key={x.label} className="pl-trace"><AgentMark agent="outbound" size={20} variant="glyph" /><span className="small">{x.label}: {x.matched ? <b>yes</b> : <span className="dim">no</span>}</span></div>)}
          </>
        )}
      </div>
    </>
  );
}

function PublishModal({ name, trigger, version, onClose, onPublish, blocked = [] }: { name: string; trigger: string; version: number; onClose: () => void; onPublish: (name: string) => void; blocked?: { app: string; name: string; why: string }[] }) {
  const [v, setV] = useState(version === 1 ? "First version" : "");
  const [busy, setBusy] = useState(false);
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>{blocked.length ? `Connect ${blocked.map((n) => n.name.split(" or ")[0]).join(" and ")} to publish` : `Publish “${name}”?`}</h2>
      <div className="small dim" title="It saves what it finds to Accounts and People. Messages still wait for your review.">Runs live, {trigger.toLowerCase()}. You still approve every message.</div>
      {blocked.length > 0 ? (
        <div className="ob-blocked">
          <b className="small">Connect {blocked.map((n) => n.name).join(" and ")} first</b>
          {blocked.map((n) => <div key={n.app} className="row small" style={{ gap: 8 }}><ToolLogo name={n.name} size={18} /><span className="grow">{n.name} <span className="dim">· {n.why.toLowerCase()}</span></span><Link className="btn small" href={`/connections#${n.app}`}>Connect {n.name}</Link></div>)}
          <span className="tiny dim">A test run still works without them; nothing is sent.</span>
        </div>
      ) : <label className="col small" style={{ gap: 4 }}>Version name<input aria-label="Version" className="input" value={v} placeholder={`Version ${version}`} onChange={(e) => setV(e.target.value)} /></label>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>{blocked.length ? "Close" : "Cancel"}</button>{!blocked.length && <button className="btn primary" disabled={busy} onClick={() => { setBusy(true); onPublish(v); }}>Publish v{version}</button>}</div>
    </Modal>
  );
}

/** What the play needs from the customer's own tools, with each one's status and a Connect button for the missing ones. */
function Needs({ needs }: { needs: NonNullable<PlayData["needs"]> }) {
  return (
    <div className="ob-needsbar" aria-label="Tools this play uses">
      <span className="tiny dim">Uses</span>
      {needs.map((n) => (
        <span key={n.app} className={`ob-need ${n.connected ? "on" : n.required ? "miss" : ""}`} title={`${n.why}${n.required ? (n.connected ? "" : " · needed only at the last step: the play runs and rows wait") : " · optional"}`}>
          <ToolLogo name={n.name.split(" or ")[0]!} size={14} />
          <span>{n.name}</span>
          {n.connected ? <Icon name="check" size={12} /> : <><span className="dim" aria-hidden>·</span><Link className="lnk" href={`/connections#${n.app}`}>{n.required ? "Connect" : "Connect (optional)"}</Link></>}
        </span>
      ))}
    </div>
  );
}

// ---- A play's overview and its steps as a numbered list ----------------------------------------------------------
const VERB: Record<string, string> = { input: "Take", judge: "Check", enrichment: "Look up", waterfall: "Find", ai: "Write", research: "Research", formula: "Work out", branch: "Split", action: "Send to", wait: "Wait" };
/** A step's condition in plain words: "{{fit.verdict}} === 'keep'" → "Only good fits continue". */
function plainWhen(c?: string | null): string {
  if (!c || c === "true") return "";
  if (/\{\{\s*fit\.verdict\s*\}\}\s*===\s*'keep'/.test(c) && !/&&|\|\|/.test(c)) return "Only good fits";
  if (/\{\{\s*fit\.verdict\s*\}\}\s*!==\s*'drop'/.test(c) && !/&&|\|\|/.test(c)) return "Skips poor fits";
  const lab = c.match(/\{\{\s*(\w+)\.label\s*\}\}\s*(===|!==)\s*'([^']+)'/);
  if (lab) return lab[2] === "===" ? `Only “${lab[3]}”` : `All but “${lab[3]}”`;
  const has = c.match(/^!!\{\{\s*(\w+)(?:\.\w+)?\s*\}\}$/);
  if (has) return `Only when it has a ${has[1]!.replace(/_/g, " ")}`;
  return `Only when ${readable(c)}`;
}
function StepList({ d }: { d: PlayData }) {
  const spec = d.play.spec ?? {};
  const cols: any[] = (spec.columns ?? []).filter((c: any) => c.kind !== "input");
  const dests: any[] = spec.destinations ?? [];
  const steps: { verb: string; what: string; when: string }[] = [
    { verb: "Start", what: d.trigger_label || sourceText(d), when: "" },
    ...cols.map((c) => ({ verb: VERB[c.kind] ?? "Do", what: c.kind === "branch" ? (c.config?.rules ?? []).map((r: any) => r.label).concat(c.config?.else ? [c.config.else] : []).join(" / ") || c.name : c.name, when: plainWhen(c.run_condition ?? c.when) })),
    ...dests.map((x) => ({ verb: x.type === "sequencer" ? "Send to" : x.type === "slack" ? "Post to" : x.type === "crm" ? "Save to" : "Send to", what: String(x.label ?? "").replace(/^Review, then /, "Review, then ").replace(/^Post to /, ""), when: plainWhen(x.when) })),
  ];
  return (
    <ol className="ob-steplist">{steps.map((x, i) => (
      <li key={i}><span className="ob-stepn">{i + 1}</span><span className="col" style={{ gap: 2, minWidth: 0 }}><span><b>{x.verb}</b> {x.what}</span>{x.when && <span className="small dim">{x.when}</span>}</span></li>
    ))}</ol>
  );
}
function PlayOverview({ d, canPublish, running, onPublish, onTest, onRecords }: { d: PlayData; canPublish: boolean; running: boolean; onPublish: () => void; onTest: () => void; onRecords: () => void }) {
  const p = d.play;
  const test = d.runs.find((r) => r.test && r.status === "done");
  const last = d.runs[0];
  const what = test ? [branchText(test.summary), ...(test.summary?.destinations ?? []).map((x: any) => x.text)].filter(Boolean).join(" · ") : "";
  return (
    <div className="ob-overview">
      <div className="card col" style={{ gap: 6 }}>
        <span className="tiny dim ob-k">What it does</span>
        <span>{p.description}</span>
        <span className="small dim">{d.trigger_label}{p.status === "live" && p.next_run_at ? ` · next ${when(p.next_run_at)}` : ""}</span>
      </div>
      <div className="card col" style={{ gap: 8 }}>
        <span className="tiny dim ob-k">{test ? "Test result" : "Test"}</span>
        {test ? <><span><b>{test.records_in}</b> rows tested {when(test.created_at)}. Nothing was sent.</span>{what && <span className="small dim">{what}</span>}<button className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={onRecords}>See the {test.records_in} rows</button></>
          : <span className="small dim">{running ? "Testing on 10 now…" : "Test it on 10 rows first. Nothing is sent or saved."}</span>}
        <div className="row" style={{ gap: 8, marginTop: 4 }}>
          {canPublish ? <button className="btn primary" onClick={onPublish}>{p.version ? "Publish changes" : "Publish"}</button>
            : p.status !== "live" && <button className="btn primary" disabled={running || !d.ready} onClick={onTest}>{running ? "Testing…" : `Test on 10${testPriceOf(d) ? ` · up to ${cents(testPriceOf(d))}` : ""}`}</button>}
          {canPublish && <button className="btn" disabled={running} onClick={onTest}>Test again</button>}
          {!canPublish && p.status === "live" && last && <span className="small dim">Live · last run {when(last.created_at)}</span>}
        </div>
      </div>
      <div className="card col" style={{ gap: 8 }}><span className="tiny dim ob-k">Steps</span><StepList d={d} /></div>
    </div>
  );
}
