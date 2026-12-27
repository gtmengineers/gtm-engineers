"use client";
// Your own accounts and API keys. Own accounts: HeyReach, lemlist, Attio, Luma on the customer's own key: paste once,
// checked, sealed, last four shown. API keys: for other tools to read and fill tables through /api/v1; shown once.
import { useEffect, useState } from "react";
import { ToolLogo } from "@/components/tool-logo";
import { post } from "@/components/outbound-agent";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { walletOn } from "@/lib/mode";

type Acct = { id: string; name: string; last4: string; label: string | null; checked_at: string; status: string; created_by?: string | null };
type App = { app: string; name: string; what: string; where: string; key_url: string; docs_url: string; placeholder: string; accounts: Acct[]; connected: Acct | null };
type Conn = { id: string; app: App | null; provider: string; name: string; sub?: string; type: "Included" | "User-added"; status: "ok" | "bad"; by: string; acct?: Acct };

/** Connections: every account this workspace runs on, filters Provider / Account type / Added by,
 *  a count, a search, + Create (pick a tool, then its key dialog), and a menu per row. */
export function OwnAccounts() {
  const [apps, setApps] = useState<App[] | null>(null);
  const [find, setFind] = useState(""); const [prov, setProv] = useState("all"); const [type, setType] = useState("all"); const [by, setBy] = useState("all");
  const [picking, setPicking] = useState(false); const [adding, setAdding] = useState<{ app: App; name?: string } | null>(null);
  const [menu, setMenu] = useState<string | null>(null);
  const load = () => fetch("/api/outbound/ownkeys", { cache: "no-store" }).then((r) => r.json()).then((j) => setApps(j.apps ?? [])).catch(() => setApps([]));
  useEffect(() => { load(); }, []);
  useEffect(() => { if (!menu) return; const c = () => setMenu(null); addEventListener("click", c); return () => removeEventListener("click", c); }, [menu]);
  async function remove(app: string, id: string) { await post("/api/outbound/ownkeys", { action: "remove", app, id }); load(); }
  const who = (e?: string | null) => (!e ? "You" : e === "owner@example.com" ? "You" : e.split("@")[0]);
  const all: Conn[] = [
    { id: "included", app: null, provider: "Built-in data", name: "Included data", sub: "Default", type: "Included", status: "ok", by: "GTM Engineers" },
    ...(apps ?? []).flatMap((a) => a.accounts.map((ac): Conn => ({ id: ac.id, app: a, provider: a.name, name: ac.name, sub: `…${ac.last4}${ac.label ? ` · ${ac.label}` : ""}`, type: "User-added", status: ac.status === "ok" ? "ok" : "bad", by: who(ac.created_by), acct: ac }))),
  ];
  const f = find.trim().toLowerCase();
  const rows = all.filter((c) => (prov === "all" || c.provider === prov) && (type === "all" || c.type === type) && (by === "all" || c.by === by) && (!f || `${c.provider} ${c.name}`.toLowerCase().includes(f)));
  const opts = (k: "provider" | "by") => [...new Set(all.map((c) => c[k]))];
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row cn-bar">
        <label className="cn-filter"><span>Provider</span><select value={prov} onChange={(e) => setProv(e.target.value)}><option value="all">All</option>{opts("provider").map((x) => <option key={x}>{x}</option>)}</select></label>
        <label className="cn-filter"><span>Account type</span><select value={type} onChange={(e) => setType(e.target.value)}><option value="all">All</option><option>Included</option><option>User-added</option></select></label>
        <label className="cn-filter"><span>Added by</span><select value={by} onChange={(e) => setBy(e.target.value)}><option value="all">All</option>{opts("by").map((x) => <option key={x}>{x}</option>)}</select></label>
        <span className="small dim">{rows.length} {rows.length === 1 ? "connection" : "connections"}</span>
        <span className="grow" />
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search connections" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span>
        <button className="btn primary" onClick={() => setPicking(true)}><Icon name="plus" size={14} />Create</button>
      </div>
      {!apps ? <span className="small dim">Loading connections...</span> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th>Provider</th><th>Connection name</th><th>Account type</th><th>Status</th><th>Added by</th><th style={{ width: 44 }} /></tr></thead>
          <tbody>{rows.map((c) => <tr key={c.id}>
            <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{c.app ? <ToolLogo name={c.app.name} size={22} /> : <span className="lp-kind"><Icon name="layers" size={13} /></span>}<b className="small">{c.provider}</b></span></td>
            <td><span className="small">{c.name}</span>{c.sub && <span className={c.type === "Included" ? "tag mute" : "tiny dim"} style={{ marginLeft: 8 }} title={c.type === "Included" ? (walletOn() ? "Data we provide, at cost from your wallet" : "Billed to your own account, at cost") : undefined}>{c.sub}</span>}</td>
            <td className="sub">{c.type}</td>
            <td><span className={`tag ${c.status === "ok" ? "good" : "bad"}`}>{c.status === "ok" ? "Connected" : "Key refused"}</span></td>
            <td className="sub">{c.by}</td>
            <td style={{ textAlign: "right", position: "relative" }}>{c.acct && c.app && <span className="pl-more"><button className="btn ghost small" aria-label={`${c.name} menu`} onClick={(e) => { e.stopPropagation(); setMenu(menu === c.id ? null : c.id); }}><Icon name="dots" size={14} /></button>
              {menu === c.id && <div className="pl-menu" style={{ top: 30, right: 0 }} onClick={(e) => e.stopPropagation()}>
                <button onClick={() => { setMenu(null); setAdding({ app: c.app!, name: c.acct!.name }); }}>Change key</button>
                <button className="danger" onClick={() => { setMenu(null); remove(c.app!.app, c.acct!.id); }}>Disconnect</button></div>}</span>}</td>
          </tr>)}</tbody></table></div>)}
      {picking && <Modal onClose={() => setPicking(false)}><PickTool apps={apps ?? []} onPick={(a) => { setPicking(false); setAdding({ app: a }); }} onClose={() => setPicking(false)} /></Modal>}
      {adding && <Modal onClose={() => setAdding(null)}><AddKey app={adding.app} name={adding.name} onClose={() => setAdding(null)} onSaved={() => { setAdding(null); load(); }} /></Modal>}
    </div>
  );
}

function PickTool({ apps, onPick, onClose }: { apps: App[]; onPick: (a: App) => void; onClose: () => void }) {
  const [find, setFind] = useState("");
  const list = apps.filter((a) => !find.trim() || `${a.name} ${a.what}`.toLowerCase().includes(find.trim().toLowerCase()));
  return (
    <div className="col" style={{ gap: 10 }}>
      <b>Connect an account</b>
      <span className="tb-fsearch"><Icon name="search" size={13} /><input autoFocus aria-label="Search tools" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span>
      <div className="col" style={{ gap: 2 }}>{list.map((a) => <button key={a.app} className="ob-pick ob-pick2 tb-item" onClick={() => onPick(a)}>
        <ToolLogo name={a.name} size={24} /><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{a.name}</span><span className="tiny dim">{a.what}</span></span><Icon name="chevron" size={14} /></button>)}</div>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button></div>
    </div>
  );
}

function AddKey({ app, name: start, onClose, onSaved }: { app: App; name?: string; onClose: () => void; onSaved: () => void }) {
  const [key, setKey] = useState(""); const [name, setName] = useState(start ?? `${app.name} Account`);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function save() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/ownkeys", { action: "save", app: app.app, key, name });
    setBusy(false); if (!ok) return setErr(j.error); onSaved();
  }
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 10 }}><ToolLogo name={app.name} size={28} /><div className="col" style={{ gap: 1 }}><b>Add {app.name} key</b><span className="small dim">Use your own {app.name} account.</span></div></div>
      <label className="ob-field"><span>{app.name} API Key</span><input className="input" type="password" autoComplete="off" placeholder={app.placeholder} value={key} onChange={(e) => setKey(e.target.value)} /></label>
      <span className="row small" style={{ gap: 14 }}><a href={app.key_url} target="_blank" rel="noopener noreferrer" title={app.where}>Get API Key ↗</a><a href={app.docs_url} target="_blank" rel="noopener noreferrer">Documentation ↗</a></span>
      <label className="ob-field"><span>Connection Name <span className="dim" title={`A friendly name to identify this connection (e.g., "Personal Account" or "Work Account")`}>ⓘ</span></span><input className="input" value={name} onChange={(e) => setName(e.target.value)} /></label>
      <span className="tiny dim">Checked with {app.name}, stored encrypted; only the last four characters show.</span>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || key.trim().length < 8 || !name.trim()} onClick={save}>{busy ? "Checking…" : "Save"}</button></div>
    </div>
  );
}

type Key = { id: string; name: string; role: string; prefix: string; expires_at: string | null; revoked_at: string | null; last_used_at: string | null; created_by: string | null; created_at: string };
export function ApiKeys() {
  const [keys, setKeys] = useState<Key[] | null>(null);
  const [name, setName] = useState(""); const [role, setRole] = useState("read"); const [days, setDays] = useState(90);
  const [made, setMade] = useState<string | null>(null); const [copied, setCopied] = useState(false); const [err, setErr] = useState<string | null>(null);
  const load = () => fetch("/api/outbound/apikeys", { cache: "no-store" }).then((r) => r.json()).then((j) => setKeys(j.keys ?? [])).catch(() => setKeys([]));
  useEffect(() => { load(); }, []);
  async function create() {
    setErr(null);
    const { ok, j } = await post("/api/outbound/apikeys", { action: "create", name, role, days });
    if (!ok) return setErr(j.error);
    setMade(j.token); setCopied(false); setName(""); load();
  }
  const day = (s: string | null) => (s ? new Date(s).toLocaleDateString("en-US", { day: "numeric", month: "short", year: "numeric" }) : "");
  const base = typeof window !== "undefined" ? location.origin : "";
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="card col" style={{ gap: 10 }}>
        <b>New API key</b>
        <span className="small dim">Lets another tool use your tables: list them, read rows{role === "edit" ? ", add rows and run a column" : ""}. The key is shown once.</span>
        <div className="row" style={{ gap: 8 }}>
          <input className="input" style={{ maxWidth: 240 }} placeholder="Name" value={name} onChange={(e) => setName(e.target.value)} />
          <select className="input ob-select" style={{ width: "auto" }} aria-label="Role" value={role} onChange={(e) => setRole(e.target.value)}><option value="read">Read only</option><option value="edit">Read and edit</option></select>
          <select className="input ob-select" style={{ width: "auto" }} aria-label="Expires" value={days} onChange={(e) => setDays(Number(e.target.value))}>{[[30, "Expires in 30 days"], [90, "Expires in 90 days"], [365, "Expires in a year"], [0, "Never expires"]].map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
          <button className="btn primary" disabled={!name.trim()} onClick={create}>Create key</button>
        </div>
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
        {made && <div className="tb-made"><span className="small"><b>Copy it now:</b> it won&apos;t show again.</span><div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><code className="tb-token">{made}</code><button className="btn small" onClick={() => { navigator.clipboard?.writeText(made); setCopied(true); }}>{copied ? "Copied" : "Copy key"}</button><button className="btn ghost small" onClick={() => setMade(null)}>Done</button></div></div>}
      </div>
      <div className="card col" style={{ gap: 6 }}>
        <b>Keys</b>
        {!keys ? <span className="small dim">Loading…</span> : !keys.length ? <span className="small dim">No keys yet.</span> : (
          <table className="tb-list"><thead><tr><th>Name</th><th>Role</th><th>Key</th><th>Expires</th><th>Last used</th><th /></tr></thead>
            <tbody>{keys.map((k) => <tr key={k.id} className={k.revoked_at ? "dim" : ""}><td><b>{k.name}</b><div className="tiny dim">by {k.created_by} · {day(k.created_at)}</div></td><td>{k.role === "edit" ? "Read and edit" : "Read only"}</td><td><code>{k.prefix}…</code></td><td>{k.revoked_at ? "Revoked" : k.expires_at ? day(k.expires_at) : "Never"}</td><td className="dim">{k.last_used_at ? day(k.last_used_at) : "Not yet"}</td>
              <td style={{ textAlign: "right" }}>{!k.revoked_at && <button className="btn small danger" onClick={async () => { await post("/api/outbound/apikeys", { action: "revoke", id: k.id }); load(); }}>Revoke</button>}</td></tr>)}</tbody></table>)}
      </div>
      <div className="card col small" style={{ gap: 6 }}>
        <b>How to use it</b>
        <span className="dim">Send the key as <code>Authorization: Bearer gtm_…</code>.</span>
        <code className="tb-code">GET  {base}/api/v1/tables{"\n"}GET  {base}/api/v1/tables/&lt;table id&gt;/rows?offset=0&amp;limit=100{"\n"}POST {base}/api/v1/tables/&lt;table id&gt;/rows   {"{ \"rows\": [{ \"company\": \"…\", \"domain\": \"…\" }] }"}{"\n"}POST {base}/api/v1/tables/&lt;table id&gt;/run    {"{ \"column\": \"<column key>\", \"which\": \"empty\" }"}</code>
      </div>
    </div>
  );
}

/** A pick-list filled from the customer's own tool (HeyReach campaigns or lists, lemlist campaigns). */
export function RemoteSelect({ of, value, onChange }: { of: string; value: string; onChange: (v: string, label: string) => void }) {
  const [opts, setOpts] = useState<[string, string][] | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { setOpts(null); setErr(null); fetch(`/api/outbound/ownkeys?options=${of}`, { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) setErr(j.error); else setOpts(j.options ?? []); }).catch(() => setErr("Couldn't load")); }, [of]);
  if (err) return <span className="small" style={{ color: "var(--er)" }}>{err} {/Connect/.test(err) && <a href="/outbound/connections">Open Connections</a>}</span>;
  if (!opts) return <span className="small dim">Loading…</span>;
  if (!opts.length) return <span className="small dim">Nothing there yet: create one in the tool first.</span>;
  return <select className="input ob-select" style={{ width: "auto", maxWidth: 260 }} value={value} onChange={(e) => onChange(e.target.value, opts.find((o) => o[0] === e.target.value)?.[1] ?? "")}><option value="">Pick one</option>{opts.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>;
}
