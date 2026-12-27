"use client";
// Creatives › Settings: pay for AI ads from the wallet, or with your own fal / Higgsfield account.
// The key is checked (for free) and kept sealed on the server; only its last 4 characters come back.
import Link from "next/link";
import { useState } from "react";
import { Status } from "@/components/ui";
import { PROVIDER_NAME, useGenKeys, type GenProvider, type Pay } from "@/lib/ad-pay";
import { walletOn } from "@/lib/mode";

/** No wallet (self-hosted): there's no "Wallet" choice, so a saved "credits" pick falls to the first own key. */
const ownFirst = (p: Pay, own: GenProvider[]): Pay => (!walletOn() && p === "credits" && own.length ? own[0] : p);

const HELP: Record<GenProvider, { line: string; models: string; where: string; ph: string }> = {
  fal: { line: "Pictures and video · billed by fal", models: "GPT Image 2.5 and Hailuo video", where: "https://fal.ai/dashboard/keys", ph: "fal API key" },
  higgsfield: { line: "Pictures and video · billed by Higgsfield", models: "Grok Image and Hailuo video", where: "https://console.higgsfield.ai", ph: "Key ID:secret" },
};

export function OwnKeys() {
  const { status, connect, remove, setDefault } = useGenKeys();
  const [open, setOpen] = useState<GenProvider | null>(null); const [key, setKey] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async (p: GenProvider) => { setBusy(true); setErr(""); try { await connect(p, key.trim()); setKey(""); setOpen(null); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  const ownKeys = Object.keys(status?.keys ?? {}) as GenProvider[];
  const pays: Pay[] = walletOn() ? ["credits", ...ownKeys] : ownKeys;
  const cur = status ? ownFirst(status.pay, ownKeys) : undefined;
  return (
    <div className="col" style={{ gap: 14 }}>
      {/* With no key added there's nothing to choose: one plain line instead of a one-option button. */}
      {!walletOn() && pays.length < 2 ? <span className="small">{pays.length ? `Billed by ${PROVIDER_NAME[pays[0] as GenProvider]}` : "Billed to your own account, at cost"}</span>
        : pays.length === 1 ? <span className="small">Paid from your wallet, at cost <span className="dim">· add a key below to use your own account</span></span> : <div className="col" style={{ gap: 6 }}>
        <span className="tiny dim">Pay for pictures and video with</span>
        <div className="chips" role="radiogroup" aria-label="Pay for pictures and video with">
          {pays.map((p) => <button key={p} role="radio" aria-checked={cur === p} className={cur === p ? "on" : ""} onClick={() => void setDefault(p).catch(() => {})}>
            {p === "credits" ? "Wallet" : `My ${PROVIDER_NAME[p]} account`}</button>)}
        </div>
        <span className="tiny dim">You can still switch each time you make something.</span>
      </div>}
      {(["fal", "higgsfield"] as GenProvider[]).map((p) => { const k = status?.keys[p]; return (
        <div key={p} className={`gencard${k ? " on" : ""}`}>
          <div className="spread">
            <div className="col" style={{ gap: 2 }} title={HELP[p].models}><b>Your own {PROVIDER_NAME[p]} key</b><span className="tiny dim">{k ? `Key …${k.last4} · checked ${new Date(k.at).toLocaleDateString("en-US", { day: "numeric", month: "short" })}` : HELP[p].line}</span></div>
            {k ? <span className="row" style={{ gap: 8 }}><Status tone="good">Connected</Status><button className="btn small ghost" onClick={() => void remove(p).catch(() => {})}>Remove key</button></span>
              : open !== p && <button className="btn small" onClick={() => { setOpen(p); setKey(""); setErr(""); }}>Add key</button>}
          </div>
          {open === p && !k && <div className="col" style={{ gap: 8, marginTop: 10 }}>
            <input className="input" type="password" autoComplete="off" autoFocus aria-label={`${PROVIDER_NAME[p]} key`} placeholder={HELP[p].ph} value={key} onChange={(e) => { setKey(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && key.trim() && void save(p)} />
            {err && <span className="tiny" style={{ color: "var(--bad, #c0392b)" }}>{err}</span>}
            <div className="row" style={{ gap: 8 }}>
              <button className="btn small primary" disabled={busy || key.trim().length < 16} onClick={() => void save(p)}>{busy ? "Checking…" : "Check and save key"}</button>
              <button className="btn small ghost" onClick={() => setOpen(null)}>Cancel</button>
              <a className="tiny dim" href={HELP[p].where} target="_blank" rel="noopener noreferrer" style={{ marginLeft: "auto" }}>Get a key</a>
            </div>
          </div>}
        </div>); })}
    </div>
  );
}

/** Per run: the wallet or one of the customer's own accounts. `value` null = the Settings default. */
export function PayWith({ value, onChange, credits }: { value: Pay | null; onChange: (p: Pay) => void; credits?: string }) {
  const { status } = useGenKeys(); const own = Object.keys(status?.keys ?? {}) as GenProvider[];
  const pay: Pay = ownFirst(value && (value === "credits" || own.includes(value)) ? value : status?.pay ?? "credits", own);
  return (
    <div className="col" style={{ gap: 6 }}>
      {/* With no key of their own there's nothing to choose, so just one grey line. */}
      {own.length > (walletOn() ? 0 : 1) && <div className="chips" role="radiogroup" aria-label="Pay with">
        {walletOn() && <button role="radio" aria-checked={pay === "credits"} className={pay === "credits" ? "on" : ""} onClick={() => onChange("credits")}>Wallet</button>}
        {own.map((p) => <button key={p} role="radio" aria-checked={pay === p} className={pay === p ? "on" : ""} onClick={() => onChange(p)} title={`Made and billed on your own ${PROVIDER_NAME[p]} account`}>My {PROVIDER_NAME[p]}</button>)}
      </div>}
      <span className="tiny dim">{pay === "credits" ? credits ?? (walletOn() ? "Paid from your wallet" : "Billed to your own account, at cost") : `Billed by ${PROVIDER_NAME[pay]}`}{own.length === 0 && <> · <Link href="/creatives/connections" title="Your own image and video key, in Connections">Use your own key</Link></>}</span>
    </div>
  );
}
/** The way to pay this run resolves to: the pick, else the Settings default. */
export function usePay(pick: Pay | null): Pay {
  const { status } = useGenKeys(); const own = Object.keys(status?.keys ?? {}) as GenProvider[];
  return ownFirst(pick && (pick === "credits" || own.includes(pick)) ? pick : status?.pay ?? "credits", own);
}
