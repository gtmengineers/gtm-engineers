"use client";
// Joining from an invite link. The token in the link is hashed and matched; links expire after 7 days, work once and
// can be turned off. In the demo this runs in the browser; live, the same checks run on the server with Supabase Auth.
import Link from "next/link";
import { Mark } from "@/components/tool-logo";
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { cardOf, hashToken } from "@/lib/access";
import { act, useLoaded, useStore } from "@/lib/store";
import type { InviteLink } from "@/lib/types";
import { isLive } from "@/lib/mode";
import { track } from "@/lib/analytics";

export default function JoinPage() { return <Suspense>{isLive() ? <LiveJoin /> : <Join />}</Suspense>; }

/** Live: the server checks the link; they pick a password here and are signed straight in. */
function LiveJoin() {
  const t = useSearchParams().get("t") ?? "";
  const [p, setP] = useState<{ ok: boolean; company?: string; email?: string | null; reason?: string } | null>(null);
  const [name, setName] = useState(""); const [email, setEmail] = useState(""); const [pw, setPw] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [exists, setExists] = useState(false);
  // Step 2: the code emailed to them proves the address before the account is made (security review).
  const [sentTo, setSentTo] = useState(""); const [code, setCode] = useState("");
  useEffect(() => { fetch(`/join/accept?peek=1&t=${encodeURIComponent(t)}`).then((r) => r.json()).then(setP).catch(() => setP({ ok: false, reason: "We couldn't check this link. Try again." })); }, [t]);
  const join = async (ev: React.FormEvent) => {
    ev.preventDefault(); setErr(""); setBusy(true);
    const r = await fetch("/api/access/join", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ t, name, email, password: pw, ...(sentTo ? { code } : {}) }) });
    const j = await r.json().catch(() => ({}));
    setBusy(false);
    if (r.ok && j.code_sent) { setSentTo(j.email ?? email); return; }
    track(r.ok ? "joined" : "join_failed", r.ok ? { company: p?.company } : { reason: String(j.error ?? r.status).slice(0, 60) });
    if (r.ok) { window.location.href = j.next ?? "/home"; return; }
    if (j.error === "exists") { setExists(true); return; }
    setErr(j.error ?? "Something went wrong · try again");
  };
  return (
    <main className="obd authpage">
      <div className="obdtop"><Mark size={24} /></div>
      {!p ? <p className="dim">Checking your link…</p> : !p.ok ? <>
        <h1>{p.reason}</h1>
        <p className="dim">Ask whoever sent it for a new one. Already joined? Sign in.</p>
        <Link className="btn primary" href="/signin">Sign in</Link>
      </> : exists ? <>
        <h1>You already have an account</h1>
        <p className="dim">Sign in with your email and password to join {p.company}.</p>
        <a className="btn primary" href={`/join/accept?t=${encodeURIComponent(t)}`}>Sign in to join</a>
      </> : sentTo ? <>
        <h1>Check your email</h1>
        <p className="dim">We sent a code to {sentTo}. Type it here to join {p.company}.</p>
        <form className="authform" onSubmit={join}>
          <label className="small" htmlFor="jc">Code</label>
          <input id="jc" className="input" inputMode="numeric" autoComplete="one-time-code" required placeholder="12345678" value={code} onChange={(e) => setCode(e.target.value)} />
          {err && <p className="small errtext" role="alert">{err}</p>}
          <button className="btn primary" type="submit" disabled={busy || code.replace(/\D/g, "").length < 6}>{busy ? "Joining…" : `Join ${p.company}`}</button>
        </form>
        <p className="small dim">No email? Check spam, or <button type="button" className="linkbtn" onClick={() => { setSentTo(""); setCode(""); setErr(""); }}>send a new code</button>.</p>
      </> : <>
        <h1>Join {p.company}</h1>
        <p className="dim">Pick a password. You&apos;ll use it with your email to sign in.</p>
        <form className="authform" onSubmit={join}>
          <label className="small" htmlFor="jn">Your name</label>
          <input id="jn" className="input" autoComplete="name" value={name} onChange={(e) => setName(e.target.value)} />
          <label className="small" htmlFor="je">Work email</label>
          {p.email ? <input id="je" className="input" value={p.email} readOnly disabled />
            : <input id="je" className="input" type="email" autoComplete="email" required placeholder="you@company.com" value={email} onChange={(e) => setEmail(e.target.value)} />}
          <label className="small" htmlFor="jp">Password</label>
          <input id="jp" className="input" type="password" autoComplete="new-password" required placeholder="At least 8 characters" value={pw} onChange={(e) => setPw(e.target.value)} />
          {err && <p className="small errtext" role="alert">{err}</p>}
          <button className="btn primary" type="submit" disabled={busy || pw.length < 8 || (!p.email && !email)}>{busy ? "Sending a code…" : "Email me a code"}</button>
        </form>
        <p className="small dim">Already have a password? <a href={`/join/accept?t=${encodeURIComponent(t)}`}>Sign in to join</a></p>
      </>}
    </main>
  );
}

function Join() {
  const s = useStore(); const loaded = useLoaded(); const t = useSearchParams().get("t") ?? "";
  const [link, setLink] = useState<InviteLink | null | undefined>(undefined);
  const [name, setName] = useState(""); const [email, setEmail] = useState(""); const [done, setDone] = useState(false);
  useEffect(() => {
    if (!loaded) return;
    if (!/^[0-9a-f]{32}$/.test(t)) { setLink(null); return; }
    hashToken(t).then((h) => setLink((s.inviteLinks ?? []).find((l) => l.hash === h) ?? null));
  }, [loaded, t, s.inviteLinks]);
  useEffect(() => { document.title = "Join · GTM Engineers"; }, []);
  const company = s.context?.company ?? "the workspace";
  const why = !link ? "This invite link isn't valid." : link.revoked ? "This invite link was turned off." : link.expiresAt < Date.now() ? "This invite link has expired." : link.usedBy && !done ? "This invite link was already used." : "";
  return (
    <div className="setup" style={{ maxWidth: 440, margin: "12vh auto", padding: "0 16px" }}>
      <div style={{ marginBottom: 20 }}><Mark size={28} /></div>
      {link === undefined ? <p className="dim">Checking your invite…</p>
        : done ? <><h1>You're in</h1><p className="dim">You joined {company}.</p><Link className="btn primary" href="/home">Open {company}</Link></>
        : why ? <><h1>Can't join</h1><p className="dim">{why} Ask whoever sent it for a new one.</p><Link className="btn" href="/home">Go to GTM Engineers</Link></>
        : <>
          <h1>Join {company}</h1>
          <p className="dim">As {cardOf(link!.card)?.name} · {cardOf(link!.card)?.line}</p>
          <div className="col" style={{ gap: 12, marginTop: 16 }}>
            <label className="col" style={{ gap: 4 }}><span className="tiny dim">Your name</span><input aria-label="Name" className="input" value={name} onChange={(e) => setName(e.target.value)} /></label>
            <label className="col" style={{ gap: 4 }}><span className="tiny dim">Work email</span><input aria-label="Work email" className="input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} /></label>
            <button className="btn primary" disabled={!name.trim() || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)} onClick={() => { act.acceptInviteLink(link!.id, email.trim().toLowerCase(), name.trim().slice(0, 80)); setDone(true); }}>Join {company}</button>
          </div>
        </>}
    </div>
  );
}
