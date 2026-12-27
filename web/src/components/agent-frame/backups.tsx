"use client";
import { t, tx } from "@/lib/i18n";
// Settings › Backups, in the Mac app only (window.gtmDesktop.backup): where backups go, the last one, back up now, the
// daily switch, the backup code (shown on request), the backups kept (Restore / Export each), restore, and Help
// (a diagnostics file, opt-in crash reports). The Mac app does the work (desktop/src-tauri backup.rs, bridge.rs).
import { useEffect, useState } from "react";
import { CopyButton, Group, Primary, Row, Status, Toggle, Warn } from "./ui";

type BackupStatus = { folder: string | null; last: string | null; auto: boolean; error: string | null; local: boolean; running: boolean; count: number; warning?: string | null; stale?: boolean; inDataFolder?: boolean };
type BackupItem = { name: string; made: string; bytes: number; reason: string };
type BackupBridge = {
  status: () => Promise<BackupStatus>; pickFolder: () => Promise<BackupStatus>; setAuto: (on: boolean) => Promise<BackupStatus>;
  now: () => Promise<BackupStatus>; showCode: () => Promise<{ code: string }>;
  restore: (code?: string, name?: string) => Promise<{ needsCode?: boolean; made?: string; canceled?: boolean; ok?: boolean }>;
  list?: () => Promise<BackupItem[]>; exportTo?: (name: string) => Promise<{ ok?: boolean; to?: string; canceled?: boolean }>;
};
type HelpBridge = { diagnostics?: () => Promise<{ file?: string }>; crashReports?: (on?: boolean) => Promise<{ available: boolean; on: boolean }> };
const desk = (): (HelpBridge & { backup?: BackupBridge }) | null => (typeof window !== "undefined" ? ((window as unknown as { gtmDesktop?: HelpBridge & { backup?: BackupBridge } }).gtmDesktop ?? null) : null);
const bridge = (): BackupBridge | null => desk()?.backup ?? null;
const size = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(b / 1e6))} MB`);
/** True in the Mac app (the Backups tab shows only there). */
export const hasBackups = () => !!bridge();

const inputCls = "h-9 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const when = (iso: string | null) => (iso ? new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : t("Never"));
const clean = (e: unknown) => String((e as Error)?.message ?? e).replace(/^Error invoking remote method '[^']+': (Error: )?/, "");

export function Backups() {
  const b = bridge();
  const [st, setSt] = useState<BackupStatus | null>(null);
  const [busy, setBusy] = useState("");
  const [say, setSay] = useState("");
  const [code, setCode] = useState("");
  const [ask, setAsk] = useState<string | null>(null);   // a restore waiting for the code: when that backup was made
  const [typed, setTyped] = useState("");
  const [items, setItems] = useState<BackupItem[]>([]);
  const [named, setNamed] = useState<string | undefined>(undefined);   // a restore from the list
  const [crash, setCrash] = useState<{ available: boolean; on: boolean } | null>(null);
  const help = desk();
  useEffect(() => { void b?.status().then(setSt).catch(() => {}); void b?.list?.().then(setItems).catch(() => {}); void help?.crashReports?.().then(setCrash).catch(() => {}); }, [b, help]);
  if (!b) return null;
  const act = async (name: string, fn: () => Promise<BackupStatus | void>) => {
    setBusy(name); setSay("");
    try { const r = await fn(); if (r) setSt(r); } catch (e) { setSay(clean(e)); } finally { setBusy(""); void b.list?.().then(setItems).catch(() => {}); }
  };
  const restore = (withCode?: string, name?: string) => act("restore", async () => {
    setNamed(name);
    const r = await b.restore(withCode, name);
    if (r.needsCode) { setAsk(r.made ?? ""); return; }
    if (r.canceled) setAsk(null);
  });
  const off = !st?.local;
  return (
    <>
      {st && off && <Warn>{t("Backups run when the app runs on this computer")}</Warn>}
      {st?.stale && <Warn>{t("No backup for 3 days. Back up now, and check the folder below is still there.")}</Warn>}
      {st?.warning && <Warn>{tx(st.warning)}</Warn>}
      <Group title={t("Backups")}>
        <Row label={t("Folder")} sub={<span className="break-all" title={st?.folder ?? ""}>{st?.folder ?? "…"}</span>}>
          <Primary label={t("Change")} variant="secondary" disabled={!!busy} onClick={() => void act("folder", b.pickFolder)} />
        </Row>
        <Row label={t("Last backup")} sub={st?.error ? <span title={tx(st.error)}>{t("Last try failed: {value1}", { value1: st.error })}</span> : st ? t("{value1} kept", { value1: st.count }) : undefined} value={st ? when(st.last) : "…"}>
          <Primary label={busy === "now" || st?.running ? t("Backing up…") : t("Back up now")} disabled={off || !!busy || !!st?.running} onClick={() => void act("now", b.now)} />
        </Row>
        {st?.inDataFolder && <Row label={t("Keep a copy off this computer")} sub={t("Pick a folder on an external drive, or export a backup there. A backup on this computer is lost with it.")} />}
        <Row label={t("Automatic daily backup")} sub={t("Keeps 7 daily and 4 weekly, each checked after it's made")}>
          <Toggle label={t("Automatic daily backup")} on={!!st?.auto} disabled={!st || !!busy} onChange={(v) => void act("auto", () => b.setAuto(v))} />
        </Row>
      </Group>
      <Group title={t("Backup code")}>
        <Row label={t("Backup code")} sub={code ? undefined : t("Needed to restore on another Mac")} value={code ? <span className="font-mono">{code}</span> : undefined}>
          {code ? <span className="flex items-center gap-1"><CopyButton text={code} label={t("Copy code")} variant="secondary" /><Primary label={t("Hide")} variant="ghost" onClick={() => setCode("")} /></span>
            : <Primary label={t("Show backup code")} variant="secondary" disabled={!!busy} onClick={() => void act("code", async () => setCode((await b.showCode()).code))} />}
        </Row>
      </Group>
      {items.length > 0 && (
        <Group title={t("Backups kept")}>
          {items.map((i) => (
            <Row key={i.name} label={when(i.made)} sub={`${size(i.bytes)}${i.reason === "before-update" ? ` · ${t("before an update")}` : ""}`}>
              <span className="flex items-center gap-1">
                <Primary label={t("Restore")} variant="secondary" disabled={!!busy || !!st?.running} onClick={() => void restore(undefined, i.name)} />
                {b.exportTo && <Primary label={t("Export")} variant="ghost" disabled={!!busy} onClick={() => void act("export", async () => { const r = await b.exportTo!(i.name); if (r.to) setSay(t("Exported to {value1}", { value1: r.to })); })} />}
              </span>
            </Row>
          ))}
        </Group>
      )}
      <Group title={t("Restore")}>
        {ask === null ? (
          <Row label={t("Restore from a backup")} sub={t("Replaces everything in the app now")}>
            <Primary label={t("Restore from a backup…")} variant="secondary" disabled={!!busy || !!st?.running} onClick={() => void restore()} />
          </Row>
        ) : (
          <div className="flex flex-wrap items-center gap-2 py-2.5 pe-3">
            <span className="w-full text-body-2-regular text-text-secondary">{t("Backup from {value1} was made on another Mac. Enter its backup code.", { value1: when(ask) })}</span>
            <input aria-label={t("Backup code")} autoComplete="off" spellCheck={false} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={"XXXX-XXXX-XXXX-XXXX-XXXX"} className={`${inputCls} flex-1 basis-64 font-mono`} />
            <Primary label={t("Restore backup")} busy={busy === "restore"} disabled={!typed.trim() || !!busy} onClick={() => void restore(typed.trim(), named)} />
            <Primary label={t("Cancel")} variant="ghost" onClick={() => { setAsk(null); setTyped(""); setNamed(undefined); }} />
          </div>
        )}
      </Group>
      {help?.diagnostics && (
        <Group title={t("Help")}>
          <Row label={t("Diagnostics")} sub={t("A file of recent logs with keys and passwords removed. Nothing is sent: attach it to an email if you want help.")}>
            <Primary label={t("Make diagnostics file")} variant="secondary" disabled={!!busy} onClick={() => void act("diag", async () => { const r = await help.diagnostics!(); if (r.file) setSay(t("Saved {value1}", { value1: r.file })); })} />
          </Row>
          {crash?.available && (
            <Row label={t("Send crash reports")} sub={t("Off unless you turn it on. Keys, passwords and your files are never included. From the next start.")}>
              <Toggle label={t("Send crash reports")} on={crash.on} disabled={!!busy} onChange={(v) => void help.crashReports?.(v).then(setCrash).catch(() => {})} />
            </Row>
          )}
        </Group>
      )}
      <Status className="text-body-2-regular text-text-secondary">{tx(say)}</Status>
    </>
  );
}
