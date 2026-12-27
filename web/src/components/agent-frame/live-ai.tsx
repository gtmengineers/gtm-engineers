"use client";
import { t } from "@/lib/i18n";
// Settings › Your AI for a real company, in the new kit (was the old app's AIConnect): the company's own API key
// (Anthropic, OpenAI or OpenRouter; checked and kept encrypted), its model, and "Use from your AI": this copy's own
// MCP address and the AI apps signed in to it, each with Disconnect.
import { useCallback, useEffect, useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { KEY_NAME, KEY_PAGE, useAI, type KeyProvider, type Model } from "@/lib/ai-connections";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { CopyButton, Group, Primary, Row, Status, ToolLogo } from "./ui";

const inputCls = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const PROVIDERS: KeyProvider[] = ["anthropic", "openai", "openrouter"];
const when = (iso?: string | null) => (iso ? new Date(iso).toLocaleDateString(undefined, { month: "short", day: "numeric" }) : "");

export function LiveAiKey() {
  const ai = useAI(); const k = ai.view?.key ?? null;
  const [open, setOpen] = useState(false); const [prov, setProv] = useState<KeyProvider>("anthropic");
  const [val, setVal] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [models, setModels] = useState<Model[] | null>(null); const [other, setOther] = useState(""); const [sure, setSure] = useState(false);
  const broken = !!k?.last_error;
  const save = async () => {
    setBusy(true); setErr("");
    try { const r = await ai.saveKey(prov, val); setModels(r.models); setVal(""); setOpen(false); }
    catch (e) { setErr((e as Error).message || t("Not saved. Try again.")); }
    setBusy(false);
  };
  const showModels = async () => { setErr(""); try { const r = await ai.keyModels(); setModels(r?.models ?? []); } catch (e) { setErr((e as Error).message); } };
  if (!ai.view) return <Row label={t("API key")} />;
  const modelName = k ? (models?.find((m) => m.id === k.model)?.name ?? k.model) : "";
  return (
    <div className="flex flex-col">
      <Row label={<span className="flex items-center gap-2">{k && <ToolLogo name={KEY_NAME[k.provider]} size={24} />}{k ? t("{value1} API key", { value1: KEY_NAME[k.provider] }) : t("API key")}</span>}
        sub={k ? (broken ? k.last_error ?? t("Stopped working") : `…${k.hint} · ${modelName}${k.added_at ? t(" · since {when}", { when: when(k.added_at) }) : ""}`) : t("Anthropic, OpenAI or OpenRouter · billed to you there")}>
        <span className="flex items-center gap-1">
          {!k && !open && <Primary label={t("Add API key")} variant="secondary" onClick={() => setOpen(true)} />}
          {k && !open && (sure
            ? <><Primary label={t("Remove key")} variant="secondary" onClick={() => { setSure(false); setModels(null); ai.removeKey(); }} /><Primary label={t("Keep it")} variant="ghost" onClick={() => setSure(false)} /></>
            : <>{broken ? <Primary label={t("Add key again")} onClick={() => { setProv(k.provider); setOpen(true); }} />
                : <Primary label={models ? t("Done") : t("Change model")} variant="ghost" onClick={() => (models ? setModels(null) : void showModels())} />}
              <Primary label={t("Remove")} variant="ghost" title={t("Deletes the key. Drafts wait until an AI is connected again.")} onClick={() => setSure(true)} /></>)}
        </span>
      </Row>
      {open && (
        <div className="flex flex-col gap-2.5 px-3 pb-4">
          <span className="flex flex-wrap gap-1" role="radiogroup" aria-label={t("Provider")}>
            {PROVIDERS.map((p) => <Primary key={p} label={KEY_NAME[p]} variant={prov === p ? "secondary" : "ghost"} onClick={() => { setProv(p); setErr(""); }} />)}
          </span>
          <div className="flex flex-wrap items-center gap-2">
            <input type="password" aria-label={t("Your {value1} key", { value1: KEY_NAME[prov] })} autoComplete="off" spellCheck={false} value={val} onChange={(e) => setVal(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Enter" && val.trim().length >= 20 && !busy) void save(); }}
              placeholder={prov === "anthropic" ? "sk-ant-…" : prov === "openai" ? "sk-…" : "sk-or-…"} className={cx(inputCls, "flex-1 basis-56")} />
            <Primary label={t("Check and save")} busy={busy} disabled={busy || val.trim().length < 20} onClick={() => void save()} />
            <Primary label={t("Cancel")} variant="ghost" onClick={() => { setOpen(false); setVal(""); setErr(""); }} />
          </div>
          <span className="text-body-2-regular text-text-tertiary">{t("Kept encrypted · checking it is free · you pay {value1} for what your agents write · ", { value1: KEY_NAME[prov] })}<a href={KEY_PAGE[prov]} target="_blank" rel="noopener noreferrer" className="text-text-primary underline-offset-2 hover:underline">{t("Get a key")}</a></span>
        </div>
      )}
      {k && !open && models && (
        <div className="flex flex-wrap items-center gap-2 px-3 pb-4">
          <select aria-label={t("Model")} value={models.some((m) => m.id === k.model) ? k.model : ""} onChange={(e) => e.target.value && ai.setModel(e.target.value)} className={cx(inputCls, "w-64")}>
            {!models.some((m) => m.id === k.model) && <option value="">{k.model}</option>}
            {models.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
          </select>
          {k.provider === "openrouter" && <>
            <input value={other} onChange={(e) => setOther(e.target.value)} aria-label={t("Other model")} placeholder={t("Other model, e.g. mistralai/mistral-large")} spellCheck={false} className={cx(inputCls, "flex-1 basis-56")} />
            <Primary label={t("Use model")} variant="secondary" disabled={!other.includes("/")} onClick={() => { ai.setModel(other.trim()); setOther(""); }} />
          </>}
        </div>
      )}
      {err && <span className="px-3 pb-3 text-body-2-regular text-text-tertiary" role="alert">{err}</span>}
    </div>
  );
}

type Grant = { id: string; app: string; email: string; scopes: string[]; last_used_at: string | null; created_at: string };
/** This copy's own MCP address (not ours) and the AI apps signed in to this company. */
export function LiveUseFromAi() {
  const [d, setD] = useState<{ mcpUrl: string; apps: Grant[]; me: string; admin: boolean } | null>(null); const [say, setSay] = useState("");
  const load = useCallback(() => fetch("/api/agent-access", { cache: "no-store" }).then((r) => r.ok ? r.json() : null).then((j) => j && setD(j), () => {}), []);
  useEffect(() => { void load(); }, [load]);
  const drop = async (id: string) => {
    const r = await fetch("/api/agent-access", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "disconnect", id }) });
    if (!r.ok) setSay(((await r.json().catch(() => ({}))) as { error?: string }).error ?? t("Couldn't disconnect")); else { setSay(""); void load(); }
  };
  const url = d?.mcpUrl ?? (typeof window === "undefined" ? "" : `${window.location.origin}/api/mcp`);
  return (
    <Group title={t("Use from your AI")}>
      <Row label={t("MCP address")} sub={url}><CopyButton text={url} /></Row>
      {!d ? null : !d.apps.length ? <Row label={t("No apps connected yet")} sub={t("Add the address in Claude, ChatGPT or Cursor; you approve it here once")} />
        : d.apps.map((g) => (
          <Row key={g.id} label={g.app} sub={`${g.email} · ${g.scopes.includes("draft") || g.scopes.some((s) => /write|draft/.test(s)) ? t("can draft") : t("read only")} · ${g.last_used_at ? t("used {when}", { when: when(g.last_used_at) }) : t("added {when}", { when: when(g.created_at) })}`}>
            {(d.admin || g.email === d.me) && <ConfirmButton label={t("Disconnect")} question={t("Disconnect {value1}?", { value1: g.app })} onConfirm={() => void drop(g.id)} />}
          </Row>
        ))}
      <Status className="px-3 pt-2 text-body-2-regular text-text-tertiary">{say}</Status>
    </Group>
  );
}
