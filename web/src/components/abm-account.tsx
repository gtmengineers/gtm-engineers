"use client";
// One account page for Outbound and ABM: logo, name, details, links, tier, stage, owner, the 1:1 program chip and one
// main button. Tabs: Plan, Committee, Activity, Assets, Ads, Plays; a research panel on the right that refreshes itself.
// Demo reads lib/abm.tsx; live reads /api/abm. No costs or suppliers.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { Modal } from "./shell";
import { Favicon, Spark, Delta } from "./datatable";
import { Empty, List, PageHeader, Row, Section, Status, Working } from "./ui";
import { Icon } from "./icons";
import { EmailBadge } from "./outbound-audiences";
import { AccountPlays } from "./account-plays-slot";
import { AccountAds } from "./account-ads-slot";
import { AccountAssets } from "./account-assets-slot";
import type { SlotAccount } from "./account-slot-types";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import {
  abm, agoLabel, accOf, daysAgo, daysInStage, industryOf, isFinding, KIND_LABEL, programCheck, programExit, programOf, ROLE_LABEL, ROLES, shortDate, stageAt, trend, useAbm,
  type AbmState, type Role, type Stage, type Tier,
} from "@/lib/abm";
import { reloadAbmRows } from "@/lib/abm-rows";
import { CHANNEL_LABEL, EXIT_LABEL, isDraftChannel, programChip, programWeek, TEMPLATES, type Channel, type ExitOutcome, type TemplateKey } from "@/lib/abm-program";

// ---- one view model for demo and live --------------------------------------------------------------------------------
export const STAGE_LABEL: Record<Stage, string> = { unknown: "Unknown", aware: "Aware", engaged: "Engaged", opportunity: "Opportunity" };
export const STAGE_TONE: Record<Stage, "good" | "warn" | "acc" | "mute"> = { unknown: "mute", aware: "acc", engaged: "warn", opportunity: "good" };
export const roleLabel = (r?: string | null) => (r ? ROLE_LABEL[r as Role] ?? r : "");
type CPerson = { id: string; entityId: string | null; name: string; title: string; email: string; emailStatus?: string; role?: string | null; dnc?: boolean; left?: boolean; replied?: boolean; signals: number };
type TouchV = { id: string; week: number; channel: Channel; role?: string | null; personId?: string | null; personName?: string; owner: string; title: string; brief: string; due: string; status: string; note?: string | null; draftId?: string | null };
type ProgramV = { id: string; template: TemplateKey; state: string; goal: string; pain: string; exit: string[]; weeks: number; owner: string; startAt: string; chip: string; week: number; touches: TouchV[];
  check: { due: boolean; engaged: number; total: number; pct: number; low: boolean; missing: string[]; quiet: string[] }; exitP: { outcome: ExitOutcome; why: string; due: boolean } };
type Act = { id: string; at: string; kind: string; text: string; who: string };
type Target = { abmId: string; tier: Tier; owner: string; stage: Stage; days: number; score: number; delta: number; line?: number[] };
type View = { target: Target | null; people: CPerson[]; program: ProgramV | null; activity: Act[]; research: { lines: [string, string][]; at: string | null; auto: string }; owners: string[] };
type Actions = {
  addToAbm: (tier: Tier) => Promise<void>; setTier: (t: Tier) => Promise<void>; setOwner: (o: string) => Promise<void>; startProgram: (t: TemplateKey) => Promise<void>;
  approve: () => Promise<void>; pause: (on: boolean) => Promise<void>; end: (o: ExitOutcome) => Promise<void>; checkDone: () => Promise<void>;
  editTouch: (id: string, patch: Partial<{ due: string; personId: string | null; channel: Channel; owner: string; title: string }>) => Promise<void>; skipTouch: (id: string, skip: boolean) => Promise<void>;
  addTouch: (t: { channel: Channel; personId?: string; due: string; title: string; owner: string }) => Promise<void>;
  findRole: (r: Role) => Promise<void>; addPerson: (x: { name: string; title: string; email: string; role?: Role }) => Promise<void>;
  setRole: (id: string, r: Role | null) => Promise<void>; setDnc: (id: string, on: boolean) => Promise<void>; setLeft: (id: string, on: boolean) => Promise<void>;
};

const DAY = 864e5;
function demoView(p: AbmState, id: string, record: any): View {
  const a = accOf(p, id);
  const own = p.people.filter((x) => x.accountId === id);
  const extra = (record?.people ?? []).filter((r: any) => !own.some((x) => x.id === r.id)).map((r: any): CPerson => ({ id: r.id, entityId: r.id, name: r.name, title: r.attrs?.title ?? "", email: r.attrs?.email ?? "", emailStatus: r.attrs?.email_status, role: null, signals: 0 }));
  const people: CPerson[] = [...own.map((x) => ({ id: x.id, entityId: x.id.startsWith("v-") ? null : x.id, name: x.name, title: x.title, email: x.email, emailStatus: x.emailStatus, role: x.role, dnc: x.dnc, left: x.left, replied: !!x.replied, signals: p.signals.filter((s) => s.personId === x.id).length })), ...extra];
  const g = programOf(p, id);
  let program: ProgramV | null = null;
  if (g) {
    const c = programCheck(p, g); const e = programExit(p, g);
    program = { id: g.id, template: g.template, state: g.state, goal: g.goal, pain: g.pain, exit: g.exit, weeks: g.weeks, owner: g.owner, startAt: g.startAt, chip: programChip(g), week: programWeek(g.startAt) + 1,
      touches: g.touches.map((t) => ({ ...t, personName: p.people.find((x) => x.id === t.personId)?.name, draftId: t.draftId })),
      check: { ...c, due: g.state === "approved" && programWeek(g.startAt) >= 3 && !g.checkDone }, exitP: { ...e, due: g.state === "approved" && programWeek(g.startAt) >= g.weeks - 1 } };
  }
  const nm = (pid?: string) => p.people.find((x) => x.id === pid)?.name;
  const act: Act[] = [
    ...p.signals.filter((s) => s.accountId === id).map((s) => ({ id: s.id, at: s.at, kind: KIND_LABEL[s.kind], text: s.text, who: s.kind === "visit" || s.kind === "ad" || s.kind === "form" || s.kind === "email" ? nm(s.personId) ?? "Someone at the company" : s.kind === "job" ? nm(s.personId) ?? "LinkedIn" : "Research" })),
    ...p.drafts.filter((d) => d.accountId === id && d.state !== "writing").map((d) => ({ id: `d${d.id}`, at: d.sentAt ?? d.createdAt, kind: d.state === "sent" ? "Emails" : "Drafts", text: d.state === "sent" ? `Sent “${d.subject}” to ${nm(d.personId)}` : d.state === "skipped" ? `Skipped the email to ${nm(d.personId)} · ${d.skipped}` : `Drafted an email to ${nm(d.personId)}`, who: d.state === "sent" ? `${a?.owner ?? "Owner"} · from their mailbox` : d.state === "skipped" ? a?.owner ?? "Owner" : "Your Claude" })),
    ...p.tasks.filter((t) => t.accountId === id).map((t) => ({ id: `t${t.id}`, at: t.done ?? t.createdAt, kind: "Tasks", text: `${t.done ? "Done: " : ""}${t.text}`, who: t.owner ?? a?.owner ?? "Owner" })),
    ...p.campaigns.flatMap((c) => c.results.filter((r) => r.accountId === id && r.impressions).map((r) => ({ id: `c${c.id}`, at: c.launchedAt ?? new Date().toISOString(), kind: "Ads", text: `${c.name}: ${r.impressions.toLocaleString("en-US")} impressions, ${r.clicks} clicks`, who: "LinkedIn Ads" }))),
    ...p.pages.filter((v) => v.scope === "account" && v.key === id && v.views).map((v) => ({ id: `p${v.id}`, at: v.updatedAt, kind: "Pages", text: `${v.views} views of the 1:1 page, ${v.clicks} clicks`, who: "Website" })),
    ...p.programs.filter((x) => x.accountId === id && x.approvedAt).map((x) => ({ id: `g${x.id}`, at: x.approvedAt!, kind: "Program", text: `1:1 program started (${TEMPLATES.find((t) => t.key === x.template)?.name})`, who: x.owner })),
  ].sort((x, y) => y.at.localeCompare(x.at));
  const recent = (k: string[]) => p.signals.filter((s) => s.accountId === id && k.includes(s.kind) && daysAgo(s.at) < 90);
  const lines: [string, string][] = [];
  if (record?.record?.attrs?.about) lines.push(["About", record.record.attrs.about]);
  if (a) lines.push(["Why", a.why]);
  for (const s of recent(["hiring", "funding", "job"]).slice(0, 4)) lines.push([KIND_LABEL[s.kind].replace(/s$/, ""), `${s.text} · ${agoLabel(s.at)}`]);
  const visits = recent(["visit"]); if (visits.length) lines.push(["Site", `${visits.length} visit${visits.length > 1 ? "s" : ""} in 90 days · last ${agoLabel(visits[0]!.at).toLowerCase()}`]);
  if (a?.openDeal) lines.push(["Deal", `${a.openDeal.stage}${a.openDeal.amount ? ` · $${a.openDeal.amount.toLocaleString("en-US")}` : ""}`]);
  return {
    target: a?.tier ? (() => { const t = trend(p, a); return { abmId: a.id, tier: a.tier!, owner: a.owner, stage: stageAt(p, a), days: daysInStage(p, a), score: t.line[13]!, delta: t.delta, line: t.line }; })() : null,
    people, program, activity: act, research: { lines, at: a?.researchAt ?? null, auto: "Refreshes every day" }, owners: p.settings.owners,
  };
}

function useDemo(id: string, record: any): [View | null, Actions] {
  const p = useAbm();
  const view = useMemo(() => (record ? demoView(p, id, record) : null), [p, id, record]);
  // Research refreshes itself: older than a day → refresh when the page opens.
  const at = accOf(p, id)?.researchAt;
  useEffect(() => { if (accOf(p, id)?.tier && (!at || Date.now() - new Date(at).getTime() > DAY)) abm.refreshResearch(id); }, [id, at]); // eslint-disable-line react-hooks/exhaustive-deps
  const g = () => programOf(p, id)!;
  const r = record?.record;
  const actions: Actions = {
    addToAbm: async (tier) => { abm.addTargets([{ id, name: r?.name ?? r?.attrs?.company ?? r?.key, domain: r?.attrs?.domain ?? r?.key, employees: Number(r?.attrs?.employees) || null, country: r?.attrs?.country ?? null }], tier); },
    setTier: async (t) => abm.setTier([id], t), setOwner: async (o) => abm.setOwner([id], o),
    startProgram: async (t) => {
      if (!accOf(p, id)) abm.addTargets([{ id, name: r?.name ?? r?.key, domain: r?.attrs?.domain ?? r?.key, employees: Number(r?.attrs?.employees) || null, country: r?.attrs?.country ?? null }], 1);
      abm.startProgram(id, t);
    },
    approve: async () => abm.approveProgram(g().id), pause: async (on) => abm.pauseProgram(g().id, on), end: async (o) => abm.endProgram(g().id, o), checkDone: async () => abm.checkDone(g().id),
    editTouch: async (tid, patch) => abm.editTouch(g().id, tid, patch as never), skipTouch: async (tid, skip) => abm.skipTouch(g().id, tid, skip), addTouch: async (t) => abm.addTouch(g().id, t),
    findRole: (role) => abm.findRole(id, role), addPerson: (x) => abm.addPerson(id, x),
    setRole: async (pid, role) => abm.setRole(pid, role ?? undefined), setDnc: async (pid, on) => abm.setDnc(pid, on), setLeft: async (pid, on) => abm.markLeft(pid, on),
  };
  return [view, actions];
}

async function call(path: string, body?: unknown, method = "POST") {
  const r = await fetch(path, { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't work. Try again.");
  return j;
}
function useLiveAcc(id: string, record: any): [View | null, Actions, string] {
  const [v, setV] = useState<View | null>(null); const [err, setErr] = useState("");
  const [abmId, setAbmId] = useState<string | null>(null);
  const load = useCallback(async () => {
    try {
      const list = await fetch("/api/abm/accounts", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { accounts: [] }));
      const a = (list.accounts ?? []).find((x: any) => x.entityId === id);
      const st: any = await fetch("/api/abm/settings", { cache: "no-store" }).then((r) => (r.ok ? r.json() : {})).catch(() => ({}));
      const owners: string[] = st.settings?.owners ?? [];
      const recPeople: CPerson[] = (record?.people ?? []).map((r: any) => ({ id: r.id, entityId: r.id, name: r.name, title: r.attrs?.title ?? "", email: r.attrs?.email ?? "", emailStatus: r.attrs?.email_status, role: null, signals: 0 }));
      const recAct: Act[] = (record?.timeline ?? []).map((t: any, i: number) => ({ id: `r${i}`, at: t.at, kind: String(t.what).startsWith("Sent") ? "Emails" : "Plays", text: t.what, who: String(t.what).startsWith("Sent") ? "Sequencer" : "Plays" }));
      if (!a) { setAbmId(null); setV({ target: null, people: recPeople, program: null, activity: recAct, research: { lines: record?.record?.attrs?.about ? [["About", record.record.attrs.about]] : [], at: null, auto: "Refreshes every Monday once it's in ABM" }, owners }); return; }
      setAbmId(a.id);
      const [d, pl] = await Promise.all([call(`/api/abm/accounts/${a.id}`, undefined, "GET").catch(() => null), fetch(`/api/abm/programs?account=${a.id}`, { cache: "no-store" }).then((r) => r.json()).catch(() => ({ programs: [] }))]);
      const cur = (pl.programs ?? []).sort((x: any, y: any) => Number(x.state === "ended") - Number(y.state === "ended") || String(y.createdAt).localeCompare(String(x.createdAt)))[0];
      const g = cur ? await fetch(`/api/abm/programs/${cur.id}`, { cache: "no-store" }).then((r) => r.json()) : null;
      const people: CPerson[] = (d?.people ?? []).map((x: any) => ({ id: x.id, entityId: x.entity_id, name: x.name, title: x.title, email: x.email ?? "", emailStatus: x.email_status ?? undefined, role: x.role, dnc: x.dnc, left: !!x.left_at, replied: !!x.replied_at, signals: (d?.signals ?? []).filter((s: any) => s.person_id === x.id).length }));
      const sig = (d?.signals ?? []) as any[];
      const act: Act[] = [
        ...sig.map((s) => ({ id: s.id, at: s.at, kind: s.label, text: `${s.label}${s.detail?.path ? ` ${s.detail.path}` : s.detail?.title ? ` · ${s.detail.title}` : ""}`, who: people.find((x) => x.id === s.person_id)?.name ?? (s.source === "enrich" ? "Research" : s.source === "tag" ? "Website" : s.source ?? "Someone") })),
        ...(d?.actions ?? []).map((x: any) => ({ id: x.id, at: x.sent_at ?? x.created_at, kind: x.kind === "email" ? "Emails" : "Tasks", text: `${x.kind === "email" ? (x.status === "sent" ? "Sent" : x.status === "review" ? "Draft" : x.status) : "Task"}: ${x.subject || x.play}`, who: x.status === "sent" ? `${a.owner ?? "Owner"} · from their mailbox` : x.kind === "email" ? "Your AI" : a.owner ?? "Owner" })),
        ...recAct,
      ].sort((x, y) => String(y.at).localeCompare(String(x.at)));
      const research = sig.filter((s) => ["hiring", "funding", "news", "job_change"].includes(s.kind));
      setV({
        target: { abmId: a.id, tier: a.tier, owner: a.owner ?? "", stage: a.stage, days: a.daysInStage, score: a.score, delta: a.delta },
        people: [...people, ...recPeople.filter((r) => !people.some((x) => x.entityId === r.entityId))], activity: act, owners,
        research: { lines: [...(record?.record?.attrs?.about ? [["About", record.record.attrs.about] as [string, string]] : []), ...research.slice(0, 5).map((s) => [s.label, `${s.detail?.title ?? s.detail?.headline ?? ""} · ${agoLabel(s.at)}`] as [string, string])], at: research[0]?.at ?? null, auto: "Refreshes every Monday" },
        program: g ? { id: g.id, template: g.template, state: g.state, goal: g.goal, pain: g.pain, exit: g.exit, weeks: g.weeks, owner: g.owner ?? "", startAt: g.startAt, chip: g.chip, week: g.week,
          touches: g.touches.map((t: any) => ({ ...t, owner: t.owner ?? "", draftId: t.actionId })), check: g.check, exitP: g.exitProposal } : null,
      });
    } catch (e) { setErr((e as Error).message); }
  }, [id, record]);
  useEffect(() => { if (record) load(); }, [load, record]);
  const progId = () => v?.program?.id ?? "";
  const run = (f: () => Promise<unknown>) => async () => { setErr(""); try { await f(); await load(); reloadAbmRows(); } catch (e) { setErr((e as Error).message); } };
  const actions: Actions = {
    addToAbm: (tier) => run(() => call("/api/abm/accounts", { picks: [{ entityId: id, tier }] }))(),
    setTier: (t) => run(() => call(`/api/abm/accounts/${abmId}`, { tier: t }, "PATCH"))(), setOwner: (o) => run(() => call(`/api/abm/accounts/${abmId}`, { owner: o }, "PATCH"))(),
    startProgram: (t) => run(() => call("/api/abm/programs", abmId ? { accountId: abmId, template: t } : { entityIds: [id], template: t }))(),
    approve: () => run(() => call(`/api/abm/programs/${progId()}`, { do: "approve" }))(), pause: (on) => run(() => call(`/api/abm/programs/${progId()}`, { do: on ? "pause" : "resume" }))(),
    end: (o) => run(() => call(`/api/abm/programs/${progId()}`, { do: "end", outcome: o }))(), checkDone: () => run(() => call(`/api/abm/programs/${progId()}`, { do: "check-done" }))(),
    editTouch: (tid, patch) => run(() => call(`/api/abm/programs/${progId()}/touches/${tid}`, patch, "PATCH"))(), skipTouch: (tid, skip) => run(() => call(`/api/abm/programs/${progId()}/touches/${tid}`, { skip }, "PATCH"))(),
    addTouch: (t) => run(() => call(`/api/abm/programs/${progId()}/touches`, t))(),
    findRole: (role) => run(() => call(`/api/abm/accounts/${abmId}/find-people`, { role }))(), addPerson: (x) => run(() => call(`/api/abm/accounts/${abmId}/people`, x))(),
    setRole: (pid, role) => run(() => call(`/api/abm/people/${pid}`, { role }, "PATCH"))(), setDnc: (pid, on) => run(() => call(`/api/abm/people/${pid}`, { dnc: on }, "PATCH"))(), setLeft: (pid, on) => run(() => call(`/api/abm/people/${pid}`, { left: on }, "PATCH"))(),
  };
  return [v, actions, err];
}

// ---- the page --------------------------------------------------------------------------------------------------------
const nice = (n: string) => (n && n === n.toLowerCase() && !n.includes(" ") && !n.includes("@") ? n.replace(/\.[a-z.]+$/, "").replace(/^./, (c) => c.toUpperCase()) : n);
const initials = (n: string) => n.split(/\s+/).map((x) => x[0]).join("").slice(0, 2).toUpperCase();

export function AccountPage({ id }: { id: string }) {
  const [record, setRecord] = useState<any>(null);
  useEffect(() => { fetch(`/api/outbound/records/${id}`, { cache: "no-store" }).then((r) => r.json()).then(setRecord).catch(() => setRecord({ error: true })); }, [id]);
  if (!record) return <div className="small dim">Loading…</div>;
  if (record.error) return <Empty icon="search" title="Not found" action={<Link className="btn" href="/outbound/accounts">Accounts</Link>} />;
  return isLive() ? <LiveBody id={id} record={record} /> : <DemoBody id={id} record={record} />;
}
function DemoBody({ id, record }: { id: string; record: any }) { const [v, a] = useDemo(id, record); return <Body id={id} record={record} v={v} a={a} err="" />; }
function LiveBody({ id, record }: { id: string; record: any }) { const [v, a, err] = useLiveAcc(id, record); return <Body id={id} record={record} v={v} a={a} err={err} />; }

function Body({ id, record, v, a, err }: { id: string; record: any; v: View | null; a: Actions; err: string }) {
  const s = useStore(); const router = useRouter(); const qs = useSearchParams();
  const r = record.record; const at = r.attrs ?? {};
  const name = nice(r.name ?? at.company ?? r.key); const domain = at.domain ?? r.key;
  const industry = industryOf(name, at.industry); const employees = Number(at.employees) || null;
  const [starting, setStarting] = useState(false);
  const t = v?.target; const g = v?.program;
  const active = g && g.state !== "ended";
  const tabs = ([["plan", "Plan"], ["committee", "Buying group"], ["activity", "Activity"], ["assets", "Assets"], ["ads", "Ads"], ["plays", "Plays"]] as const).filter(([k]) => k !== "plan" || t || g);
  const want = qs.get("tab");
  const tab = tabs.some(([k]) => k === want) ? want! : g && g.state !== "ended" ? "plan" : "committee";
  const setTab = (k: string) => router.replace(`/outbound/accounts/${id}?tab=${k}`, { scroll: false });
  const mayApprove = can(s, "abm", "approve");
  const slot: SlotAccount = { entityId: id, abmAccountId: t?.abmId ?? null, name, domain, tier: t?.tier ?? null, industry, employees };
  const linkedin = at.linkedin_url ?? at.company_linkedin ?? `https://www.linkedin.com/search/results/companies/?keywords=${encodeURIComponent(name)}`;
  const primary = at.customer === "yes" || at.dnc === "yes" ? null
    : !t ? <button className="btn primary small" onClick={() => a.addToAbm(3)}>Add to ABM</button>
    : !active ? <button className="btn primary small" onClick={() => setStarting(true)}>Start 1:1 program</button> : null;
  return (
    <div className="acct">
      <PageHeader back={["/outbound/accounts", "Accounts"]} icon={<Favicon domain={domain} name={name} size={40} />}
        title={name}
        sub={<span className="acctsub">{[industry, employees ? `${employees} people` : null, at.country].filter(Boolean).join(" · ")}<span className="dim"> · </span><a href={`https://${domain}`} target="_blank" rel="noopener noreferrer">{domain}<Icon name="out" size={11} /></a><span className="dim"> · </span><a href={linkedin} target="_blank" rel="noopener noreferrer">LinkedIn<Icon name="out" size={11} /></a></span>}
        actions={<>
          {at.customer === "yes" && <Status tone="good">Customer</Status>}{at.dnc === "yes" && <Status tone="bad">Never contact</Status>}
          {!t && !primary ? null : !t && <button className="btn small" onClick={() => setStarting(true)}>Start 1:1 program</button>}
          {g?.state === "approved" && <button className="btn small" onClick={() => a.pause(true)}>Pause program</button>}
          {g?.state === "paused" && <button className="btn small" onClick={() => a.pause(false)}>Resume program</button>}
          {(g?.state === "approved" || g?.state === "paused") && <EndButton onEnd={a.end} proposed={g.exitP.outcome} />}
          {primary}
        </>} />
      {t && (
        <div className="acctchips">
          <TierSelect tier={t.tier} onChange={a.setTier} />
          <span title={`${STAGE_LABEL[t.stage]} for ${t.days} days`}><Status tone={STAGE_TONE[t.stage]}>{STAGE_LABEL[t.stage]}</Status><span className="dim small"> · {t.days >= 119 ? "120+" : t.days} d</span></span>
          <span className="acctscore" title="Score 0–100 from signals, with decay · 14 days"><b>{t.score}</b>{t.line && <Spark data={t.line} w={48} h={16} tone="var(--ag-outbound)" />}<Delta n={t.delta} /></span>
          <span className="acctowner"><span className="dim small">Owner</span><select className="input acctsel" aria-label="Owner" value={t.owner} onChange={(e) => a.setOwner(e.target.value)}>{[...new Set([t.owner, ...v!.owners].filter(Boolean))].map((o) => <option key={o}>{o}</option>)}</select></span>
          {g && <button className="tag acc" onClick={() => setTab("plan")} title="Open the plan">{g.chip}</button>}
        </div>
      )}
      {err && <div className="flag red small" style={{ marginBottom: 12 }}><span>{err}</span></div>}
      <div className="acctgrid">
        <div style={{ minWidth: 0 }}>
          <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>{tabs.map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}{k === "committee" && v ? <span className="dim"> {committeeCount(v.people)}</span> : null}</button>)}</div>
          {!v ? <div className="small dim">Loading…</div>
            : tab === "plan" ? <PlanTab v={v} a={a} mayApprove={mayApprove} />
            : tab === "committee" ? <CommitteeTab v={v} a={a} id={id} name={name} target={!!t} />
            : tab === "activity" ? <ActivityTab items={v.activity} />
            : tab === "assets" ? <AccountAssets account={slot} />
            : tab === "ads" ? <AccountAds account={slot} />
            : <AccountPlays account={slot} />}
        </div>
        <Research v={v} record={record} industry={industry} />
      </div>
      {starting && <StartProgram name={name} onClose={() => setStarting(false)} onStart={async (tk) => { setStarting(false); await a.startProgram(tk); setTab("plan"); }} />}
    </div>
  );
}
const committeeCount = (ps: CPerson[]) => `${new Set(ps.filter((p) => p.role && !p.left && !p.dnc).map((p) => p.role)).size}/5`;

function TierSelect({ tier, onChange }: { tier: Tier; onChange: (t: Tier) => void }) {
  return <select className={`tiersel t${tier}`} aria-label="Tier" title="Tier 1: 1:1 · Tier 2: 1:few · Tier 3: on signals" value={tier} onChange={(e) => onChange(Number(e.target.value) as Tier)}>{[1, 2, 3].map((n) => <option key={n} value={n}>Tier {n}</option>)}</select>;
}

function EndButton({ onEnd, proposed }: { onEnd: (o: ExitOutcome) => void; proposed: ExitOutcome }) {
  const [open, setOpen] = useState(false);
  return (
    <span style={{ position: "relative" }}>
      <button className="btn small" onClick={() => setOpen(!open)} aria-expanded={open}>End program</button>
      {open && <div className="menu acctmenu" onMouseLeave={() => setOpen(false)}>{(["deal", "tier2", "stop"] as ExitOutcome[]).map((o) => <button key={o} onClick={() => { setOpen(false); onEnd(o); }}>{EXIT_LABEL[o]}{o === proposed ? <span className="dim"> · suggested</span> : null}</button>)}</div>}
    </span>
  );
}

export function StartProgram({ name, onClose, onStart }: { name: string; onClose: () => void; onStart: (t: TemplateKey) => void }) {
  const [t, setT] = useState<TemplateKey>("tier1");
  return (
    <Modal onClose={onClose}>
      <h3>Start a 1:1 program for {name}</h3>
      <div className="col" style={{ gap: 8, margin: "12px 0" }}>{TEMPLATES.map((x) => (
        <label key={x.key} className={`acctpick${t === x.key ? " on" : ""}`}><input type="radio" name="tpl" checked={t === x.key} onChange={() => setT(x.key)} /><span className="col" style={{ gap: 2, minWidth: 0 }}><b className="small">{x.name}</b><span className="tiny dim">{x.line}</span></span></label>))}</div>
      <div className="small dim">The agent fills the plan from the account and its buying group. You approve it before anything goes out.</div>
      <div className="row" style={{ justifyContent: "flex-end", gap: 8, marginTop: 16 }}><button className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" onClick={() => onStart(t)}>Fill the plan</button></div>
    </Modal>
  );
}

// ---- Plan ------------------------------------------------------------------------------------------------------------
const TOUCH_TONE: Record<string, ["good" | "warn" | "acc" | "mute" | "bad", string]> = { planned: ["mute", "Planned"], drafted: ["acc", "In Review"], task: ["acc", "Task open"], sent: ["good", "Sent"], done: ["good", "Done"], skipped: ["mute", "Skipped"], blocked: ["warn", "On hold"] };
const day = (d: string) => new Date(d).toISOString().slice(0, 10);

function PlanTab({ v, a, mayApprove }: { v: View; a: Actions; mayApprove: boolean }) {
  const g = v.program;
  const [adding, setAdding] = useState(false);
  if (!g) return <Empty icon="calendar" title="No 1:1 program yet" text="Start one from the top: pick a template, the agent fills a dated plan, you approve it." />;
  if (g.state === "writing") return <Working>The agent is filling the plan from the account and its buying group</Working>;
  const people = v.people.filter((p) => !p.left && !p.dnc);
  const weeks = [...new Set(g.touches.map((x) => x.week))].sort((x, y) => x - y);
  const editable = (x: TouchV) => x.status === "planned" || x.status === "blocked";
  const channels = new Set(g.touches.filter((x) => x.status !== "skipped").map((x) => x.channel)).size;
  return (
    <div className="col" style={{ gap: 16 }}>
      {g.state === "draft" && (
        <div className="flag amber"><span><b>First review: approve the plan.</b> Emails then go to Review as drafts on the date; the rest become dated tasks.</span>
          <button className="btn primary small" disabled={!mayApprove} title={mayApprove ? undefined : "You can edit here but not approve. Ask an owner or admin."} onClick={() => a.approve()}>Approve plan</button></div>
      )}
      {g.check.due && (
        <div className={`flag ${g.check.low ? "amber" : "done"}`}><span><b>Week 4 check:</b> {g.check.engaged} of {g.check.total} roles engaged ({g.check.pct}%).{g.check.low ? " Under half: add people." : " On track."}</span>
          <span className="row" style={{ gap: 6 }}>{g.check.low && g.check.missing.slice(0, 2).map((r) => <button key={r} className="btn small" onClick={() => a.findRole(r as Role)}>Find {roleLabel(r).toLowerCase()}</button>)}<button className="btn ghost small" onClick={() => a.checkDone()}>Done</button></span></div>
      )}
      {g.exitP.due && g.state !== "ended" && (
        <div className="flag amber"><span><b>Week {g.weeks}: decide the exit.</b> {g.exitP.why}</span>
          <span className="row" style={{ gap: 6 }}>{(["deal", "tier2", "stop"] as ExitOutcome[]).map((o) => <button key={o} className={`btn small${o === g.exitP.outcome ? " primary" : ""}`} onClick={() => a.end(o)}>{EXIT_LABEL[o]}</button>)}</span></div>
      )}
      <div className="planhead card">
        <dl className="abmdl">
          <dt>Goal</dt><dd>{g.goal}</dd>
          <dt>Pain</dt><dd title="The agent's hypothesis, from the account's signals and your Brain">{g.pain}</dd>
          <dt>Exit</dt><dd>{g.exit.join(" · ")}</dd>
          <dt>Plan</dt><dd>{TEMPLATES.find((x) => x.key === g.template)?.name} · {g.touches.length} touches · {channels} channels · {g.state === "draft" ? "starts when approved" : `started ${shortDate(g.startAt)}`} · owner {g.owner}</dd>
        </dl>
      </div>
      <div className="tcard planwrap"><table className="dt plan">
        <thead><tr><th style={{ width: 132 }}>Date</th><th style={{ width: 136 }}>Channel</th><th>Touch</th><th style={{ width: 150 }}>Person</th><th style={{ width: 104 }}>Owner</th><th style={{ width: 104 }}>Status</th><th style={{ width: 76 }} /></tr></thead>
        {weeks.map((w) => (
          <tbody key={w}>
            <tr className="planweek"><td colSpan={7}>Week {w + 1}</td></tr>
            {g.touches.filter((x) => x.week === w).map((x) => { const [tone, l] = TOUCH_TONE[x.status] ?? ["mute", x.status]; const ed = editable(x); return (
              <tr key={x.id} className={x.status === "skipped" ? "muted" : ""}>
                <td>{ed ? <input className="input plancell" type="date" aria-label="Date" value={day(x.due)} onChange={(e) => e.target.value && a.editTouch(x.id, { due: new Date(`${e.target.value}T09:00:00`).toISOString() })} /> : <span className="small">{shortDate(x.due)}</span>}</td>
                <td>{ed ? <select className="input plancell" aria-label="Channel" value={x.channel} onChange={(e) => a.editTouch(x.id, { channel: e.target.value as Channel })}>{(Object.keys(CHANNEL_LABEL) as Channel[]).map((c) => <option key={c} value={c}>{CHANNEL_LABEL[c]}</option>)}</select> : <span className="small">{CHANNEL_LABEL[x.channel]}</span>}</td>
                <td className="wrap"><span className="small">{x.title}</span>{x.note && <span className="tiny dim" style={{ display: "block" }}>{x.note}</span>}</td>
                <td>{ed && x.channel !== "page" && x.channel !== "ads" ? <select className="input plancell" aria-label="Person" value={x.personId ?? ""} onChange={(e) => a.editTouch(x.id, { personId: e.target.value || null })}><option value="">{x.role ? `No ${roleLabel(x.role).toLowerCase()} yet` : "Nobody"}</option>{people.map((p) => <option key={p.id} value={p.id}>{p.name}{p.role ? ` · ${roleLabel(p.role)}` : ""}</option>)}</select> : <span className="small">{x.personName ?? (x.channel === "page" || x.channel === "ads" ? "Account" : "–")}</span>}</td>
                <td>{ed ? <select className="input plancell" aria-label="Owner" value={x.owner} onChange={(e) => a.editTouch(x.id, { owner: e.target.value })}>{[...new Set([x.owner, ...v.owners].filter(Boolean))].map((o) => <option key={o}>{o}</option>)}</select> : <span className="small">{x.owner}</span>}</td>
                <td><Status tone={tone}>{l}</Status></td>
                <td className="num">{x.status === "drafted" && x.draftId ? <Link className="btn ghost small" href={isLive() ? "/outbound/review" : `/outbound/review?d=${x.draftId}`}>Open</Link>
                  : ed ? <button className="btn ghost small" title="Skip this touch" onClick={() => a.skipTouch(x.id, true)}>Skip</button>
                  : x.status === "skipped" && g.state !== "ended" ? <button className="btn ghost small" onClick={() => a.skipTouch(x.id, false)}>Undo</button> : null}</td>
              </tr>); })}
          </tbody>
        ))}
      </table></div>
      {g.state !== "ended" && (adding ? <AddTouch v={v} onAdd={async (t) => { await a.addTouch(t); setAdding(false); }} onCancel={() => setAdding(false)} owner={g.owner} start={g.startAt} />
        : <div><button className="btn small" onClick={() => setAdding(true)}><Icon name="plus" size={14} />Add touch</button></div>)}
    </div>
  );
}

function AddTouch({ v, onAdd, onCancel, owner, start }: { v: View; onAdd: (t: { channel: Channel; personId?: string; due: string; title: string; owner: string }) => void; onCancel: () => void; owner: string; start: string }) {
  const [c, setC] = useState<Channel>("email"); const [pid, setPid] = useState(""); const [d, setD] = useState(day(new Date(Math.max(Date.now(), new Date(start).getTime()) + 2 * DAY).toISOString())); const [title, setTitle] = useState("");
  const who = v.people.find((p) => p.id === pid);
  return (
    <div className="card row" style={{ padding: 12, gap: 8, flexWrap: "wrap" }}>
      <select className="input plancell" style={{ width: 150 }} aria-label="Channel" value={c} onChange={(e) => setC(e.target.value as Channel)}>{(Object.keys(CHANNEL_LABEL) as Channel[]).map((x) => <option key={x} value={x}>{CHANNEL_LABEL[x]}</option>)}</select>
      <select className="input plancell" style={{ width: 170 }} aria-label="Person" value={pid} onChange={(e) => setPid(e.target.value)}><option value="">Person</option>{v.people.filter((p) => !p.left && !p.dnc).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
      <input className="input plancell" style={{ width: 150 }} type="date" aria-label="Date" value={d} onChange={(e) => setD(e.target.value)} />
      <input className="input grow" aria-label="What" placeholder={`${CHANNEL_LABEL[c]}${who ? ` to ${who.name.split(" ")[0]}` : ""}`} value={title} onChange={(e) => setTitle(e.target.value)} />
      <button className="btn small" disabled={isDraftChannel(c) && !pid} title={isDraftChannel(c) && !pid ? "Pick who it goes to" : undefined} onClick={() => onAdd({ channel: c, personId: pid || undefined, due: new Date(`${d}T09:00:00`).toISOString(), title: title.trim() || `${CHANNEL_LABEL[c]}${who ? ` to ${who.name.split(" ")[0]}` : ""}`, owner })}>Add touch</button>
      <button className="btn ghost small" onClick={onCancel}>Cancel</button>
    </div>
  );
}

// ---- Committee -------------------------------------------------------------------------------------------------------
function CommitteeTab({ v, a, id, name, target }: { v: View; a: Actions; id: string; name: string; target: boolean }) {
  const [adding, setAdding] = useState<Role | "" | null>(null);
  const live = v.people.filter((p) => !p.left);
  const filled = ROLES.filter((r) => live.some((p) => p.role === r && !p.dnc));
  const left = v.people.filter((p) => p.left);
  const others = v.people.filter((p) => !p.role && !p.left);
  if (!target) return (
    <div className="col" style={{ gap: 12 }}>
      <div className="small dim">Add {name} to ABM to map its buying group by role.</div>
      {v.people.length ? <List>{v.people.map((p) => <PersonRow key={p.id} p={p} a={a} target={false} />)}</List> : <Empty icon="users" title="No one found yet" />}
    </div>
  );
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="covmeter" title={`Roles with someone you can reach: ${filled.map(roleLabel).join(", ") || "none"}`}>
        <span className="small"><b>{filled.length} of 5 roles</b> covered</span>
        <span className="covbar">{ROLES.map((r) => <i key={r} className={filled.includes(r) ? "on" : ""} title={roleLabel(r)} />)}</span>
        <span className="grow" />
        <button className="btn small" onClick={() => setAdding("")}><Icon name="plus" size={14} />Add person</button>
      </div>
      {left.map((p) => <div key={p.id} className="flag amber small"><span><b>{p.name} left {name}</b>{p.role ? ` · was your ${roleLabel(p.role).toLowerCase()}` : ""}. Nothing more goes to them.</span>{p.role && !filled.includes(p.role as Role) && <button className="btn small" onClick={() => a.findRole(p.role as Role)}>Find a new {roleLabel(p.role).toLowerCase()}</button>}</div>)}
      {adding !== null && <AddPerson role={adding || undefined} onAdd={async (x) => { await a.addPerson(x); setAdding(null); }} onCancel={() => setAdding(null)} />}
      {ROLES.map((r) => { const ps = live.filter((p) => p.role === r); return (
        <div key={r} className="slot">
          <div className="slothead"><b className="small">{roleLabel(r)}</b>{!ps.some((p) => !p.dnc) && <span className="tiny warnt">Missing</span>}</div>
          {ps.length ? <List>{ps.map((p) => <PersonRow key={p.id} p={p} a={a} target />)}</List> : (
            <div className="slotempty"><span className="small dim">No {roleLabel(r).toLowerCase()} yet</span><span className="grow" />
              {isFinding(id, r) ? <span className="small dim">Looking…</span> : <button className="btn small" onClick={() => a.findRole(r)}>Find person</button>}
              <button className="btn ghost small" onClick={() => setAdding(r)}>Add person</button></div>
          )}
        </div>); })}
      {others.length > 0 && <Section title={<>Others at {name} <span className="dim" style={{ fontWeight: 400 }}>{others.length}</span></>}><List>{others.map((p) => <PersonRow key={p.id} p={p} a={a} target />)}</List></Section>}
    </div>
  );
}

function PersonRow({ p, a, target }: { p: CPerson; a: Actions; target: boolean }) {
  return (
    <div className={`lrow personrow${p.dnc ? " muted" : ""}`}>
      <span className="ob-av">{initials(p.name)}</span>
      <span className="lmain">
        <span className="ltitle">{p.entityId ? <Link href={`/outbound/people/${p.entityId}`}>{p.name}</Link> : p.name}{p.replied && <Status tone="good">Replied</Status>}{p.dnc && <span className="tag bad">Do not contact</span>}</span>
        <span className="lmeta">{p.title}{p.email && <> · {p.email} <EmailBadge s={p.emailStatus} /></>}{p.signals ? ` · ${p.signals} signal${p.signals > 1 ? "s" : ""}` : ""}</span>
      </span>
      {target && <span className="lright">
        <select className="input acctsel" aria-label={`Role for ${p.name}`} value={p.role ?? ""} onChange={(e) => a.setRole(p.id, (e.target.value || null) as Role | null)}><option value="">No role</option>{ROLES.map((r) => <option key={r} value={r}>{roleLabel(r)}</option>)}</select>
        <button className="btn ghost small" title={p.dnc ? "Allow contact again" : "Never contact this person (also on Outbound's list)"} onClick={() => a.setDnc(p.id, !p.dnc)}>{p.dnc ? "Allow contact" : "Do not contact"}</button>
        <button className="btn ghost small" title="They left the company: nothing more goes to them" onClick={() => a.setLeft(p.id, true)}>Left</button>
      </span>}
    </div>
  );
}

function AddPerson({ role, onAdd, onCancel }: { role?: Role; onAdd: (x: { name: string; title: string; email: string; role?: Role }) => void; onCancel: () => void }) {
  const [x, setX] = useState({ name: "", title: "", email: "", role: role ?? ("" as Role | "") });
  return (
    <div className="card row" style={{ padding: 12, gap: 8, flexWrap: "wrap" }}>
      <input className="input" style={{ width: 160 }} aria-label="Name" placeholder="Name" value={x.name} onChange={(e) => setX({ ...x, name: e.target.value })} autoFocus />
      <input className="input" style={{ width: 170 }} aria-label="Title" placeholder="Title" value={x.title} onChange={(e) => setX({ ...x, title: e.target.value })} />
      <input className="input grow" style={{ minWidth: 160 }} aria-label="Email" placeholder="Email (optional)" value={x.email} onChange={(e) => setX({ ...x, email: e.target.value })} />
      <select className="input acctsel" aria-label="Role" value={x.role} onChange={(e) => setX({ ...x, role: e.target.value as Role })}><option value="">Role</option>{ROLES.map((r) => <option key={r} value={r}>{roleLabel(r)}</option>)}</select>
      <button className="btn small" disabled={!x.name.trim()} onClick={() => onAdd({ name: x.name.trim(), title: x.title.trim(), email: x.email.trim(), role: x.role || undefined })}>Add person</button>
      <button className="btn ghost small" onClick={onCancel}>Cancel</button>
    </div>
  );
}

// ---- Activity --------------------------------------------------------------------------------------------------------
function ActivityTab({ items }: { items: Act[] }) {
  const kinds = [...new Set(items.map((x) => x.kind))];
  const [k, setK] = useState("All");
  const shown = items.filter((x) => k === "All" || x.kind === k);
  return (
    <div>
      {kinds.length > 1 && <div className="chips" role="group" aria-label="Filter" style={{ marginBottom: 12 }}>{["All", ...kinds].map((x) => <button key={x} className={k === x ? "on" : ""} onClick={() => setK(x)}>{x}</button>)}</div>}
      {shown.length ? <List>{shown.slice(0, 80).map((x) => <Row key={x.id} icon={<span className="tag mute">{x.kind}</span>} title={x.text} meta={`${agoLabel(x.at)} · ${x.who}`} />)}</List> : <Empty icon="history" title="Nothing yet" />}
    </div>
  );
}

// ---- Research panel --------------------------------------------------------------------------------------------------
function Research({ v, record, industry }: { v: View | null; record: any; industry: string }) {
  const at = record.record.attrs ?? {};
  const facts: [string, ReactNode][] = [["Industry", industry], ["Employees", at.employees ?? "–"], ["Country", at.country ?? "–"], ...(at.fit ? [["Fit", String(at.fit).replace(/^./, (c: string) => c.toUpperCase())] as [string, ReactNode]] : []), ...(at.last_play ? [["Last play", at.last_play] as [string, ReactNode]] : [])];
  return (
    <aside className="acctside">
      <div className="card" style={{ padding: 16 }}>
        <div className="spread" style={{ marginBottom: 8 }}><b className="small">Research</b><span className="tiny dim" title={v?.research.auto}>{v?.research.at ? `Refreshed ${agoLabel(v.research.at).toLowerCase()}` : v?.research.auto}</span></div>
        {v?.research.lines.length ? <dl className="acctdl">{v.research.lines.map(([k, x], i) => <div key={i}><dt>{k}</dt><dd>{x}</dd></div>)}</dl> : <div className="small dim">Signals, hiring, funding and news show here.</div>}
      </div>
      <div className="card" style={{ padding: 16 }}>
        <b className="small">Details</b>
        <dl className="acctdl">{facts.map(([k, x]) => <div key={k}><dt>{k}</dt><dd>{x}</dd></div>)}</dl>
      </div>
    </aside>
  );
}
