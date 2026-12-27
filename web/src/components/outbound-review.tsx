"use client";
// Outbound › Review, the second human review: one row per person with Approve and Skip, one "Approve all N", missing
// connections as one banner, and a draft opens in a side panel to edit and send. Drafts still being written can't be
// approved. The campaign plan (the first review) stays above each play's people; ABM's drafts and tasks show here too.
import { everyVisible, sharedJson } from "@/lib/poll";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { post } from "@/components/outbound-agent";
import { Empty, List, PageHeader, Row, Section, Working } from "@/components/ui";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { EmailBadge } from "./outbound-audiences";
import { CampaignPlan, PlanBar, showSender, type Check, type FullEmail, type PlanView } from "@/components/outbound-campaign";
import { useAbmReviewCount } from "@/components/abm-review";
import { LiveAbmReview } from "@/components/abm-live";
import { useMailbox } from "@/components/abm-ui";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { abm, accOf, agoLabel, draftChecks, fill, personOf, useAbm, words, type Draft, type Task } from "@/lib/abm";
import { UsedFacts } from "./used-facts";

type RRow = { row_id: string; company: string; domain?: string; name: string; title: string; email: string; email_status?: string; email_sources?: number; email_chain?: string; first_line: string; why: string; full?: FullEmail | null; in_thread?: string };
/** Drafts of a paused play or segment: one collapsed group each, at the bottom, out of the counts. */
type Held = { kind: "play" | "segment"; key: string; name: string; why: string; n: number; rows: { row_id: string; name: string; company: string }[] };
type Camp = { id: string; name: string; ours?: boolean };
type Group = { table_id: string; play_id: string | null; name: string; at: string; app: string; app_name: string; connected: boolean; native?: boolean; plan?: PlanView | null; campaigns: Camp[]; campaign_id: string | null; rows: RRow[] };
/** One person to review: the newest draft for them, plus older drafts for the same person from earlier runs. */
type Person = RRow & { g: Group; dupes: { g: Group; row_id: string }[] };
type Play = { key: string; name: string; play_id: string | null; at: string; app: string; app_name: string; connected: boolean; native: boolean; plan: PlanView | null; table_id: string; campaigns: Camp[]; people: Person[]; groups: Group[] };
const NEW = "__new";
const OPEN_ABM = ["writing", "waiting_claude", "review"];

/** A person whose full email can't go yet: still being written, or a blocking check. */
const blocked = (x: RRow) => !!x.in_thread || (!!x.full && (x.full.status !== "ready" || x.full.checks.some((c) => c.level === "block")));
const writingFull = (x: RRow) => !!x.full && (x.full.status === "writing" || x.full.status === "on_hold");

/** Groups by play name (runs of the same play merge) and shows each person once, in their newest run. */
function byPlay(groups: Group[]): Play[] {
  const plays = new Map<string, Play>();
  const people = new Map<string, Person>();
  for (const g of [...groups].sort((a, b) => b.at.localeCompare(a.at))) {
    const p = plays.get(g.name) ?? { key: g.name, name: g.name, play_id: g.play_id, at: g.at, app: g.app, app_name: g.app_name, connected: g.connected, native: !!g.native, plan: g.plan ?? null, table_id: g.table_id, campaigns: g.campaigns, people: [], groups: [] };
    p.groups.push(g);
    for (const r of g.rows) {
      const id = (r.email || `${r.name}|${r.company}`).toLowerCase();
      const seen = people.get(id);
      if (seen) seen.dupes.push({ g, row_id: r.row_id });
      else { const x = { ...r, g, dupes: [] }; people.set(id, x); p.people.push(x); }
    }
    plays.set(g.name, p);
  }
  return [...plays.values()].filter((p) => p.people.length);
}
const initials = (n: string) => n.split(/\s+/).map((x) => x[0]).join("").slice(0, 2).toUpperCase();
const day = (d: string) => new Date(d).toLocaleDateString("en-US", { month: "short", day: "numeric" });
/** Any ISO date inside a sentence becomes "Oct 9". */
const dates = (t: string) => String(t ?? "").replace(/,?\s*posted (\d{4}-\d{2}-\d{2})/g, " · $1").replace(/\b\d{4}-\d{2}-\d{2}(T[\d:.]+Z?)?\b/g, (m) => day(m));
const firstWords = (t: string) => String(t ?? "").split("\n").map((x) => x.trim()).filter(Boolean).filter((x) => !/^(hi|hey|hello|dear)\b[^.!?]{0,30}[,!]?$/i.test(x)).join(" ");

/** One row on the page and one draft in the side panel, whatever it came from. */
type Item = {
  key: string; kind: "play" | "abm" | "task";
  name: string; sub: string; company: string; domain?: string;
  why: string; when?: string;
  subject: string; preview: string;
  state: "ready" | "writing" | "waiting_ai" | "blocked" | "task";
  play?: Play; person?: Person; draft?: Draft; task?: Task;
};

export function Review() {
  const live = isLive();
  const qs = useSearchParams();
  const [d, setD] = useState<{ groups: Group[]; count: number; lists?: { table_id: string; name: string; n: number }[]; held?: Held[]; has_offer?: boolean } | null>(null);
  const [openHeld, setOpenHeld] = useState<string | null>(null);
  const [lines, setLines] = useState<Record<string, string>>({});
  const [camp, setCamp] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [undo, setUndo] = useState<{ ids: string[]; name: string } | null>(null);
  const [startable, setStartable] = useState<{ app: string; id: string; name: string } | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [nextRun, setNextRun] = useState<{ name: string; at: string } | null>(null);
  const p = useAbm(); const box = useMailbox(); const s = useStore();
  const mayAbm = can(s, "abm", "approve");
  const abmN = useAbmReviewCount();

  const load = useCallback(async () => {
    const r = await fetch("/api/outbound/review", { cache: "no-store" });
    const j = await r.json(); setD(j);
    setLines((l) => ({ ...Object.fromEntries(j.groups.flatMap((g: Group) => g.rows.map((x) => [x.row_id, x.first_line]))), ...l }));
    setCamp((c) => ({ ...Object.fromEntries(j.groups.map((g: Group) => [g.name, g.campaign_id ?? g.campaigns[0]?.id ?? (g.native ? NEW : "")])), ...c }));
  }, []);
  useEffect(() => { load(); sharedJson("/api/outbound/summary").then((j: any) => setNextRun(j?.next_run ?? null)).catch(() => {}); }, [load]);
  // While a plan or emails are being written, check again every 2 seconds.
  const writing = !!d?.groups.some((g) => g.plan?.status === "writing" || g.rows.some((r) => r.full?.status === "writing"));
  useEffect(() => { if (!writing) return; return everyVisible(load, 2000); }, [writing, load]);

  // Plays first; a one-off table shows as "Table: …" so it never reads as a play.
  const plays = useMemo(() => (d ? byPlay(d.groups).sort((a, b) => Number(!a.play_id) - Number(!b.play_id)) : []), [d]);
  const abmDrafts = live ? [] : p.drafts.filter((x) => OPEN_ABM.includes(x.state));
  const abmTasks = live ? [] : p.tasks.filter((t) => !t.done);

  const abmItems: Item[] = [
    ...abmDrafts.map((x): Item => {
      const a = accOf(p, x.accountId); const who = personOf(p, x.personId);
      const why = x.programId ? `1:1 program` : p.plays.find((y) => y.id === x.playId)?.name ?? "Your draft";
      const body = fill(x.body);
      return { key: `abm:${x.id}`, kind: "abm", name: who?.name ?? "Someone", sub: [who?.title, a?.name].filter(Boolean).join(", "), company: a?.name ?? "", domain: a?.domain, why, when: agoLabel(x.createdAt),
        subject: x.subject, preview: firstWords(body), draft: x,
        state: x.state === "writing" ? "writing" : x.state === "waiting_claude" ? "waiting_ai" : draftChecks(x).length ? "blocked" : "ready" };
    }),
    ...abmTasks.map((t): Item => {
      const a = accOf(p, t.accountId);
      return { key: `task:${t.id}`, kind: "task", name: t.text, sub: [a?.name, `for ${t.owner ?? a?.owner}`].filter(Boolean).join(" · "), company: a?.name ?? "", domain: a?.domain,
        why: t.programId ? "1:1 program" : p.plays.find((x) => x.id === t.playId)?.name ?? "Task", when: t.due ? `due ${day(t.due)}` : undefined, subject: "", preview: "", state: "task", task: t };
    }),
  ];
  const playItems: Record<string, Item[]> = Object.fromEntries(plays.map((pl) => [pl.key, pl.plan?.status === "draft" ? [] : pl.people.map((x): Item => ({
    key: `row:${x.row_id}`, kind: "play", name: x.name, sub: [x.title, x.company].filter(Boolean).join(", "), company: x.company, domain: x.domain,
    why: dates(x.why), subject: x.full?.subject ? showSender(x.full.subject) : "", preview: x.full?.body ? firstWords(showSender(x.full.body)) : (lines[x.row_id] ?? x.first_line),
    state: writingFull(x) ? "writing" : blocked(x) ? "blocked" : "ready", play: pl, person: x,
  }))]));
  // The side panel walks every draft in page order; tasks aren't drafts.
  const all: Item[] = [...abmItems.filter((x) => x.kind !== "task"), ...plays.flatMap((pl) => playItems[pl.key] ?? [])];
  const canSendPlay = (pl: Play) => pl.connected && !!camp[pl.key] && pl.plan?.status !== "draft";
  const approvable = (x: Item) => x.state === "ready" && (x.kind === "abm" ? !!box && mayAbm : x.kind === "play" ? canSendPlay(x.play!) : false);
  const readyN = all.filter(approvable).length;
  const total = plays.reduce((n, pl) => n + pl.people.length, 0);
  const nPlays = plays.filter((pl) => pl.play_id).length;

  // A link from elsewhere (?d=<abm draft id>) opens that draft.
  useEffect(() => { const k = qs.get("d"); if (k && !open) setOpen(`abm:${k}`); }, [qs]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!open) return; const k = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(null); }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [open]);

  /** Approves the newest draft for each person (one call per run) and skips their older duplicates. */
  async function approvePlay(pl: Play, people: Person[]): Promise<{ text: string | null; err: string | null }> {
    people = people.filter((x) => !blocked(x));
    if (!people.length) return { text: null, err: null };
    let c = pl.campaigns.find((x) => x.id === camp[pl.key]);
    // "New campaign": made in their tool with our settings and steps, paused until they press Start.
    if (camp[pl.key] === NEW) {
      const { ok, j } = await post("/api/outbound/review", { action: "new_campaign", app: pl.groups[0]!.app, name: pl.name });
      if (!ok) return { text: null, err: j.error };
      c = { id: j.id, name: j.name, ours: true };
      setCamp((m) => ({ ...m, [pl.key]: j.id }));
    }
    if (!c) return { text: null, err: "Pick a campaign first" };
    let sent = 0, skippedN = 0, paused = false, app = "", err: string | null = null;
    for (const g of pl.groups) {
      const mine = people.filter((x) => x.g.table_id === g.table_id);
      if (!mine.length) continue;
      const { ok, j } = await post("/api/outbound/review", { action: "approve", table_id: g.table_id, app: g.app, campaign: c, rows: mine.map((x) => ({ row_id: x.row_id, first_line: lines[x.row_id] ?? "" })) });
      if (ok) { sent += j.sent ?? mine.length; skippedN += Object.values(j.skipped ?? {}).reduce((a: number, n) => a + (Number(n) || 0), 0); if (j.campaign_active === false) { paused = true; app = g.app; } } else err = j.error;
    }
    for (const x of people) for (const dup of x.dupes) await post("/api/outbound/review", { action: "skip", row_id: dup.row_id, reason: "Same person, newer draft approved" });
    if (paused && !err) setStartable({ app, id: c.id, name: c.name });
    return { text: `Sent ${sent} to ${pl.app_name} · ${c.name}${skippedN ? ` · ${skippedN} skipped (already emailed, never contact or email no longer valid)` : ""}`, err };
  }
  async function approveItem(x: Item) {
    if (!approvable(x)) return false;
    setBusy(x.key); setMsg(null); setStartable(null);
    if (x.kind === "abm") { abm.approveSend(x.draft!.id, box!.name); setBusy(null); setMsg(`Sent to ${x.name} from your ${box!.name}`); return true; }
    const r = await approvePlay(x.play!, [x.person!]);
    setBusy(null); setMsg(r.err ?? r.text); load(); return !r.err;
  }
  async function approveAll() {
    setBusy("all"); setMsg(null); setStartable(null);
    const out: string[] = []; const errs: string[] = [];
    for (const pl of plays) {
      if (!canSendPlay(pl)) continue;
      const r = await approvePlay(pl, pl.people);
      if (r.text) out.push(r.text); if (r.err) errs.push(r.err);
    }
    let abmSent = 0;
    if (box && mayAbm) for (const x of abmItems) if (x.kind === "abm" && x.state === "ready") { abm.approveSend(x.draft!.id, box.name); abmSent++; }
    if (abmSent) out.push(`Sent ${abmSent} ABM message${abmSent === 1 ? "" : "s"} from your ${box!.name}`);
    setBusy(null); setOpen(null); setMsg(errs[0] ?? (out.join(" · ") || null)); load();
  }
  async function skipItem(x: Item) {
    setBusy(x.key);
    if (x.kind === "abm") { abm.skipDraft(x.draft!.id); setBusy(null); return; }
    const ids = [x.person!.row_id, ...x.person!.dupes.map((y) => y.row_id)];
    for (const id of ids) await post("/api/outbound/review", { action: "skip", row_id: id, reason: "Not this person" });
    setBusy(null); setUndo({ ids, name: x.name }); load();
  }
  async function unskip() {
    if (!undo) return;
    if (undo.ids.length > 1) await post("/api/outbound/review", { action: "unskip_many", row_ids: undo.ids });
    else for (const id of undo.ids) await post("/api/outbound/review", { action: "unskip", row_id: id });
    setUndo(null); load();
  }
  async function startCamp() {
    if (!startable) return;
    setBusy("start");
    const { ok, j } = await post("/api/outbound/review", { action: "start", app: startable.app, campaign_id: startable.id });
    setBusy(null); setMsg(ok ? `Started ${startable.name}` : j.error); setStartable(null);
  }
  async function resumeHeld(h: Held) {
    setBusy(`h:${h.key}`); setMsg(null);
    const { ok, j } = await post("/api/outbound/review", { action: "resume_held", kind: h.kind, key: h.key });
    setBusy(null); setMsg(ok ? `Resumed ${h.name}` : j.error); load();
  }
  async function skipHeld(h: Held) {
    setBusy(`h:${h.key}`); setMsg(null);
    const ids = h.rows.map((x) => x.row_id);
    const { ok, j } = await post("/api/outbound/review", { action: "skip_many", row_ids: ids, reason: h.kind === "play" ? "Paused play" : "Paused segment" });
    setBusy(null); if (!ok) { setMsg(j.error); return; }
    setUndo({ ids, name: `${ids.length} from ${h.name}` }); load();
  }

  if (!d) return <div className="small dim">Loading…</div>;

  // Missing connections, once each, at the top (not on every row).
  const banners: { key: string; text: ReactNode; href: string; label: string }[] = [];
  const offPlay = plays.find((pl) => !pl.connected);
  if (offPlay) banners.push({ key: "seq", text: <><b>Connect {offPlay.app_name} to send</b> · approved messages wait until then</>, href: "/outbound/connections", label: `Connect ${offPlay.app_name}` });
  if (abmItems.some((x) => x.kind === "abm") && !box) banners.push({ key: "mail", text: <><b>Connect Gmail to send</b> · ABM messages go from your own mailbox</>, href: "/connections#gmail", label: "Connect Gmail" });
  const waitingAi = abmItems.filter((x) => x.state === "waiting_ai").length + plays.reduce((n, pl) => n + pl.people.filter((x) => x.full?.status === "on_hold").length, 0);
  if (waitingAi) banners.push({ key: "ai", text: <><b>Connect your AI to write {waitingAi} draft{waitingAi === 1 ? "" : "s"}</b> · your own Claude or ChatGPT writes them</>, href: "/connections#claude", label: "Connect your AI" });

  const cur = open ? all.find((x) => x.key === open) ?? null : null;
  const idx = cur ? all.indexOf(cur) : -1;
  const after = (k: string) => { const i = all.findIndex((x) => x.key === k); return all.slice(i + 1).find((x) => x.state !== "task")?.key ?? all.slice(0, Math.max(0, i)).find((x) => x.state === "ready")?.key ?? null; };

  const sub = total || abmN ? [total ? `${total} message${total > 1 ? "s" : ""} · ${nPlays === plays.length ? `${nPlays} play${nPlays === 1 ? "" : "s"}` : `${plays.length} sources`}` : "", abmN ? `${abmN} from ABM` : ""].filter(Boolean).join(" · ") : "Nothing waiting";

  const row = (x: Item) => {
    const on = cur?.key === x.key;
    return (
      <div key={x.key} className={`rv-row ${on ? "on" : ""} ${x.kind === "task" ? "task" : ""}`}>
        {x.domain ? <Favicon domain={x.domain} name={x.company || x.name} size={28} /> : <span className="ob-av">{initials(x.company || x.name)}</span>}
        <button type="button" className="rv-who" onClick={() => x.kind !== "task" && setOpen(x.key)} disabled={x.kind === "task"}>
          <b>{x.name}</b><span>{x.kind === "task" ? x.sub : x.company}</span>
        </button>
        <span className="rv-why" title={x.why}><Icon name="zap" size={12} /><span>{x.why}{x.when ? ` · ${x.when}` : ""}</span></span>
        <button type="button" className="rv-msg" onClick={() => x.kind !== "task" && setOpen(x.key)} disabled={x.kind === "task"} title={x.kind === "task" ? undefined : "Open the draft"}>
          {x.kind === "task" ? null : x.state === "writing" ? <span className="rv-writing"><Icon name="pen" size={12} />Writing draft…</span>
            : x.state === "waiting_ai" ? <span className="rv-writing"><Icon name="pen" size={12} />Waiting for your AI</span>
            : <><b>{x.subject || (x.kind === "play" ? "First line" : "")}</b><span>{x.preview}</span></>}
        </button>
        <span className="rv-acts">
          {x.kind === "task" ? <>
            {(x.task!.kind === "connect" || x.task!.kind === "linkedin") && <a className="btn ghost small" href={`https://www.linkedin.com/search/results/people/?keywords=${encodeURIComponent(x.company)}`} target="_blank" rel="noreferrer">Open LinkedIn</a>}
            <button className="btn small" onClick={() => abm.doneTask(x.task!.id)}>Mark done</button>
          </> : <>
            <button className="btn small" disabled={!!busy || !approvable(x)} title={approvableWhy(x)} onClick={() => approveItem(x)}><Icon name="check2" size={13} />{busy === x.key ? "Sending…" : "Approve"}</button>
            <button className="btn ghost small" disabled={!!busy} title="Skip this draft (Undo after)" onClick={() => skipItem(x)}>Skip</button>
          </>}
        </span>
      </div>
    );
  };
  function approvableWhy(x: Item): string | undefined {
    if (approvable(x)) return undefined;
    if (x.state === "writing" || x.state === "waiting_ai") return "The draft isn't written yet";
    if (x.state === "blocked") return x.person?.in_thread ? "Already in a reply thread: answer there, or skip this draft" : "Fix the red checks in the draft first";
    if (x.kind === "abm") return !box ? "Connect Gmail to send" : "You can edit here but not send. Ask an owner or admin.";
    if (x.play && !x.play.connected) return `Connect ${x.play.app_name} to send`;
    if (x.play?.plan?.status === "draft") return "Approve the plan first";
    return "Pick a campaign first";
  }

  return (
    <div className={`rv ${cur ? "rv-open" : ""}`}>
      <PageHeader title="Review" sub={sub} actions={readyN > 0 ? <button className={`btn ${cur ? "" : "primary"}`} disabled={!!busy} onClick={approveAll}><Icon name="check2" size={14} />{busy === "all" ? "Sending…" : `Approve all ${readyN}`}</button> : undefined} />
      {banners.map((b) => <div key={b.key} className="rv-banner"><Icon name="mail" size={15} /><span className="grow">{b.text}</span><Link className="btn small" href={b.href}>{b.label}</Link></div>)}
      {msg && <div className="ob-msg"><Icon name="check" size={14} />{msg}{startable && <button className="btn small" style={{ marginLeft: 12 }} disabled={busy === "start"} title={`${startable.name} is paused in your sending tool. Nothing goes out until it starts.`} onClick={startCamp}>{busy === "start" ? "Starting…" : `Start ${startable.name}`}</button>}</div>}
      {undo && <div className="ob-msg"><Icon name="x" size={14} />Skipped {undo.name}<button className="linkbtn" onClick={unskip}>Undo</button></div>}
      {live && <LiveAbmReview />}
      {(d?.lists?.length ?? 0) > 0 && <Section title={<>Ready in your lists <span className="dim" style={{ fontWeight: 400 }}>{d!.lists!.reduce((t, x) => t + x.n, 0)}</span></>}>
        <List>{d!.lists!.map((x) => <Row key={x.table_id} icon={<Icon name="send" size={14} />} title={x.name} meta={`${x.n} ready to send`} href={`/outbound/t/${x.table_id}?review=1`} right={<Link className="btn small" href={`/outbound/t/${x.table_id}?review=1`}>Review &amp; send</Link>} />)}</List>
      </Section>}
      {!plays.length && !abmN && !abmItems.length && !d?.lists?.length && <Empty icon="check2" title="All caught up" text={nextRun ? `Next run ${new Date(nextRun.at).toLocaleString("en-US", { weekday: "short", hour: "numeric", minute: "2-digit" })} · ${nextRun.name}. New messages land here before they're sent.` : "New messages land here before they're sent."} action={<Link className="btn" href="/outbound/find/people">Find people</Link>} />}
      {abmItems.length > 0 && (
        <Section title={<>ABM <span className="dim" style={{ fontWeight: 400 }}>{abmItems.length}</span></>} action={<span className="small dim" title="Sent from each account owner's own mailbox">Sends from your mailbox</span>}>
          <div className="rv-list">{abmItems.map(row)}</div>
        </Section>
      )}
      {plays.map((pl) => { const plan = pl.plan; const full = plan?.status === "approved"; const ourCamp = pl.campaigns.find((x) => x.id === camp[pl.key]); return (
        <Section key={pl.key} title={<span className="row ob-rvhead" style={{ gap: 8 }} title={pl.name}>{pl.play_id ? <Link href={`/outbound/plays/${pl.play_id}`}>{pl.name}</Link> : <span><span className="dim" style={{ fontWeight: 400 }}>Table: </span>{pl.name}</span>}<span className="dim" style={{ fontWeight: 400 }}>{pl.people.length}</span></span>}
          action={pl.connected ? (
            <span className="row" style={{ gap: 8 }}>
              <span className="small dim" title={`Approved messages go to this ${pl.app_name} campaign`}>Sends to {pl.app_name}</span>
              <select className="input ob-select" aria-label="Campaign" title={full && ourCamp && !ourCamp.ours ? "This campaign uses its own steps in your sending tool, not these emails. Pick New campaign to send them as written" : undefined} value={camp[pl.key] ?? ""} onChange={(e) => setCamp({ ...camp, [pl.key]: e.target.value })}>
                {!camp[pl.key] && <option value="">Pick a campaign</option>}
                {pl.campaigns.map((c) => <option key={c.id} value={c.id}>{c.name}{full && !c.ours ? " (its own steps)" : ""}</option>)}
                {pl.native && <option value={NEW}>+ New campaign</option>}
              </select>
            </span>
          ) : undefined}>
          {pl.play_id && <PlanBar plan={plan} tableId={pl.table_id} hasOffer={!!d.has_offer} onChange={load} />}
          {plan?.status === "draft" && <CampaignPlan plan={plan} onChange={load} />}
          {full && <div className="small dim" style={{ marginBottom: 8 }} title={plan!.thesis}>Plan approved · {plan!.variants.filter((v) => v.status === "on").map((v) => `${v.key} ${v.framework_name.split(" + ")[0]}`).join(" · ")}</div>}
          {plan?.status === "draft" ? <div className="small dim">{pl.people.length} people get their full email once you approve the plan</div> : <div className="rv-list">{(playItems[pl.key] ?? []).map(row)}</div>}
        </Section>
      ); })}
      {(d.held ?? []).map((h) => { const k = `${h.kind}:${h.key}`; const isOpen = openHeld === k; return (
        <Section key={k} title={<span className="row ob-rvhead" style={{ gap: 8 }} title={h.why}><button className="linkbtn" aria-expanded={isOpen} title={isOpen ? "Hide" : "Show who"} onClick={() => setOpenHeld(isOpen ? null : k)}><Icon name={isOpen ? "down" : "chevron"} size={14} /></button><span>{h.name}</span><span className="dim" style={{ fontWeight: 400 }}>Paused {h.kind} · {h.n} held</span></span>}
          action={<span className="row" style={{ gap: 8 }}>
            <button className="btn ghost small" disabled={!!busy} title="Skip these drafts (Undo after)" onClick={() => skipHeld(h)}>Skip these</button>
            <button className="btn small" disabled={!!busy} title={`Undo the pause · ${h.why}`} onClick={() => resumeHeld(h)}>{busy === `h:${h.key}` ? "Working…" : `Resume the ${h.kind}`}</button>
          </span>}>
          {isOpen && <div className="rv-list">{h.rows.map((x) => <div key={x.row_id} className="rv-row task"><span className="ob-av">{initials(x.name || "?")}</span><span className="rv-who"><b>{x.name}</b><span>{x.company}</span></span></div>)}</div>}
        </Section>); })}
      {cur && <Drawer key={cur.key} x={cur} n={idx + 1} of={all.length} busy={busy} box={box?.name ?? null} mayAbm={mayAbm} campName={cur.play ? (camp[cur.play.key] === NEW ? "New campaign" : cur.play.campaigns.find((c) => c.id === camp[cur.play!.key])?.name ?? null) : null}
        camps={cur.play ? cur.play.campaigns : []} camp={cur.play ? camp[cur.play.key] ?? "" : ""} onCamp={(v) => cur.play && setCamp({ ...camp, [cur.play.key]: v })}
        line={cur.person ? lines[cur.person.row_id] ?? "" : ""} onLine={(v) => cur.person && setLines({ ...lines, [cur.person.row_id]: v })}
        canApprove={approvable(cur)} why={approvableWhy(cur)} onClose={() => setOpen(null)} onNext={() => setOpen(after(cur.key))} onSaved={load}
        onSkip={async () => { const nx = after(cur.key); await skipItem(cur); setOpen(nx); }}
        onApprove={async () => { const nx = after(cur.key); if (await approveItem(cur)) setOpen(nx); }} />}
    </div>
  );
}

/** The draft in a side panel: who it sends as, the subject and message to edit, Skip / Next / Approve and send. */
function Drawer({ x, n, of, busy, box, mayAbm, campName, camps, camp, onCamp, line, onLine, canApprove, why, onClose, onNext, onSkip, onApprove, onSaved }: {
  x: Item; n: number; of: number; busy: string | null; box: string | null; mayAbm: boolean; campName: string | null; camps: Camp[]; camp: string; onCamp: (v: string) => void;
  line: string; onLine: (v: string) => void; canApprove: boolean; why?: string; onClose: () => void; onNext: () => void; onSkip: () => void; onApprove: () => void; onSaved: () => void;
}) {
  const p = useAbm();
  const [changing, setChanging] = useState(false);
  const full = x.person?.full ?? null;
  const [em, setEm] = useState({ subject: full?.subject ?? "", body: full?.body ?? "", followup: full?.followup ?? "" });
  const [checks, setChecks] = useState<Check[]>(full?.checks ?? []);
  const [saving, setSaving] = useState(false); const [err, setErr] = useState<string | null>(null);
  const dirty = !!full && (em.subject !== (full.subject ?? "") || em.body !== (full.body ?? "") || em.followup !== (full.followup ?? ""));
  const a = x.draft ? accOf(p, x.draft.accountId) : null;
  const abmChecks = x.draft && x.draft.state === "review" ? draftChecks(x.draft) : [];
  const body = x.draft ? fill(x.draft.body) : full ? em.body : line;
  const nWords = words(body);
  async function save(): Promise<boolean> {
    if (!dirty || !x.person) return true;
    setSaving(true); setErr(null);
    const { ok, j } = await post("/api/outbound/review", { action: "email_save", row_id: x.person.row_id, email: em });
    setSaving(false);
    if (!ok) { setErr(j.error); return false; }
    setChecks(j.checks ?? []); onSaved();
    return !(j.checks ?? []).some((c: Check) => c.level === "block");
  }
  const sender = x.kind === "abm" ? a?.owner ?? "you" : campName ? `${x.play!.app_name} · ${campName}` : x.play!.app_name;
  const notReady = x.state === "writing" || x.state === "waiting_ai";
  return (
    <aside className="rv-drawer" role="dialog" aria-label={`Draft to ${x.name}`}>
      <header className="rv-dhead">
        {x.domain ? <Favicon domain={x.domain} name={x.company || x.name} size={32} /> : <span className="ob-av">{initials(x.company || x.name)}</span>}
        <div className="rv-dwho"><b>{x.name}</b><span>{x.sub}</span></div>
        <span className="small dim" style={{ whiteSpace: "nowrap" }}>{n} of {of}</span>
        <button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button>
      </header>
      <div className="rv-dmeta">
        <span className="row" style={{ gap: 6, minWidth: 0 }}><Icon name="mail" size={13} />Sends as <b>{sender}</b>
          {!changing && (x.kind === "abm" ? (p.settings.owners?.length ?? 0) > 1 : camps.length > 0 || x.play?.native) && <><span className="dim">·</span><button className="linkbtn small" onClick={() => setChanging(true)}>Change</button></>}</span>
        <span className="rv-why" title={x.why}><Icon name="zap" size={12} /><span>{x.why}{x.when ? ` · ${x.when}` : ""}</span></span>
      </div>
      {changing && (x.kind === "abm" && a
        ? <select className="input" aria-label="Sends as" value={a.owner} onChange={(e) => { abm.setOwner([a.id], e.target.value); setChanging(false); }}>{p.settings.owners.map((o) => <option key={o} value={o}>{o}</option>)}</select>
        : <select className="input" aria-label="Campaign" value={camp} onChange={(e) => { onCamp(e.target.value); setChanging(false); }}>{!camp && <option value="">Pick a campaign</option>}{camps.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}{x.play?.native && <option value={NEW}>+ New campaign</option>}</select>)}
      <div className="rv-dbody">
        {notReady ? <Working>{x.state === "writing" ? "Writing draft…" : "Waiting for your AI to write it"}</Working>
          : x.draft ? <>
            <label className="rv-lab">Subject<input className="input" value={x.draft.subject} onChange={(e) => abm.editDraft(x.draft!.id, { subject: e.target.value })} /></label>
            <label className="rv-lab grow">Message<textarea className="input" value={body} onChange={(e) => abm.editDraft(x.draft!.id, { body: e.target.value })} /></label>
            <span className="tiny dim">{nWords} words</span>
            {abmChecks.map((c) => <div key={c} className="flag red small"><span>{c}</span>{c.includes("Brain") && <Link className="btn small" href="/company/brain">Open Brain</Link>}</div>)}
          </> : full ? <>
            <label className="rv-lab">Subject<input className="input" value={em.subject} onChange={(e) => setEm({ ...em, subject: e.target.value })} /></label>
            <label className="rv-lab grow">Message<textarea className="input" value={em.body} onChange={(e) => setEm({ ...em, body: e.target.value })} /></label>
            <label className="rv-lab">Follow-up <span className="tiny dim">3 days later, same thread</span><textarea className="input" rows={3} value={em.followup} onChange={(e) => setEm({ ...em, followup: e.target.value })} /></label>
            <span className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}><span className="dim">{nWords} words{full.edited || dirty ? " · edited" : ""}</span>{checks.map((c, i) => <span key={i} className={`tag ${c.level === "block" ? "bad" : "warn"}`} title={c.text}>{c.text}</span>)}</span>
            <UsedFacts ids={full.facts} />
          </> : <>
            <label className="rv-lab grow" title={`The rest of the email comes from your ${x.play?.app_name ?? "sending tool"} campaign`}>First line<textarea className="input" value={line} onChange={(e) => onLine(e.target.value)} /></label>
            <span className="tiny dim">{nWords} words · the rest comes from your {x.play?.app_name ?? "sending tool"} campaign</span>
          </>}
        {x.person?.email && <span className="row tiny" style={{ gap: 8 }}><span className="dim">To {x.person.email}</span><EmailBadge s={x.person.email_status} n={x.person.email_sources} chain={x.person.email_chain} /></span>}
        {x.person?.in_thread && <Link className="tag warn tiny" style={{ alignSelf: "flex-start" }} href={x.person.in_thread}>Already in a reply thread</Link>}
        {err && <span className="small bad">{err}</span>}
      </div>
      <footer className="rv-dfoot">
        <button className="btn ghost" disabled={!!busy} onClick={onSkip}><Icon name="x" size={13} />Skip</button>
        <span className="grow" />
        <button className="btn" onClick={onNext}><Icon name="chevron" size={13} />Next</button>
        {x.kind === "abm" && !box ? <Link className="btn primary" href="/connections#gmail">Connect Gmail</Link>
          : <button className="btn primary" disabled={!!busy || saving || !canApprove || (x.kind === "abm" && !mayAbm)} title={why} onClick={async () => { if (await save()) onApprove(); }}><Icon name="send" size={13} />{busy === x.key || saving ? "Sending…" : "Approve and send"}</button>}
      </footer>
    </aside>
  );
}
