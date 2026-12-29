"use client";
// Sign in to the new app (AUTH_MODE=local): Google or an email link, on BoardUI's Auth Card (components/agent-ui/kit/auth.tsx).
// Same calls as before: POST /api/auth/email, GET /api/auth/google. States: ?e= (a link that failed, e.g. expired or
// used), ?state=signed-out | no-access; the desktop app (window.gtmDesktop) adds "Open a sign-in link".
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { AuthDivider, AuthShell, EmailForm, GoogleButton, QuietLink, QuietLinks, Resend, TermsLine } from "@/components/agent-ui/kit/auth";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Input } from "@/components/agent-ui/base/input/input";
import { safeNext } from "@/lib/safe-next";

export default function LocalSignInPage() { return <Suspense><LocalSignIn /></Suspense>; }

function LocalSignIn() {
  const p = useSearchParams(); const next = safeNext(p.get("next"), "/agent");
  const state = p.get("state");
  const [email, setEmail] = useState(p.get("email") ?? ""); const [busy, setBusy] = useState(false);
  // ?state=sent&email=… opens the check-your-email card directly (a link back to it, and check:screens).
  const [sent, setSent] = useState(state === "sent"); const [err, setErr] = useState("");
  const [here, setHere] = useState("");   // mail off on this computer: the link itself
  const [unmailed, setUnmailed] = useState(false);   // this server sends no email: the link is in its log
  const [desktop, setDesktop] = useState(false);
  useEffect(() => { setDesktop(typeof window !== "undefined" && "gtmDesktop" in window); }, []);
  // Google only when this server has it set up.
  const [google, setGoogle] = useState(false);
  useEffect(() => { fetch("/api/auth/options", { cache: "no-store" }).then((r) => r.json()).then((j) => setGoogle(!!j.google)).catch(() => {}); }, []);
  const failed = p.get("e");
  const send = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/auth/email", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ email, next }) });
    const j = await r.json().catch(() => ({})); setBusy(false);
    if (!r.ok) { setErr(j.error ?? "Something went wrong · try again"); return; }
    setHere(typeof j.link === "string" ? j.link : "");
    setUnmailed(j.mailed === false);
    setSent(true);
  };
  // After Google, someone in more than one company chooses which to open (the same page the email link uses).
  const googleHref = `/api/auth/google?next=${encodeURIComponent(`/auth/local/company?next=${encodeURIComponent(next)}`)}`;
  const signIn = (
    <>
      {google && <><GoogleButton href={googleHref} /><AuthDivider /></>}
      <EmailForm email={email} onEmail={setEmail} onSubmit={() => void send()} busy={busy} error={err} />
      {desktop || state === "desktop" ? <OpenLink /> : null}
    </>
  );

  if (sent && here) return (
    <AuthShell title="Sign in" line={<>Email isn&apos;t set up on this computer, so here is the link for <span className="text-body-medium text-text-primary">{email}</span>.</>} footnote={<TermsLine />}>
      <a href={here} className="flex min-h-10 items-center justify-center rounded-lg bg-accent-500 px-4 text-body-medium text-white hover:bg-accent-600">Open the sign-in link</a>
      <QuietLink onClick={() => { setSent(false); setHere(""); }}>Use another email</QuietLink>
    </AuthShell>
  );
  if (sent && unmailed) return (
    <AuthShell title="Email isn't set up here" line="This server can't send email, so no link was sent. Whoever runs it can find the link in its log, or open the app with its pairing code." footnote={<TermsLine />}>
      <QuietLink href="/auth/pair">Use the pairing code</QuietLink>
      <QuietLink onClick={() => { setSent(false); setUnmailed(false); }}>Use another email</QuietLink>
    </AuthShell>
  );
  if (sent) {
    const domain = email.split("@")[1]?.toLowerCase() ?? "";
    const outlook = /outlook|hotmail|live\.com|office|microsoft/.test(domain);
    return (
      <AuthShell title="Check your email" line={<>We sent a sign-in link to <span className="text-body-medium text-text-primary">{email}</span>. It works for 15 minutes.</>} footnote={<TermsLine />}>
        <QuietLinks>
          {outlook ? <QuietLink href="https://outlook.office.com/mail/">Open Outlook</QuietLink> : <QuietLink href="https://mail.google.com/">Open Gmail</QuietLink>}
          {outlook ? <QuietLink href="https://mail.google.com/">Open Gmail</QuietLink> : <QuietLink href="https://outlook.office.com/mail/">Open Outlook</QuietLink>}
        </QuietLinks>
        <Resend onResend={() => void send()} />
        <QuietLink onClick={() => setSent(false)}>Use another email</QuietLink>
      </AuthShell>
    );
  }
  if (state === "signed-out") return <AuthShell title="You're signed out" line="Sign in again to pick up where you left off." footnote={<TermsLine />}>{signIn}</AuthShell>;
  if (state === "no-access") return (
    <AuthShell title="You don't have access to this company" line="Ask someone there to invite you, or sign in with the email they invited." footnote={<TermsLine />}>{signIn}</AuthShell>
  );
  if (failed) return <AuthShell title="That link didn't work" line={failed} footnote={<TermsLine />}>{signIn}</AuthShell>;
  return <AuthShell title="Sign in to GTM Engineers" line="Use your work email. We'll send you a sign-in link." footnote={<TermsLine />}>{signIn}</AuthShell>;
}

/** The desktop app: paste the link from the email (or use File › Open a sign-in link). Opens the same link page. */
function OpenLink() {
  const [link, setLink] = useState("");
  const go = () => { try { const u = new URL(link.trim()); if (u.pathname === "/auth/local/link") window.location.href = `${u.pathname}${u.search}`; } catch { /* not a link */ } };
  return (
    <form className="flex flex-col gap-3 border-t border-separator-border pt-4" onSubmit={(e) => { e.preventDefault(); go(); }}>
      <Input name="link" label="Open a sign-in link" placeholder="Paste the link from the email" value={link} onChange={setLink} />
      <Button type="submit" variant="secondary" className="w-full" disabled={!link.trim()}>Open the link</Button>
    </form>
  );
}
