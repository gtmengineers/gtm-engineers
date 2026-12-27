"use client";
// Opening your Always on server with its pairing code: /auth/pair#code=… signs you in as its owner. The
// code rides in the # so it never reaches a server log. The Mac app and a browser both land here.
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { AuthShell } from "@/components/agent-ui/kit/auth";

export default function PairPage() {
  const [code, setCode] = useState(""); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const go = async (c: string) => {
    setBusy(true); setErr("");
    const r = await fetch("/api/auth/pair", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ code: c }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) { setBusy(false); setErr(j.error ?? "That didn't work. Try again."); return; }
    window.location.replace(j.next ?? "/agent");
  };
  useEffect(() => { const c = new URLSearchParams(window.location.hash.slice(1)).get("code"); if (c) { setCode(c); history.replaceState(null, "", "/auth/pair"); void go(c); } }, []);
  return (
    <AuthShell title="Open your server" line="Paste the pairing code from your server's settings (PAIR_CODE).">
      <div className="flex flex-col gap-3">
        <input aria-label="Pairing code" value={code} onChange={(e) => setCode(e.target.value)} placeholder="Pairing code" autoComplete="off"
          className="h-10 rounded-lg bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default" />
        {err && <span role="alert" className="text-body-2-regular text-text-danger-primary">{err}</span>}
        <Button className="w-full" onClick={() => void go(code.trim())} disabled={busy || code.trim().length < 8}>{busy ? "Opening…" : "Open"}</Button>
      </div>
    </AuthShell>
  );
}
