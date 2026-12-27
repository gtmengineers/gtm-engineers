"use client";
// Request access. Invite-only: this files a request for the GTM Engineers team to approve. The marketing site
// will post the same fields to /api/access/request.
import Link from "next/link";
import { useState } from "react";
import { Wordmark } from "@/components/tool-logo";
import { redirect } from "next/navigation";
import { isLive } from "@/lib/mode";

// The desktop app is download-and-go: no "invite-only" page.
export default function RequestAccess() {
  if (isLive()) return redirect("/agent");
  return <RequestAccessForm />;
}

function RequestAccessForm() {
  const [f, setF] = useState({ company: "", name: "", email: "", website: "", need: "", website_url: "" });
  const [state, setState] = useState<"" | "sending" | "sent">(""); const [err, setErr] = useState("");
  const set = (k: keyof typeof f) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setF({ ...f, [k]: e.target.value });
  const send = async (ev: React.FormEvent) => {
    ev.preventDefault(); setErr(""); setState("sending");
    const r = await fetch("/api/access/request", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(f) });
    const j = await r.json().catch(() => ({}));
    if (r.ok || r.status === 429) setState("sent"); else { setState(""); setErr(j.error ?? "Something went wrong. Try again."); }
  };
  return (
    <main className="obd authpage">
      <div className="obdtop"><Wordmark size={24} /></div>
      {state === "sent" ? <>
        <h1>Thanks, we&apos;ve got it</h1>
        <p className="dim">We review every company ourselves. Once you&apos;re approved, an invite goes to {f.email || "your email"}.</p>
        <Link className="btn ghost" href="/signin">Back to sign in</Link>
      </> : <>
        <h1>Request access</h1>
        <p className="dim">GTM Engineers is invite-only. Tell us about your company.</p>
        <form className="authform" onSubmit={send}>
          <label className="small" htmlFor="ra-company">Company</label>
          <input id="ra-company" className="input" required maxLength={120} value={f.company} onChange={set("company")} />
          <label className="small" htmlFor="ra-name">Your name</label>
          <input id="ra-name" className="input" maxLength={120} autoComplete="name" value={f.name} onChange={set("name")} />
          <label className="small" htmlFor="ra-email">Work email</label>
          <input id="ra-email" className="input" type="email" required autoComplete="email" value={f.email} onChange={set("email")} />
          <label className="small" htmlFor="ra-site">Website</label>
          <input id="ra-site" className="input" placeholder="company.com" maxLength={200} value={f.website} onChange={set("website")} />
          <label className="small" htmlFor="ra-need">What do you need help with?</label>
          <textarea id="ra-need" className="input" rows={4} maxLength={2000} value={f.need} onChange={set("need")} />
          {/* Honeypot: hidden from people, filled by bots */}
          <input className="hp" tabIndex={-1} autoComplete="off" aria-hidden="true" value={f.website_url} onChange={set("website_url")} />
          {err && <p className="small errtext" role="alert">{err}</p>}
          <button className="btn primary" type="submit" disabled={state === "sending"}>{state === "sending" ? "Sending…" : "Request access"}</button>
        </form>
        <p className="small dim">Already approved? <Link href="/signin">Sign in</Link></p>
      </>}
    </main>
  );
}
