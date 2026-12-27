"use client";
// Ask for access on the sign-in card (BoardUI Auth Card). Same call as the old /request-access page and the marketing
// site (POST /api/access/request): it records a request the owner approves in Admin › Requests; it never grants
// anything. Signed in already (no company yet): the email is the one they signed in with.
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Input } from "@/components/agent-ui/base/input/input";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";
import { AuthShell, QuietLink, TermsLine } from "@/components/agent-ui/kit/auth";

export default function RequestAccessPage() {
  const [f, setF] = useState({ company: "", website: "", name: "", email: "", need: "", website_url: "" });
  const [signedIn, setSignedIn] = useState(false);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [done, setDone] = useState(false);
  useEffect(() => {
    void fetch("/api/auth/companies").then((r) => r.json()).then((j) => {
      if (j?.email) { setSignedIn(true); setF((x) => ({ ...x, email: x.email || j.email, website: x.website || String(j.email).split("@")[1] || "" })); }
    }, () => {});
  }, []);
  const set = (k: keyof typeof f) => (v: string) => setF((x) => ({ ...x, [k]: v }));
  const send = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/access/request", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(f) });
    const j = await r.json().catch(() => ({}));
    setBusy(false);
    if (!r.ok && r.status !== 429) { setErr(j.error ?? "Couldn't send that · try again"); return; }
    setDone(true);
  };
  if (done) return (
    <AuthShell title="Thanks, we've got it" line={<>We review every company ourselves. Once you're approved, an invite goes to <span className="text-body-medium text-text-primary">{f.email}</span>.</>} footnote={<TermsLine />}>
      <QuietLink href="/auth/local">Back to sign in</QuietLink>
    </AuthShell>
  );
  return (
    <AuthShell title="Ask for access" line="Tell us about your company. We reply by email." footnote={<TermsLine />}>
      <form className="flex flex-col gap-4" onSubmit={(e) => { e.preventDefault(); void send(); }}>
        <Input name="company" label="Company" placeholder="Acme" autoComplete="organization" value={f.company} onChange={set("company")} isRequired />
        <Input name="website" label="Website" placeholder="acme.com" autoComplete="url" value={f.website} onChange={set("website")} />
        <Input name="name" label="Your name" placeholder="Alex Kim" autoComplete="name" value={f.name} onChange={set("name")} />
        <Input name="email" type="email" label="Work email" placeholder="you@company.com" autoComplete="email" value={f.email} onChange={set("email")} isRequired isReadOnly={signedIn} />
        <Textarea label="What do you want to get done?" placeholder="More demos from search, outbound to legal teams…" value={f.need} onChange={set("need")} rows={3} />
        {/* Honeypot: people never see it; bots fill it. */}
        <input type="text" name="website_url" tabIndex={-1} autoComplete="off" aria-hidden className="hidden" value={f.website_url} onChange={(e) => set("website_url")(e.target.value)} />
        {err ? <p role="alert" className="text-body-2-regular text-text-secondary">{err}</p> : null}
        <Button type="submit" className="w-full" disabled={busy || f.company.trim().length < 2 || !f.email}>{busy ? "Sending…" : "Send request"}</Button>
      </form>
      <QuietLink href="/auth/local">Back to sign in</QuietLink>
    </AuthShell>
  );
}
