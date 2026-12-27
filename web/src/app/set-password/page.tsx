"use client";
// Pick a new password, after a reset code or an invite email. Needs the session they just got.
import { useSearchParams } from "next/navigation";
import { safeNext } from "@/lib/safe-next";
import { Suspense, useState } from "react";
import { Wordmark } from "@/components/tool-logo";

export default function SetPasswordPage() { return <Suspense><SetPassword /></Suspense>; }

function SetPassword() {
  const p = useSearchParams(); const next = safeNext(p.get("next"));
  const [pw, setPw] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async (ev: React.FormEvent) => {
    ev.preventDefault(); setErr("");
    if (pw.length < 8) { setErr("Use at least 8 characters"); return; }
    setBusy(true);
    // On the server (app/api/account/password): the sign-in cookie is httpOnly, the browser can't use the session.
    const r = await fetch("/api/account/password", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ password: pw }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setBusy(false);
    if (!r?.ok) { setErr(r?.status === 401 ? "Your code expired · go back and get a new one" : j.error ?? "We couldn't save it · try a different password"); return; }
    window.location.href = next;
  };
  return (
    <main className="obd authpage">
      <div className="obdtop"><Wordmark size={24} /></div>
      <h1>Pick a password</h1>
      <p className="dim">You&apos;ll sign in with your email and this password from now on.</p>
      <form className="authform" onSubmit={save}>
        <label className="small" htmlFor="pw">New password</label>
        <input id="pw" className="input" type="password" autoComplete="new-password" autoFocus value={pw} onChange={(ev) => setPw(ev.target.value)} placeholder="At least 8 characters" />
        {err && <p className="small errtext" role="alert">{err}</p>}
        <button className="btn primary" type="submit" disabled={busy || pw.length < 8}>{busy ? "Saving…" : "Save and continue"}</button>
      </form>
      <a className="btn ghost small" href={next}>Skip for now</a>
    </main>
  );
}
