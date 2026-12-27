"use client";
// Outbound's everyday screens: Home, Review, Results, Settings, and one account's or person's page.
// No costs, credits or supplier names.
import { everyVisible, sharedJson } from "@/lib/poll";
import { ApiKeys } from "@/components/own-accounts";
import { useCredits } from "@/components/credits";
import { AgentMark } from "./agent-mark";
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { post } from "@/components/outbound-agent";
import { Lists, useSetup } from "@/components/outbound-setup";
import { AGENT_LOOK, Empty, ErrorLine, Glyph, List, PageHeader, Row, Section, SkelChart, SkelStrip, SkelTable, Status } from "@/components/ui";
import { Bar, Delta, Favicon, MetricStrip, Spark } from "@/components/datatable";
import { PLAY_LOOK } from "@/components/outbound-plays";
import { fmt } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { IcpCards, Icps } from "@/components/outbound-icps";
import { TrashPage } from "@/components/outbound-trash";
import { DataProviders } from "@/components/outbound-waterfall";
import { YourOffer } from "@/components/outbound-offer";
import { OthersLikeYou, type Bench } from "@/components/outbound-shared";
import { fmtDay } from "@/lib/dates";
import { cents } from "@/lib/money";

type Summary = { setup: { done?: boolean; step?: number }; needs: { text: string; href: string; button: string }[]; review: number; inbox_hot?: number; week: { accounts: number; people: number; signals: Record<string, number>; sent: number; replied: number; meetings: number }; connections: Record<string, boolean>; offline?: boolean; running?: { play_id: string; name: string; table_id: string; total: number; done: number }[]; next_run?: { name: string; at: string } | null; loop?: { cards: RCard[]; reply_contacts: { found: number; waiting: number } } };
/** "9 Oct" */
export const day = (d: string | null) => (d ? fmtDay(d) : "");
/** "9 Oct, 14:05" */
const when = (d: string | null) => (d ? new Date(d).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) : "");
/** Any ISO date inside a sentence becomes "9 Oct". */
export const dates = (t: string) => String(t ?? "").replace(/,?\s*posted (\d{4}-\d{2}-\d{2})/g, " · $1").replace(/\b\d{4}-\d{2}-\d{2}(T[\d:.]+Z?)?\b/g, (m) => day(m));
const LOOK = AGENT_LOOK.outbound!;
const Loading = () => <div className="small dim">Loading…</div>;

export function useSummary(poll = 0) {
  const [s, setS] = useState<Summary | null>(null);
  // load() (after an action) always asks fresh; the first read and timed refreshes share one request per page.
  const load = useCallback(async () => { const r = await fetch("/api/outbound/summary?fresh=1", { cache: "no-store" }); setS(await r.json().catch(() => null)); }, []);
  const soft = useCallback(() => { sharedJson("/api/outbound/summary").then((j) => setS(j)).catch(() => {}); }, []);
  useEffect(() => { soft(); if (!poll) return; return everyVisible(soft, Math.max(poll, 60_000)); }, [soft, poll]);
  return { s, load };
}

// ---- Before Find: setup ---------------------------------------------------------------------------------------------
// Outbound lands on Find. Until setup is done, this checklist shows instead; it also covers "offline".
const SETUP: [string, string][] = [["Your ICP", "target"], ["Your first list", "list"]];

export function OutboundHome(_: { plays?: React.ReactNode }) {
  const { s } = useSummary();
  if (!s) return <Loading />;
  if (s.offline) return <Empty icon="info" title="Outbound is offline" text="Try again in a minute" />;
  const at = s.setup?.step ?? 1;
  return (
    <div className="setup">
      <PageHeader icon={<AgentMark agent="outbound" size={32} />} title="Set up Outbound" sub="About 2 minutes" actions={<Link className="btn primary" href="/outbound/setup">{at > 1 ? "Continue setup" : "Start setup"}</Link>} />
      <List>{SETUP.map(([x, ic], i) => <Row key={x} href="/outbound/setup" icon={<Glyph icon={ic} tint={i + 1 < at ? "var(--ok)" : "var(--n500)"} />} title={x} right={i + 1 < at ? <Status tone="good">Done</Status> : i + 1 === at ? <Status tone="acc">Next</Status> : null} />)}</List>
    </div>
  );
}

// ---- Review ------------------------------------------------------------------------------------------------------
export { Review } from "@/components/outbound-review";
const initials = (n: string) => n.split(/\s+/).map((x) => x[0]).join("").slice(0, 2).toUpperCase();

// ---- Results -----------------------------------------------------------------------------------------------------
type RRes = { key: string; sent: number; replied: number; positive: number; bounced: number; meetings: number };
type ResRow = RRes & { name: string; reply_rate: number; positive_rate: number; bounce_rate: number; per_lead: number | null };
type RPlay = ResRow & { template: string | null; series: number[] };
type RCamp = ResRow & { bracket: string | null; variants: ResRow[] };
type RReply = { id: string; email: string; company: string | null; name?: string | null; domain?: string | null; play?: string; at: string; intent: string | null };
export type RCard = { id: string; rule: string; title: string; why: string; next: string | null; action: any; auto: boolean; undo: any; status: string };
type RDiag = { step: string | null; title: string; why: string; fix: { label: string; href: string } | null; pcpl: number | null; band: "good" | "okay" | "broken" | null; worst?: { name: string; pcpl: number | null; band: string } | null };
type RData = { diagnosis?: RDiag; demo: boolean; weeks: RRes[]; plays: RPlay[]; other: RPlay[]; campaigns: RCamp[]; mailboxes: ResRow[]; replies: RReply[]; cards: RCard[]; median_reply_minutes: number | null; meetings_total?: number; show_rate: number | null; total: number;
  segments?: ResRow[]; paused?: string[]; reply_contacts?: { found: number; waiting: number }; benchmark?: Bench | null };
const pc = (x: number) => `${(x * 100).toFixed(x > 0 && x < 0.1 ? 1 : 0)}%`;
/** People contacted per lead, with its band: under 500 good, 500–1,000 okay, over 1,000 broken. */
// The bands follow the workspace's own limits (Settings › Advanced); 500 / 1,000 by default.
const LIM = { good: 500, broken: 1000 }; const LIMB = { bounce: 0.03 };
function Pcpl({ v, sent }: { v: number | null; sent: number }) {
  const b = v === null ? (sent >= LIM.good ? "broken" : null) : v < LIM.good ? "good" : v <= LIM.broken ? "okay" : "broken";
  if (!b) return <>–</>;
  const tip = b === "good" ? `Under ${fmt(LIM.good)}: scale it` : b === "okay" ? `${fmt(LIM.good)}–${fmt(LIM.broken)}: okay` : `Over ${fmt(LIM.broken)}: broken`;
  return <span className={`tag ${b === "good" ? "good" : b === "okay" ? "warn" : "bad"}`} title={tip}>{v ? `1 per ${fmt(v)}` : "no lead"}</span>;
}
/** The one thing to fix: the first broken step, in order: list, deliverability, offer, copy, follow-up. */
function Diagnosis({ d }: { d: RDiag }) {
  const bad = !!d.step;
  return (
    <div className={`ob-diag ${bad ? "broken" : d.title === "Nothing broken" ? "ok" : ""}`}>
      <Icon name={bad ? "flame" : "check"} size={16} />
      <div className="col grow" style={{ gap: 2 }}>
        <span className="small">{bad ? <>The one thing to fix: <b>{d.title}</b></> : <b>{d.title}</b>}</span>
        <span className="tiny dim">{d.why}{d.worst ? ` · weakest: ${d.worst.name}${d.worst.pcpl ? ` at 1 per ${fmt(d.worst.pcpl)}` : ", no lead yet"}` : ""}</span>
      </div>
      {d.fix && <Link className={`btn small ${bad ? "primary" : ""}`} href={d.fix.href}>{d.fix.label}</Link>}
    </div>
  );
}
const INTENT_TAG: Record<string, [string, string]> = { interested: ["Interested", "good"], meeting: ["Wants a meeting", "good"], more_info: ["Wants more info", "acc"], price: ["Asks the price", "acc"], wrong_person: ["Wrong person", "warn"], not_now: ["Not now", "mute"], no: ["No", "mute"], opt_out: ["Opted out", "bad"], ooo: ["Out of office", "mute"], other: ["Needs a look", "warn"] };
const CARD_LINK: Record<string, string> = { checklist: "/outbound/sending?tab=checks", plan_next: "/outbound/review", open_results: "/outbound/results" };

/** The rules' cards: why it fired and one click; anything done can be undone for 7 days. A card that opens a page goes
 *  there; a circle back opens Review once its drafts are made. */
export function RuleCards({ cards, onChange }: { cards: RCard[]; onChange: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  async function card(c: RCard, action: "do" | "dismiss" | "undo") {
    const link = c.action?.href ?? CARD_LINK[c.action?.kind];
    if (action === "do" && link) { await post("/api/outbound/cards", { id: c.id, action: "do" }); location.href = link; return; }
    setBusy(c.id); setMsg(null);
    const { ok, j } = await post("/api/outbound/cards", { id: c.id, action });
    setBusy(null); if (!ok) { setMsg(j.error); return; }
    if (action === "do" && c.action?.kind === "circle_back") { location.href = "/outbound/review"; return; }
    onChange();
  }
  if (!cards.length) return null;
  return (
    <div className="ob-cards">
      {cards.map((c) => { const done = c.auto || c.status === "done"; return (
        <div key={c.id} className="ob-card">
          <Icon name={done ? "check" : c.rule === "circle_back" ? "history" : "flame"} size={16} />
          <div className="col grow" style={{ gap: 2 }}><b className="small">{c.title}</b><span className="tiny dim">{c.why}{c.auto && c.next ? ` · ${c.next}` : !c.auto && done && c.next ? (c.action?.kind === "find_more" ? ` · ${c.next}` : ` · done: ${c.next.replace(/^Scale it: /, "")}`) : ""}</span></div>
          {done ? (c.undo && <button className="btn small" disabled={busy === c.id} title={c.action?.kind === "find_more" ? "Remove the rows it added (nothing was sent to them yet)" : "Put it back as it was"} onClick={() => card(c, "undo")}>Undo</button>)
            : c.action?.kind === "find_more" ? <><button className="btn ghost small" disabled={busy === c.id} onClick={() => card(c, "dismiss")} title="Hide this card">Dismiss</button><FindMore refKey={c.action.ref} cardId={c.id} onDone={onChange} /></>
            : <><button className="btn ghost small" disabled={busy === c.id} onClick={() => card(c, "dismiss")} title="Hide this card">Dismiss</button><button className="btn small" disabled={busy === c.id} title={c.why} onClick={() => card(c, "do")}>{busy === c.id ? "Working…" : c.next ?? "Do it"}</button></>}
        </div>); })}
      {msg && <span className="small bad">{msg}</span>}
    </div>
  );
}

type MoreQuote = { ok: boolean; credits: number; want: number; table_id: string; table_name: string; steps: string[]; last: { id: string; line: string } | null };
type MoreDone = { id?: string; added: number; line: string; checking?: boolean; table_id?: string };
/** "Find 200 more like these": the price on the button, a yes in place, then what was added, with Undo while
 *  nothing was sent to them. From a card it goes through the card (so the card keeps the result and its Undo). */
function FindMore({ refKey, cardId, onDone }: { refKey: string; cardId?: string; onDone?: () => void }) {
  const [qt, setQt] = useState<MoreQuote | null>(null);
  const [ask, setAsk] = useState(false);
  const [busy, setBusy] = useState(false);
  const [res, setRes] = useState<MoreDone | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch(`/api/outbound/more?ref=${encodeURIComponent(refKey)}`, { cache: "no-store" }).then((r) => r.json()).then(setQt).catch(() => setQt(null)); }, [refKey]);
  if (!qt?.ok) return null;
  async function find() {
    setBusy(true); setErr(null);
    const { ok, j } = cardId ? await post("/api/outbound/cards", { id: cardId, action: "do" }) : await post("/api/outbound/more", { ref: refKey });
    setBusy(false); setAsk(false);
    if (!ok) { setErr(j.error); return; }
    setRes(cardId ? j.more : j);
  }
  async function undo(id?: string) {
    setBusy(true); setErr(null);
    const { ok, j } = cardId ? await post("/api/outbound/cards", { id: cardId, action: "undo" }) : await post("/api/outbound/more", { action: "undo", id });
    setBusy(false);
    if (!ok) { setErr(j.error); return; }
    setRes(null); setQt({ ...qt!, last: null });
    if (cardId) onDone?.();
  }
  const shown = res ?? (qt.last ? { id: qt.last.id, added: 1, line: qt.last.line } : null);
  return (
    <span className="row" style={{ gap: 8, flexWrap: "wrap", justifyContent: "flex-end" }}>
      {shown && <span className="tiny" title={res?.checking ? "Facts and fit run on them now; the segment keeps the ones that match" : `In ${qt.table_name}`}>{shown.line}</span>}
      {shown && shown.added > 0 && <><Link className="tiny" href={`/outbound/t/${qt.table_id}`}>Open table</Link><button className="btn ghost small" disabled={busy} title="Remove the rows it added (nothing was sent to them yet)" onClick={() => undo(shown.id)}>Undo</button></>}
      {!res && (ask
        ? <><span className="small">Add up to {fmt(qt.want)} to {qt.table_name}?</span><button className="btn ghost small" disabled={busy} onClick={() => setAsk(false)}>Cancel</button><button className="btn primary small" disabled={busy} onClick={find}>{busy ? "Finding…" : `Yes, find ${fmt(qt.want)}`}</button></>
        : <button className="btn small" title={`Usually about ${cents(qt.credits)}. From the same sources, filtered to this segment; skips anyone already on your list or on never-contact.${qt.steps.length ? ` New rows get: ${qt.steps.join(", ")}.` : ""}`} onClick={() => setAsk(true)}>Find {fmt(qt.want)} more like these · {cents(qt.credits)}</button>)}
      {err && <span className="small bad">{err}</span>}
    </span>
  );
}

/** Results. On Home it sits under what's waiting on you, with its title as a section and without the rule
 *  cards (Home lists them above). */
/** Results; brief (Overview) shows the numbers and a link to the full page. */
export function Results({ embedded, brief }: { embedded?: boolean; brief?: boolean } = {}) {
  const [d, setD] = useState<RData | null>(null);
  const [more, setMore] = useState(false);
  const load = useCallback(() => fetch("/api/outbound/results", { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => setD({ demo: true, weeks: [], plays: [], other: [], campaigns: [], mailboxes: [], replies: [], cards: [], median_reply_minutes: null, show_rate: null, total: 0 })), []);
  useEffect(() => { load(); }, [load]);
  const lim = (d as any)?.limits; if (lim) { LIM.good = lim.pcpl_good; LIM.broken = lim.pcpl_broken; LIMB.bounce = lim.bounce; }
  const Head = embedded ? ({ title, sub }: { title: string; sub?: React.ReactNode }) => <div className="ob-reshead"><h2>{title}</h2>{sub && <div className="phsub">{sub}</div>}</div> : PageHeader;
  if (!d) return <div><Head title="Results" /><SkelStrip n={5} /><div style={{ height: 24 }} /><SkelChart h={220} /><div style={{ height: 24 }} /><SkelTable rows={4} /></div>;
  const all = [...d.plays, ...d.other];
  const sum = (k: keyof RRes) => all.reduce((a, r) => a + (r[k] as number), 0);
  const [prev, now] = [d.weeks.at(-2), d.weeks.at(-1)];
  const series = (k: keyof RRes) => d.weeks.map((w) => w[k] as number);
  const hadPrev = !!prev && (prev.sent > 0 || prev.replied > 0);
  const vsLast = (k: keyof RRes) => now ? (hadPrev ? <><Delta n={(now[k] as number) - (prev![k] as number)} /> vs last week</> : <span className="dim">first week</span>) : null;
  const contacts = sum("sent"), replied = sum("replied"), positive = sum("positive"), bounced = sum("bounced");
  return (
    <div id="results">
      <Head title="Results" sub={d.total ? <>{d.total.toLocaleString("en-US")} people emailed · last 8 weeks{d.demo && <> · <span title="Real numbers replace these once your sending tool reports back">demo numbers</span></>}
        {!!d.reply_contacts?.found && <> · <Link href="/outbound/inbox" title={d.reply_contacts.waiting ? `${d.reply_contacts.waiting} wait in Review` : "Named in wrong-person, left-the-company and out-of-office replies"}>{fmt(d.reply_contacts.found)} new contact{d.reply_contacts.found > 1 ? "s" : ""} from replies</Link></>}</> : undefined} />
      {d.total > 0 && d.diagnosis && <Diagnosis d={d.diagnosis} />}
      {!embedded && <RuleCards cards={d.cards} onChange={load} />}
      {!d.total ? <Empty icon="bars" title="No results yet" text="They appear after your first messages go out." action={<Link className="btn primary" href="/outbound/review">Review messages</Link>} /> : (
        <>
          <MetricStrip items={[
            { label: "Emailed", value: fmt(contacts), spark: series("sent"), sub: vsLast("sent") },
            { label: "Reply rate", value: pc(contacts ? replied / contacts : 0), sub: <span title="Tells you about deliverability. Under 0.5% usually means spam">{fmt(replied)} replied</span> },
            { label: "Positive", value: pc(contacts ? positive / contacts : 0), spark: series("positive"), sub: <span title="Interested, wants info or a meeting. Tells you about the offer">{fmt(positive)} leads</span> },
            { label: "Bounce rate", value: pc(contacts ? bounced / contacts : 0), sub: <span title="Tells you about the list. Keep it under 3%">{fmt(bounced)} bounced</span> },
            { label: "Contacts per lead", value: positive ? `1 per ${fmt(Math.round(contacts / positive))}` : "–", sub: d.median_reply_minutes !== null ? <span title="Median time from their reply to yours">answered in {d.median_reply_minutes < 120 ? `${d.median_reply_minutes} min` : d.median_reply_minutes < 2880 ? `${Math.round(d.median_reply_minutes / 60)} h` : `${Math.round(d.median_reply_minutes / 1440)} d`}</span> : <span className="dim">the number to watch</span> },
            { label: "Meetings", value: fmt(d.meetings_total ?? sum("meetings")), sub: d.show_rate !== null ? <span title="Showed ÷ (showed + no-show); aim for 70–80%">{Math.round(d.show_rate * 100)}% showed</span> : <span className="dim">show rate once marked</span> },
          ]} />
          {brief && <div className="row" style={{ justifyContent: "flex-end", marginTop: 8 }}><Link className="small" href="/outbound/results">Full results: by week, play, segment and replies</Link></div>}
          {!brief && <>{d.benchmark && <div style={{ marginTop: 16 }}><OthersLikeYou b={d.benchmark} judge={(d as any).limits?.min_contacts ?? 100} own={contacts ? { emailed: contacts, reply_rate: replied / contacts, positive_rate: positive / contacts, bounce_rate: bounced / contacts, pcpl: positive ? Math.round(contacts / positive) : null } : null} /></div>}
          <Section title="By week" action={<span className="row tiny dim" style={{ gap: 12 }}><span className="row" style={{ gap: 4 }}><i className="ob-key sent" />Emailed</span><span className="row" style={{ gap: 4 }}><i className="ob-key rep" />Replied</span></span>}>
            <div className="card"><WeekChart weeks={d.weeks} /></div>
          </Section>
          {d.campaigns.length > 0 && <Section title="By campaign"><CampaignResults rows={d.campaigns} /></Section>}
          {!!d.segments?.length && <Section title="By segment" action={<span className="tiny dim" title="A segment is a saved view of a table, or the Audiences segment a play runs on">where each send came from</span>}><SegmentResults rows={d.segments} paused={new Set(d.paused ?? [])} /></Section>}
          <Section title="By play">
            {!d.plays.length ? <Empty icon="zap" title="No play has sent yet" text="Messages from one-off tables are under Other tables." /> : <PlayResults rows={d.plays} />}
            {d.other.length > 0 && <div style={{ marginTop: 12 }}>
              <button className="linkbtn small" onClick={() => setMore(!more)}>{more ? "Hide" : "Show"} other tables ({d.other.length})</button>
              {more && <div style={{ marginTop: 12 }}><PlayResults rows={d.other} /></div>}
            </div>}
          </Section>
          {d.mailboxes.length > 0 && <Section title="By mailbox" action={<span className="tiny dim">weakest first</span>}><RowsTable rows={d.mailboxes} first="Mailbox" /></Section>}
          <Section title="Latest replies" action={<Link className="tiny" href="/outbound/inbox">All replies</Link>}>
            {!d.replies.length ? <Empty icon="inbox" title="No replies yet" text="Replies show up here as your sending tool reports them." /> : (
              <div className="tcard"><table className="dt ah">
                <thead><tr><th>Who</th><th>Email</th><th>When</th><th>What they want</th></tr></thead>
                <tbody>{d.replies.map((r) => { const t = INTENT_TAG[r.intent ?? "other"] ?? INTENT_TAG.other!; return <tr key={r.id}>
                  <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{r.domain && <Favicon domain={r.domain} />}<b className="small">{r.name ?? r.company ?? r.domain ?? "–"}</b>{r.name && r.company && <span className="small dim">{r.company}</span>}</span></td>
                  <td className="small mono">{r.email}</td><td className="small dim">{day(r.at)}</td>
                  <td><span className={`tag ${t[1]}`}>{t[0]}</span></td>
                </tr>; })}</tbody>
              </table></div>
            )}
          </Section></>}
        </>
      )}
    </div>
  );
}

function PlayResults({ rows }: { rows: RPlay[] }) {
  const max = { reply: Math.max(0.0001, ...rows.map((r) => r.reply_rate)), pos: Math.max(0.0001, ...rows.map((r) => r.positive_rate)), sent: Math.max(1, ...rows.map((r) => r.sent)) };
  return (
    <div className="tcard"><table className="dt ah ob-res">
      <thead><tr><th>Play</th><th className="num">Emailed</th><th title="People who replied">Reply rate</th><th title="Interested, wants info or a meeting">Positive</th><th className="num" title="Bounces per email sent">Bounce</th><th className="num" title="People emailed per positive reply">Contacts per lead</th><th title="People emailed per week, last 8 weeks">Trend</th></tr></thead>
      <tbody>{rows.map((r) => { const look = PLAY_LOOK[r.template ?? ""] ?? ["layers", "var(--n500)"]; return (
        <tr key={r.key}>
          <td>{r.template ? <Link className="row lnk" style={{ gap: 12, flexWrap: "nowrap" }} href={`/outbound/plays/${r.key}`}><Glyph icon={look[0]} tint={look[1]} /><b className="small">{r.name}</b></Link>
            : <span className="row" style={{ gap: 12, flexWrap: "nowrap" }}><Glyph icon="layers" tint="var(--n500)" /><span className="small">{r.name}</span></span>}</td>
          <td className="num"><Bar v={r.sent} max={max.sent} /></td>
          <td><Bar v={r.reply_rate} max={max.reply} label={pc(r.reply_rate)} /></td>
          <td><Bar v={r.positive_rate} max={max.pos} label={pc(r.positive_rate)} /></td>
          <td className={`num ${r.bounce_rate > 0.03 ? "bad" : ""}`}>{pc(r.bounce_rate)}</td>
          <td className="num"><Pcpl v={r.per_lead} sent={r.sent} /></td>
          <td>{r.series.some((x) => x) ? <Spark data={r.series} /> : <span className="tiny dim">–</span>}</td>
        </tr>); })}</tbody>
    </table></div>
  );
}

function RowsTable({ rows, first }: { rows: ResRow[]; first: string }) {
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th>{first}</th><th className="num">Emailed</th><th className="num">Reply rate</th><th className="num">Positive</th><th className="num">Bounce</th><th className="num">Contacts per lead</th></tr></thead>
      <tbody>{rows.map((r) => <tr key={r.key}><td className="small">{r.name}</td><td className="num">{fmt(r.sent)}</td><td className="num">{pc(r.reply_rate)}</td><td className="num">{pc(r.positive_rate)}</td><td className={`num ${r.bounce_rate > 0.03 ? "bad" : ""}`}>{pc(r.bounce_rate)}</td><td className="num">{r.per_lead ? `1 per ${fmt(r.per_lead)}` : "–"}</td></tr>)}</tbody>
    </table></div>
  );
}

function SegmentResults({ rows, paused }: { rows: ResRow[]; paused: Set<string> }) {
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th>Segment</th><th className="num">Emailed</th><th className="num">Reply rate</th><th className="num">Positive</th><th className="num">Bounce</th><th className="num" title="People emailed per positive reply">Contacts per lead</th><th /></tr></thead>
      <tbody>{rows.map((r) => <tr key={r.key}>
        <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><b className="small">{r.name}</b>{paused.has(r.key) && <span className="tag bad" title="Paused for a broken contacts-per-lead; undo on its card">paused</span>}</span></td>
        <td className="num">{fmt(r.sent)}</td><td className="num">{pc(r.reply_rate)}</td><td className="num">{pc(r.positive_rate)}</td>
        <td className={`num ${r.bounce_rate > LIMB.bounce ? "bad" : ""}`}>{pc(r.bounce_rate)}</td><td className="num"><Pcpl v={r.per_lead} sent={r.sent} /></td>
        <td className="num">{r.per_lead !== null && r.per_lead < LIM.good && !paused.has(r.key) && <FindMore refKey={r.key} />}</td></tr>)}</tbody>
    </table></div>
  );
}

function CampaignResults({ rows }: { rows: RCamp[] }) {
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th>Campaign</th><th className="num">Emailed</th><th className="num">Reply rate</th><th className="num">Positive</th><th className="num">Bounce</th><th className="num">Contacts per lead</th><th title="What to expect from your offer and market scores">Expected</th></tr></thead>
      <tbody>{rows.flatMap((c) => [
        <tr key={c.key}><td><b className="small">{c.name}</b></td><td className="num">{fmt(c.sent)}</td><td className="num">{pc(c.reply_rate)}</td><td className="num">{pc(c.positive_rate)}</td><td className={`num ${c.bounce_rate > LIMB.bounce ? "bad" : ""}`}>{pc(c.bounce_rate)}</td><td className="num"><Pcpl v={c.per_lead} sent={c.sent} /></td><td className="small dim">{c.bracket ?? "–"}</td></tr>,
        ...c.variants.map((v) => <tr key={c.key + v.key}><td className="small dim" style={{ paddingLeft: 28 }}>Variant {v.name}</td><td className="num small">{fmt(v.sent)}</td><td className="num small">{pc(v.reply_rate)}</td><td className="num small">{pc(v.positive_rate)}</td><td className="num small">{pc(v.bounce_rate)}</td><td className="num small">{v.per_lead ? `1 per ${fmt(v.per_lead)}` : "–"}</td><td /></tr>),
      ])}</tbody>
    </table></div>
  );
}

/** Eight weeks: sent as bars, replied as the darker part of each bar. Drawn to one scale; labels name real values. */
function WeekChart({ weeks }: { weeks: RRes[] }) {
  const W = 1100, H = 200, pad = { l: 36, r: 12, t: 12, b: 28 };
  const max = Math.max(1, ...weeks.map((w) => w.sent));
  const top = Math.ceil(max / 10) * 10 || 10;  // a multiple of 10, so the middle tick is a whole number
  const bw = (W - pad.l - pad.r) / weeks.length;
  const y = (v: number) => pad.t + (H - pad.t - pad.b) * (1 - v / top);
  return (
    <svg viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label="Messages sent and replied by week" className="ob-chart">
      {[0, Math.round(top / 2), top].map((v) => <g key={v}><line x1={pad.l} x2={W - pad.r} y1={y(v)} y2={y(v)} stroke="var(--n150)" /><text x={pad.l - 8} y={y(v) + 4} textAnchor="end" fontSize={11} fill="var(--n400)">{v}</text></g>)}
      {weeks.map((w, i) => { const x = pad.l + i * bw + bw * 0.25, wd = bw * 0.5; return (
        <g key={w.key}><title>{`Week of ${day(w.key)}: ${w.sent} emailed, ${w.replied} replied, ${w.positive} positive`}</title>
          {w.sent > 0 && <rect x={x} y={y(w.sent)} width={wd} height={y(0) - y(w.sent)} rx={3} fill="var(--acc-bg, #e8eafd)" />}
          {w.replied > 0 && <rect x={x} y={y(w.replied)} width={wd} height={y(0) - y(w.replied)} rx={3} fill="var(--acc)" />}
          <text x={x + wd / 2} y={H - 8} textAnchor="middle" fontSize={11} fill="var(--n400)">{day(w.key)}</text>
        </g>); })}
    </svg>
  );
}

// ---- Settings ------------------------------------------------------------------------------------------------------
// Settings: Ideal customer links to Company › Ideal customer; AI context and Trash live here; Connections, Sending and
// ABM have their own pages, so their old tab links go there.
const MOVED: Record<string, string> = { connections: "/outbound/connections", sending: "/outbound/sending", abm: "/abm/settings" };
export function OutboundSettings() {
  const params = useSearchParams();
  const router = useRouter();
  const want = params.get("tab") ?? "icp";
  const [tab, setTab] = useState(want === "email" ? "email" : want === "advanced" ? "alerts" : want);
  useEffect(() => { const to = MOVED[want]; if (to) router.replace(to); }, [want, router]);
  const { d, load } = useSetup();
  // The operator view is for our team only, never in a customer's Settings.
  const staff = !!useCredits()?.staff;
  const tabs: [string, string][] = [["icp", "ICP"], ["offer", "Your offer"], ["context", "AI context"], ["lists", "Lists"], ["email", "Email finding"], ["alerts", "Alerts"], ["api", "API keys"], ["trash", "Trash"]];
  if (MOVED[want]) return <Loading />;
  return (
    <div>
      <PageHeader title="Settings" sub={d ? `${Object.values(d.connections).filter(Boolean).length} tools connected · ${d.lists.customers} customers` : undefined} />
      <div className="chips" style={{ marginBottom: 24 }}>{tabs.map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => { setTab(k); router.replace(`/outbound/settings?tab=${k}`, { scroll: false }); }}>{l}</button>)}</div>
      {!d ? <Loading /> : tab === "icp" ? <IcpCards />
        : tab === "context" ? <Icps embedded />
        : tab === "trash" ? <TrashPage embedded />
        : tab === "api" ? <ApiKeys />
        : tab === "offer" ? <YourOffer />
        : tab === "email" ? <DataProviders />
        : tab === "lists" ? <Lists lists={d.lists} onChange={load} />
        : <div className="col" style={{ gap: 24 }}><AlertLimits saved={(d.setup as any)?.diag_limits} autoPause={(d.setup as any)?.pcpl_auto_pause} />
          <ShareSources on={(d.setup as any)?.share_sources !== false} />
          <List>
            <Row href="/outbound/find" icon={<Glyph icon="layers" tint="var(--n500)" />} title="All tables" meta="Every table, including play runs" right={<Icon name="chevron" size={14} />} />
            <Row href="/outbound/agents" icon={<Glyph icon="layers" tint="var(--n500)" />} title="Saved columns" meta="AI columns and recipes you reuse; add them from a table's Add column › Saved" right={<Icon name="chevron" size={14} />} />
            <Row href="/outbound/setup" icon={<Glyph icon="history" tint="var(--n500)" />} title="Run setup again" right={<Icon name="chevron" size={14} />} />
            {staff && <Row href="/outbound/operator" icon={<Glyph icon="terminal" tint="var(--n500)" />} title="Operator view" meta="GTM Engineers team only" right={<Icon name="chevron" size={14} />} />}
          </List></div>}
    </div>
  );
}

function CopyButton({ text, label }: { text: string; label: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" onClick={() => { navigator.clipboard.writeText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }).catch(() => {}); }}>{done ? "Copied" : label}</button>;
}

// ---- One account or person ---------------------------------------------------------------------------------------
/** Field names as people read them on a record. */
const FIELD: Record<string, string> = { route: "Timing", last_play: "Last play", last_play_at: "Last play date", about: "What they sell", hiring: "Hiring for", first_line: "First line", email_status: "Email", employees: "Employees", new_domain: "New company website", job: "New job" };
const HIDE_ALWAYS = ["company", "domain", "full_name", "email", "title", "list", "customer", "dnc", "never_contact", "fit", "fit_score", "email_sources"];
export function RecordView({ id, kind }: { id: string; kind: "company" | "person" }) {
  const [d, setD] = useState<any>(null);
  const [picking, setPicking] = useState(false);
  const [more, setMore] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => { fetch(`/api/outbound/records/${id}`, { cache: "no-store" }).then((r) => r.json()).then(setD); }, [id]);
  useEffect(() => { if (!more) return; const off = () => setMore(false); addEventListener("click", off); return () => removeEventListener("click", off); }, [more]);
  if (!d) return <Loading />;
  if (d.error) return <Empty icon="search" title="Not found" action={<Link className="btn" href={kind === "company" ? "/outbound/accounts" : "/outbound/people"}>Back</Link>} />;
  const r = d.record, a = r.attrs ?? {};
  // A company shows company facts only; person fields (email checks, LinkedIn) belong on the person. ABM's
  // bookkeeping (abm_*) stays on ABM's pages.
  const hide = new Set([...HIDE_ALWAYS, ...(kind === "company" ? ["linkedin", "first_line", "email_status"] : [])]);
  // A date-only value ("2026-10-30") is a day, not midnight in some time zone.
  const fmt = (k: string, v: unknown) => (k === "email_status" ? (v === "verified" ? "Verified" : v === "risky" ? "May bounce" : String(v)) : k.endsWith("_at") ? (/^\d{4}-\d{2}-\d{2}$/.test(String(v)) ? day(String(v)) : when(String(v))) : dates(String(v)));
  const facts = Object.entries(a).filter(([k, v]) => !hide.has(k) && !k.startsWith("abm_") && v !== null && v !== "");
  const sub = kind === "company" ? <>{a.domain ?? r.key}</> : <>{a.title}{(d.company || a.company) && " · "}{d.company ? <Link href={`/outbound/accounts/${d.company.id}`}>{d.company.name}</Link> : a.company}</>;
  // Fit as one pill: "Keep · 80".
  const fitWord = a.fit ? String(a.fit).replace(/^./, (c) => c.toUpperCase()) : null;
  const fitNum = a.fit_score !== undefined && a.fit_score !== null && a.fit_score !== "" ? Math.round(Number(a.fit_score) * (Number(a.fit_score) <= 1 ? 100 : 1)) : null;
  const fitTone = /keep|good|strong/i.test(a.fit ?? "") ? "good" : /drop|poor|bad/i.test(a.fit ?? "") ? "bad" : "warn";
  // The timeline grouped: "Found by Hiring-signal outbound (2 runs) · Nov 14", sends and replies as their own events.
  const groups: { what: string; n: number; at: string; detail?: string }[] = [];
  for (const t of d.timeline as { at: string; what: string; detail?: string | null }[]) {
    const play = String(t.what).match(/^In “(.+)”$/);
    const what = play ? `Found by ${play[1]}` : t.what;
    const g = play ? groups.find((x) => x.what === what) : null;
    if (g) g.n++; else groups.push({ what, n: 1, at: t.at, detail: t.detail ?? undefined });
  }
  return (
    <div>
      <PageHeader back={kind === "company" ? ["/outbound/accounts", "Accounts"] : ["/outbound/people", "People"]} icon={<Glyph icon={kind === "company" ? "building" : "user"} tint={LOOK.tint} size={40} />}
        title={r.name ?? a.company ?? r.key} sub={sub}
        actions={<>
          {fitWord && <Status tone={fitTone as any}>{fitWord}{fitNum !== null ? ` · ${fitNum}` : ""}</Status>}
          {a.customer === "yes" && <Status tone="good">Customer</Status>}{a.dnc === "yes" && <Status tone="bad">Do not contact</Status>}
          {kind === "company"
            ? <><Link className="btn small" href={`/outbound/find/people?domain=${encodeURIComponent(a.domain ?? r.key)}`}>Find people</Link><button className="btn small primary" onClick={() => setPicking(true)}>Send to a play</button>
              <span className="pl-more" onClick={(e) => e.stopPropagation()}><button className="btn small ghost" aria-label="More" onClick={() => setMore(!more)}><Icon name="dots" size={14} /></button>
                {more && <div className="pl-menu" style={{ right: 0, left: "auto", top: 34 }}><Link className="tb-menulink" href={`/outbound/accounts/${id}?view=abm`}>ABM view: buying group, 1:1 program</Link></div>}</span></>
            : <>{a.linkedin && <a className="btn small" href={a.linkedin} target="_blank" rel="noopener noreferrer">Open LinkedIn</a>}{a.email && <CopyButton text={a.email} label="Copy email" />}<button className="btn small primary" onClick={() => setPicking(true)}>Send to a play</button></>}
        </>} />
      {msg && <div className="ob-msg"><Icon name="check" size={14} />{msg}</div>}
      {kind === "company" && (
        <Section title={<>People <span className="dim" style={{ fontWeight: 400 }}>{d.people.length || ""}</span></>}>
          {d.people.length ? <List>{d.people.map((p: any) => <Row key={p.id} href={`/outbound/people/${p.id}`} icon={<span className="ob-av">{initials(p.name ?? "?")}</span>} title={p.name} meta={p.attrs?.title} right={<span className="small dim">{p.attrs?.email}</span>} />)}</List> : <Empty icon="users" title="No one found yet" />}
        </Section>
      )}
      <div className="grid2 ob-pair">
        <Section title="Details">
          {facts.length ? <div className="tcard"><table className="dt"><tbody>{facts.map(([k, v]) => <tr key={k}><td className="dim">{FIELD[k] ?? k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase())}</td><td className="wrap" style={{ textAlign: "right" }}>{fmt(k, v)}</td></tr>)}</tbody></table></div> : <Empty icon="info" title="No details yet" />}
        </Section>
        <Section title="Timeline">
          {groups.length ? <List>{groups.map((t, i) => <Row key={i} title={`${t.what}${t.n > 1 ? ` (${t.n} runs)` : ""}`} meta={<>{day(t.at)}{t.detail && <> · <span title={t.detail}>“{t.detail}”</span></>}</>} />)}</List> : <Empty icon="clock" title="Nothing yet" />}
        </Section>
      </div>
      {picking && <PlayPicker kind={kind} record={r} people={d.people ?? []} onClose={() => setPicking(false)} onSent={(m) => { setPicking(false); setMsg(m); }} />}
    </div>
  );
}

/** "Send to a play": the live plays that take this kind of record; one click runs the play on it. */
function PlayPicker({ kind, record, people, onClose, onSent }: { kind: "company" | "person"; record: any; people: any[]; onClose: () => void; onSent: (msg: string) => void }) {
  const [plays, setPlays] = useState<any[] | null>(null); const [busy, setBusy] = useState<string | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch("/api/outbound/plays", { cache: "no-store" }).then((r) => r.json()).then((j) => setPlays((j ?? []).filter((p: any) => p.status === "live" && !p.finder && p.entity === kind))).catch(() => setPlays([])); }, []);
  const a = record.attrs ?? {};
  const rows = kind === "person" ? [{ full_name: record.name ?? a.full_name, title: a.title, company: a.company, domain: a.domain, email: a.email, linkedin: a.linkedin }]
    : [{ company: record.name ?? a.company, domain: a.domain ?? record.key, employees: a.employees, country: a.country }];
  async function go(p: any) {
    setBusy(p.id); setErr(null);
    const { ok, j } = await post(`/api/outbound/plays/${p.id}`, { action: "run", rows });
    setBusy(null); if (!ok) return setErr(j.error);
    onSent(`Sent to ${p.name}. Its messages wait in Review.`);
  }
  return (
    <Modal onClose={onClose}>
      <div className="spread"><h2 style={{ margin: 0 }}>Send to a play</h2><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <span className="small dim">{kind === "company" ? `The play finds the right people at ${record.name ?? "this company"}${people.length ? ` (${people.length} already found)` : ""} and drafts their messages.` : "The play drafts the message; you approve it in Review."}</span>
      {!plays ? <span className="small dim">Loading…</span> : !plays.length ? <Empty icon="zap" title="No live plays" action={<Link className="btn" href="/outbound/plays">Open Plays</Link>} />
        : <List>{plays.map((p) => <Row key={p.id} title={p.name} meta={p.trigger_label} right={<button className="btn small" disabled={!!busy} onClick={() => go(p)}>{busy === p.id ? "Sending…" : "Send"}</button>} />)}</List>}
      {err && <ErrorLine>{err}</ErrorLine>}
    </Modal>
  );
}

// ---- Results alerts, editable in Settings -----------------------------------------------------------------------
const ALERT_FIELDS: { k: string; label: string; unit: "%" | "h" | "n" | "d"; hint: string }[] = [
  { k: "bounce", label: "Bounces over", unit: "%", hint: "The list or its emails are bad" },
  { k: "fit", label: "People who fit under", unit: "%", hint: "Of the people emailed, how many fit your ICP" },
  { k: "spam_reply", label: "Spam: replies under", unit: "%", hint: "This low usually means the emails land in spam" },
  { k: "low_reply", label: "Replies under", unit: "%", hint: "The list is clean but the email isn't landing" },
  { k: "positive_share", label: "Positive replies under", unit: "%", hint: "Of all replies: they answer but don't want it" },
  { k: "meetings_share", label: "Meetings under", unit: "%", hint: "Of positive replies: follow-up isn't turning interest into meetings" },
  { k: "slow_minutes", label: "Answer replies within", unit: "h", hint: "Slower than this is flagged" },
  { k: "pcpl_good", label: "Contacts per lead: good under", unit: "n", hint: "Scale it" },
  { k: "pcpl_broken", label: "Contacts per lead: rework over", unit: "n", hint: "Rework the offer" },
  { k: "min_contacts", label: "Wait until emailed", unit: "n", hint: "People emailed before anything is flagged" },
  { k: "pcpl_judge", label: "Pause a broken play after", unit: "n", hint: "People emailed before a play or segment over the broken limit is paused" },
  { k: "circle_days", label: "Circle back after", unit: "d", hint: "Same list, new angle: offered this long after a list was sent" },
];
const DEF: Record<string, number> = { min_contacts: 100, bounce: 0.03, fit: 0.5, spam_reply: 0.005, low_reply: 0.01, positive_share: 0.25, meetings_share: 0.3, slow_minutes: 240, pcpl_good: 500, pcpl_broken: 1000, pcpl_judge: 2000, circle_days: 42 };
const toShow = (k: string, v: number) => { const f = ALERT_FIELDS.find((x) => x.k === k)!; return f.unit === "%" ? +(v * 100).toFixed(2) : f.unit === "h" ? +(v / 60).toFixed(1) : v; };
const fromShow = (k: string, v: number) => { const f = ALERT_FIELDS.find((x) => x.k === k)!; return f.unit === "%" ? v / 100 : f.unit === "h" ? v * 60 : v; };
/** Share anonymous source results with other senders (on by default). Off stops adding; others' figures stay. */
function ShareSources({ on: start }: { on: boolean }) {
  const [on, setOn] = useState(start); const [msg, setMsg] = useState("");
  const toggle = async (v: boolean) => { setOn(v); setMsg("Saving…"); const { ok } = await post("/api/outbound/setup", { action: "share_sources", on: v }); setMsg(ok ? "Saved" : "Couldn't save"); if (!ok) setOn(!v); };
  return (
    <div className="card col" style={{ gap: 8 }}>
      <label className="ob-switch small" title="Adds counts only: which public pages you pulled, how many rows, people emailed and leads, and your reply, positive and bounce rates. Never contacts, replies, company names or your offer. Off: we delete yours and stop adding; you still see others' figures">
        <input type="checkbox" checked={on} onChange={(e) => toggle(e.target.checked)} />
        <span>Share anonymous source results</span><span className="tiny dim">{on ? "counts only, no contacts" : "off: you still see others'"}</span>
        <span className="tiny dim" role="status">{msg}</span>
      </label>
    </div>
  );
}
function AlertLimits({ saved, autoPause }: { saved?: Record<string, number> | null; autoPause?: boolean }) {
  const [v, setV] = useState<Record<string, number>>({ ...DEF, ...(saved ?? {}) });
  const [msg, setMsg] = useState("");
  const [pause, setPause] = useState(autoPause !== false);
  const togglePause = async (on: boolean) => { setPause(on); setMsg("Saving…"); const { ok } = await post("/api/outbound/setup", { action: "pcpl_auto_pause", on }); setMsg(ok ? "Saved" : "Couldn't save"); if (!ok) setPause(!on); };
  const save = async (next: Record<string, number> | null) => {
    setMsg("Saving…");
    const { ok, j } = await post("/api/outbound/setup", next ? { action: "diag_limits", limits: next } : { action: "diag_limits", reset: true });
    if (ok) { setV(j.limits); setMsg(next ? "Saved" : "Back to the defaults"); } else setMsg(j.error ?? "Couldn't save");
  };
  const changed = Object.keys(DEF).some((k) => v[k] !== DEF[k]);
  // The four that matter most up front; the rest behind "More thresholds".
  const KEY = ["bounce", "spam_reply", "low_reply", "meetings_share"];
  const [all, setAll] = useState(false);
  const fields = all ? ALERT_FIELDS : ALERT_FIELDS.filter((f) => KEY.includes(f.k));
  return (
    <div className="card col" style={{ gap: 12 }}>
      <div className="spread"><span><b>Results alerts</b> <span className="small dim">when Results and the top bar flag a problem</span></span>
        <span className="row" style={{ gap: 10 }}><span className="small dim" role="status">{msg}</span>{changed && <button className="btn ghost small" onClick={() => save(null)}>Reset to defaults</button>}</span></div>
      <div className="alert-grid">{fields.map((f) => (
        <label key={f.k} className="col" style={{ gap: 4 }} title={f.hint}>
          <span className="small">{f.label}</span>
          <span className="fxgroup" style={{ width: 190 }}><input type="number" min={0} step={f.unit === "%" ? 0.1 : 1} value={toShow(f.k, v[f.k] ?? DEF[f.k]!)} aria-label={f.label} style={{ flex: 1, minWidth: 0, width: "auto" }}
            onChange={(e) => setV({ ...v, [f.k]: fromShow(f.k, Math.max(0, Number(e.target.value) || 0)) })} onBlur={() => save(v)} />
            <span style={{ whiteSpace: "nowrap", borderRight: 0, borderLeft: "1px solid var(--n200)" }}>{f.unit === "%" ? "%" : f.unit === "h" ? "hours" : f.unit === "d" ? "days" : f.k === "pcpl_judge" ? "emailed" : f.k.startsWith("pcpl") ? "contacts" : "emailed"}</span></span>
          <span className="tiny dim">{f.hint}</span>
        </label>))}</div>
      <button className="linkbtn small" style={{ alignSelf: "flex-start" }} aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Fewer thresholds" : `More thresholds (${ALERT_FIELDS.length - KEY.length})`}</button>
      <label className="ob-switch small" title="Over the broken limit after enough people: the play (or segment) stops, with a card saying why and Undo. Off: the card asks first">
        <input type="checkbox" checked={pause} onChange={(e) => togglePause(e.target.checked)} />
        <span>Pause a broken play or segment on its own</span><span className="tiny dim">with Undo on its card</span>
      </label>
    </div>
  );
}
