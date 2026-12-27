"use client";
// Signed in but in no company yet (local sign-in): every /agent address goes to "You're not in a company yet". Next's
// layout checked this on the server (lib/session); here the browser asks GET /api/auth/companies, the same answer.
import { useEffect } from "react";

export function NoCompanyCheck() {
  useEffect(() => {
    let live = true;
    void fetch("/api/auth/companies").then(async (r) => {
      const j = await r.json().catch(() => ({}));
      if (live && r.ok && j.email && Array.isArray(j.companies) && !j.companies.length) window.location.replace("/auth/local/company?next=%2Fagent");
    }, () => {});
    return () => { live = false; };
  }, []);
  return null;
}
