"use client";
// ABM, live: Overview, Accounts (+ Pick), the account page, Plays (Review · Run log) and Settings on the
// /api/abm routes. Demo pages are untouched; each page renders these only in live mode. Honest empty states until there's
// data: "Pick accounts", "Install the tag", "Connect your visitor provider".
import { adaptivePoll } from "@/lib/poll";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { AgentMark } from "./agent-mark";
import { Icon } from "./icons";
import { initials } from "@/lib/abm-flow";
import { TierTag } from "./abm-ui";
import { Favicon } from "./datatable";
import { Delta } from "./datatable";
import { Empty, ErrorLine, List, PageHeader, Row, Section, Skel, SkelTable, Stat, Stats, Status, Working } from "./ui";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { OPT_OUT } from "@/lib/pr-rules";
import { LinkedInSettings } from "./abm-ads-live";
import { UsedFacts } from "./used-facts";

type Stage = "unknown" | "aware" | "engaged" | "opportunity";
const STAGE_LABEL: Record<Stage, string> = { unknown: "Unknown", aware: "Aware", engaged: "Engaged", opportunity: "Opportunity" };
const STAGE_TONE: Record<Stage, "good" | "warn" | "acc" | "mute"> = { unknown: "mute", aware: "acc", engaged: "warn", opportunity: "good" };
const ROLES = ["Economic buyer", "Champion", "User", "Technical", "Legal / procurement"];
const KIND: Record<string, string> = { visit_high: "High-intent visit", visit: "Page visit", multi_person: "Several people", form: "Form", ad: "Ad", ad_impression: "Saw ad", ad_click: "Ad click", ad_engaged: "Ad engaged", email_reply: "Reply", hiring: "Hiring", funding: "Funding", news: "News", job_change: "Job change" };
type Acc = { id: string; domain: string; name: string; tier: number; owner: string | null; stage: Stage; daysInStage: number; score: number; delta: number; lastSignalAt: string | null; people: number; coverage: { filled: string[]; missing: string[] }; top: { kind: string; detail: any } | null; manualStage: string | null };

async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "POST" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}
const get = <T,>(path: string) => api<T>(path);

function useLoad<T>(path: string): [T | null, string, () => void, (v: T) => void] {
  const [v, setV] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => { setErr(""); get<T>(path).then(setV).catch((e) => setErr(e.message)); }, [path]);
  useEffect(load, [load]);
  return [v, err, load, setV];
}

const ago = (d?: string | null) => { if (!d) return "–"; const h = Math.round((Date.now() - new Date(d).getTime()) / 36e5); return h < 1 ? "Just now" : h < 24 ? `${h} h ago` : `${Math.round(h / 24)} d ago`; };
const shortDate = (d?: string | null) => (d ? new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
function StageTag({ s, days }: { s: Stage; days?: number }) { return <span title={days !== undefined ? `${STAGE_LABEL[s]} for ${days} days` : undefined}><Status tone={STAGE_TONE[s]}>{STAGE_LABEL[s]}</Status>{days !== undefined && <span className="dim small"> · {days} d</span>}</span>; }
function Cov({ c }: { c: Acc["coverage"] }) { const n = c.filled.length; return <span className="abmcov" title={c.missing.length ? `Missing: ${c.missing.join(", ")}` : "Every role covered"}><span className="abmdots">{[0, 1, 2, 3, 4].map((i) => <i key={i} className={i < n ? "on" : ""} />)}</span><span className={n < 3 ? "warnt" : ""}>{n} of 5</span></span>; }
const Loading = () => <div className="col" style={{ gap: 16 }}><Skel w={240} h={28} /><SkelTable rows={5} cols={6} /></div>;
function Wrap({ err, onRetry, title, children }: { err: string; onRetry: () => void; title: string; children: ReactNode }) {
  if (err) return <div><PageHeader title={title} /><ErrorLine onRetry={onRetry}>{err}</ErrorLine></div>;
  return <>{children}</>;
}

// ---- Overview -----------------------------------------------------------------------------------------------------------
type Overview = {
  accounts: number; tier1: number; provider: { provider: string; status: string; last_sync_at: string | null } | null; mailboxes: number; tagSeenAt: string | null; waiting: Record<string, number>;
  monday: { moved: { id: string; name: string; tier: number; stage: Stage; from: Stage; score: number; delta: number; why: string }[]; waiting: number };
  friday: { numbers: { key: string; label: string; hint: string; value: number; last: number; pair?: boolean }[]; stages: Record<Stage, number>; coverage: number | null; needsCrm: string[] };
};
export function LiveOverview() {
  const [o, err, load] = useLoad<Overview>("/api/abm/overview");
  if (!o) return <Wrap err={err} onRetry={load} title="ABM"><Loading /></Wrap>;
  if (!o.accounts) return (
    <div><PageHeader icon={<AgentMark agent="abm" size={32} />} title="ABM" sub="No target accounts yet" />
      <Empty icon="target" title="Pick your target accounts" text="20–50 from Outbound's accounts, with a tier and an owner each." action={<Link className="btn primary" href="/outbound/accounts">Pick accounts</Link>} /></div>
  );
  const waiting = (o.waiting.email ?? 0) + (o.waiting.task ?? 0) + (o.waiting.alert ?? 0);
  return (
    <div>
      <PageHeader icon={<AgentMark agent="abm" size={32} />} title="ABM" sub={`${o.accounts} targets · ${o.tier1} tier 1`} actions={waiting ? <Link className="btn primary" href="/outbound/review">Review {waiting}</Link> : <Link className="btn" href="/outbound/accounts?segment=targets">Open accounts</Link>} />
      {(!o.tagSeenAt || !o.provider || !o.mailboxes) && (
        <Section title="Set up">
          <List>
            {!o.tagSeenAt && <Row title="Install the tag" meta="Website visits from your target accounts" right={<Link className="btn small" href="/connections/website">Install the tag</Link>} />}
            {!o.provider && <Row title="Connect your visitor provider" meta="Snitcher, Dealfront, RB2B, HubSpot or any webhook" right={<Link className="btn small" href="/outbound/settings?tab=abm#provider">Connect</Link>} />}
            {!o.mailboxes && <Row title="Connect Gmail or Outlook" meta="Emails go from each account owner's own mailbox" right={<Link className="btn small" href="/outbound/settings?tab=abm#mailbox">Connect</Link>} />}
          </List>
        </Section>
      )}
      <Section title="What moved this week">
        {!o.monday.moved.length ? <Empty icon="target" title="Nothing moved yet" text="Accounts show here when their stage goes up or their score rises 15+." /> : (
          <List>{o.monday.moved.map((m) => (
            <Row key={m.id} href={`/outbound/accounts/${m.id}`} icon={<TierTag tier={m.tier} />} title={<b>{m.name}</b>} meta={m.why || `Score ${m.score}`}
              right={<span className="row" style={{ gap: 8 }}><StageTag s={m.stage} /><span className="small">{m.score} <Delta n={m.delta} /></span></span>} />
          ))}</List>
        )}
      </Section>
      <Section title="Stages">
        <Stats>{(["unknown", "aware", "engaged", "opportunity"] as Stage[]).map((s) => <Stat key={s} label={STAGE_LABEL[s]} value={o.friday.stages[s] ?? 0} />)}</Stats>
      </Section>
      <Section title="This week">
        <Stats>{o.friday.numbers.map((n) => <Stat key={n.key} label={n.label} value={n.pair ? `${n.value} · ${n.last}` : n.value} note={n.pair ? <span title={n.hint}>list · everyone else</span> : <span title={n.hint}>last week {n.last}</span>} />)}
          {o.friday.coverage !== null && <Stat label="Roles covered" value={`${o.friday.coverage} of 5`} note="average per account" />}</Stats>
        {o.friday.needsCrm.length > 0 && <p className="small dim" title="Connect HubSpot or Salesforce in Connections">{o.friday.needsCrm.join(", ")}: connect your CRM</p>}
      </Section>
    </div>
  );
}

// ---- Accounts ------------------------------------------------------------------------------------------------------------
export function LiveAccounts() {
  const router = useRouter(); const sp = useSearchParams(); const view = sp.get("view") ?? "all";
  const [d, err, load] = useLoad<{ accounts: Acc[] }>("/api/abm/accounts");
  const [q, setQ] = useState("");
  if (!d) return <Wrap err={err} onRetry={load} title="Accounts"><Loading /></Wrap>;
  const t1 = d.accounts.filter((a) => a.tier === 1).length;
  const rows = d.accounts.filter((a) => (view === "missing" ? a.coverage.filled.length < 3 : view === "engaged" ? ["engaged", "opportunity"].includes(a.stage) : view === "t1" ? a.tier === 1 : true) && (!q.trim() || a.name.toLowerCase().includes(q.trim().toLowerCase())));
  const views: [string, string][] = [["all", "All"], ["t1", "Tier 1"], ["engaged", "Engaged"], ["missing", "Missing buying roles"]];
  return (
    <div>
      <PageHeader title="Accounts" sub={`${d.accounts.length} targets · ${t1} tier 1`} actions={<Link className="btn primary" href="/outbound/accounts">Pick accounts</Link>} />
      {!d.accounts.length ? <Empty icon="building" title="No target accounts yet" text="Pick 20–50 from Outbound's accounts." action={<Link className="btn primary" href="/outbound/accounts">Pick accounts</Link>} /> : <>
        <div className="row" style={{ marginBottom: 12, gap: 8 }}>
          <div className="chips" role="group" aria-label="View">{views.map(([k, l]) => <button key={k} className={view === k ? "on" : ""} onClick={() => router.replace(k === "all" ? "/outbound/accounts?segment=targets" : `/outbound/abm?view=${k}`)}>{l}</button>)}</div>
          <span className="grow" />
          <input className="input" style={{ width: 200 }} aria-label="Find an account" placeholder="Find an account" value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
        {!rows.length ? <Empty icon="building" title="No accounts here" /> : (
          <div className="tcard"><table className="dt ah">
            <thead><tr><th>Company</th><th title="Tier 1: every play · Tier 2: most plays · Tier 3: signals only">Tier</th><th title="Unknown → Aware → Engaged → Opportunity, and days in it">Stage</th>
              <th className="num" title="0–100 from signals, with decay; change in 7 days">Score</th><th>Top signal</th><th title="Buying roles with a person, of 5">Buying group</th><th>Owner</th><th>Last signal</th></tr></thead>
            <tbody>{rows.map((a) => (
              <tr key={a.id} className="click" onClick={() => router.push(`/outbound/accounts/${a.id}`)}>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={a.domain} size={18} /><Link href={`/outbound/accounts/${a.id}`} onClick={(e) => e.stopPropagation()}><b>{a.name}</b></Link></span></td>
                <td><TierTag tier={a.tier} /></td>
                <td style={{ whiteSpace: "nowrap" }}><StageTag s={a.stage} days={a.daysInStage} /></td>
                <td className="num"><b>{a.score}</b> <Delta n={a.delta} /></td>
                <td style={{ maxWidth: 220 }}>{a.top ? <span className="tag mute">{KIND[a.top.kind] ?? a.top.kind}</span> : <span className="dim">–</span>} <span className="dim small">{a.top?.detail?.path ?? a.top?.detail?.title ?? ""}</span></td>
                <td><Cov c={a.coverage} /></td>
                <td className="dim">{a.owner ?? "–"}</td>
                <td className="dim">{ago(a.lastSignalAt)}</td>
              </tr>))}</tbody>
          </table></div>
        )}
      </>}
    </div>
  );
}

type Sug = { entityId: string; domain: string; name: string; why: string; fit: number | null; source: string; employees: number | null; industry: string };
export function LivePick() {
  const router = useRouter();
  const [d, err, load] = useLoad<{ suggestions: Sug[]; left: { domain: string; name: string; why: string }[]; total?: number; caps: { tier1Max: number; listMin: number; listMax: number }; owners: string[]; me: string }>("/api/abm/accounts/suggestions");
  const [have, , , ] = useLoad<{ accounts: Acc[] }>("/api/abm/accounts");
  const [rows, setRows] = useState<Record<string, { on: boolean; tier: number; owner: string }>>({});
  const [busy, setBusy] = useState(false); const [msg, setMsg] = useState("");
  if (!d || !have) return <Wrap err={err} onRetry={load} title="Pick accounts"><Loading /></Wrap>;
  const owners = d.owners.length ? d.owners : [d.me];
  const r = (s: Sug) => rows[s.entityId] ?? { on: false, tier: s.source === "target" || (s.fit ?? 0) >= 85 ? 2 : 3, owner: owners[0]! };
  const upd = (s: Sug, p: Partial<{ on: boolean; tier: number; owner: string }>) => setRows({ ...rows, [s.entityId]: { ...r(s), ...p } });
  const picked = d.suggestions.filter((s) => r(s).on);
  const t1 = have.accounts.filter((a) => a.tier === 1).length + picked.filter((s) => r(s).tier === 1).length;
  const total = have.accounts.length + picked.length; const overT1 = t1 > d.caps.tier1Max;
  const add = async () => {
    setBusy(true); setMsg("");
    try { await api("/api/abm/accounts", { picks: picked.map((s) => ({ entityId: s.entityId, tier: r(s).tier, owner: r(s).owner })) }); router.push("/outbound/accounts?segment=targets"); }
    catch (e) { setMsg((e as Error).message); setBusy(false); }
  };
  return (
    <div>
      <PageHeader back={["/outbound/accounts?segment=targets", "Accounts"]} title="Pick accounts" sub={(d.total ?? 0) > d.suggestions.length ? `The best ${d.suggestions.length} of ${d.total!.toLocaleString("en-US")} in Outbound · add any of the others from Accounts` : `${d.suggestions.length} suggestions from Outbound`}
        actions={<button className="btn primary" disabled={!picked.length || overT1 || busy} title={overT1 ? `Tier 1 is capped at ${d.caps.tier1Max}` : undefined} onClick={add}>{busy ? "Adding…" : `Add ${picked.length || ""} account${picked.length === 1 ? "" : "s"}`}</button>} />
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <div className="row" style={{ marginBottom: 12, gap: 8 }}>
        <span className="grow" />
        <span className="small" title="20–50 accounts, one owner each"><Status tone={total > d.caps.listMax || total < d.caps.listMin ? "warn" : "good"}>{total} targets after this</Status><span className="dim"> · aim {d.caps.listMin}–{d.caps.listMax}</span></span>
        <span className="small"><Status tone={overT1 ? "bad" : "mute"}>Tier 1: {t1} of {d.caps.tier1Max}</Status></span>
      </div>
      {!d.suggestions.length ? <Empty icon="building" title="No accounts in Outbound yet" text="Find accounts there first; they show here with their fit." action={<Link className="btn" href="/outbound/find">Open Find</Link>} /> : (
        <div className="tcard"><table className="dt ah">
          <thead><tr><th style={{ width: 28 }} /><th>Company</th><th>Why</th><th className="num" title="Fit to your ICP from Outbound">Fit</th><th className="num">Employees</th><th>Tier</th><th>Owner</th></tr></thead>
          <tbody>{d.suggestions.map((s) => { const x = r(s); return (
            <tr key={s.entityId} className={x.on ? "on" : ""}>
              <td><input type="checkbox" aria-label={`Pick ${s.name}`} checked={x.on} onChange={() => upd(s, { on: !x.on })} /></td>
              <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={s.domain} size={18} /><b>{s.name}</b><span className="dim small">{s.industry}</span></span></td>
              <td className="dim small">{s.why}</td>
              <td className="num">{s.fit ?? "–"}</td>
              <td className="num">{s.employees ?? "–"}</td>
              <td><select className="input small" style={{ width: 92 }} aria-label={`Tier for ${s.name}`} value={x.tier} onChange={(e) => upd(s, { tier: Number(e.target.value), on: true })}>{[1, 2, 3].map((t) => <option key={t} value={t}>Tier {t}</option>)}</select></td>
              <td><select className="input small" style={{ width: 160 }} aria-label={`Owner for ${s.name}`} value={x.owner} onChange={(e) => upd(s, { owner: e.target.value, on: true })}>{owners.map((o) => <option key={o}>{o}</option>)}</select></td>
            </tr>); })}
            {d.left.map((l) => <tr key={l.domain} className="muted" title={`${l.why}: left out of ABM`}><td /><td><span className="row" style={{ gap: 8 }}><Favicon domain={l.domain} size={18} />{l.name}</span></td><td className="dim small">{l.why}</td><td /><td /><td /><td /></tr>)}
          </tbody>
        </table></div>
      )}
    </div>
  );
}

/** The account page as a route: the id from the URL. */
export function LiveAccountRoute() { const { id } = useParams<{ id: string }>(); return <LiveAccount id={String(id)} />; }

// ---- Account page --------------------------------------------------------------------------------------------------------
type AccountView = { account: Acc; people: { id: string; name: string; title: string; email: string | null; linkedin: string | null; role: string | null; past_champion: boolean; replied_at: string | null; source: string }[]; coverage: Acc["coverage"];
  signals: { id: string; kind: string; label: string; at: string; source: string; detail: any }[]; actions: { id: string; kind: string; play: string; status: string; subject: string; to_email: string | null; created_at: string }[] };
export function LiveAccount({ id }: { id: string }) {
  const [d, err, load] = useLoad<AccountView>(`/api/abm/accounts/${id}`);
  const [busy, setBusy] = useState(""); const [msg, setMsg] = useState(""); const [filter, setFilter] = useState("all");
  const s = useStore(); const mayEdit = can(s, "abm", "edit");
  if (!d) return <Wrap err={err} onRetry={load} title="Account"><Loading /></Wrap>;
  const a = d.account;
  const act = async (what: string, fn: () => Promise<unknown>) => { setBusy(what); setMsg(""); try { await fn(); load(); } catch (e) { setMsg((e as Error).message); } finally { setBusy(""); } };
  const sigs = d.signals.filter((x) => filter === "all" || (filter === "visits" ? x.kind.startsWith("visit") || x.kind === "multi_person" : filter === "emails" ? x.kind === "email_reply" : !x.kind.startsWith("visit") && x.kind !== "email_reply"));
  return (
    <div>
      <PageHeader back={["/outbound/accounts?segment=targets", "Accounts"]} icon={<Favicon domain={a.domain} size={28} />} title={a.name} sub={`${a.domain} · owner ${a.owner ?? "none"}`}
        actions={mayEdit && <>
          <select className="input" style={{ width: "auto" }} aria-label="Tier" value={a.tier} onChange={(e) => act("tier", () => api(`/api/abm/accounts/${a.id}`, { tier: Number(e.target.value) }, "PATCH"))}>{[1, 2, 3].map((t) => <option key={t} value={t}>Tier {t}</option>)}</select>
          <button className="btn" disabled={!!busy} title="Without a CRM, mark it by hand" onClick={() => act("opp", () => api(`/api/abm/accounts/${a.id}`, { opportunity: a.manualStage !== "opportunity" }, "PATCH"))}>{a.manualStage === "opportunity" ? "Unmark opportunity" : "Mark as opportunity"}</button>
        </>} />
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <Stats>
        <Stat label="Stage" value={<StageTag s={a.stage} />} note={`${a.daysInStage} days`} />
        <Stat label="Score" value={a.score} note={<><Delta n={a.delta} /> in 7 days</>} />
        <Stat label="Buying group" value={`${a.coverage.filled.length} of 5`} note={a.coverage.missing.length ? `Missing ${a.coverage.missing.join(", ")}` : "All roles"} />
        <Stat label="Last signal" value={ago(a.lastSignalAt)} />
      </Stats>
      <Section title="Buying group">
        <List>
          {d.people.map((p) => (
            <Row key={p.id} title={<>{p.name}{p.past_champion && <span className="tag mute" title="A past champion"> Champion before</span>}{p.replied_at && <span className="tag good"> Replied</span>}</>} meta={[p.title, p.email].filter(Boolean).join(" · ")}
              right={mayEdit ? <select className="input small" style={{ width: 170 }} aria-label={`Role for ${p.name}`} value={p.role ?? ""} onChange={(e) => act("role", () => api(`/api/abm/people/${p.id}`, { role: e.target.value || null }, "PATCH"))}><option value="">No role</option>{ROLES.map((r) => <option key={r}>{r}</option>)}</select> : <span className="dim">{p.role ?? "–"}</span>} />
          ))}
          {d.coverage.missing.map((r) => (
            <Row key={r} muted title={<span className="dim">{r}</span>} meta="Nobody yet"
              right={mayEdit && <button className="btn small" disabled={!!busy} onClick={() => act(r, () => api(`/api/abm/accounts/${a.id}/find-people`, { role: r }))}>{busy === r ? "Finding…" : `Find a ${r.toLowerCase()}`}</button>} />
          ))}
        </List>
      </Section>
      <Section title="Timeline" action={<div className="chips" role="group" aria-label="Filter">{[["all", "All"], ["visits", "Visits"], ["emails", "Emails"], ["other", "Other"]].map(([k, l]) => <button key={k} className={filter === k ? "on" : ""} onClick={() => setFilter(k!)}>{l}</button>)}</div>}>
        {!sigs.length ? <Empty icon="inbox" title="No signals yet" text="Install the tag or connect your visitor provider." action={<Link className="btn" href="/connections/website">Install the tag</Link>} /> : (
          <List>{sigs.map((x) => <Row key={x.id} title={<><span className="tag mute">{x.label}</span> {x.detail?.path ?? x.detail?.title ?? (x.detail?.to ? `${x.detail.name} → ${x.detail.to}` : "")}</>} meta={`${shortDate(x.at)} · ${x.source.startsWith("provider") ? "Your visitor provider" : x.source === "tag" ? "Your site" : x.source === "enrich" ? "Weekly check" : "Email"}`} />)}</List>
        )}
      </Section>
      {d.actions.length > 0 && <Section title="Plays"><List>{d.actions.map((x) => <Row key={x.id} href="/outbound/review" title={x.subject || x.kind} meta={`${x.kind} · ${x.status} · ${shortDate(x.created_at)}`} />)}</List></Section>}
    </div>
  );
}

// ---- Plays (Plays · Review · Run log) -----------------------------------------------------------------------------------
type Action = { id: string; kind: "email" | "task" | "alert"; play: string; status: string; subject: string; body: string; flags: { level: "red" | "amber"; text: string }[]; to: string | null; owner: string | null; error: string | null; via: string | null; facts?: string[];
  account: { id: string; name: string; tier: number } | null; person: { id: string; name: string; title: string; role: string | null } | null; signal: { label: string; detail: any } | null; createdAt: string; sentAt: string | null; repliedAt: string | null };
type PlaysView = { plays: { key: string; name: string; on: boolean; last30: Record<string, number> }[]; actions: Action[]; runs: { id: string; playName: string; account: string | null; person: string | null; outcome: string; reason: string; at: string }[]; replies: "thread" | "manual" };
export function LivePlays() {
  const router = useRouter(); const sp = useSearchParams(); const tab = sp.get("tab") ?? "review";
  const [d, err, load] = useLoad<PlaysView>("/api/abm/plays");
  useEffect(() => adaptivePoll(load, { fast: 15_000 }).stop, [load]);
  if (!d) return <Wrap err={err} onRetry={load} title="Plays"><Loading /></Wrap>;
  const open = d.actions.filter((x) => ["writing", "waiting_ai", "failed", "review", "sending", "unknown", "open"].includes(x.status));
  const done = d.actions.filter((x) => !open.includes(x));
  return (
    <div>
      <PageHeader title="Plays" sub={`${open.length} waiting · every first touch is approved`} />
      <div className="chips" role="group" aria-label="Tab" style={{ marginBottom: 12 }}>{[["review", `Review ${open.length || ""}`], ["plays", "Plays"], ["log", "Run log"]].map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => router.replace(`/outbound/review?tab=${k}`)}>{l}</button>)}</div>
      {tab === "plays" && <PlaysList d={d} reload={load} />}
      {tab === "log" && (!d.runs.length ? <Empty icon="inbox" title="Nothing has run yet" text="Plays run when signals come in." /> : (
        <div className="tcard"><table className="dt"><thead><tr><th>When</th><th>Play</th><th>Account</th><th>Person</th><th>Outcome</th></tr></thead>
          <tbody>{d.runs.map((r) => <tr key={r.id}><td className="dim">{ago(r.at)}</td><td>{r.playName}</td><td>{r.account ?? "–"}</td><td className="dim">{r.person ?? "–"}</td><td><Status tone={r.outcome === "skipped" || r.outcome === "stopped" ? "mute" : "good"}>{r.outcome[0]!.toUpperCase() + r.outcome.slice(1)}</Status> <span className="dim small">{r.reason}</span></td></tr>)}</tbody></table></div>
      ))}
      {tab === "review" && (!open.length ? <Empty icon="inbox" title="Nothing to review" text="Drafts, LinkedIn tasks and alerts land here when a play fires." /> : (
        <div className="col" style={{ gap: 12 }}>{open.map((x) => <ActionCard key={x.id} x={x} replies={d.replies} reload={load} />)}</div>
      ))}
      {tab === "review" && done.length > 0 && <Section title="Last 30 days"><List>{done.slice(0, 40).map((x) => (
        <Row key={x.id} title={x.subject || x.kind} meta={`${x.account?.name ?? ""}${x.person ? ` · ${x.person.name}` : ""} · ${x.status}${x.sentAt ? ` ${shortDate(x.sentAt)}` : ""}`}
          right={x.kind === "email" && x.status === "sent" && !x.repliedAt ? <MarkReplied id={x.id} reload={load} manual={d.replies === "manual"} /> : x.repliedAt ? <Status tone="good">Replied</Status> : undefined} />
      ))}</List></Section>}
    </div>
  );
}

/** Outbound › Review's ABM part: drafts, tasks and alerts from plays and 1:1 programs. Same rows and side panel as
 *  the demo's Review (outbound-review.tsx): one row each with Approve and Skip, the draft opens on the right. */
export function LiveAbmReview() {
  const [d, , load] = useLoad<PlaysView>("/api/abm/plays");
  useEffect(() => adaptivePoll(load, { fast: 15_000 }).stop, [load]);
  const s = useStore(); const mayApprove = can(s, "abm", "approve");
  const [openId, setOpenId] = useState<string | null>(null);
  const [busy, setBusy] = useState(""); const [msg, setMsg] = useState("");
  const open = (d?.actions ?? []).filter((x) => ["writing", "waiting_ai", "failed", "review", "sending", "unknown", "open"].includes(x.status));
  if (!d || !open.length) return null;
  const run = async (x: Action, what: string, payload: Record<string, unknown>) => { setBusy(`${x.id}:${what}`); setMsg(""); try { await api(`/api/abm/actions/${x.id}`, payload); if (what !== "save") { const i = open.findIndex((y) => y.id === x.id); setOpenId(open[i + 1]?.id ?? null); } load(); } catch (e) { setMsg((e as Error).message); } finally { setBusy(""); } };
  const blockedWhy = (x: Action) => !mayApprove ? "You can edit here but not send. Ask an owner or admin." : x.status === "unknown" ? x.error ?? "Check first: it may have gone out" : x.status !== "review" ? "The draft isn't ready yet" : x.flags.find((f) => f.level === "red" && f.text.startsWith("No customer result in your Brain"))?.text;
  const cur = open.find((x) => x.id === openId) ?? null;
  const who = (x: Action) => x.person?.name ?? x.account?.name ?? "Past champion";
  return (
    <Section title={<>ABM <span className="dim" style={{ fontWeight: 400 }}>{open.length}</span></>} action={<span className="small dim" title="Sent from each account owner's own mailbox">Sends from your mailbox</span>}>
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <div className="rv-list">{open.map((x) => {
        const email = x.kind === "email"; const ready = email && x.status === "review";
        return (
          <div key={x.id} className={`rv-row ${cur?.id === x.id ? "on" : ""} ${email ? "" : "task"}`}>
            <span className="ob-av">{initials(x.account?.name ?? who(x))}</span>
            <button type="button" className="rv-who" onClick={() => email && setOpenId(x.id)} disabled={!email}><b>{who(x)}</b><span>{x.person ? x.account?.name ?? "" : x.subject}</span></button>
            {x.signal ? <span className="rv-why" title={x.signal.label}><Icon name="zap" size={12} /><span>{x.signal.label}</span></span> : <span />}
            {email ? <button type="button" className="rv-msg" onClick={() => setOpenId(x.id)} title="Open the draft">
              {x.status === "writing" ? <span className="rv-writing"><Icon name="pen" size={12} />Writing draft…</span>
                : x.status === "waiting_ai" || x.status === "failed" ? <span className="rv-writing"><Icon name="pen" size={12} />{x.status === "failed" ? "Couldn’t write it" : "Waiting for your AI"}</span>
                : x.status === "sending" ? <span className="rv-writing"><Icon name="send" size={12} />Sending…</span>
                : x.status === "unknown" ? <span className="rv-writing" title={x.error ?? ""}><Icon name="send" size={12} />Check first</span>
                : <><b>{x.subject}</b><span>{x.body.slice(0, 140)}</span></>}
            </button> : <span className="rv-msg"><span>{x.kind === "task" ? "LinkedIn task" : "Alert"}</span></span>}
            <span className="rv-acts">
              {email ? <>
                {(x.status === "waiting_ai" || x.status === "failed") ? <button className="btn small" disabled={!!busy} onClick={() => run(x, "retry", { do: "retry" })}>Try again</button>
                  : <button className="btn small" disabled={!!busy || !ready || !!blockedWhy(x)} title={blockedWhy(x)} onClick={() => run(x, "send", { do: "send", subject: x.subject, body: x.body, to: x.to ?? "" })}><Icon name="check2" size={13} />{busy === `${x.id}:send` ? "Sending…" : "Approve"}</button>}
                <button className="btn ghost small" disabled={!!busy} onClick={() => run(x, "skip", { do: "skip" })}>Skip</button>
              </> : <>
                {x.kind === "task" && x.body && <a className="btn ghost small" href={x.body} target="_blank" rel="noopener noreferrer">Open LinkedIn</a>}
                <button className="btn small" disabled={!!busy} onClick={() => run(x, "done", { do: "done" })}>Mark done</button>
              </>}
            </span>
          </div>);
      })}</div>
      {cur && <AbmDrawer key={cur.id} x={cur} n={open.indexOf(cur) + 1} of={open.length} replies={d.replies} busy={busy} blocked={blockedWhy(cur)}
        onClose={() => setOpenId(null)} onNext={() => setOpenId(open[(open.indexOf(cur) + 1) % open.length]!.id)}
        onSkip={() => run(cur, "skip", { do: "skip" })} onSend={(p) => run(cur, "send", { do: "send", ...p })} />}
    </Section>
  );
}

function AbmDrawer({ x, n, of, replies, busy, blocked, onClose, onNext, onSkip, onSend }: { x: Action; n: number; of: number; replies: string; busy: string; blocked?: string; onClose: () => void; onNext: () => void; onSkip: () => void; onSend: (p: { subject: string; body: string; to: string }) => void }) {
  const [subject, setSubject] = useState(x.subject); const [body, setBody] = useState(x.body); const [to, setTo] = useState(x.to ?? "");
  const notReady = x.status !== "review";
  return (
    <aside className="rv-drawer" role="dialog" aria-label={`Draft to ${x.person?.name ?? x.account?.name ?? ""}`}>
      <header className="rv-dhead">
        <span className="ob-av">{initials(x.account?.name ?? "?")}</span>
        <div className="rv-dwho"><b>{x.person?.name ?? x.account?.name ?? "Past champion"}</b><span>{[x.person?.title, x.account?.name].filter(Boolean).join(" · ")}</span></div>
        <span className="small dim" style={{ whiteSpace: "nowrap" }}>{n} of {of}</span>
        <button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button>
      </header>
      <div className="rv-dmeta">
        <span className="row" style={{ gap: 6, minWidth: 0 }}><Icon name="mail" size={13} />Sends as <b>{x.owner ?? "no owner"}</b></span>
        {x.signal && <span className="rv-why" title={x.signal.label}><Icon name="zap" size={12} /><span>{x.signal.label}</span></span>}
      </div>
      <div className="rv-dbody">
        {notReady ? <Working>{x.status === "writing" ? "Your Claude is writing it" : x.status === "sending" ? "Sending" : x.error ?? "Waiting for your AI to write it"}</Working> : <>
          <label className="rv-lab">To<input className="input" value={to} placeholder="Their email" onChange={(e) => setTo(e.target.value)} /></label>
          <label className="rv-lab">Subject<input className="input" value={subject} onChange={(e) => setSubject(e.target.value)} /></label>
          <label className="rv-lab grow">Message<textarea className="input" value={body} onChange={(e) => setBody(e.target.value)} /></label>
          <span className="tiny dim" title="Added to every email; can't be removed">“{OPT_OUT}” · {replies === "manual" ? "mark replies by hand" : "replies read from the thread"}</span>
          {x.flags.map((f, i) => <div key={i} className={`flag ${f.level} small`}>{f.text}</div>)}
          <UsedFacts ids={x.facts} />
        </>}
      </div>
      <footer className="rv-dfoot">
        <button className="btn ghost" disabled={!!busy} onClick={onSkip}><Icon name="x" size={13} />Skip</button>
        <span className="grow" />
        <button className="btn" onClick={onNext}><Icon name="chevron" size={13} />Next</button>
        <button className="btn primary" disabled={!!busy || notReady || !!blocked} title={blocked} onClick={() => onSend({ subject, body, to })}><Icon name="send" size={13} />{busy.endsWith(":send") ? "Sending…" : "Approve and send"}</button>
      </footer>
    </aside>
  );
}

function MarkReplied({ id, reload, manual }: { id: string; reload: () => void; manual: boolean }) {
  const [busy, setBusy] = useState(false);
  return <button className="btn small" disabled={busy} title={manual ? "We can't read replies in your mailbox, so mark it here: nothing more goes to them" : "Replies are read from the thread; mark it here if it came another way"}
    onClick={async () => { setBusy(true); try { await api(`/api/abm/actions/${id}`, { do: "replied" }); reload(); } finally { setBusy(false); } }}>Mark replied</button>;
}

function PlaysList({ d, reload }: { d: PlaysView; reload: () => void }) {
  const [busy, setBusy] = useState("");
  return (
    <List>{d.plays.map((p) => (
      <Row key={p.key} title={p.name} meta={`Last 30 days: ${Object.entries(p.last30).map(([k, n]) => `${n} ${k}`).join(", ") || "nothing yet"}`}
        right={<button className={`btn small${p.on ? "" : " primary"}`} disabled={busy === p.key} onClick={async () => { setBusy(p.key); try { await api("/api/abm/settings", { plays: { [p.key]: !p.on } }); reload(); } finally { setBusy(""); } }}>{p.on ? "Turn off" : "Turn on"}</button>} />
    ))}</List>
  );
}

function ActionCard({ x, replies, reload }: { x: Action; replies: string; reload: () => void }) {
  const s = useStore(); const mayApprove = can(s, "abm", "approve");
  const [subject, setSubject] = useState(x.subject); const [body, setBody] = useState(x.body); const [to, setTo] = useState(x.to ?? "");
  const [busy, setBusy] = useState(""); const [msg, setMsg] = useState("");
  useEffect(() => { setSubject(x.subject); setBody(x.body); setTo(x.to ?? ""); }, [x.subject, x.body, x.to]);
  const run = async (what: string, payload: Record<string, unknown>) => { setBusy(what); setMsg(""); try { await api(`/api/abm/actions/${x.id}`, payload); reload(); } catch (e) { setMsg((e as Error).message); } finally { setBusy(""); } };
  const head = <span className="row" style={{ gap: 8 }}>{x.account && <TierTag tier={x.account.tier} />}<b>{x.account?.name ?? "Past champion"}</b>{x.person && <span className="dim small">{x.person.name}{x.person.title ? ` · ${x.person.title}` : ""}</span>}{x.signal && <span className="tag mute">{x.signal.label}</span>}</span>;
  if (x.kind !== "email") return (
    <div className="card col" style={{ gap: 8, padding: 16 }}>{head}<div>{x.subject}</div>
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {x.kind === "task" && x.body && <a className="btn small" href={x.body} target="_blank" rel="noopener noreferrer">Open LinkedIn</a>}
        <button className="btn ghost small" disabled={!!busy} onClick={() => run("skip", { do: "skip" })}>Skip</button>
        <button className="btn small" disabled={!!busy} onClick={() => run("done", { do: "done" })}>Mark done</button>
      </div></div>
  );
  if (["writing", "sending"].includes(x.status)) return <div className="card col" style={{ gap: 8, padding: 16 }}>{head}<Working>{x.status === "writing" ? "Your Claude is writing it" : "Sending"}</Working></div>;
  if (x.status === "unknown") return <div className="card col" style={{ gap: 8, padding: 16 }}>{head}<span className="small">{x.error}</span></div>;
  if (["waiting_ai", "failed"].includes(x.status)) return (
    <div className="card col" style={{ gap: 8, padding: 16 }}>{head}<span className="small">{x.error}</span>
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>{x.status === "waiting_ai" && <Link className="btn small" href="/connections#claude">Reconnect</Link>}<button className="btn small" disabled={!!busy} onClick={() => run("retry", { do: "retry" })}>Try again</button><button className="btn ghost small" onClick={() => run("skip", { do: "skip" })}>Skip</button></div></div>
  );
  const red = x.flags.filter((f) => f.level === "red");
  return (
    <div className="card col" style={{ gap: 8, padding: 16 }}>
      {head}
      <label className="sxrow"><span>To</span><input className="input" aria-label="To" value={to} placeholder="Their email" onChange={(e) => setTo(e.target.value)} /></label>
      <label className="sxrow"><span>Subject</span><input className="input" aria-label="Subject" value={subject} onChange={(e) => setSubject(e.target.value)} /></label>
      <textarea className="input" rows={6} aria-label="Email" value={body} onChange={(e) => setBody(e.target.value)} />
      <span className="small dim" title="Added to every email; can't be removed">“{OPT_OUT}”</span>
      {x.flags.map((f, i) => <div key={i} className={`flag ${f.level} small`}>{f.text}</div>)}
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        <span className="small dim grow">From {x.owner ?? "no owner"}'s mailbox · {replies === "manual" ? "mark replies by hand" : "replies read from the thread"}</span>
        <button className="btn ghost small" disabled={!!busy} onClick={() => run("skip", { do: "skip" })}>Skip</button>
        <button className="btn small" disabled={!!busy || !mayApprove || red.some((f) => f.text.startsWith("No customer result in your Brain"))}
          title={!mayApprove ? "You can edit here but not send. Ask an owner or admin." : red[0]?.text}
          onClick={() => run("send", { do: "send", subject, body, to })}>{busy === "send" ? "Sending…" : "Approve and send"}</button>
      </div>
    </div>
  );
}

// ---- Settings ------------------------------------------------------------------------------------------------------------
type Settings = { owners: string[]; tier1Max: number; weeklyCap: number; reentryDays: number; threshold: number; weights: Record<string, number>; guard: Record<string, boolean>; competitors: string[]; plays: Record<string, boolean>; slackChannel: string; highIntentPaths: string[] };
type Provider = { key: string; label: string; via: "api" | "webhook"; fields: { key: string; label: string; secret: boolean; hint: string }[]; connected: boolean; status: string | null; lastSyncAt: string | null; error: string | null; synced: number; config: Record<string, string>; hookUrl: string | null; verified?: boolean };
const WEIGHT_LABEL: Record<string, string> = { highIntent: "Pricing or demo visit", visit: "Other page visit", multi: "Several people this week", form: "Form filled", ad: "Ad engagement (likes, comments)", adSeen: "Saw your ad", adClick: "Clicked your ad", email: "Email reply", hiring: "Hiring for the role", funding: "Funding", news: "In the news", job: "Champion changed jobs" };

export function LiveSettings({ embedded }: { embedded?: boolean } = {}) {
  const sp = useSearchParams();
  const [d, err, load, setD] = useLoad<{ settings: Settings; members: { email: string; name: string }[]; prices?: { action_key: string; label: string; credits: number; unit: string }[] }>("/api/abm/settings");
  const [pv] = useLoad<{ providers: Provider[]; notInList: { domain: string; name: string; visits: number; high_intent: number; last_seen: string }[] }>("/api/abm/providers");
  const [mb, , loadMb] = useLoad<{ mailboxes: { user_email: string; provider: string; status: string }[]; me: string; ready: boolean; replies: string }>("/api/abm/mailbox");
  const [msg, setMsg] = useState(""); const [saved, setSaved] = useState("");
  if (!d || !pv || !mb) return <Wrap err={err} onRetry={load} title="ABM settings"><Loading /></Wrap>;
  const st = d.settings;
  const save = async (patch: Partial<Settings>, what = "Saved") => { setMsg(""); try { const r = await api<{ settings: Settings }>("/api/abm/settings", patch); setD({ ...d, settings: r.settings }); setSaved(what); setTimeout(() => setSaved(""), 1500); } catch (e) { setMsg((e as Error).message); } };
  const mine = mb.mailboxes.find((m) => m.user_email === mb.me && m.status === "active");
  return (
    <div className={embedded ? "" : "pgnarrow"}>
      {embedded ? (saved ? <div className="small dim">{saved}</div> : null) : <PageHeader title="ABM settings" sub={saved || undefined} />}
      {msg && <ErrorLine>{msg}</ErrorLine>}
      {sp.get("mailbox") === "failed" && <ErrorLine>That mailbox didn&apos;t connect. Try again.</ErrorLine>}
      <Section title={<span id="mailbox">Send from</span>}>
        <List>
          {mb.mailboxes.filter((m) => m.status !== "revoked").map((m) => <Row key={m.user_email} title={m.user_email} meta={m.provider === "gmail" ? "Gmail" : "Outlook"} right={<Status tone={m.status === "active" ? "good" : "warn"}>{m.status === "active" ? "Connected" : "Not finished"}</Status>} />)}
          <Row title="Your mailbox" meta={`Emails for accounts you own go from ${mb.me}`} right={mine
            ? <button className="btn ghost small" onClick={async () => { await api("/api/abm/mailbox", { disconnect: true }); loadMb(); }}>Disconnect</button>
            : <span className="row" style={{ gap: 6 }}>{(["gmail", "outlook"] as const).map((b) => <button key={b} className={`btn small${b === "gmail" ? " primary" : ""}`} disabled={!mb.ready} title={mb.ready ? undefined : "Not available yet · ask your GTM Engineers team"}
                onClick={async () => { try { const r = await api<{ url: string }>("/api/abm/mailbox", { box: b }); window.location.href = r.url; } catch (e) { setMsg((e as Error).message); } }}>Connect {b === "gmail" ? "Gmail" : "Outlook"}</button>)}</span>} />
        </List>
      </Section>

      <LinkedInSettings onError={setMsg} />

      <Section title="Owners">
        <div className="formbox">
          <span className="small dim">Who owns accounts (their mailbox sends)</span>
          <div className="chips">{d.members.map((m) => <button key={m.email} className={st.owners.includes(m.email) ? "on" : ""} onClick={() => save({ owners: st.owners.includes(m.email) ? st.owners.filter((x) => x !== m.email) : [...st.owners, m.email] })}>{m.name || m.email}</button>)}</div>
        </div>
      </Section>

      <Section title="Guardrails">
        <div className="formbox">
          <div className="sxrow"><span title="Emails and tasks per account per week">Weekly cap</span><span className="row" style={{ gap: 6 }}><input key={st.weeklyCap} className="input" type="number" min={1} max={50} step={1} style={{ width: 90 }} aria-label="Weekly cap" defaultValue={st.weeklyCap} onBlur={(e) => { if (Number(e.target.value) !== st.weeklyCap) void save({ weeklyCap: Number(e.target.value) }); }} /><span className="small dim">a week, 1 to 50</span></span></div>
          <div className="sxrow"><span title="A play won't fire again for the same account within this">Re-entry</span><span className="row" style={{ gap: 6 }}><input key={st.reentryDays} className="input" type="number" min={1} max={365} step={1} style={{ width: 90 }} aria-label="Re-entry days" defaultValue={st.reentryDays} onBlur={(e) => { if (Number(e.target.value) !== st.reentryDays) void save({ reentryDays: Number(e.target.value) }); }} /><span className="small dim">days, 1 to 365</span></span></div>
          <div className="sxrow"><span>Leave out</span><div className="chips">{[["customers", "Customers"], ["openDeals", "Open deals"], ["competitors", "Competitors"]].map(([k, l]) => <button key={k} className={st.guard[k!] ? "on" : ""} onClick={() => save({ guard: { ...st.guard, [k!]: !st.guard[k!] } })}>{l}</button>)}</div></div>
          <div className="sxrow"><span>Always</span><span className="small">Every first touch approved · one sequence per person · stop on reply</span></div>
          <label className="sxrow"><span title="Domains, one per line">Competitors</span><textarea className="input" rows={2} aria-label="Competitors" defaultValue={st.competitors.join("\n")} onBlur={(e) => save({ competitors: e.target.value.split(/[\n,]/).map((x) => x.trim()).filter(Boolean) })} /></label>
          <label className="sxrow"><span title="Alerts go to this Slack channel when Slack is connected; otherwise to Review">Slack channel</span><input className="input" aria-label="Slack channel" placeholder="#sales" defaultValue={st.slackChannel} onBlur={(e) => save({ slackChannel: e.target.value })} /></label>
        </div>
      </Section>

      <Section title="Score">
        <div className="formbox">
          <label className="sxrow"><span title="Engaged at this score, with at least one known person">Engaged at</span><input className="input" type="number" min={10} max={90} style={{ width: 90 }} aria-label="Engaged at" defaultValue={st.threshold} onBlur={(e) => save({ threshold: Number(e.target.value) })} /></label>
          {Object.entries(WEIGHT_LABEL).map(([k, l]) => <label key={k} className="sxrow"><span>{l}</span><input className="input" type="number" min={0} max={60} style={{ width: 90 }} aria-label={l} defaultValue={st.weights[k]} onBlur={(e) => save({ weights: { ...st.weights, [k]: Number(e.target.value) } })} /></label>)}
          <span className="small dim" title="Full weight 0–7 days, 0.75× to 30, 0.5× to 89, gone at 90">Signals fade over 90 days</span>
        </div>
      </Section>

      {d.prices && <Section title="Prices (staff only)"><List>{d.prices.map((p) => <Row key={p.action_key} title={p.label} meta={p.action_key} right={<span>{p.credits} / {p.unit}</span>} />)}</List></Section>}
    </div>
  );
}

/** The customer's own visitor provider: on Connections › Website, next to the tag. */
export function LiveProviders() {
  const [pv, err, loadPv] = useLoad<{ providers: Provider[]; notInList: { domain: string; name: string; visits: number; high_intent: number; last_seen: string }[] }>("/api/abm/providers");
  const [msg, setMsg] = useState("");
  if (!pv) return err ? <ErrorLine onRetry={loadPv}>{err}</ErrorLine> : <Loading />;
  return (
    <div>
      {msg && <ErrorLine>{msg}</ErrorLine>}
      <Section title={<span id="visitors">Visitor identification</span>}>
        <span className="small dim">Your visitor ID tool; we read the companies it finds</span>
        <div className="col" style={{ gap: 8, marginTop: 8 }}>{pv.providers.map((p) => <ProviderTile key={p.key} p={p} onChange={loadPv} onError={setMsg} />)}</div>
        {pv.notInList.length > 0 && <List>{pv.notInList.slice(0, 10).map((u) => <Row key={u.domain} icon={<Favicon domain={u.domain} size={18} />} title={u.name || u.domain} meta={`Not in your list · ${u.visits} visits${u.high_intent ? ` · ${u.high_intent} high-intent` : ""} · ${ago(u.last_seen)}`} />)}</List>}
      </Section>

    </div>
  );
}

function ProviderTile({ p, onChange, onError }: { p: Provider; onChange: () => void; onError: (m: string) => void }) {
  const [open, setOpen] = useState(false); const [vals, setVals] = useState<Record<string, string>>({}); const [busy, setBusy] = useState(false);
  const post = async (body: Record<string, unknown>) => { setBusy(true); onError(""); try { await api("/api/abm/providers", body); setOpen(false); onChange(); } catch (e) { onError((e as Error).message); } finally { setBusy(false); } };
  return (
    <div className="formbox">
      <div className="row" style={{ gap: 8 }}>
        <b>{p.label}</b>
        {p.connected && <Status tone={p.status === "failed" ? "bad" : "good"}>{p.status === "failed" ? "Needs attention" : "Connected"}</Status>}
        {p.verified === false && <span className="tag mute" title="Staff: built from the public docs, not yet run on a real account">Unverified</span>}
        <span className="grow" />
        {p.connected ? <>
          {p.via === "api" && <button className="btn small" disabled={busy} onClick={() => post({ sync: true })}>Sync now</button>}
          <button className="btn ghost small" disabled={busy} onClick={() => post({ provider: p.key, disconnect: true })}>Disconnect</button>
        </> : <button className="btn small" onClick={() => (p.via === "webhook" ? post({ provider: p.key }) : setOpen(!open))}>{p.via === "webhook" ? "Get webhook URL" : `Connect ${p.label}`}</button>}
      </div>
      {p.connected && <span className="small dim">{p.error ?? (p.lastSyncAt ? `Last ${p.via === "api" ? "sync" : "push"} ${ago(p.lastSyncAt)} · ${p.synced} companies` : p.via === "api" ? "Syncs every hour" : "Waiting for the first visit data")}</span>}
      {p.connected && p.hookUrl && <div className="row" style={{ gap: 8 }}><input className="input grow mono" readOnly aria-label="Webhook URL" value={p.hookUrl} /><button className="btn small" onClick={() => navigator.clipboard?.writeText(p.hookUrl!).catch(() => {})}>Copy</button></div>}
      {open && !p.connected && <div className="col" style={{ gap: 8 }}>
        {p.fields.map((f) => <label key={f.key} className="sxrow"><span title={f.hint}>{f.label}</span><input className="input" type={f.secret ? "password" : "text"} autoComplete="off" aria-label={f.label} value={vals[f.key] ?? ""} onChange={(e) => setVals({ ...vals, [f.key]: e.target.value })} /></label>)}
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn primary small" disabled={busy || p.fields.some((f) => !vals[f.key]?.trim())} onClick={() => post({ provider: p.key, ...vals })}>{busy ? "Checking…" : `Connect ${p.label}`}</button></div>
      </div>}
    </div>
  );
}
