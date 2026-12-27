"use client";
// The buttons on a connect link. Live: ask the server for LinkedIn's sign-in page and go there.
import { useState } from "react";
import { gtm, team, useGtm } from "@/lib/gtm";
import { useLoaded } from "@/lib/store";

export function ConnectButton({ token }: { token: string }) {
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const go = async () => {
    setBusy(true); setErr("");
    const r = await fetch(`/api/connect/linkedin/${encodeURIComponent(token)}`, { method: "POST" }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (r?.ok && j?.url) { window.location.assign(j.url); return; }
    setBusy(false); setErr(j?.error ?? "Couldn't start · try again");
  };
  return <>
    <button className="btn primary" disabled={busy} onClick={() => void go()}>{busy ? "Opening LinkedIn…" : "Connect LinkedIn"}</button>
    {err && <p className="small errtext" role="alert">{err}</p>}
  </>;
}

/** Demo: "demo-<person>" links connect that person in the demo workspace (same browser). */
export function DemoInvite({ token }: { token: string }) {
  const g = useGtm(); const loaded = useLoaded(); const [done, setDone] = useState(false);
  const id = token.startsWith("demo-") ? token.slice(5) : "";
  const p = team(g).find((x) => x.id === id);
  if (!loaded) return <p className="dim">Checking your link…</p>;
  if (!p) return <><h1>This link doesn&apos;t work</h1><p className="dim">Ask whoever sent it for a new one.</p></>;
  const company = g.social.accounts.page.name || "your company";
  const by = g.social.accounts.profile.name;
  if (done || p.connected) return <><h1>You&apos;re connected</h1><p className="dim">LinkedIn connected as <b>{p.name}</b> for {company}. You can close this page.</p></>;
  return <>
    <h1>Connect your LinkedIn</h1>
    <p className="dim">{by} invited you ({p.name}) to post on LinkedIn with {company}. Nothing posts without your team&apos;s approval.</p>
    <button className="btn primary" onClick={() => { gtm.connectPerson(p.id); setDone(true); }}>Connect LinkedIn</button>
    <p className="tiny dim">You sign in on LinkedIn&apos;s own page. We never see your password. Disconnect any time.</p>
  </>;
}
