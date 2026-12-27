"use client";
import { t, tn, tx } from "@/lib/i18n";
// Outbound's drafts, sending, replies, meetings and results on a real company's own data, in the new look. Same server routes as the old screens: Review = app/outbound/review (GET/POST /api/outbound/review: skip,
// approve the campaign plan, approve and send a play's drafts to its campaign); a one-off list's ready rows = the table's
// send review (GET/POST /api/outbound/send); Replies = app/outbound/inbox (GET/POST /api/outbound/inbox); Sending =
// the sending tool (GET/POST /api/outbound/sender, Smartlead through Connections); Meetings = GET/POST
// /api/outbound/bookings; Results = GET /api/outbound/results (shown only once the sending tool reports real events).
// A person reviews every draft: nothing goes out until its Send button is pressed, and only to a connected sending tool.
// Only for a signed-in company (live-resolve.tsx).
import { RiCalendarLine, RiChatSmile2Line, RiMailSendLine, RiPulseLine } from "@remixicon/react";
import { useMemo, useState } from "react";
import { ConfirmButton, DataTable, EmptyState, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { area, day, input, Loading, Note, nf, pct, plural, Problem, send, showSender, useGet, when } from "./live-bits";

/* ================================================================ sending, shared */

type Camp = { id: string; name: string };
type App = { app: string; name: string; campaigns: Camp[]; error?: string; kind?: string };
type Draft = { row_id: string; name: string; title?: string; company: string; email?: string; email_status?: string; first_line: string; in_thread?: string; full?: { subject?: string; body?: string } | null; why?: string | null };

/** No sending tool: say so, and the two ways to connect one. */
function NoSender() {
  const { openArtifact } = useFrame();
  return (
    <Warn>
      <span className="flex flex-wrap items-center gap-2">
        <span className="min-w-0 flex-1">{t("No sending tool connected · nothing can go out yet.")}</span>
        <Primary label={t("Connect Instantly")} variant="secondary" compact onClick={() => openArtifact("sending")} />
        <Primary label={t("Open Connections")} variant="ghost" onClick={() => openArtifact("connections")} />
      </span>
    </Warn>
  );
}

/** Drafts to read before sending: skip any, edit the first line, then send the rest to a campaign. */
function DraftRows({ rows, lines, setLine, skipped, onSkip }: { rows: Draft[]; lines: Record<string, string>; setLine: (id: string, v: string) => void; skipped: Set<string>; onSkip: (r: Draft) => void }) {
  return (
    <>
      {rows.map((r) => {
        const off = skipped.has(r.row_id);
        return (
          <div key={r.row_id} className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span className="flex min-w-[10rem] flex-1 flex-col">
                <span className={`text-body-regular ${off ? "text-text-tertiary line-through" : "text-text-primary"}`}>{r.name || r.email}{r.title ? ` · ${r.title}` : ""}</span>
                <span className="text-body-2-regular text-text-tertiary">{[r.company, r.email, r.email_status && r.email_status !== "verified" ? tx(r.email_status) : ""].filter(Boolean).join(" · ")}</span>
              </span>
              {r.in_thread ? <Status size="sm" tone="amber">{t("In a reply thread")}</Status> : <Primary label={off ? t("Undo skip") : t("Skip")} variant="ghost" onClick={() => onSkip(r)} />}
            </div>
            {!off && (r.full?.body ? (
              <div className="rounded-xl bg-background-primary-default px-3 py-2">
                {r.full.subject && <p className="text-body-2-medium text-text-primary">{showSender(r.full.subject)}</p>}
                <p className="whitespace-pre-wrap text-body-2-regular text-text-secondary">{showSender(r.full.body)}</p>
              </div>
            ) : <textarea aria-label={t("First line for {name}", { name: r.name })} className={area} value={lines[r.row_id] ?? r.first_line} onChange={(e) => setLine(r.row_id, e.target.value)} placeholder={t("First line (not written yet)")} />)}
            {!off && r.why && <span className="text-body-2-regular text-text-tertiary">{tx(r.why)}</span>}
          </div>
        );
      })}
    </>
  );
}

/** The campaign picker and the Send button (the old review's approve). */
function SendBar({ apps, campaignId, count, busy, onSend, quiet }: { apps: App[]; campaignId?: string | null; count: number; busy: boolean; onSend: (app: string, c: Camp) => void; /** Not the panel's first send: secondary, so one blue per panel. */ quiet?: boolean }) {
  const opts = apps.flatMap((a) => a.campaigns.map((c) => ({ key: `${a.app}|${c.id}`, app: a, c })));
  const [pick, setPick] = useState(() => opts.find((o) => o.c.id === campaignId)?.key ?? opts[0]?.key ?? "");
  const o = opts.find((x) => x.key === pick);
  if (!apps.length) return <NoSender />;
  if (!opts.length) return <Warn>{apps.find((a) => a.error)?.error ?? t("No campaigns in {value} yet · make one there, then come back.", { value: apps.map((a) => a.name).join(" or ") })}</Warn>;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <select aria-label={t("Campaign")} className={`${input} min-w-[14rem]`} value={pick} onChange={(e) => setPick(e.target.value)}>
        {opts.map((x) => <option key={x.key} value={x.key}>{x.app.name} · {x.c.name}</option>)}
      </select>
      <Primary busy={!!busy} label={busy ? t("Sending…") : t("Send {value} to {value2}", { value: tn(count, "{count} email", "{count} emails"), value2: o?.app.name ?? t("your tool") })} variant={quiet ? "secondary" : "primary"} disabled={busy || !count || !o} onClick={() => o && onSend(o.app.app, o.c)} />
    </div>
  );
}

/* ================================================================ Review (drafts) */

type Group_ = { table_id: string; play_id: string; name: string; at: string; app: string; app_name: string; connected: boolean; campaigns: Camp[]; campaign_id: string | null; plan: { id: string; status: string; name?: string; error?: string | null } | null; rows: Draft[] };
type Review = { groups: Group_[]; count: number; lists: { table_id: string; name: string; n: number }[]; held: { kind: string; key: string; name: string; why: string; can_undo: boolean; n: number }[] };

function PlayDrafts({ g, reload, quiet }: { g: Group_; reload: () => Promise<void>; quiet?: boolean }) {
  const { openArtifact } = useFrame();
  const [lines, setLines] = useState<Record<string, string>>({});
  const [skipped, setSkipped] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState(""); const [sent, setSent] = useState("");
  const onSkip = async (r: Draft) => {
    const off = skipped.has(r.row_id); const next = new Set(skipped); if (off) next.delete(r.row_id); else next.add(r.row_id); setSkipped(next);
    const x = await send("/api/outbound/review", { action: off ? "unskip" : "skip", row_id: r.row_id }); if (!x.ok) setProblem(x.error);
  };
  const ready = g.rows.filter((r) => !skipped.has(r.row_id) && !r.in_thread);
  const planWaiting = g.plan && g.plan.status !== "approved";
  const approvePlan = async () => { setBusy(true); setProblem(""); const r = await send("/api/outbound/review", { action: "plan_approve", plan_id: g.plan!.id }); if (!r.ok) setProblem(r.error); setBusy(false); await reload(); };
  const go = async (app: string, c: Camp) => {
    setBusy(true); setProblem("");
    const r = await send("/api/outbound/review", { table_id: g.table_id, app, campaign: c, rows: ready.map((x) => ({ row_id: x.row_id, first_line: lines[x.row_id] ?? x.first_line })) });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    setSent(t("Sent {emails} to {campaign}", { emails: tn(ready.length, "{count} email", "{count} emails"), campaign: c.name })); await reload();
  };
  return (
    <Group title={<span className="tabular-nums">{g.name} · {tn(g.rows.length, "{count} draft", "{count} drafts")}</span>}> {/* not-a-count: counts the rows this panel shows */}
      {planWaiting && <Row label={t("Campaign plan waiting for you")} sub={g.plan?.error ?? t("Approve it and your AI writes each email")}><span className="flex gap-1"><Primary label={t("Edit plan")} variant="ghost" onClick={() => openArtifact(`campaign:${g.play_id}`)} /><Primary busy={!!busy} label={busy ? t("Approving…") : t("Approve plan")} variant="secondary" compact onClick={() => void approvePlan()} /></span></Row>}
      <DraftRows rows={g.rows} lines={lines} setLine={(id, v) => setLines({ ...lines, [id]: v })} skipped={skipped} onSkip={(r) => void onSkip(r)} />
      <div className="flex flex-col gap-2 py-3 pe-3">
        <Problem text={problem} />
        {sent ? <Note>{sent}</Note> : g.connected
          ? <SendBar apps={[{ app: g.app, name: g.app_name, campaigns: g.campaigns }]} campaignId={g.campaign_id} count={ready.length} busy={busy} quiet={quiet} onSend={(a, c) => void go(a, c)} />
          : <NoSender />}
      </div>
    </Group>
  );
}

/** A one-off list's rows ready to send (the table's own send review). */
function ListDrafts({ tableId, name, reload }: { tableId: string; name: string; reload: () => Promise<void> }) {
  const { d, err, load } = useGet<{ rows: Draft[]; apps: App[] }>(`/api/outbound/send?table_id=${tableId}`);
  const [lines, setLines] = useState<Record<string, string>>({});
  const [skipped, setSkipped] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState(""); const [sent, setSent] = useState("");
  if (!d) return err ? <LoadFailed what={t("the drafts")} onRetry={() => void load()} /> : <Loading />;
  const ready = d.rows.filter((r) => !skipped.has(r.row_id));
  const email = d.apps.filter((a) => a.kind !== "linkedin");
  const go = async (app: string, c: Camp) => {
    setBusy(true); setProblem("");
    const r = await send("/api/outbound/send", { table_id: tableId, app, campaign: c, rows: ready.map((x) => ({ row_id: x.row_id, first_line: lines[x.row_id] ?? x.first_line })) });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    setSent(t("Sent {emails} to {campaign}", { emails: tn(ready.length, "{count} email", "{count} emails"), campaign: c.name })); await reload();
  };
  return (
    <Group title={<span className="tabular-nums">{t("{name} · {value1} ready", { name, value1: tn(d.rows.length, "{count} row", "{count} rows") })}</span>}> {/* not-a-count: counts the rows this panel shows */}
      <DraftRows rows={d.rows} lines={lines} setLine={(id, v) => setLines({ ...lines, [id]: v })} skipped={skipped} onSkip={(r) => { const n = new Set(skipped); if (n.has(r.row_id)) n.delete(r.row_id); else n.add(r.row_id); setSkipped(n); }} />
      <div className="flex flex-col gap-2 py-3 pe-3">
        <Problem text={problem} />
        {sent ? <Note>{sent}</Note> : <SendBar apps={email} count={ready.length} busy={busy} onSend={(a, c) => void go(a, c)} />}
      </div>
    </Group>
  );
}

export function LiveReview() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Review>("/api/outbound/review");
  const [list, setList] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  if (!d) return err ? <LoadFailed what={t("your drafts")} onRetry={() => void load()} /> : <Loading />;
  const resume = async (h: Review["held"][number]) => { setBusy(h.key); await send("/api/outbound/review", { action: "resume_held", kind: h.kind, key: h.key }); setBusy(null); await load(); };
  if (!d.groups.length && !d.lists.length && !d.held.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Drafts")} right={<Primary label={t("Open plays")} variant="secondary" onClick={() => openArtifact("plays")} />} /><EmptyState icon={RiMailSendLine} title={t("No drafts to review")} hint={t("Plays and lists with written emails land here before anything is sent.")} /></div>;
  const shown = list ? d.lists.find((l) => l.table_id === list) : null;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Drafts")} sub={t("{value} waiting for you · nothing sends until you press Send", { value: tn(d.count, "{count} email", "{count} emails") })} />
      {d.groups.map((g, k) => <PlayDrafts key={g.table_id} g={g} reload={load} quiet={k > 0} />)}
      {d.lists.length > 0 && !shown && (
        <Group title={t("Lists with rows ready")}>
          {d.lists.map((l) => <Row key={l.table_id} label={l.name} sub={tn(l.n, "{count} row ready", "{count} rows ready")}><Primary label={t("Review rows")} variant="secondary" compact onClick={() => setList(l.table_id)} /></Row>)}
        </Group>
      )}
      {shown && <><ListDrafts key={shown.table_id} tableId={shown.table_id} name={shown.name} reload={load} /><div><Primary label={t("Back to all drafts")} variant="ghost" onClick={() => setList(null)} /></div></>}
      {d.held.length > 0 && (
        <Group title={t("On hold")}>
          {d.held.map((h) => <Row key={`${h.kind}:${h.key}`} label={`${h.name} · ${tn(h.n, "{count} draft", "{count} drafts")}`} sub={tx(h.why)}>{h.can_undo && <Primary busy={busy === h.key} label={busy === h.key ? t("Resuming…") : t("Resume")} variant="ghost" onClick={() => void resume(h)} />}</Row>)}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ Replies */

type Reply = { id: string; email: string; name: string | null; company: string | null; title?: string | null; subject: string | null; body: string | null; intent: string; reason?: string | null; status: string; draft: string | null; answer?: string | null; received_at: string; snooze_until?: string | null };
type Inbox = { replies: Reply[]; hot: number; intents: Record<string, { label: string; hot: boolean; tone: string }> };
const TONE: Record<string, "good" | "blue" | "amber" | "neutral" | "red"> = { good: "good", acc: "blue", warn: "amber", mute: "neutral", bad: "red" };

function ReplyCard({ r, intents, reload }: { r: Reply; intents: Inbox["intents"]; reload: () => Promise<void> }) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState(r.draft ?? "");
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState("");
  const i = intents[r.intent];
  const act = async (what: string, body: Record<string, unknown>) => { setBusy(what); setProblem(""); const x = await send("/api/outbound/inbox", { id: r.id, ...body }); setBusy(null); if (!x.ok) return setProblem(x.error); await reload(); };
  const week = () => { const d = new Date(Date.now() + 7 * 864e5); return d.toISOString().slice(0, 10); };
  return (
    <div className="flex flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0">
      <button type="button" onClick={() => setOpen(!open)} className="flex cursor-pointer flex-wrap items-center gap-x-3 gap-y-1 text-start">
        <span className="flex min-w-[10rem] flex-1 flex-col">
          <span className="text-body-regular text-text-primary">{r.name || r.email}{r.company ? ` · ${r.company}` : ""}</span>
          <span className="line-clamp-1 text-body-2-regular text-text-tertiary">{r.body?.slice(0, 140)}</span>
        </span>
        <Status size="sm" tone={TONE[i?.tone ?? "mute"] ?? "neutral"}>{tx(i?.label ?? r.intent ?? "")}</Status>
        <span className="text-body-2-regular text-text-tertiary tabular-nums">{r.status === "answered" ? t("Answered") : r.status === "snoozed" ? t("Snoozed to {value}", { value: day(r.snooze_until) }) : when(r.received_at)}</span>
      </button>
      {open && (
        <div className="flex flex-col gap-2">
          {r.subject && <p className="text-body-2-medium text-text-primary">{r.subject}</p>}
          <p className="whitespace-pre-wrap rounded-xl bg-background-primary-default px-3 py-2 text-body-2-regular text-text-secondary">{r.body}</p>
          <Problem text={problem} />
          {r.status === "answered" ? <Note>{t("You answered: {value1}", { value1: r.answer })}</Note> : (
            <>
              <textarea aria-label={t("Your reply")} className={area} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("Write your reply")} />
              <div className="flex flex-wrap items-center gap-2">
                <Primary busy={busy === "send"} label={busy === "send" ? t("Sending…") : t("Send reply")} disabled={!!busy || !text.trim()} onClick={() => void act("send", { action: "send", text })} />
                <Primary busy={busy === "snooze"} label={busy === "snooze" ? t("Snoozing…") : t("Snooze a week")} variant="ghost" onClick={() => void act("snooze", { action: "snooze", until: week() })} />
                <select aria-label={t("Reply type")} className={`${input} max-w-[12rem]`} value={r.intent} onChange={(e) => void act("intent", { action: "intent", intent: e.target.value })}>
                  {Object.entries(intents).map(([k, v]) => <option key={k} value={k}>{tx(v.label)}</option>)}
                </select>
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}

export function LiveReplies() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Inbox>("/api/outbound/inbox");
  const [all, setAll] = useState(false);
  if (!d) return err ? <LoadFailed what={t("replies")} onRetry={() => void load()} /> : <Loading />;
  if (!d.replies.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Replies")} right={<Primary label={t("Open sending")} variant="secondary" onClick={() => openArtifact("sending")} />} /><EmptyState icon={RiChatSmile2Line} title={t("No replies yet")} hint={t("Replies from your sending tool land here with a draft answer.")} /></div>;
  const open = d.replies.filter((r) => r.status === "open");
  const list = all ? d.replies : open.length ? open : d.replies;
  const hotFirst = [...list].sort((a, b) => Number(!!d.intents[b.intent]?.hot) - Number(!!d.intents[a.intent]?.hot));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Replies")} sub={t("{value} · {value2} waiting for an answer", { value: tn(d.replies.length, "{count} reply", "{count} replies"), value2: nf(d.hot) })}
        right={open.length && open.length < d.replies.length ? <Primary label={all ? t("Show open only") : t("Show all replies")} variant="ghost" onClick={() => setAll(!all)} /> : undefined} />
      <Group>{hotFirst.map((r) => <ReplyCard key={r.id} r={r} intents={d.intents} reload={load} />)}</Group>
    </div>
  );
}

/* ================================================================ Sending (the company's own sending tool) */

type Sender = { instantly: { connected: boolean; key?: boolean; mailboxes?: { email?: string; status?: string }[]; campaigns?: Camp[]; error?: string } };

export function LiveSending() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Sender>("/api/outbound/sender");
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState("");
  if (!d) return err ? <LoadFailed what={t("your sending accounts")} onRetry={() => void load()} /> : <Loading />;
  // Connected without the company's own key is the route's stand-in sender (no live data mode): never shown as theirs.
  const i = d.instantly.connected && d.instantly.key === false ? { connected: false } as Sender["instantly"] : d.instantly;
  const connect = async () => { setBusy("connect"); setProblem(""); const r = await send("/api/outbound/sender", { app: "instantly", api_key: key.trim() }); setBusy(null); if (!r.ok) return setProblem(r.error); setKey(""); await load(); };
  const disconnect = async () => { setBusy("off"); setProblem(""); const r = await send("/api/outbound/sender", { action: "disconnect", app: "instantly" }); setBusy(null); if (!r.ok) return setProblem(r.error); await load(); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Sending")} sub={t("Emails go out from your own sending tool, only after you press Send")} right={<Primary label={t("Plan sending")} variant="ghost" onClick={() => openArtifact("ramp")} />} />
      <Problem text={problem} />
      <Group title="Instantly">
        {i.connected ? (
          <>
            <Row label={t("Your Instantly account")} sub={i.error ? tx(i.error) : `${tn(i.mailboxes?.length ?? 0, "{count} mailbox", "{count} mailboxes")} · ${tn(i.campaigns?.length ?? 0, "{count} campaign", "{count} campaigns")}`} value={<Status size="sm" tone={i.error ? "amber" : "good"}>{i.error ? t("Check it") : t("Connected")}</Status>}>
              <ConfirmButton label={busy === "off" ? t("Disconnecting…") : t("Disconnect Instantly")} question={t("Disconnect Instantly?")} yes={t("Disconnect")} disabled={busy === "off"} onConfirm={() => void disconnect()} />
            </Row>
            {(i.mailboxes ?? []).slice(0, 20).map((m, x) => <Row key={m.email ?? x} label={m.email ?? t("Mailbox")} value={m.status ? <span className="text-body-2-regular text-text-tertiary">{m.status}</span> : undefined} />)}
          </>
        ) : (
          <Row label={t("Not connected")} sub={<span title={t("In Instantly: Settings › Integrations › API keys. We never show it again.")}>{t("Paste your Instantly key to send from your mailboxes")}</span>}>
            <span className="flex min-w-[16rem] flex-1 flex-wrap gap-2">
              <input aria-label={t("Instantly key")} placeholder={t("Paste your Instantly key")} type="password" autoComplete="off" className={`${input} min-w-[12rem] flex-1`} value={key} onChange={(e) => setKey(e.target.value)} />
              <Primary busy={busy === "connect"} label={busy === "connect" ? t("Connecting…") : t("Connect Instantly")} variant="secondary" compact disabled={!key.trim() || !!busy} onClick={() => void connect()} />
            </span>
          </Row>
        )}
      </Group>
      <Group title="Smartlead">
        <Row label={t("Connects with its own sign-in")}><Primary label={t("Open Connections")} variant="ghost" onClick={() => openArtifact("connections")} /></Row>
      </Group>
      <div className="flex flex-wrap gap-2"><Primary label={t("Review drafts")} variant="secondary" onClick={() => openArtifact("drafts")} /><Primary label={t("Meetings")} variant="ghost" onClick={() => openArtifact("meetings")} /></div>
    </div>
  );
}

/* ================================================================ Meetings */

type Booking = { id: string; source: string; email: string; name: string | null; starts_at: string; status: string };

export function LiveMeetings() {
  const { d, err, load } = useGet<{ bookings: Booking[]; show_rate: { rate: number | null; showed: number; no_show: number } | null }>("/api/outbound/bookings");
  const [busy, setBusy] = useState<string | null>(null); const [problem, setProblem] = useState("");
  if (!d) return err ? <LoadFailed what={t("meetings")} onRetry={() => void load()} /> : <Loading />;
  const mark = async (b: Booking, showed: boolean) => { setBusy(b.id); setProblem(""); const r = await send("/api/outbound/bookings", { action: "show", id: b.id, showed }); setBusy(null); if (!r.ok) return setProblem(r.error); await load(); };
  const rows = d.bookings.filter((b) => b.email !== "-");
  if (!rows.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Meetings")} /><EmptyState icon={RiCalendarLine} title={t("No meetings yet")} hint={t("Meetings booked from your emails show here with their reminders.")} /></div>;
  const past = (b: Booking) => new Date(b.starts_at).getTime() < Date.now();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Meetings")} sub={`${tn(rows.length, "{count} meeting", "{count} meetings")}${typeof d.show_rate?.rate === "number" ? t(" · {value1} showed", { value1: pct(d.show_rate.rate) }) : ""}`} /> {/* not-a-count: counts the rows this panel shows */}
      <Problem text={problem} />
      <Group>
        {rows.map((b) => (
          <Row key={b.id} label={b.name || b.email} sub={`${when(b.starts_at)} · ${b.email}`} value={<Status size="sm" tone={b.status === "showed" ? "good" : b.status === "no_show" || b.status === "cancelled" ? "amber" : "blue"}>{b.status === "no_show" ? t("No-show") : tx(b.status.replace(/^./, (c) => c.toUpperCase()))}</Status>}>
            {past(b) && b.status === "booked" && <span className="flex gap-1"><Primary busy={busy === b.id} label={busy === b.id ? t("Saving…") : t("Showed")} variant="ghost" onClick={() => void mark(b, true)} /><Primary label={t("No-show")} variant="ghost" onClick={() => void mark(b, false)} /></span>}
          </Row>
        ))}
      </Group>
    </div>
  );
}

/* ================================================================ Results */

type Num = { key: string; name?: string; sent: number; replied: number; positive: number; bounced: number; meetings: number; reply_rate?: number; per_lead?: number | null };
type Results = { demo: boolean; total: number; weeks: Num[]; plays: Num[]; other: Num[]; diagnosis?: { title?: string; why?: string } | null; meetings_total?: number };

export function LiveResults() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<Results>("/api/outbound/results");
  const rows = useMemo(() => (d && !d.demo ? [...d.plays, ...d.other] : []), [d]);
  if (!d) return err ? <LoadFailed what={t("results")} onRetry={() => void load()} /> : <Loading />;
  // Until the sending tool reports real events the route makes up steady rates: those never show to a company.
  if (d.demo) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={t("Replies and meetings show once your sending tool reports back")} />
      <Group><Row label={t("People emailed")} value={nf(d.total)} /></Group>
      <div className="flex flex-wrap gap-2"><Primary label={t("Open sending")} variant="secondary" onClick={() => openArtifact("sending")} /><Primary label={t("Review drafts")} variant="ghost" onClick={() => openArtifact("drafts")} /></div>
    </div>
  );
  const textValue = rows.reduce((a, x) => ({ sent: a.sent + x.sent, replied: a.replied + x.replied, positive: a.positive + x.positive, bounced: a.bounced + x.bounced }), { sent: 0, replied: 0, positive: 0, bounced: 0 }); // not-a-count: totals of the per-play rows shown under it
  const cols: Column<Num & { id: string }>[] = [
    { id: "name", label: t("Play"), cell: (r) => r.name ?? t("Other lists"), sort: (r) => r.name ?? "" },
    { id: "sent", label: t("Emailed"), cell: (r) => nf(r.sent), sort: (r) => r.sent, num: true },
    { id: "reply", label: t("Reply rate"), cell: (r) => pct(r.sent ? r.replied / r.sent : 0), sort: (r) => (r.sent ? r.replied / r.sent : 0), num: true },
    { id: "pos", label: t("Positive"), cell: (r) => nf(r.positive), sort: (r) => r.positive, num: true },
    { id: "meet", label: t("Meetings"), cell: (r) => nf(r.meetings), sort: (r) => r.meetings, num: true },
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={t("Last 8 weeks")} />
      {d.diagnosis?.title && <Group><Row icon={RiPulseLine} label={tx(d.diagnosis.title)} sub={d.diagnosis.why ? tx(d.diagnosis.why) : undefined} /></Group>}
      {/* Nothing sent yet: one line, not 8 weeks of zeros (UI audit). */}
      {!textValue.sent && !(d.meetings_total ?? 0) ? <Group><Row label={t("Nothing sent yet")} value={<Primary label={t("Open sending")} variant="ghost" onClick={() => openArtifact("sending")} />} /></Group> : <>
      <Group>
        <Row label={t("People emailed")} value={nf(textValue.sent)} />
        <Row label={t("Reply rate")} value={pct(textValue.sent ? textValue.replied / textValue.sent : 0)} />
        <Row label={t("Positive replies")} value={nf(textValue.positive)} />
        <Row label={t("Meetings")} value={nf(d.meetings_total ?? 0)} />
        <Row label={t("Bounce rate")} value={pct(textValue.sent ? textValue.bounced / textValue.sent : 0)} />
      </Group>
      {rows.length > 0 && <DataTable label={t("By play")} rows={rows.map((r) => ({ ...r, id: r.key }))} columns={cols} minWidth="min-w-[560px]" />}
      <Group title={t("By week")}>{d.weeks.filter((w) => w.sent || w.replied).map((w) => <Row key={w.key} label={day(w.key)} value={<span className="tabular-nums">{t("{value1} emailed · {value2} replied", { value1: nf(w.sent), value2: nf(w.replied) })}</span>} />)}</Group>
      </>}
    </div>
  );
}
