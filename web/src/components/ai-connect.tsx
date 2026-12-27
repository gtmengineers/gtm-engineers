"use client";
// "Your AI": each person connects Claude, ChatGPT, or both (onboarding's "Connect your AI" step and Settings).
// Shows the sign-in link (and the code to enter or paste), then the state: Connected · Signing in · Disconnected ·
// Not connected. Plus the banner when the writer drops.
import Link from "next/link";
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { usePathname } from "next/navigation";
import { isLive } from "@/lib/mode";
import { ToolLogo } from "@/components/tool-logo";
import { Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { AI_NAME, AI_PLAN, KEY_NAME, KEY_PAGE, useAI, type AiRow, type KeyProvider, type Model, type Provider } from "@/lib/ai-connections";
import { track } from "@/lib/analytics";

const fmt = (d?: string | null) => (d ? new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");

/** `keysOnly`: just the API key. */
export function AIConnect({ compact = false, keysOnly = false }: { compact?: boolean; keysOnly?: boolean }) {
  const ai = useAI();
  const v = ai.view;
  if (!v) return <div className="aiconnect"><div className="aicard skel" /><div className="aicard skel" /></div>;
  const both = v.claude.status === "connected" && v.chatgpt.status === "connected";
  return (
    <div className="aiconnect" id="your-ai">
      {ai.error && <p className="small bad aierr" role="alert">{ai.error}</p>}
      {!keysOnly && !v.ready && <p className="small dim">Signing in to Claude or ChatGPT isn&apos;t switched on yet for this workspace. You can add an API key below.</p>}
      {!keysOnly && (["claude", "chatgpt"] as Provider[]).map((p) => <Card key={p} row={v[p]} ai={ai} writer={v.writer === p} disabled={!v.ready} compact={compact} />)}
      <KeyCard ai={ai} compact={compact} />
      {!keysOnly && both && (
        <div className="aipref">
          <span className="small">Who writes</span>
          <div className="seg" role="radiogroup" aria-label="Who writes">
            {(["claude", "chatgpt"] as Provider[]).map((p) => <button key={p} type="button" role="radio" aria-checked={v.prefer === p} className={v.prefer === p ? "on" : ""} onClick={() => ai.prefer(p)}>{AI_NAME[p]}</button>)}
          </div>
          <span className="tiny dim">If it signs out, the other one takes over</span>
        </div>
      )}
    </div>
  );
}

function Card({ row, ai, writer, disabled, compact }: { row: AiRow; ai: ReturnType<typeof useAI>; writer: boolean; disabled: boolean; compact: boolean }) {
  const p = row.provider; const name = AI_NAME[p];
  const [code, setCode] = useState(""); const [copied, setCopied] = useState(false); const [opened, setOpened] = useState(false); const [codeBusy, setCodeBusy] = useState(false); const [sure, setSure] = useState(false);
  const s = row.status;
  // A new sign-in (new link) starts again at step 1, so an old code can't be pasted into it.
  useEffect(() => { setOpened(false); setCode(""); }, [row.login_url]);
  // How connecting goes, per AI (the error line only, never the code).
  useEffect(() => { if (s === "connected") track("ai_connected", { provider: p }); }, [s, p]);
  useEffect(() => { if (row.last_error) track("ai_connect_problem", { provider: p, problem: row.last_error.slice(0, 80) }); }, [row.last_error, p]);
  return (
    <div className={`aicard ${s}`}>
      <div className="aihead">
        <ToolLogo name={name} size={compact ? 28 : 32} />
        <div className="col grow" style={{ gap: 2, minWidth: 0 }}>
          <b>{name}{writer && <span className="tag mute" style={{ marginLeft: 8 }}>Writes</span>}</b>
          <span className="small dim">
            {s === "connected" ? `Connected${row.account ? ` as ${row.account}` : ""}${row.connected_at ? ` · since ${fmt(row.connected_at)}` : ""}${row.plan ? ` · ${row.plan}` : ""}`
              : s === "signing_in" ? "Signing in…"
              : s === "disconnected" ? `Signed out${row.last_ok_at ? ` · last worked ${fmt(row.last_ok_at)}` : ""}`
              : s === "error" ? (row.last_error ?? "Sign-in didn't finish")
              : AI_PLAN[p]}
          </span>
        </div>
        {s === "connected" && <><Status tone="good">Connected</Status>{sure
          ? <><button type="button" className="btn danger small" onClick={() => { setSure(false); ai.disconnect(p); }}>Sign out of {name}</button><button type="button" className="btn ghost small" onClick={() => setSure(false)}>Keep</button></>
          : <button type="button" className="btn ghost small" title={`Signs ${name} out of your writer machine. Drafts wait until you connect again.`} onClick={() => setSure(true)}>Disconnect</button>}</>}
        {(s === "not_connected" || s === "error") && <button type="button" className="btn" disabled={disabled} onClick={() => ai.connect(p)}>{s === "error" ? `Try ${name} again` : `Connect ${name}`}</button>}
        
        {s === "disconnected" && <><Status tone="warn">Signed out</Status><button type="button" className="btn primary" disabled={disabled} onClick={() => ai.connect(p)}>Reconnect {name}</button></>}
        {s === "signing_in" && <button type="button" className="btn ghost small" onClick={() => ai.cancel(p)}>Cancel</button>}
      </div>

      {/* Signing in, one step at a time: getting ready → sign in → (Claude) paste the code → checking. Only the current step
          shows, with one button. */}
      {s === "signing_in" && (() => {
        const link = row.login_url?.startsWith("https://") ? row.login_url : null;
        const total = p === "claude" ? 2 : 1;
        if (!link) return <SettingUp name={name} />;
        if (codeBusy) return <div className="aistep small"><span className="spin" /> Checking with {name} · up to a minute</div>;
        if (!opened || p === "chatgpt") return (
          <div className="aistep">
            <span className="tiny dim">Step 1 of {total}</span>
            {row.last_error && <span className="small errtext">{row.last_error}</span>}
            <b className="small">Sign in with your {name} account</b>
            {p === "chatgpt" && row.login_code && (
              <span className="small">Enter this code there: <code className="aicode">{row.login_code}</code>{" "}
                <button type="button" className="btn ghost small" onClick={async () => { try { await navigator.clipboard.writeText(row.login_code!); setCopied(true); } catch { /* select it instead */ } }}>{copied ? "Copied" : "Copy code"}</button></span>
            )}
            <span className="row" style={{ gap: 8 }}>
              <a className="btn primary" href={link} target="_blank" rel="noopener noreferrer" onClick={() => { setOpened(true); track("ai_sign_in_opened", { provider: p }); }}>Sign in to {name} ↗</a>
              {opened && p === "chatgpt" && <span className="small dim"><span className="spin" /> Waiting for you to finish in ChatGPT</span>}
            </span>
            <span className="tiny dim">Opens in a new tab</span>
          </div>
        );
        return (
          <div className="aistep">
            <span className="tiny dim">Step 2 of 2</span>
            <label htmlFor="ai-code" className="small"><b>Paste the code Claude showed you</b></label>
            <span className="row" style={{ gap: 8 }}>
              <input id="ai-code" className="input" autoComplete="off" spellCheck={false} value={code} onChange={(e) => setCode(e.target.value)} placeholder="Code from Claude" />
              <button type="button" className="btn primary" disabled={code.trim().length < 6} onClick={async () => { setCodeBusy(true); track("ai_code_pasted", { provider: p }); await ai.submitCode(code); setCode(""); setCodeBusy(false); }}>Finish</button>
            </span>
            <span className="tiny dim">Page after signing in didn&apos;t load? Paste its address from the browser bar instead · <a href={link} target="_blank" rel="noopener noreferrer">Open the sign-in page again</a></span>
          </div>
        );
      })()}

    </div>
  );
}

/**
 * Your own API key: Anthropic, OpenAI or OpenRouter, billed to your account there. When set, it writes first.
 * Paste → we check it (free: we list its models) → pick a model. The key never comes back to the screen, only "…abcd".
 */
const KEY_PROVIDERS: KeyProvider[] = ["anthropic", "openai", "openrouter"];
function KeyCard({ ai, compact }: { ai: ReturnType<typeof useAI>; compact: boolean }) {
  const k = ai.view?.key ?? null;
  const [open, setOpen] = useState(false); const [prov, setProv] = useState<KeyProvider>("anthropic");
  const [val, setVal] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [models, setModels] = useState<Model[] | null>(null); const [other, setOther] = useState(""); const [sure, setSure] = useState(false);
  const broken = !!k?.last_error;
  const save = async () => {
    setBusy(true); setErr("");
    try { const r = await ai.saveKey(prov, val); setModels(r.models); setVal(""); setOpen(false); track("ai_key_added", { provider: prov }); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  const showModels = async () => { setErr(""); try { const r = await ai.keyModels(); setModels(r?.models ?? []); } catch (e) { setErr((e as Error).message); } };
  const modelName = k ? (models?.find((m) => m.id === k.model)?.name ?? k.model) : "";
  return (
    <div className={`aicard ${k ? (broken ? "disconnected" : "connected") : ""}`}>
      <div className="aihead">
        {k ? <ToolLogo name={KEY_NAME[k.provider]} size={compact ? 28 : 32} /> : <span className="tlogo letter" style={{ width: compact ? 28 : 32, height: compact ? 28 : 32, borderRadius: 8 }}><Icon name="key" size={16} /></span>}
        <div className="col grow" style={{ gap: 2, minWidth: 180 }}>
          <b>{k ? `${KEY_NAME[k.provider]} API key` : "API key"}{k && !broken && ai.view?.writer === "key" && <span className="tag mute" style={{ marginLeft: 8 }}>Writes</span>}</b>
          <span className="small dim">{k ? (broken ? k.last_error : `…${k.hint} · ${modelName}${k.added_at ? ` · since ${fmt(k.added_at)}` : ""}`) : "Anthropic, OpenAI or OpenRouter · billed to your account there"}</span>
        </div>
        {k && !broken && <Status tone="good">Connected</Status>}
        {k && broken && <Status tone="warn">Stopped working</Status>}
        {!k && !open && <button type="button" className="btn" onClick={() => setOpen(true)}>Add API key</button>}
        {k && !open && (sure
          ? <><button type="button" className="btn danger small" onClick={() => { setSure(false); setModels(null); ai.removeKey(); }}>Remove key</button><button type="button" className="btn ghost small" onClick={() => setSure(false)}>Keep</button></>
          : <>{broken ? <button type="button" className="btn primary" onClick={() => { setProv(k.provider); setOpen(true); }}>Add key again</button>
              : <button type="button" className="btn ghost small" onClick={() => (models ? setModels(null) : showModels())}>{models ? "Done" : "Change model"}</button>}
             <button type="button" className="btn ghost small" title="Deletes the key from GTM Engineers. Drafts wait until an AI is connected again." onClick={() => setSure(true)}>Remove</button></>)}
      </div>

      {open && (
        <div className="aistep">
          <div className="seg" role="radiogroup" aria-label="Provider" style={{ alignSelf: "flex-start" }}>
            {KEY_PROVIDERS.map((p) => <button key={p} type="button" role="radio" aria-checked={prov === p} className={prov === p ? "on" : ""} onClick={() => { setProv(p); setErr(""); }}>{KEY_NAME[p]}</button>)}
          </div>
          <label htmlFor="ai-key" className="small"><b>Paste your {KEY_NAME[prov]} key</b> · <a href={KEY_PAGE[prov]} target="_blank" rel="noopener noreferrer">Get a key ↗</a></label>
          <span className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            <input id="ai-key" className="input" style={{ minWidth: 200 }} type="password" autoComplete="off" spellCheck={false} value={val} onChange={(e) => setVal(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Enter" && val.trim().length >= 20 && !busy) save(); }} placeholder={prov === "anthropic" ? "sk-ant-…" : prov === "openai" ? "sk-…" : "sk-or-…"} />
            <button type="button" className="btn primary" disabled={busy || val.trim().length < 20} onClick={save}>{busy ? <><span className="spin" /> Checking</> : "Check and save"}</button>
            <button type="button" className="btn ghost small" onClick={() => { setOpen(false); setVal(""); setErr(""); }}>Cancel</button>
          </span>
          {err && <span className="small errtext" role="alert">{err}</span>}
          <span className="tiny dim">Kept encrypted · checking it is free · you pay {KEY_NAME[prov]} for what your agents write</span>
        </div>
      )}

      {k && !open && models && (
        <div className="aistep">
          <label htmlFor="ai-model" className="small"><b>Model</b></label>
          <span className="row" style={{ gap: 8 }}>
            <select id="ai-model" className="input" value={models.some((m) => m.id === k.model) ? k.model : ""} onChange={(e) => e.target.value && ai.setModel(e.target.value)}>
              {!models.some((m) => m.id === k.model) && <option value="">{k.model}</option>}
              {models.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </span>
          {k.provider === "openrouter" && (
            <span className="row" style={{ gap: 8 }}>
              <input className="input" value={other} onChange={(e) => setOther(e.target.value)} placeholder="Other model, e.g. mistralai/mistral-large" spellCheck={false} />
              <button type="button" className="btn small" disabled={!other.includes("/")} onClick={() => { ai.setModel(other.trim()); setOther(""); }}>Use model</button>
            </span>
          )}
        </div>
      )}
      {k && !open && err && <span className="small errtext" role="alert">{err}</span>}
    </div>
  );
}

/** The 10–16 s before the sign-in link, told as what's happening, one line at a time. No percentages; the last line
 *  stays until the link arrives. */
const SETUP_STEPS = (name: string) => [
  "Setting up your private computer…",
  `Your ${name} sign-in stays on it, not on our servers`,
  `Starting ${name}…`,
  "Getting your sign-in link…",
];
function SettingUp({ name }: { name: string }) {
  const steps = SETUP_STEPS(name);
  const [i, setI] = useState(0);
  useEffect(() => { const t = setInterval(() => setI((x) => Math.min(x + 1, steps.length - 1)), 3500); return () => clearInterval(t); }, [steps.length]); // local-only
  return (
    <div className="aistep aiwait" role="status" aria-live="polite">
      <span className="aiwait-dots" aria-hidden><i /><i /><i /></span>
      <span key={i} className="small aiwait-line">{steps[i]}</span>
      <ol className="aiwait-steps" aria-hidden>{steps.map((_, k) => <li key={k} className={k < i ? "done" : k === i ? "on" : ""} />)}</ol>
    </div>
  );
}

/** Shown across the app when the person's writer has signed out: drafts wait until they reconnect. */
export function AIBanner() {
  const ai = useAI();
  const v = ai.view;
  if (!v || !v.waiting) return null;
  const lost = (["claude", "chatgpt"] as const).find((p) => v[p].status === "disconnected");
  return (
    <div className="aibanner" role="status">
      <span className="small"><b>{lost ? `${AI_NAME[lost]} disconnected` : v.key?.last_error ? `Your ${KEY_NAME[v.key.provider]} key stopped working` : "Your AI disconnected"}</b> · drafts are waiting</span>
      <Link className="btn small primary" href="/settings#your-ai">Reconnect</Link>
    </div>
  );
}

/**
 * Asks the person to connect Claude or ChatGPT. Opens on every page (not sign-up, Settings or Admin) until one is
 * connected or the person says "Do it later" (here or in the setup chat). That choice is kept in this browser; after it, nothing pops up or nags, and it's offered again only where writing needs it
 * (Home's checklist, a screen that calls openAIGate). Live only; the demo can show it with NEXT_PUBLIC_DEMO_AIGATE=1.
 */
const LATER = "gtm-ai-later";
/** "Do it later": remembered for this person in this browser. */
export function aiLater() { try { localStorage.setItem(LATER, "1"); sessionStorage.setItem(LATER, "1"); } catch { /* private window */ } }
/** Home's setup checklist opens the same pop-up (Connect your AI → Claude / ChatGPT). */
export function openAIGate(_p?: "claude" | "chatgpt") { window.dispatchEvent(new CustomEvent("gtm-ai-open")); }
export function AIGate() {
  const ai = useAI(); const v = ai.view; const path = usePathname();
  const [later, setLater] = useState(true);
  useEffect(() => { try { setLater(localStorage.getItem(LATER) === "1" || sessionStorage.getItem(LATER) === "1"); } catch { setLater(false); } }, []);
  const on = isLive() || process.env.NEXT_PUBLIC_DEMO_AIGATE === "1";
  const skip = ["/start", "/settings", "/admin", "/signin", "/signout", "/join", "/set-password", "/access", "/request-access", "/auth", "/share"].some((x) => path.startsWith(x));
  const needed = !!v && !v.writer && v.claude.status !== "connected" && v.chatgpt.status !== "connected";
  const hide = () => { aiLater(); setLater(true); };
  // Opened on purpose (openAIGate): show it now, without forgetting "Do it later" for the next visit.
  const show = () => setLater(false);
  useEffect(() => { const o = () => show(); window.addEventListener("gtm-ai-open", o); return () => window.removeEventListener("gtm-ai-open", o); }, []);
  useEffect(() => {
    if (!on || skip || !needed || later) return;
    const k = (e: KeyboardEvent) => { if (e.key === "Escape") hide(); };
    window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k);
  }, [on, skip, needed, later]);
  if (!on || skip || !needed) return null;
  // "Do it later": no bar on every page; Home's checklist and the screens that write offer it again.
  if (later) return null;
  // Drawn on the page body, so the dimmed background covers the whole screen (inside the page's animated wrapper it
  // would only cover part of it).
  return createPortal(
    <>
      <div className="scrim" onClick={hide} />
      <div className="modal aigate" role="dialog" aria-modal="true" aria-labelledby="aigate-h">
        <div className="col" style={{ gap: 4 }}>
          <h2 id="aigate-h" style={{ margin: 0 }}>Connect your AI</h2>
          <span className="small dim">Your agents write with your own Claude or ChatGPT plan, or your own API key. Connect one to start.</span>
        </div>
        <AIConnect />
        <div className="row" style={{ justifyContent: "flex-end" }}><button type="button" className="btn ghost small" onClick={hide}>Do it later</button></div>
      </div>
    </>,
    document.body,
  );
}
