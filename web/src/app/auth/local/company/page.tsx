"use client";
// After signing in: someone in more than one company picks which to open (GET/POST /api/auth/companies). With one
// company (or none to choose), it goes straight on. Same card as sign-in.
import { useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { AuthShell, CompanyList, QuietLink, TermsLine, type AuthCompany } from "@/components/agent-ui/kit/auth";
import { safeNext } from "@/lib/safe-next";

export default function ChooseCompanyPage() { return <Suspense><Choose /></Suspense>; }

function Choose() {
  const p = useSearchParams(); const next = safeNext(p.get("next"), "/agent");
  const [list, setList] = useState<AuthCompany[] | null>(null);
  const [email, setEmail] = useState(""); const [err, setErr] = useState(""); const [none, setNone] = useState(false);
  useEffect(() => {
    let live = true;
    void fetch("/api/auth/companies").then(async (r) => {
      const j = await r.json().catch(() => ({}));
      if (!live) return;
      // Signed in but in no company yet: say so, never open an empty app.
      if (r.ok && j.email && Array.isArray(j.companies) && !j.companies.length) { setEmail(j.email); setNone(true); return; }
      if (!r.ok || !Array.isArray(j.companies) || j.companies.length < 2) {
        if (r.ok && j.companies?.length === 1 && j.current !== j.companies[0].id) await fetch("/api/auth/companies", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ companyId: j.companies[0].id }) });
        window.location.replace(next); return;
      }
      setEmail(j.email ?? ""); setList(j.companies);
    }, () => window.location.replace(next));
    return () => { live = false; };
  }, [next]);
  const pick = async (c: AuthCompany) => {
    setErr("");
    const r = await fetch("/api/auth/companies", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ companyId: c.id }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) { setErr(j.error ?? "Couldn't open that company · try again"); return; }
    window.location.href = next;
  };
  const signOut = () => { void fetch("/api/auth/signout", { method: "POST" }).finally(() => { window.location.href = "/auth/local"; }); };
  if (none) return (
    <AuthShell title="You're not in a company yet" line={<>Signed in as <span className="text-body-medium text-text-primary">{email}</span>. Ask a teammate to invite you, or ask for access for your company.</>} footnote={<TermsLine />}>
      <Button className="w-full" onClick={() => { window.location.href = "/auth/request-access"; }}>Ask for access</Button>
      <QuietLink onClick={signOut}>Use a different email</QuietLink>
    </AuthShell>
  );
  if (!list) return <AuthShell title="Signing you in…" footnote={<TermsLine />} />;
  return (
    <AuthShell title="Choose a company" line={email ? <>You can open these as <span className="text-body-medium text-text-primary">{email}</span>.</> : "Pick the company to open."} footnote={<TermsLine />}>
      <CompanyList companies={list} onPick={(c) => void pick(c)} />
      {err ? <p role="alert" className="text-body-2-regular text-text-secondary">{err}</p> : null}
    </AuthShell>
  );
}
