"use client";
// Settings › Team: one list of people with what they can use; one invite: email, the agents they can use (only the ones
// this company has), and whether they approve or only view. Access levels per agent from lib/access.ts (Admin =
// everything). Demo keeps the team in the store; live uses /api/access/members.
import { useEffect, useRef, useState } from "react";
import { AGENTS, CARDS, LEVELS, companyDomain, domainAllowed, newInviteToken } from "@/lib/access";
import type { Access, AgentId, Member, RoleCard } from "@/lib/types";
import { act as storeAct, useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { useLocked } from "@/components/credits";
import { Avatar } from "@/components/assignee";
import { AgentMark } from "@/components/agent-mark";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { Empty, Skel } from "@/components/ui";

type AccessMap = Partial<Record<AgentId, Access>>;
export type Person = { key: string; email: string; name?: string; role: "Owner" | "Admin" | "Member"; access: AccessMap; invited: boolean; you: boolean; when?: string; linkOnly?: boolean; inviteId?: string; emailFailed?: string };
/** What sending an invite did: null = it failed; why + url = saved, but the email didn't go out (live fix 45). */
type Sent = { why?: string; url?: string } | null;
type Team = {
  ready: boolean; err: string; people: Person[]; canEdit: boolean; domain: string; domainOn: boolean; domainOk: boolean;
  invite: (email: string, admin: boolean, access: AccessMap) => Promise<Sent>;
  relink?: (p: Person) => Promise<string | null>;
  link: (admin: boolean, access: AccessMap) => Promise<string | null>;
  update: (p: Person, admin: boolean, access: AccessMap) => Promise<boolean>;
  remove: (p: Person) => Promise<void>; cancel: (p: Person) => Promise<void>; resend?: (p: Person) => void;
  setDomain: (on: boolean) => void; viewAs?: (p: Person) => void;
};

/** The agents a teammate can be given: the company's own (not locked, not "coming soon"). */
export function useCompanyAgents(): [AgentId, string][] {
  const locked = useLocked();
  return AGENTS.filter(([id]) => id !== "ads" && !locked.has(id));
}

// The stored role card: the matching preset if there is one, else Freelancer ("only what you pick").
const same = (a: AccessMap, b: AccessMap) => { const k = new Set([...Object.keys(a), ...Object.keys(b)]) as Set<AgentId>; return [...k].every((x) => (a[x] ?? "none") === (b[x] ?? "none")); };
const cardFor = (admin: boolean, access: AccessMap): RoleCard => admin ? "admin" : CARDS.find((c) => c.key !== "admin" && same(c.access, access))?.key ?? (Object.values(access).every((l) => l === "view") ? "viewer" : "freelancer");
const clean = (a: AccessMap): AccessMap => Object.fromEntries(Object.entries(a).filter(([, l]) => l && l !== "none")) as AccessMap;
const day = (iso?: string | number | null) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
const ago = (iso: string | null) => { if (!iso) return "Not signed in yet"; const d = (Date.now() - new Date(iso).getTime()) / 86_400_000; return d < 1 ? "Active today" : d < 2 ? "Active yesterday" : `Active ${Math.round(d)} days ago`; };
const nameOf = (p: Person) => (p.you ? "You" : p.name || p.email.split("@")[0]!.replace(/^./, (x) => x.toUpperCase()));

function useDemoTeam(): Team {
  const s = useStore();
  const list: Member[] = s.members ?? [{ email: "you", role: "Owner", state: "active" }];
  const domain = companyDomain(s.context?.site);
  const people: Person[] = list.map((m) => ({ key: m.email, email: m.email, name: m.name, role: m.role, access: m.access ?? {}, invited: m.state === "invited", you: m.email === "you", when: m.state === "invited" ? `Invited ${day(m.invitedAt)}` : m.lastActive ? `Active ${m.lastActive}` : undefined }));
  return {
    ready: true, err: "", people, canEdit: true, domain, domainOn: !!s.domainJoin?.on, domainOk: domainAllowed(domain),
    invite: async (email, admin, access) => { storeAct.inviteCard(email, cardFor(admin, access), admin ? undefined : clean(access)); return {}; },
    link: async (admin, access) => {
      const { token, hash } = await newInviteToken();
      storeAct.addInviteLink({ id: hash.slice(0, 12), hash, card: cardFor(admin, access), access: admin ? undefined : clean(access), createdAt: Date.now(), expiresAt: Date.now() + 7 * 864e5 });
      return `${location.origin}/join?t=${token}`;
    },
    update: async (p, admin, access) => { storeAct.setMemberCard(p.email, cardFor(admin, access), admin ? undefined : clean(access)); return true; },
    remove: async (p) => storeAct.removeMember(p.email), cancel: async (p) => storeAct.cancelInvite(p.email), resend: (p) => storeAct.resendInvite(p.email),
    setDomain: (on) => storeAct.setDomainJoin(on, domain), viewAs: (p) => storeAct.setViewAs(p.email),
  };
}

type ApiMember = { email: string; name: string; role: "owner" | "admin" | "member"; access: Record<string, string>; last_active: string | null };
type ApiInvite = { id: string; email: string | null; role: string; access?: Record<string, string>; expires_at: string; used_at: string | null; created_at?: string; email_error?: string | null };
type ApiTeam = { me: { email: string; role: string }; members: ApiMember[]; invites: ApiInvite[]; domain: string; domain_join: boolean };

function useLiveTeam(on: boolean): Team {
  const [t, setT] = useState<ApiTeam | null>(null); const [err, setErr] = useState("");
  const load = () => fetch("/api/access/members", { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) throw new Error(j.error); setT(j); }).catch((e) => setErr(e.message || "We couldn't load the team"));
  useEffect(() => { if (on) void load(); }, [on]);
  const post = async (body: Record<string, unknown>) => {
    setErr("");
    const r = await fetch("/api/access/members", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) { setErr(j.error ?? "That didn't work. Try again."); return null; }
    await load(); return j;
  };
  const role = (r: string) => (r === "owner" ? "Owner" : r === "admin" ? "Admin" : "Member") as Person["role"];
  const people: Person[] = !t ? [] : [
    ...t.members.map((m) => ({ key: m.email, email: m.email, name: m.name || undefined, role: role(m.role), access: m.access as AccessMap, invited: false, you: m.email === t.me.email, when: ago(m.last_active) })),
    ...t.invites.filter((i) => !i.used_at).map((i) => ({ key: i.id, inviteId: i.id, email: i.email ?? "Join link", linkOnly: !i.email, role: role(i.role), access: (i.access ?? {}) as AccessMap, invited: true, you: false, when: `Expires ${day(i.expires_at)}`, emailFailed: i.email ? i.email_error ?? undefined : undefined })),
  ];
  const body = (admin: boolean, access: AccessMap) => ({ role: admin ? "admin" : "member", card: cardFor(admin, access), access: admin ? {} : clean(access) });
  return {
    ready: !!t, err, people, canEdit: !!t && t.me.role !== "member", domain: t?.domain ?? "", domainOn: !!t?.domain_join, domainOk: !!t?.domain,
    invite: async (email, admin, access) => { const j = await post({ action: "invite_email", email, ...body(admin, access) }); return j ? { why: j.why, url: j.url } : null; },
    relink: async (p) => (await post({ action: "relink", id: p.inviteId }))?.url ?? null,
    link: async (admin, access) => (await post({ action: "invite_link", ...body(admin, access) }))?.url ?? null,
    update: async (p, admin, access) => !!(await post({ action: "update", email: p.email, ...body(admin, access) })),
    remove: async (p) => { await post({ action: "remove", email: p.email }); }, cancel: async (p) => { await post({ action: "revoke", id: p.inviteId }); },
    setDomain: (v) => { void post({ action: "domain_join", on: v }); },
  };
}

/** "Approves Search & AI, LinkedIn · Views Outbound" */
function AccessLine({ p, agents }: { p: Person; agents: [AgentId, string][] }) {
  if (p.role !== "Member") return <span className="st-acc"><span className="st-lvl">Everything</span>{p.role === "Admin" ? " · also manages the team and billing" : ""}</span>;
  const by = (l: Access) => agents.filter(([id]) => p.access[id] === l);
  const groups = ([["approve", "Approves"], ["edit", "Works in"], ["view", "Views"]] as const).map(([l, n]) => [n, by(l)] as const).filter(([, a]) => a.length);
  if (!groups.length) return <span className="st-acc dim">No agents yet</span>;
  return <span className="st-acc">{groups.map(([n, a]) => <span key={n} className="st-grp"><span className="st-lvl">{n}</span>{a.map(([id, name]) => <span key={id} className="st-ag" title={name}><AgentMark agent={id} size={14} />{name}</span>)}</span>)}</span>;
}

export function TeamSettings({ company, inviteOpen, onInviteClose }: { company: string; inviteOpen: boolean; onInviteClose: () => void }) {
  const live = isLive();
  const demo = useDemoTeam(); const srv = useLiveTeam(live);
  const t = live ? srv : demo;
  const agents = useCompanyAgents();
  const [edit, setEdit] = useState<Person | null>(null);
  if (!t.ready) return t.err ? <Empty icon="info" title="Couldn't load the team" text={t.err} /> : <div className="col" style={{ gap: 8 }}><Skel h={64} /><Skel h={64} /><Skel h={64} /></div>;
  const active = t.people.filter((p) => !p.invited); const pending = t.people.filter((p) => p.invited);
  return (
    <div className="col" style={{ gap: 28 }}>
      {t.err && <p className="small errtext" role="alert">{t.err}</p>}
      <div className="st-list" role="list" aria-label="People">
        {active.map((p) => (
          <div key={p.key} className="st-row" role="listitem">
            <Avatar email={p.email} size={36} />
            <div className="st-main">
              <div className="st-name"><b>{nameOf(p)}</b>{!p.you && p.email !== "you" && <span className="small dim">{p.email}</span>}</div>
              <AccessLine p={p} agents={agents} />
            </div>
            <div className="st-side">
              {p.role !== "Member" && <span className="tag mute">{p.role}</span>}
              {p.when && <span className="tiny dim st-when">{p.when}</span>}
              {t.canEdit && p.role !== "Owner" && !p.you
                ? <More items={[["Change access", () => setEdit(p)], ...(t.viewAs ? [[`View as ${nameOf(p)}`, () => t.viewAs!(p)] as [string, () => void]] : []), ["Remove from team", () => void t.remove(p), true]]} />
                : <span className="st-morespace" />}
            </div>
          </div>))}
      </div>

      {pending.length > 0 && <div className="col" style={{ gap: 8 }}>
        <h2 className="st-h">Invited <span className="dim">{pending.length}</span></h2>
        <div className="st-list" role="list" aria-label="Invited">{pending.map((p) => (
          <div key={p.key} className="st-row" role="listitem">
            {p.linkOnly ? <span className="st-linkic"><Icon name="link" size={16} /></span> : <Avatar email={p.email} size={36} />}
            <div className="st-main"><div className="st-name"><b>{p.email}</b></div><AccessLine p={p} agents={agents} /></div>
            <div className="st-side">
              {p.emailFailed
                ? <><span className="tag warn" title={`${p.emailFailed}. Send them the join link instead.`}>Email didn&apos;t send</span>{t.canEdit && t.relink && <CopyJoin get={() => t.relink!(p)} />}</>
                : <span className="tag warn">Invited</span>}
              <span className="tiny dim st-when">{p.when}</span>
              {t.canEdit && <More items={[...(t.resend ? [["Send again", () => t.resend!(p)] as [string, () => void]] : []), ["Cancel invite", () => void t.cancel(p), true]]} />}
            </div>
          </div>))}
        </div>
      </div>}

      {t.canEdit && <label className="st-domain">
        <input type="checkbox" checked={t.domainOn} disabled={!t.domainOk} onChange={(e) => t.setDomain(e.target.checked)} />
        <span className="col" style={{ gap: 2 }}>
          <span className="small"><b>{t.domainOk ? `Anyone with an @${t.domain} email can join` : "Join with a company email"}</b></span>
          <span className="tiny dim">{t.domainOk ? "They join with view only. You can give them more after." : "Needs your company domain. Free email addresses can't be used."}</span>
        </span>
      </label>}

      {inviteOpen && t.canEdit && <InviteModal t={t} company={company} agents={agents} onClose={onInviteClose} />}
      {edit && <EditModal t={t} p={edit} agents={agents} onClose={() => setEdit(null)} />}
    </div>
  );
}

/** Tick the agents they can use; per agent, View or Approve. Admin = everything. */
function AccessPicker({ agents, admin, setAdmin, access, setAccess }: { agents: [AgentId, string][]; admin: boolean; setAdmin: (v: boolean) => void; access: AccessMap; setAccess: (a: AccessMap) => void }) {
  const tip = (l: Access) => LEVELS.find(([k]) => k === l)?.[2];
  const allOn = agents.every(([id]) => (access[id] ?? "none") !== "none");
  return (
    <div className="col" style={{ gap: 10 }}>
      {!admin && <>
        <div className="spread"><span className="small"><b>Agents they can use</b></span>
          <button type="button" className="linkbtn small" onClick={() => setAccess(allOn ? {} : Object.fromEntries(agents.map(([id]) => [id, access[id] && access[id] !== "none" ? access[id] : "approve"])))}>{allOn ? "Clear all" : "Select all"}</button></div>
        <div className="st-pick">{agents.map(([id, name]) => {
          const l = access[id] ?? "none"; const on = l !== "none";
          return (
            <div key={id} className={`st-pickrow ${on ? "on" : ""}`}>
              <label className="st-pickl"><input type="checkbox" checked={on} onChange={(e) => setAccess({ ...access, [id]: e.target.checked ? "approve" : "none" })} /><AgentMark agent={id} size={20} muted={!on} /><span>{name}</span></label>
              {on && <div className="seg" role="radiogroup" aria-label={`${name} access`}>
                {(l === "edit" ? (["view", "edit", "approve"] as Access[]) : (["view", "approve"] as Access[])).map((k) => (
                  <button key={k} type="button" role="radio" aria-checked={l === k} className={l === k ? "on" : ""} title={tip(k)} onClick={() => setAccess({ ...access, [id]: k })}>{k === "view" ? "View only" : k === "edit" ? "Edit" : "Can approve"}</button>))}
              </div>}
            </div>);
        })}</div>
      </>}
      <label className="st-admin"><input type="checkbox" checked={admin} onChange={(e) => setAdmin(e.target.checked)} /><span className="small"><b>Admin</b> <span className="dim">· every agent, plus the team and billing</span></span></label>
    </div>
  );
}

/** Live fix 45: the email didn't go out, so copy a fresh join link (the old one stops). */
function CopyJoin({ get }: { get: () => Promise<string | null> }) {
  const [state, setState] = useState<"" | "busy" | "copied">("");
  const go = async () => {
    setState("busy"); const u = await get();
    if (!u) { setState(""); return; }
    try { await navigator.clipboard.writeText(u); setState("copied"); } catch { window.prompt("Copy this link", u); setState(""); }
  };
  return <button className="btn small" disabled={state === "busy"} title="One person, works once, for 14 days. Paste it in Slack, Teams or WhatsApp." onClick={go}>{state === "copied" ? "Copied" : "Copy join link"}</button>;
}

function InviteModal({ t, company, agents, onClose }: { t: Team; company: string; agents: [AgentId, string][]; onClose: () => void }) {
  const [email, setEmail] = useState(""); const [admin, setAdmin] = useState(false);
  const [access, setAccess] = useState<AccessMap>({});
  const [busy, setBusy] = useState(false); const [sent, setSent] = useState<string | null>(null);
  const [link, setLink] = useState<string | null>(null); const [copied, setCopied] = useState(false);
  const ok = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim());
  const some = admin || Object.values(access).some((l) => l && l !== "none");
  const [failed, setFailed] = useState<string | null>(null);
  const send = async () => {
    setBusy(true); const e = email.trim().toLowerCase(); const r = await t.invite(e, admin, access);
    if (r) { setSent(e); setEmail(""); setFailed(r.why ?? null); setLink(r.url ?? null); setCopied(false); }
    setBusy(false);
  };
  const makeLink = async () => { setBusy(true); const u = await t.link(admin, access); setBusy(false); if (u) { setLink(u); try { await navigator.clipboard.writeText(u); setCopied(true); } catch { setCopied(false); } } };
  return (
    <Modal onClose={onClose}>
      <div className="col st-modal">
        <div className="spread"><b className="st-mtitle">Invite a teammate</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
        {sent ? <div className="col" style={{ gap: 12 }}>
          {failed
            ? <><div className="st-sent" role="alert"><Icon name="info" size={16} /><span className="small">Email didn&apos;t send to <b>{sent}</b>: {failed}. Copy the join link and send it yourself.</span></div>
              {link && <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input className="input grow" readOnly value={link} aria-label="Join link" onFocus={(e) => e.currentTarget.select()} /><button className="btn small primary" onClick={async () => { try { await navigator.clipboard.writeText(link); setCopied(true); } catch { /* select it instead */ } }}>{copied ? "Copied" : "Copy join link"}</button></div>}</>
            : <div className="st-sent"><Icon name="check" size={16} /><span className="small">Invite sent to <b>{sent}</b>. They get a link to join {company}.</span></div>}
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={() => { setSent(null); setFailed(null); setLink(null); }}>Invite someone else</button><button className="btn primary" onClick={onClose}>Done</button></div>
        </div> : <>
          <label className="ob-field"><span>Work email</span><input className="input" type="email" autoFocus placeholder="name@company.com" value={email} onChange={(e) => setEmail(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ok && some) void send(); }} /></label>
          <AccessPicker agents={agents} admin={admin} setAdmin={setAdmin} access={access} setAccess={setAccess} />
          <span className="small dim">They get a link to join {company}.</span>
          {t.err && <p className="small errtext" role="alert">{t.err}</p>}
          {link && <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input className="input grow" readOnly value={link} aria-label="Join link" onFocus={(e) => e.currentTarget.select()} /><button className="btn small" onClick={async () => { try { await navigator.clipboard.writeText(link); setCopied(true); } catch { /* select it instead */ } }}>{copied ? "Copied" : "Copy link"}</button></div>}
          <div className="st-mfoot">
            <button className="linkbtn small" disabled={busy || !some} title="One person, works once, for 7 days. Paste it in Slack, Teams or WhatsApp." onClick={makeLink}><Icon name="link" size={13} />{link ? "Make another join link" : "Copy a join link instead"}</button>
            <span className="grow" />
            <button className="btn ghost" onClick={onClose}>Cancel</button>
            <button className="btn primary" disabled={busy || !ok || !some} title={!some ? "Pick at least one agent" : undefined} onClick={send}>{busy ? "Sending…" : "Send invite"}</button>
          </div>
        </>}
      </div>
    </Modal>
  );
}

function EditModal({ t, p, agents, onClose }: { t: Team; p: Person; agents: [AgentId, string][]; onClose: () => void }) {
  const [admin, setAdmin] = useState(p.role === "Admin"); const [access, setAccess] = useState<AccessMap>(p.access);
  const [busy, setBusy] = useState(false);
  const save = async () => { setBusy(true); if (await t.update(p, admin, access)) onClose(); setBusy(false); };
  return (
    <Modal onClose={onClose}>
      <div className="col st-modal">
        <div className="spread"><span className="row" style={{ gap: 10, flexWrap: "nowrap", minWidth: 0 }}><Avatar email={p.email} size={28} /><b className="st-mtitle">{nameOf(p)}&apos;s access</b></span><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
        <AccessPicker agents={agents} admin={admin} setAdmin={setAdmin} access={access} setAccess={setAccess} />
        {t.err && <p className="small errtext" role="alert">{t.err}</p>}
        <div className="st-mfoot"><span className="grow" /><button className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy} onClick={save}>Save access</button></div>
      </div>
    </Modal>
  );
}

/** A small ⋯ menu. Closes on a click elsewhere or Escape. */
function More({ items }: { items: [string, () => void, boolean?][] }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  return (
    <div className="mbmore" ref={ref}>
      <button className="btn ghost small" aria-label="More" aria-expanded={open} onClick={() => setOpen(!open)}><Icon name="dots" size={16} /></button>
      {open && <div className="mbmenu">{items.map(([l, fn, danger]) => <button key={l} className={danger ? "danger" : ""} onClick={() => { setOpen(false); fn(); }}>{l}</button>)}</div>}
    </div>
  );
}
