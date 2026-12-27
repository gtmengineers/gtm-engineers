"use client";
// Sign in: email and password. Forgot it: we email a code, they type it, then pick a new password. No
// one-time email links to click (work-email scanners use them up). New people join from the link they were sent
// (/join). Older links that land here with the session after a # still sign in (useHashSession).
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { safeNext } from "@/lib/safe-next";
import { Suspense, useState } from "react";
import { Wordmark } from "@/components/tool-logo";
import { supabaseBrowser } from "@/lib/supabase/browser";
import { useHashSession } from "@/lib/supabase/hash-session";
import { track } from "@/lib/analytics";

const GOOGLE = process.env.NEXT_PUBLIC_AUTH_GOOGLE === "on";

export default function SignInPage() { return <Suspense><SignIn /></Suspense>; }

type Mode = "password" | "forgot" | "code" | "not_approved";

function SignIn() {
  const p = useSearchParams(); const next = safeNext(p.get("next")); const e = p.get("e");
  const [email, setEmail] = useState(p.get("email") ?? "");
  const [password, setPassword] = useState(""); const [code, setCode] = useState("");
  const [mode, setMode] = useState<Mode>(e === "not_approved" ? "not_approved" : "password");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState(e === "link" ? "That link has expired or was already used · sign in with your password, or reset it below" : "");
  const sb = supabaseBrowser();
  const hash = useHashSession();
  const go = (m: Mode) => { setMode(m); setErr(""); };

  const post = async (url: string, body: object) => {
    setBusy(true); setErr("");
    const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    setBusy(false);
    if (j.error === "not_approved") { setMode("not_approved"); return null; }
    if (!r.ok) { setErr(j.error ?? "Something went wrong · try again"); return null; }
    return j;
  };
  const signIn = async (ev: React.FormEvent) => { ev.preventDefault(); const j = await post("/api/access/password", { email, password, next }); track(j ? "sign_in" : "sign_in_failed", { how: "password" }); if (j) window.location.href = j.next ?? next; };
  const sendCode = async (ev: React.FormEvent) => { ev.preventDefault(); if (await post("/api/access/link", { email, next: "/set-password" })) { track("reset_code_sent"); setMode("code"); setCode(""); } };
  const checkCode = async (ev: React.FormEvent) => { ev.preventDefault(); const ok = await post("/api/access/otp", { email, code, next: `/set-password?next=${encodeURIComponent(next)}` }); track(ok ? "sign_in" : "sign_in_failed", { how: "code" }); if (ok) window.location.href = `/set-password?next=${encodeURIComponent(next)}`; };
  const google = () => sb?.auth.signInWithOAuth({ provider: "google", options: { redirectTo: `${location.origin}/auth/callback?next=${encodeURIComponent(next)}` } });

  const emailField = (
    <>
      <label className="small" htmlFor="email">Work email</label>
      <input id="email" className="input" type="email" autoComplete="email" required placeholder="you@company.com" value={email} onChange={(ev) => setEmail(ev.target.value)} disabled={!sb} />
    </>
  );
  const error = err && <p className="small errtext" role="alert">{err}</p>;

  return (
    <main className="obd authpage">
      <div className="obdtop"><Wordmark size={24} /></div>
      {hash ? <h1>Signing you in…</h1>
      : mode === "not_approved" ? <>
        <h1>This email isn&apos;t on a company yet</h1>
        <p className="dim">Use the join link you were sent, or ask your team to invite you.</p>
        <div className="row" style={{ gap: 8 }}><Link className="btn primary" href="/request-access">Request access</Link><button className="btn ghost" onClick={() => go("password")}>Try another email</button></div>
      </>
      : mode === "forgot" ? <>
        <h1>Reset your password</h1>
        <p className="dim">We&apos;ll email you a code.</p>
        <form className="authform" onSubmit={sendCode}>
          {emailField}{error}
          <button className="btn primary" type="submit" disabled={!sb || busy || !email}>{busy ? "Sending…" : "Email me a code"}</button>
        </form>
        <button className="btn ghost small" type="button" onClick={() => go("password")}>Back to sign in</button>
      </>
      : mode === "code" ? <>
        <h1>Check your email</h1>
        <p className="dim">We sent a code to <b>{email}</b>. It works for an hour.</p>
        <form className="authform" onSubmit={checkCode}>
          <label className="small" htmlFor="code">Code</label>
          <input id="code" className="input" inputMode="numeric" autoComplete="one-time-code" maxLength={10} placeholder="12345678" autoFocus value={code} onChange={(ev) => setCode(ev.target.value)} />
          {error}
          <button className="btn primary" type="submit" disabled={busy || code.replace(/\D/g, "").length < 6}>{busy ? "Checking…" : "Continue"}</button>
        </form>
        <button className="btn ghost small" type="button" onClick={() => go("forgot")}>Send a new code</button>
      </>
      : <>
        <h1>Sign in</h1>
        {!sb && <p className="small dim">Sign-in turns on once the app runs in live mode. <Link href="/home">Open the demo</Link></p>}
        <form className="authform" onSubmit={signIn}>
          {emailField}
          <label className="small" htmlFor="password">Password</label>
          <input id="password" className="input" type="password" autoComplete="current-password" required value={password} onChange={(ev) => setPassword(ev.target.value)} disabled={!sb} />
          {error}
          <button className="btn primary" type="submit" disabled={!sb || busy || !email || !password}>{busy ? "Signing in…" : "Sign in"}</button>
        </form>
        <button className="btn ghost small" type="button" onClick={() => go("forgot")}>Forgot or never set a password?</button>
        {GOOGLE && <>
          <div className="author"><span className="tiny dim">or</span></div>
          <button className="btn" type="button" onClick={google} disabled={!sb}>Continue with Google</button>
        </>}
        <p className="small dim">New here? Open the join link you were sent, or <Link href="/request-access">request access</Link></p>
      </>}
    </main>
  );
}
