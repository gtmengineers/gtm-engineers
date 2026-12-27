"use client";
// Google Ads on Connections: after signing in, which ad accounts we read. Every account on the Google login,
// including the ones under a manager account; tick one or more. Read-only: we never change ads here.
import { useEffect, useState } from "react";

type Account = { id: string; name: string; via: string; manager: boolean; currency: string; test: boolean };
type Data = { state: string; picked: Account[]; accounts?: Account[]; error: string | null };
const fmtId = (id: string) => id.replace(/^(\d{3})(\d{3})(\d{4})$/, "$1-$2-$3");

export function GoogleAdsAccounts({ onDone }: { onDone: () => void }) {
  const [d, setD] = useState<Data | null>(null);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [edit, setEdit] = useState(false); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null);
  const load = () => fetch("/api/connections/google-ads", { cache: "no-store" }).then((r) => r.json()).then((j: Data) => { setD(j); setSel(new Set(j.picked.map((a) => a.id))); if (j.state === "pick_accounts") setEdit(true); })
    .catch(() => setD({ state: "error", picked: [], error: "Couldn't load your ad accounts" }));
  useEffect(() => { void load(); }, []);
  useEffect(() => {
    const r = new URLSearchParams(location.search).get("gads");
    const t: Record<string, { bad?: boolean; text: string }> = { connected: { text: "Connected · your Google Ads numbers start loading" }, pick: { text: "Signed in · pick the ad accounts to read" },
      denied: { bad: true, text: "Google sign-in was canceled" }, expired: { bad: true, text: "That sign-in took too long · try Connect again" }, no_scope: { bad: true, text: "Tick Google Ads on Google's page so we can read your numbers" },
      signin: { bad: true, text: "Sign in to GTM Engineers first, then connect" }, failed: { bad: true, text: "Google sign-in didn't finish · try Connect again" }, not_ready: { bad: true, text: "Google Ads isn't set up yet · ask your GTM Engineers team" } };
    if (r && t[r]) setMsg(t[r]!);
  }, []);

  async function save() {
    setBusy(true); setMsg(null);
    const r = await fetch("/api/connections/google-ads", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ accounts: [...sel] }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setBusy(false);
    if (!r?.ok) { setMsg({ bad: true, text: j.error ?? "Couldn't save · try again" }); return; }
    setEdit(false); setMsg({ text: "Saved · numbers from these accounts start loading" }); void load(); onDone();
  }

  if (!d) return <div className="liwho">Reading your Google Ads accounts…</div>;
  const note = msg && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }} role={msg.bad ? "alert" : undefined}>{msg.text}</span>;
  if (d.error && !d.accounts?.length) return <div className="liwho"><div className="liwho-txt"><span className="small" style={{ color: "var(--er)" }}>{d.error}</span>{note}</div></div>;
  const all = d.accounts ?? [];
  const ads = all.filter((a) => !a.manager);
  const managers = new Map(all.filter((a) => a.manager).map((a) => [a.id, a.name]));
  if (!edit) return (
    <div className="liwho">
      <div className="liwho-txt">
        <span className="small" title={d.picked.map((a) => `${a.name} (${fmtId(a.id)})`).join(", ")}>Reading <b>{d.picked.length === 1 ? d.picked[0]!.name : `${d.picked.length} ad accounts`}</b>
          {d.picked.some((a) => a.test) && <span className="dim"> · test</span>}</span>
        {note}
      </div>
      <button className="btn ghost small" onClick={() => setEdit(true)}>Change accounts</button>
    </div>
  );
  return (
    <div className="liwho" style={{ flexDirection: "column", alignItems: "stretch", gap: 10 }}>
      <div className="liwho-txt">
        <span className="small">{ads.length ? "Which ad accounts should we read?" : "No ad accounts on this Google login · sign in with the login that runs your ads"}</span>
        {note}
      </div>
      {ads.length > 0 && <div className="col" style={{ gap: 6 }}>
        {ads.map((a) => (
          <label key={a.id} className="row small" style={{ gap: 8, alignItems: "center" }}>
            <input type="checkbox" checked={sel.has(a.id)} onChange={(e) => setSel((s) => { const n = new Set(s); if (e.target.checked) n.add(a.id); else n.delete(a.id); return n; })} />
            <span>{a.name}</span>
            <span className="dim tiny">{fmtId(a.id)}{a.currency ? ` · ${a.currency}` : ""}{a.via !== a.id && managers.get(a.via) ? ` · under ${managers.get(a.via)}` : ""}</span>
            {a.test && <span className="tag mute" title="A Google Ads test account: no real ads or spend">Test</span>}
          </label>
        ))}
      </div>}
      {ads.length > 0 && <div className="row" style={{ gap: 8 }}>
        <button className="btn small primary" disabled={busy || !sel.size} onClick={() => void save()}>{busy ? "Saving…" : sel.size > 1 ? `Read ${sel.size} accounts` : "Read this account"}</button>
        {d.picked.length > 0 && <button className="btn ghost small" disabled={busy} onClick={() => { setEdit(false); setSel(new Set(d.picked.map((a) => a.id))); }}>Cancel</button>}
      </div>}
    </div>
  );
}
