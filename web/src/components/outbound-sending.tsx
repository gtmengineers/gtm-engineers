"use client";
// Outbound › Sending: plan mailboxes from emails a day, see each mailbox, the warm-up and ramp
// schedule (pause, skip, change, run now), and daily domain checks with the deliverability checklist.
import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import Link from "next/link";
import { post } from "@/components/outbound-agent";
import { Empty, PageHeader, Stat, Stats } from "@/components/ui";

type Mailbox = { email: string; status: string; warmup: string; dailyLimit: number | null };
type Ramp = { id: string; name: string; mailboxes: string[]; start_date: string; warmup_days: number; start_cap: number; step: number; target: number; reserve: string[]; paused: boolean; skip_until: string | null; today: number; next: { day: string; cap: number }[]; log: { id: string; day: string; from_cap: number | null; to_cap: number; reason: string; undone: boolean }[] };
type Health = { domain: string; checks: Record<string, { ok: boolean; detail: string }>; ok: boolean; checked_at: string };
type Plan = { mailboxes: { google: number; microsoft: number; reserve: number; total: number }; domains: { google: number; microsoft: number; total: number }; cost: { path: string; label: string; monthly: number; yearly: number; note: string }[]; ready: string; ramp: { day: string; perDay: number }[] };
type Data = { connected: boolean; error: string | null; mailboxes: Mailbox[]; ramps: Ramp[]; health: Health[]; plan: Plan };

const TABS: [string, string][] = [["plan", "Planner"], ["mailboxes", "Mailboxes"], ["ramp", "Ramp"], ["checks", "Checks"]];
const day = (d: string) => new Date(`${d}T00:00:00Z`).toLocaleDateString("en-US", { day: "numeric", month: "short", timeZone: "UTC" });
const money = (n: number) => `$${Math.round(n).toLocaleString("en-US")}`;
const CHECKLIST: [string, string][] = [
  ["Text only, no open or link tracking", "Set on every campaign we make"],
  ["15 or fewer cold emails a mailbox a day", "The ramp holds each mailbox there"],
  ["Warm-up stays on", "Keep it running alongside cold sends"],
  ["SPF, DKIM and DMARC pass on every domain", "See the table above"],
  ["Each domain redirects to your site", "So a curious prospect lands somewhere real"],
  ["Bounces under 3%", "Emails are verified and re-checked before sending"],
  ["No links or images in the first email", "The copy checks flag them"],
  ["An opt-out line in every email", "The copy checks block emails without one"],
  ["Short emails, varied wording", "25–45 words; the similarity check catches repeats"],
];

export function Sending({ embedded }: { embedded?: boolean } = {}) {
  const params = useSearchParams();
  const [tab, setTab] = useState(params.get("tab") ?? "plan");
  const [d, setD] = useState<Data | null>(null);
  const load = useCallback(async () => setD(await fetch("/api/outbound/sending", { cache: "no-store" }).then((r) => r.json())), []);
  useEffect(() => { load(); }, [load]);
  if (!d) return <div className="small dim">Loading…</div>;
  return (
    <div>
      <PageHeader title={embedded ? "" : "Sending"} sub={d.connected ? `You have ${d.mailboxes.length} mailbox${d.mailboxes.length === 1 ? "" : "es"} · ${d.health.filter((h) => !h.ok).length ? `${d.health.filter((h) => !h.ok).length} domains need a fix` : "domains pass"}` : "Instantly isn't connected"} />
      <div className="chips" style={{ marginBottom: 20 }}>{TABS.map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div>
      {tab === "plan" ? <Planner initial={d.plan} />
        : !d.connected ? <Empty icon="send" title="Connect Instantly first" text="Mailboxes, the ramp and domain checks read from your sending tool." action={<Link className="btn primary" href="/outbound/connections">Connect Instantly</Link>} />
        : tab === "mailboxes" ? <Mailboxes d={d} reload={load} />
        : tab === "ramp" ? <Ramps d={d} reload={load} />
        : <Checks d={d} reload={load} />}
    </div>
  );
}

function Planner({ initial }: { initial: Plan }) {
  const [inp, setInp] = useState({ perDay: 200, mix: "google" as "google" | "mixed", reserve: false, prewarmed: true });
  const [p, setP] = useState(initial);
  useEffect(() => { const t = setTimeout(async () => { const { ok, j } = await post("/api/outbound/sending", { action: "plan", input: inp }); if (ok) setP(j); }, 250); return () => clearTimeout(t); }, [inp]);
  const max = Math.max(1, ...p.ramp.map((r) => r.perDay));
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="card row" style={{ gap: 20, flexWrap: "wrap" }}>
        <label className="row" style={{ gap: 8 }}><span className="small">Emails a day</span><input className="input" type="number" min={10} max={20000} step={10} style={{ width: 96 }} value={inp.perDay} onChange={(e) => setInp({ ...inp, perDay: Number(e.target.value) })} /></label>
        <div className="chips" role="radiogroup" aria-label="Mailboxes">
          <button className={inp.prewarmed ? "on" : ""} onClick={() => setInp({ ...inp, prewarmed: true })} title="Bought warm from your sending tool: send within a day, then the ramp">Pre-warmed</button>
          <button className={!inp.prewarmed ? "on" : ""} onClick={() => setInp({ ...inp, prewarmed: false })} title="New mailboxes warm up for 15 days first">New</button>
        </div>
        <div className="chips" role="radiogroup" aria-label="Provider">
          <button className={inp.mix === "google" ? "on" : ""} onClick={() => setInp({ ...inp, mix: "google" })}>Google</button>
          <button className={inp.mix === "mixed" ? "on" : ""} onClick={() => setInp({ ...inp, mix: "mixed" })} title="Half the volume from Microsoft mailboxes, capped at 3 a day each">Half Microsoft</button>
        </div>
        <label className="row small" style={{ gap: 6 }} title="One warm spare per mailbox, never cold-sending, to swap in when one burns"><input type="checkbox" checked={inp.reserve} onChange={(e) => setInp({ ...inp, reserve: e.target.checked })} />Spare mailboxes</label>
      </div>
      <Stats>
        <Stat label="Mailboxes you need" value={String(p.mailboxes.total)} note={[p.mailboxes.google && `${p.mailboxes.google} Google`, p.mailboxes.microsoft && `${p.mailboxes.microsoft} Microsoft`, p.mailboxes.reserve && `${p.mailboxes.reserve} reserve`].filter(Boolean).join(" · ")} />
        <Stat label="Domains" value={String(p.domains.total)} note="3 Google mailboxes a domain" />
        <Stat label="Ready to send" value={day(p.ready)} note={inp.prewarmed ? "a day to settle, then the ramp" : "15 days of warm-up, then the ramp"} />
      </Stats>
      <div className="card col" style={{ gap: 8 }}>
        <span className="small" title="Cold emails a day across all mailboxes as the ramp climbs">Daily volume</span>
        <div className="ob-rampbars">{p.ramp.map((r) => <span key={r.day} title={`${day(r.day)}: ${r.perDay} a day`} style={{ height: `${Math.max(2, (100 * r.perDay) / max)}%` }} className={r.perDay >= inp.perDay ? "full" : ""} />)}</div>
        <span className="tiny dim">{day(p.ramp[0]!.day)} → {day(p.ramp.at(-1)!.day)}</span>
      </div>
      <div className="tcard"><table className="dt">
        {/* One cost per way to buy; the plan's details in the hover. */}
        <thead><tr><th>Ways to buy them</th><th className="num">Cost</th></tr></thead>
        <tbody>{p.cost.map((c) => <tr key={c.path} title={`${c.note}${c.yearly ? ` · plus about ${money(c.yearly)} a year for the domains` : ""}`}><td><b className="small">{c.label}</b></td><td className="num">about {money(c.monthly)}/month</td></tr>)}</tbody>
      </table></div>
      <span className="small dim" title="Buy them in Instantly; they show up under Mailboxes">Buy them in your sending tool; they show up under Mailboxes and join the ramp.</span>
    </div>
  );
}

function Mailboxes({ d, reload }: { d: Data; reload: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const group = (e: string) => d.ramps.find((r) => r.mailboxes.includes(e));
  async function toggle(m: Mailbox) { setBusy(m.email); await post("/api/outbound/sending", { action: m.status === "Paused" ? "resume_mailbox" : "pause_mailbox", email: m.email }); setBusy(null); reload(); }
  if (!d.mailboxes.length) return <Empty icon="mail" title="No mailboxes yet" text="Plan them in Planner, buy them in your sending tool, and they show up here." />;
  return (
    <div className="tcard"><table className="dt">
      <thead><tr><th>Mailbox</th><th>Status</th><th>Warm-up</th><th className="num" title="Cold emails a day, set by the ramp">Daily cap</th><th>Ramp</th><th /></tr></thead>
      <tbody>{d.mailboxes.map((m) => { const g = group(m.email); const reserve = g?.reserve.includes(m.email); return (
        <tr key={m.email}>
          <td className="small mono">{m.email}</td>
          <td><span className={`tag ${m.status === "Active" ? "good" : m.status === "Paused" ? "mute" : "warn"}`}>{m.status}</span></td>
          <td className="small">{m.warmup}</td>
          <td className="num">{reserve ? <span className="dim" title="Reserve: stays warm, never cold-sends">reserve</span> : m.dailyLimit ?? "–"}</td>
          <td className="small dim">{g?.name ?? "–"}</td>
          <td style={{ textAlign: "right" }}><button className="btn ghost small" disabled={busy === m.email} onClick={() => toggle(m)}>{m.status === "Paused" ? "Resume" : "Pause"}</button></td>
        </tr>); })}</tbody>
    </table></div>
  );
}

function Ramps({ d, reload }: { d: Data; reload: () => void }) {
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [edit, setEdit] = useState<Record<string, Partial<Ramp>>>({});
  async function save(r: Partial<Ramp> & { name: string; mailboxes: string[] }, note?: string) {
    setBusy(r.id ?? "new"); const { ok, j } = await post("/api/outbound/sending", { action: "save_ramp", ramp: { ...r, over_ok: true } }); setBusy(null);
    setMsg(ok ? note ?? "Saved" : j.error); if (ok) { setEdit({}); reload(); }
  }
  async function run() { setBusy("run"); const { ok, j } = await post("/api/outbound/sending", { action: "run_ramp" }); setBusy(null); setMsg(ok ? (j.changes.length ? `${j.changes.length} mailbox caps changed` : "Nothing to change today") : j.error); reload(); }
  const ungrouped = d.mailboxes.map((m) => m.email).filter((e) => !d.ramps.some((r) => r.mailboxes.includes(e)));
  const today = new Date().toISOString().slice(0, 10);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="row" style={{ gap: 12, justifyContent: "flex-end" }}>
        {msg && <span className="small dim" style={{ marginRight: "auto" }}>{msg}</span>}
        {ungrouped.length > 0 && <button className="btn" disabled={!!busy} onClick={() => save({ name: d.ramps.length ? `Mailboxes ${d.ramps.length + 1}` : "All mailboxes", mailboxes: ungrouped, warmup_days: 0 }, "Schedule made")} title={`${ungrouped.length} mailboxes aren't on a schedule`}>Schedule {ungrouped.length} mailboxes</button>}
        <button className="btn" disabled={!!busy || !d.ramps.length} onClick={run} title="Runs today's step now instead of at 06:00">{busy === "run" ? "Running…" : "Run today's step"}</button>
      </div>
      {!d.ramps.length && <Empty icon="calendar" title="No ramp yet" text="Put your mailboxes on a schedule: warm-up, then 5 cold emails a day, +1 a day up to 15." />}
      {d.ramps.map((r) => { const e = { ...r, ...(edit[r.id] ?? {}) }; const set = (p: Partial<Ramp>) => setEdit({ ...edit, [r.id]: { ...(edit[r.id] ?? {}), ...p } }); const dirty = !!edit[r.id]; const skipped = r.skip_until && r.skip_until >= today; return (
        <div key={r.id} className="card col" style={{ gap: 12 }}>
          <div className="spread">
            <div className="col" style={{ gap: 2 }}><b>{r.name}</b><span className="small dim">{r.mailboxes.length} mailboxes · today {r.today ? `${r.today} a day` : "warming"}{r.paused ? " · paused" : skipped ? ` · skipped until ${day(r.skip_until!)}` : ""}</span></div>
            <span className="row" style={{ gap: 8 }}>
              <button className="btn ghost small" disabled={!!busy} onClick={() => save({ ...r, skip_until: skipped ? null : today }, skipped ? "Back on" : "Skipped today")}>{skipped ? "Unskip" : "Skip today"}</button>
              <button className="btn ghost small" disabled={!!busy} onClick={() => save({ ...r, paused: !r.paused }, r.paused ? "Resumed" : "Paused")}>{r.paused ? "Resume" : "Pause"}</button>
            </span>
          </div>
          <div className="row small" style={{ gap: 16, flexWrap: "wrap" }}>
            <label className="row" style={{ gap: 6 }}>Start<input className="input" type="date" value={e.start_date} onChange={(x) => set({ start_date: x.target.value })} /></label>
            <label className="row" style={{ gap: 6 }} title="Days of warm-up before any cold email">Warm-up<input className="input" type="number" min={0} max={30} style={{ width: 64 }} value={e.warmup_days} onChange={(x) => set({ warmup_days: Number(x.target.value) })} />days</label>
            <label className="row" style={{ gap: 6 }}>Start at<input className="input" type="number" min={1} max={2000} style={{ width: 64 }} value={e.start_cap} onChange={(x) => set({ start_cap: Number(x.target.value) })} /></label>
            <label className="row" style={{ gap: 6 }}>+<input className="input" type="number" min={1} max={5} style={{ width: 56 }} value={e.step} onChange={(x) => set({ step: Number(x.target.value) })} />a day</label>
            <label className="row" style={{ gap: 6 }}>up to<input className="input" type="number" min={1} max={2000} style={{ width: 64 }} value={e.target} onChange={(x) => set({ target: Number(x.target.value) })} /></label>
            {dirty && <button className="btn small primary" disabled={!!busy} onClick={() => save(e as any)}>{e.target > 30 ? `Send up to ${e.target} anyway` : "Save schedule"}</button>}
            {e.target > 30 && <span className="tiny dim">More than 30 a day from one mailbox often lands in spam.</span>}
          </div>
          <div className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}>{r.next.map((n) => <span key={n.day} className="tag mute" title={day(n.day)}>{new Date(`${n.day}T00:00:00Z`).toLocaleDateString("en-US", { weekday: "short", timeZone: "UTC" })} {n.cap || "warm"}</span>)}</div>
          {r.log.length > 0 && <div className="col tiny dim" style={{ gap: 2 }}>{r.log.slice(0, 5).map((l) => <span key={l.id} style={{ textDecoration: l.undone ? "line-through" : undefined }}>{day(String(l.day).slice(0, 10))}: {l.from_cap ?? "–"} → {l.to_cap} a day{l.reason === "step_back" ? " · stepped back after replies dropped" : ""}</span>)}</div>}
        </div>); })}
    </div>
  );
}

function Checks({ d, reload }: { d: Data; reload: () => void }) {
  const [busy, setBusy] = useState(false);
  const cols = ["mx", "spf", "dkim", "dmarc", "redirect"];
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="spread"><span className="small dim">{d.health[0] ? `Checked ${new Date(d.health[0].checked_at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })} · every morning` : "Not checked yet"}</span><button className="btn" disabled={busy} onClick={async () => { setBusy(true); await post("/api/outbound/sending", { action: "check_domains" }); setBusy(false); reload(); }}>{busy ? "Checking…" : "Check now"}</button></div>
      {d.health.length > 0 && <div className="tcard"><table className="dt">
        <thead><tr><th>Domain</th>{cols.map((c) => <th key={c} style={{ textAlign: "center" }}>{c === "redirect" ? "Redirect" : c.toUpperCase()}</th>)}</tr></thead>
        <tbody>{d.health.map((h) => <tr key={h.domain}><td className="small mono">{h.domain}</td>{cols.map((c) => <td key={c} style={{ textAlign: "center" }} title={h.checks[c]?.detail}><span className={`tag ${h.checks[c]?.ok ? "good" : "bad"}`}>{h.checks[c]?.ok ? "Pass" : "Fix"}</span></td>)}</tr>)}</tbody>
      </table></div>}
      <div className="card col" style={{ gap: 8 }}>
        <b className="small">Deliverability checklist</b>
        {CHECKLIST.map(([a, b]) => <div key={a} className="row small" style={{ gap: 8 }}><span className="tag good">✓</span><span>{a}</span><span className="dim">· {b}</span></div>)}
      </div>
    </div>
  );
}
