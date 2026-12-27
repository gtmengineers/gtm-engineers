"use client";
// Sign-in links land here first, not on /auth/callback. Work email scanners (Microsoft Safe Links, Mimecast…)
// open every link, which would use up the one-time link before the person clicks. Scanners don't press buttons.
import { useSearchParams } from "next/navigation";
import { Suspense } from "react";
import { useHashSession } from "@/lib/supabase/hash-session";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { AuthShell, QuietLink, TermsLine } from "@/components/agent-ui/kit/auth";

export default function ConfirmPage() { return <Suspense><Confirm /></Suspense>; }

function Confirm() {
  const p = useSearchParams();
  const busy = useHashSession();
  const go = () => {
    const q = new URLSearchParams();
    for (const k of ["token_hash", "type", "code", "next"]) { const v = p.get(k); if (v) q.set(k, v); }
    window.location.href = `/auth/callback?${q.toString()}`;
  };
  const ok = !!(p.get("token_hash") || p.get("code"));
  if (busy) return <AuthShell title="Signing you in…" footnote={<TermsLine />} />;
  return (
    <AuthShell title="Sign in to GTM Engineers" line={ok ? "One click finishes signing in on this device." : "This link is incomplete."} footnote={<TermsLine />}>
      {ok ? <Button className="w-full" onClick={go}>Sign in</Button> : <QuietLink href="/signin">Get a new one</QuietLink>}
    </AuthShell>
  );
}
