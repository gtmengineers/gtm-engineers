"use client";
import { t, tx } from "@/lib/i18n";
// Settings › Always on, desktop app only: a public address for this computer (a Cloudflare Tunnel on the person's own
// Cloudflare account), so the website tag, landing pages, webhooks and Slack reach the app running here.
import { useCallback, useEffect, useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { everyVisible } from "@/lib/poll";
import { Group, Primary, Row, Warn } from "./ui";

type Status = { hostname: string; hasToken: boolean; on: boolean; address: string; installed: boolean; version: string | null; state: string; connected: boolean; error: string; port: number | null; local: boolean; restarting?: boolean };
type Bridge = { status: () => Promise<Status>; save: (b: { hostname: string; token: string }) => Promise<Status>; turnOn: () => Promise<Status>; turnOff: () => Promise<Status>; install: () => Promise<Status> };
const bridge = (): Bridge | undefined => (typeof window === "undefined" ? undefined : (window as unknown as { gtmDesktop?: { tunnel?: Bridge } }).gtmDesktop?.tunnel);
const inputCls = "h-10 min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";

export function PublicAddress() {
  const [b, setB] = useState<Bridge | undefined>(undefined);
  const [s, setS] = useState<Status | null>(null);
  const [host, setHost] = useState(""); const [token, setToken] = useState("");
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const load = useCallback(async (t = bridge()) => { if (!t) return; const v = await t.status().catch(() => null); if (v) { setS(v); setHost((h) => h || v.hostname); } }, []);
  useEffect(() => { const t = bridge(); setB(t); if (!t) return; void load(t); return everyVisible(() => void load(t), 4000); }, [load]);
  if (!b || !s || !s.local) return null;
  const act = async (what: string, f: () => Promise<Status>) => {
    setBusy(what); setErr("");
    try { const v = await f(); setS(v); if (what === "save") setToken(""); if (v.restarting) setBusy("restart"); else setBusy(""); }
    catch (e) { setErr(String((e as Error).message || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, "")); setBusy(""); }
  };
  const port = s.port ?? (typeof location !== "undefined" ? location.port : "");
  const saved = !!s.hostname && s.hasToken;
  const changed = host.trim().toLowerCase() !== s.hostname || !!token.trim();
  return (
    <Group title={t("Public address")}>
      <ol className="flex list-decimal flex-col gap-1 py-3 ps-5 pe-3 text-body-2-regular text-text-secondary">
        <li>{t("Cloudflare › Zero Trust › Networks › Tunnels › Create a tunnel")}</li>
        <li>{t("Add a public hostname pointing to http://localhost:{port}", { port })}</li>
        <li>{t("Paste the hostname and the token here")}</li>
      </ol>
      <div className="flex flex-wrap items-center gap-2 border-b border-separator-border pb-3 pe-3">
        <input aria-label={t("Hostname")} spellCheck={false} autoCorrect="off" autoCapitalize="off" inputMode="url" value={host} onChange={(e) => setHost(e.target.value)} placeholder={"gtm.yourdomain.com"} autoComplete="off" className={cx(inputCls, "flex-1 basis-48")} />
        <input type="password" aria-label={t("Token")} value={token} onChange={(e) => setToken(e.target.value)} placeholder={s.hasToken ? t("Token saved") : t("Tunnel token")} autoComplete="off" className={cx(inputCls, "flex-1 basis-48")} />
        <Primary label={t("Save address")} busy={busy === "save"} variant="secondary" disabled={!!busy || !host.trim() || (!token.trim() && !s.hasToken) || !changed} onClick={() => void act("save", () => b.save({ hostname: host, token }))} />
      </div>
      {!s.installed && (
        <Row label={t("cloudflared")} sub={t("Runs the tunnel · from Cloudflare's GitHub")}>
          <Primary label={t("Install cloudflared")} busy={busy === "install"} variant="secondary" disabled={!!busy} onClick={() => void act("install", b.install)} />
        </Row>
      )}
      <Row label={busy === "restart" ? t("Restarting the app…") : s.connected ? t("Connected") : t("Not connected")}
        sub={s.address || (s.hostname ? `https://${s.hostname} · off` : t("No address yet"))}>
        {s.on
          ? <Primary label={t("Turn off")} busy={busy === "off"} variant="ghost" disabled={!!busy} onClick={() => void act("off", b.turnOff)} />
          : <Primary label={t("Turn on")} busy={busy === "on"} disabled={!!busy || !saved || !s.installed} onClick={() => void act("on", b.turnOn)} />}
      </Row>
      {(err || (s.on && !s.connected && s.error)) && <div className="pb-3 pe-3"><Warn>{tx(err || s.error)}</Warn></div>}
    </Group>
  );
}
