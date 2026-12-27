"use client";
// Sign out (the company pill's last item): ends this browser's session (POST /api/auth/signout), then the sign-in card
// says "You're signed out". Its own page so agent screens never make requests outside the data adapter.
import { useEffect } from "react";
import { AuthShell, TermsLine } from "@/components/agent-ui/kit/auth";

export default function SignOutPage() {
  useEffect(() => { void fetch("/api/auth/signout", { method: "POST" }).finally(() => window.location.replace("/auth/local?state=signed-out")); }, []);
  return <AuthShell title="Signing you out…" footnote={<TermsLine />} />;
}
