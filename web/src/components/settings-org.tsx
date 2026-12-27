"use client";
// Settings › Workspaces and Organization settings: the organization's workspaces with a search, a count and + Create a
// new workspace; the organization's name and logo; Transfer ownership.
import { SRow, SSection } from "@/components/settings-ui";
import { useCallback, useEffect, useState } from "react";
import { post } from "./outbound-agent";
import { Icon } from "./icons";
import { Modal } from "./shell";
import { ErrorLine } from "./ui";
import { useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";

type Ws = { id: string; name: string; created_at: string; role: string | null; members: number; current: boolean };
type Org = { org: { id: string; name: string; logo: string | null; owner: string | null }; workspaces: Ws[]; people: { email: string; name: string; role: string }[]; me: { email: string; role: string }; can_switch: boolean };
const ROLE: Record<string, string> = { owner: "Owner", admin: "Admin", member: "Member" };

export function useOrg() {
  const [d, setD] = useState<Org | null>(null); const [err, setErr] = useState<string | null>(null);
  // The demo's server workspace is called "Demo"; show the company from setup instead.
  const company = useStore().context?.company;
  const named = (n: string) => (!isLive() && company && /^demo$/i.test(n) ? company : n);
  const load = useCallback(() => fetch("/api/org", { cache: "no-store" }).then((r) => r.json()).then((j) => (j.error ? setErr(j.error) : setD({ ...j, org: { ...j.org, name: named(j.org?.name ?? "") }, workspaces: (j.workspaces ?? []).map((w: Ws) => ({ ...w, name: named(w.name) })) }))).catch(() => setErr("Couldn't load")), [company]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { load(); }, [load]);
  return { d, err, load };
}

export function OrgLogo({ name, logo, size = 32 }: { name: string; logo: string | null; size?: number }) {
  return logo ? <img className="so-logo" src={logo} alt="" width={size} height={size} /> : <span className="so-logo" style={{ width: size, height: size, fontSize: size * 0.45 }}>{(name || "?")[0]!.toUpperCase()}</span>;
}

export function Workspaces() {
  const { d, err, load } = useOrg();
  const [find, setFind] = useState(""); const [making, setMaking] = useState(false); const [switching, setSwitching] = useState<string | null>(null);
  async function go(id: string) {
    setSwitching(id);
    const { ok } = await post("/api/account", { workspace: id });
    if (ok) location.href = "/"; else setSwitching(null);
  }
  const list = (d?.workspaces ?? []).filter((w) => !find.trim() || w.name.toLowerCase().includes(find.trim().toLowerCase()));
  return (
    <div className="card col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8 }}>
        <b>Workspaces</b><span className="tag mute">{d?.workspaces.length ?? 0}</span><span className="grow" />
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search workspaces" placeholder="Search workspaces" value={find} onChange={(e) => setFind(e.target.value)} /></span>
        {d && d.me.role !== "member" && <button className="btn primary" onClick={() => setMaking(true)}><Icon name="plus" size={14} />Create a new workspace</button>}
      </div>
      {err && <ErrorLine>{err}</ErrorLine>}
      {!d ? <span className="small dim">Loading…</span> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th>Name</th><th>Your role</th><th className="num">Members</th><th>Created</th><th /></tr></thead>
          <tbody>{list.map((w) => <tr key={w.id}>
            <td><b className="small">{w.name}</b></td><td className="sub">{w.role ? ROLE[w.role] : "—"}</td><td className="num">{w.members}</td>
            <td className="sub">{new Date(w.created_at).toLocaleDateString("en-US", { day: "numeric", month: "short", year: "numeric" })}</td>
            <td style={{ textAlign: "right" }}>{w.current ? <span className="tag good">You&apos;re here</span> : w.role ? <button className="btn small" disabled={!d.can_switch || !!switching} title={d.can_switch ? undefined : "Switching works once you sign in"} onClick={() => go(w.id)}>{switching === w.id ? "Switching…" : "Switch to it"}</button> : null}</td>
          </tr>)}</tbody></table></div>)}
      {making && <Modal onClose={() => setMaking(false)}><NewWorkspace org={d?.org.name ?? ""} onClose={() => setMaking(false)} onMade={() => { setMaking(false); load(); }} /></Modal>}
    </div>
  );
}

function NewWorkspace({ org, onClose, onMade }: { org: string; onClose: () => void; onMade: () => void }) {
  const [name, setName] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function make() { setBusy(true); setErr(null); const { ok, j } = await post("/api/org", { action: "create_workspace", name }); setBusy(false); if (!ok) return setErr(j.error); onMade(); }
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="col" style={{ gap: 2 }}><b>Create a new workspace</b><span className="small dim" title="Same agents and pricing; its own tables, people and settings">In {org}. You&apos;re its owner.</span></div>
      <label className="ob-field"><span>Name</span><input className="input" autoFocus placeholder="Workspace name" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && name.trim()) make(); }} /></label>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !name.trim()} onClick={make}>{busy ? "Creating…" : "Create workspace"}</button></div>
    </div>
  );
}

export function OrgSettings({ onRenamed }: { onRenamed?: (n: string) => void }) {
  const { d, err, load } = useOrg();
  const [name, setName] = useState<string | null>(null); const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const [to, setTo] = useState(""); const [sure, setSure] = useState(false); const [busy, setBusy] = useState(false);
  if (!d) return err ? <ErrorLine>{err}</ErrorLine> : <span className="small dim">Loading…</span>;
  const admin = d.me.role !== "member";
  async function update(b: any, note: string) {
    setMsg(null); const { ok, j } = await post("/api/org", { action: "update", ...b });
    if (!ok) return setMsg({ text: j.error, bad: true });
    setMsg({ text: note }); load(); if (b.name) onRenamed?.(b.name);
  }
  async function logo(f: File) {
    if (f.size > 200_000) return setMsg({ text: "Logo up to 200 KB", bad: true });
    const url = await new Promise<string>((res) => { const r = new FileReader(); r.onload = () => res(String(r.result)); r.readAsDataURL(f); });
    update({ logo: url }, "Logo saved");
  }
  async function transfer() {
    setBusy(true); const { ok, j } = await post("/api/org", { action: "transfer", email: to }); setBusy(false); setSure(false);
    if (!ok) return setMsg({ text: j.error, bad: true });
    setMsg({ text: "Ownership transferred" }); setTo(""); load();
  }
  const n = name ?? d.org.name;
  return (
    <div className="stsecs">
      {/* The sections' own 36px gap, nothing added. */}
      <SSection title="Details">
        <SRow label="Name" hint={`${d.workspaces.length} ${d.workspaces.length === 1 ? "workspace" : "workspaces"}`}>
          <div className="row" style={{ gap: 8, flexWrap: "nowrap", width: "100%" }}>
            <input className="input" aria-label="Organization name" disabled={!admin} value={n} onChange={(e) => setName(e.target.value)} />
            {admin && <button className="btn primary small" disabled={!n.trim() || n.trim() === d.org.name} onClick={() => update({ name: n.trim() }, "Name saved")}>Save</button>}
          </div>
        </SRow>
        <SRow label="Logo" hint="Square PNG, JPG or SVG · up to 200 KB">
          <div className="row" style={{ gap: 12 }}>
            <OrgLogo name={d.org.name} logo={d.org.logo} size={40} />
            {admin && <label className="btn small" style={{ cursor: "pointer" }}>{d.org.logo ? "Change logo" : "Upload logo"}<input type="file" hidden accept="image/png,image/jpeg,image/webp,image/svg+xml" onChange={(e) => { const f = e.target.files?.[0]; if (f) logo(f); e.target.value = ""; }} /></label>}
            {admin && d.org.logo && <button className="btn ghost small" onClick={() => update({ logo: null }, "Logo removed")}>Remove</button>}
          </div>
        </SRow>
      </SSection>
      <SSection title="Ownership">
        <SRow label="Owner" hint={d.me.role === "owner" ? "You" : undefined}>
          {d.me.role !== "owner" ? <span className="small dim">Only the owner can hand over ownership</span>
            : !d.people.length ? <span className="small dim">To hand over ownership, invite someone to your team first</span>
            : <div className="row" style={{ gap: 8, flexWrap: "nowrap", width: "100%" }}>
                <select className="input ob-select" aria-label="New owner" value={to} onChange={(e) => setTo(e.target.value)}>
                  <option value="">Choose a person</option>
                  {d.people.map((p) => <option key={p.email} value={p.email}>{p.name ? `${p.name} · ${p.email}` : p.email}</option>)}
                </select>
                <button className="btn danger small" disabled={!to || busy} onClick={() => setSure(true)}>Transfer</button>
              </div>}
        </SRow>
      </SSection>
      {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`} style={msg.bad ? { color: "var(--er)" } : undefined}>{msg.text}</span>}
      {sure && <Modal onClose={() => setSure(false)}>
        <div className="col" style={{ gap: 12 }}>
          <b>Make {to} the owner?</b>
          <span className="small">You become an admin. Only the new owner can give it back.</span>
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn ghost" onClick={() => setSure(false)}>Cancel</button><button className="btn danger" disabled={busy} onClick={transfer}>{busy ? "Transferring…" : "Transfer ownership"}</button></div>
        </div>
      </Modal>}
    </div>
  );
}
