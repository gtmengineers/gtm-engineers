"use client";
// The email link lands here. One button spends it, so mail scanners that open links can't use it up. Same call as
// before (POST /api/auth/link); the look is BoardUI's Auth Card.
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { AuthShell, QuietLink, TermsLine } from "@/components/agent-ui/kit/auth";
import { safeNext } from "@/lib/safe-next";

export default function LinkPage() { return <Suspense><Link /></Suspense>; }

function Link() {
  const p = useSearchParams(); const t = p.get("token") ?? "";
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  // What the link is before it's spent (GET never spends it): an invite says which company it joins.
  const [peek, setPeek] = useState<{ state?: string; invite?: boolean; email?: string; company?: string | null } | null>(null);
  useEffect(() => { if (t) void fetch(`/api/auth/link?token=${encodeURIComponent(t)}`).then((r) => r.json()).then(setPeek, () => setPeek({})); }, [t]);
  const go = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/auth/link", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ token: t }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) { setBusy(false); setErr(j.error ?? "Something went wrong · try again"); return; }
    // Someone in more than one company chooses which to open first.
    window.location.href = `/auth/local/company?next=${encodeURIComponent(safeNext(j.next, "/agent"))}`;
  };
  if (peek?.invite && peek.state === "expired") return <AuthShell title="This invite link has expired" line="Invite links work for 7 days. Ask whoever invited you for a new one." footnote={<TermsLine />}><QuietLink href="/auth/local">Sign in</QuietLink></AuthShell>;
  if (peek?.invite && peek.state === "used") return <AuthShell title="This invite link was already used" line="Ask whoever invited you for a new one, or sign in." footnote={<TermsLine />}><QuietLink href="/auth/local">Sign in</QuietLink></AuthShell>;
  if (peek?.invite && peek.state === "ok" && !err) return (
    <AuthShell title={`Join ${peek.company ?? "your team"} on GTM Engineers`} line={<>You were invited as <span className="text-body-medium text-text-primary">{peek.email}</span>.</>} footnote={<TermsLine />}>
      <Button className="w-full" onClick={() => void go()} disabled={busy}>{busy ? "Joining…" : `Join ${peek.company ?? "your team"}`}</Button>
      <QuietLink href="/auth/local">Not you? Sign in with another email</QuietLink>
    </AuthShell>
  );
  if (err || !t) return (
    <AuthShell title="That link didn't work" line={err || "This link is incomplete."} footnote={<TermsLine />}>
      <Button className="w-full" onClick={() => { window.location.href = "/auth/local"; }}>Ask for a new link</Button>
    </AuthShell>
  );
  return (
    <AuthShell title="Sign in to GTM Engineers" line="One click finishes signing in on this device." footnote={<TermsLine />}>
      <Button className="w-full" onClick={() => void go()} disabled={busy}>{busy ? "Signing in…" : "Sign in"}</Button>
      <QuietLink href="/auth/local">Use a different email</QuietLink>
    </AuthShell>
  );
}
