"use client";
// The access code page: the branded front door while SITE_PASSWORD is set, instead of the browser's pop-up.
// The real sign-in (/signin) still applies after it.
import { redirect, useSearchParams } from "next/navigation";
import { isLive } from "@/lib/mode";
import { safeNext } from "@/lib/safe-next";
import { Suspense, useState } from "react";
import { Wordmark } from "@/components/tool-logo";

// The desktop app is download-and-go: no access code, no "private preview".
export default function AccessPage() { if (isLive()) return redirect("/agent"); return <Suspense><Access /></Suspense>; }

function Access() {
  const p = useSearchParams(); const next = safeNext(p.get("next"));
  const [code, setCode] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const go = async (ev: React.FormEvent) => {
    ev.preventDefault(); setErr(""); setBusy(true);
    const r = await fetch("/api/access/code", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ code, next }) });
    const j = await r.json().catch(() => ({}));
    if (r.ok) { location.href = j.next ?? "/home"; return; }
    setBusy(false); setErr(j.error ?? "Something went wrong. Try again.");
  };
  return (
    <main className="obd authpage">
      <div className="obdtop"><Wordmark size={24} /></div>
      <h1>Early access</h1>
      <p className="dim">GTM Engineers is in private preview.</p>
      <form className="authform" onSubmit={go}>
        <label className="small" htmlFor="code">Access code</label>
        <input id="code" className="input" type="password" autoComplete="current-password" required autoFocus value={code} onChange={(e) => setCode(e.target.value)} />
        {err && <p className="small errtext" role="alert">{err}</p>}
        <button className="btn primary" type="submit" disabled={busy || !code}>{busy ? "Checking…" : "Continue"}</button>
      </form>
      {process.env.NEXT_PUBLIC_SUPPORT_EMAIL && <p className="small dim">No code? <a href={`mailto:${process.env.NEXT_PUBLIC_SUPPORT_EMAIL}`}>Email us</a></p>}
    </main>
  );
}
