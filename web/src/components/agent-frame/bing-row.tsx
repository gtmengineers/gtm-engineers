"use client";
// Settings › Connections › Bing Webmaster Tools: paste its key (checked with Bing, never shown again), then which of
// your sites is read. Clicks and pages from Bing land in Search › Results.
import { EveryOf, ToolTile } from "./tool-tile";
import { useEffect, useState } from "react";
import { RiArrowRightUpLine } from "@remixicon/react";
import { cx } from "@/components/agent-ui/utils/cx";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { t, tn, tx } from "@/lib/i18n";
import { noAnswer } from "@/lib/no-answer";
import { liveCompany } from "./frame-api";
import { Primary, Status } from "./ui";

type V = { connected: boolean; sites: { url: string; verified: boolean }[]; chosen: string | null; auto: string | null; error?: string };
const input = "h-10 w-full min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
const short = (u: string) => u.replace(/^https?:\/\//, "").replace(/\/$/, "");

export function BingRow() {
  const [v, setV] = useState<V | null>(null); const [open, setOpen] = useState(false);
  const [key, setKey] = useState(""); const [say, setSay] = useState(""); const [busy, setBusy] = useState(false);
  const load = async () => { const j = await fetch(`/api/connections/bing?domain=${encodeURIComponent(liveCompany()?.site ?? "")}`, { cache: "no-store" }).then((r) => r.json()).catch(() => null); if (j && typeof j.connected === "boolean") setV(j); };
  useEffect(() => { void load(); }, []);
  const post = async (body: object) => {
    setBusy(true); setSay("");
    const r = await fetch("/api/connections/bing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy(false);
    if (!r?.ok) { setSay(j.error ? tx(j.error) : r ? t("That didn't work. Try again.") : noAnswer()); return false; }
    await load(); return true;
  };
  const using = v?.chosen ?? v?.auto;
  const sub = !v?.connected ? t("Your clicks and pages on Bing · ChatGPT search reads Bing's index") : v.error ? tx(v.error) : using ? t("Connected · {site}", { site: short(using) }) : t("Connected · pick your site");
  const showForm = open && !!v && !v.connected, showSites = !!v?.connected && !v.error && (v.sites.length > 1 || !using);
  return (
    <ToolTile name={t("Bing Webmaster Tools")} logo="Bing" line={sub} on={!!v?.connected && !v.error} busy={!!v?.error} foot={v?.connected ? <EveryOf name="Bing Webmaster Tools" /> : undefined} below={showForm || showSites || say ? <>
      {open && v && !v.connected && (
        <form className="flex flex-col gap-2.5 " onSubmit={(e) => { e.preventDefault(); if (key.trim()) void post({ key: key.trim() }).then((ok) => { if (ok) { setKey(""); setOpen(false); } }); }}>
          <span className="flex flex-wrap items-center gap-x-2 text-body-2-regular text-text-secondary">{t("In Bing: Settings › API access › Generate API key.")}<a href="https://www.bing.com/webmasters" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-0.5 text-text-primary underline-offset-2 hover:underline">{t("Open Bing Webmaster Tools")}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a></span>
          <div className="flex flex-wrap items-center gap-2">
            <input type="password" autoComplete="off" spellCheck={false} aria-label={t("Bing API key")} placeholder={t("Paste the key")} value={key} onChange={(e) => setKey(e.target.value)} className={cx(input, "flex-1 basis-56")} />
            <Primary label={t("Save key")} busy={busy} disabled={busy || !key.trim()} onClick={() => void post({ key: key.trim() }).then((ok) => { if (ok) { setKey(""); setOpen(false); } })} />
          </div>
        </form>
      )}
      {v?.connected && !v.error && (v.sites.length > 1 || !using) && (
        <div >
          <select aria-label={t("Bing site")} disabled={busy || !v.sites.length} value={v.chosen ?? v.auto ?? ""} onChange={(e) => void post({ site: e.target.value || null })} className={input}>
            <option value="" disabled>{v.sites.length ? tn(v.sites.length, "Pick your site ({count})", "Pick your site ({count})") : t("No sites on this key")}</option>
            {v.sites.map((x) => <option key={x.url} value={x.url}>{short(x.url)}</option>)}
          </select>
        </div>
      )}
      {say && <Status className="text-body-2-regular text-text-error-primary">{say}</Status>}
    </> : undefined}>
        {v?.connected ? <ConfirmButton label={t("Disconnect")} question={t("Disconnect {value1}?", { value1: "Bing" })} disabled={busy} onConfirm={() => void post({ disconnect: true })} />
          : v && <Primary label={open ? t("Close") : t("Connect")} variant="secondary" onClick={() => { setOpen(!open); setSay(""); setKey(""); }} />}
    </ToolTile>
  );
}
