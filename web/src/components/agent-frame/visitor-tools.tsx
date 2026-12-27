"use client";
import { t, tn, tx } from "@/lib/i18n";
// ABM › Website visits: the customer's own visitor-ID tool — Leadfeeder, Snitcher, RB2B or Warmly — read
// with its API key. The tool's servers see the visits all day; this app pulls what's new every 30 minutes while it runs, once
// when it starts (a laptop opened again) and on Sync now. No public address needed, so it works in the Mac app.
// One tool at a time (connecting another switches). Keys are sealed on the server and never come back.
import { useEffect, useState } from "react";
import { Logo } from "@/components/agent-ui/kit/logo";
import { Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";

type Provider = {
  key: string; label: string; via: "api" | "webhook"; fields: { key: string; label: string; secret: boolean; hint: string }[];
  connected: boolean; status: string | null; lastSyncAt: string | null; error: string | null; synced: number;
};
type View = { providers: Provider[] };
const PULLED = ["dealfront", "snitcher", "rb2b", "warmly"];
const SITE: Record<string, string> = { dealfront: "leadfeeder.com", snitcher: "snitcher.com", rb2b: "rb2b.com", warmly: "warmly.ai" };
const inputCls = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";

const ago = (iso: string | null) => {
  if (!iso) return t("not yet");
  const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000);
  return m < 1 ? t("just now") : m < 60 ? t("{m} min ago", { m }) : m < 1440 ? t("{value1} h ago", { value1: Math.round(m / 60) }) : new Date(iso).toLocaleDateString(undefined, { month: "short", day: "numeric" });
};

async function call(body?: object): Promise<View & { result?: { companies: number; signals: number } | null }> {
  const r = await fetch("/api/abm/providers", body ? { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) } : { cache: "no-store" });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? t("That didn't work · try again"));
  return j;
}

export function VisitorTools() {
  const [v, setV] = useState<View | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [form, setForm] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [say, setSay] = useState("");
  const [failed, setFailed] = useState(false);
  const load = () => { setFailed(false); return call().then(setV).catch(() => setFailed(true)); };
  useEffect(() => { void load(); }, []);
  if (!v) return failed ? <LoadFailed what={t("your visitor tools")} onRetry={() => void load()} /> : <Skeleton rows={3} />;
  const tools = v.providers.filter((p) => PULLED.includes(p.key));
  const on = tools.find((p) => p.connected);
  const run = async (what: string, body: object, done?: (j: Awaited<ReturnType<typeof call>>) => void) => {
    setBusy(what); setErr(""); setSay("");
    try { const j = await call(body); setV(j); done?.(j); } catch (e) { setErr((e as Error).message); }
    setBusy("");
  };
  return (
    <Group title={t("Your visitor tool")} action={on ? <Primary label={t("Sync now")} busy={busy === "sync"} variant="ghost" compact disabled={!!busy}
      onClick={() => void run("sync", { sync: true }, (j) => setSay(j.result ? tn(j.result.companies, "{count} company came in", "{count} companies came in") : ""))} /> : undefined}>
      {tools.map((p) => {
        const isOpen = open === p.key;
        const sub = p.connected
          ? (p.status === "failed" && p.error ? tx(p.error) : tn(p.synced, "Last synced {when} · {count} company so far", "Last synced {when} · {count} companies so far", { when: ago(p.lastSyncAt) }))
          : p.fields.find((f) => f.secret)?.hint ?? "";
        return (
          <div key={p.key} className="flex flex-col border-b border-separator-border last:border-b-0">
            <Row label={<span className="flex items-center gap-2"><Logo name={p.label} domain={SITE[p.key]} size={24} />{p.label}</span>} sub={sub}>
              {p.connected
                ? <Primary label={t("Disconnect")} busy={busy === `off:${p.key}`} variant="ghost" disabled={!!busy} onClick={() => void run(`off:${p.key}`, { provider: p.key, disconnect: true })} />
                : <Primary label={isOpen ? t("Close") : t("Connect {value1}", { value1: p.label.replace(/ \(.*\)$/, "") })} variant="secondary" disabled={!!busy} onClick={() => { setOpen(isOpen ? null : p.key); setForm({}); setErr(""); }} />}
            </Row>
            {isOpen && !p.connected && (
              <div className="flex flex-col gap-2 pb-4 ps-3 pe-3">
                {on && <span className="text-body-2-regular text-text-tertiary">{t("Connecting {value1} stops syncing {value2}.", { value1: p.label, value2: on.label })}</span>}
                <div className="flex flex-wrap items-center gap-2">
                  {p.fields.map((f) => (
                    <input key={f.key} type={f.secret ? "password" : "text"} autoComplete="off" aria-label={`${p.label} ${f.label}`} title={tx(f.hint ?? "")} placeholder={tx(f.label)}
                      value={form[f.key] ?? ""} onChange={(e) => setForm({ ...form, [f.key]: e.target.value })} className={`${inputCls} flex-1 basis-56`} />
                  ))}
                  <Primary label={t("Connect")} busy={busy === `on:${p.key}`} disabled={!!busy || p.fields.some((f) => f.secret && !(form[f.key] ?? "").trim())}
                    onClick={() => void run(`on:${p.key}`, { provider: p.key, ...form }, () => { setOpen(null); setForm({}); setSay(t("{value1} connected · first sync runs within 30 minutes, or press Sync now", { value1: p.label })); })} />
                </div>
              </div>
            )}
          </div>
        );
      })}
      {err && <div className="px-3 pb-3"><Warn>{tx(err)}</Warn></div>}
      {say && <div className="px-3 pb-3 text-body-2-regular text-text-secondary">{tx(say)}</div>}
    </Group>
  );
}
