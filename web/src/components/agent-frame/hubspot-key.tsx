"use client";
// HubSpot on the company's own service key: read straight from HubSpot, so a CRM of any size is copied without using a
// Composio call. In Connections under HubSpot, and on Data when the rest of a large CRM waits for a choice.
import { useState } from "react";
import { runAction, useView } from "@/components/agent-ui/kit";
import { t, tx } from "@/lib/i18n";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { CopyButton, Primary, Warn } from "./ui";

const SCOPES = ["crm.objects.deals.read", "crm.objects.companies.read", "crm.objects.contacts.read", "crm.schemas.deals.read", "crm.schemas.companies.read", "crm.schemas.contacts.read"];

export const useHubspotKey = () => (useView("frame.keys").data?.rows ?? []).find((k) => String(k.tool).toLowerCase() === "hubspot");

export function HubspotKey({ start = false, onSaved }: { start?: boolean; onSaved?: () => void }) {
  const keys = useView("frame.keys");
  const saved = useHubspotKey();
  const [open, setOpen] = useState(start); const [key, setKey] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async () => {
    setBusy(true); setErr("");
    try { await runAction("frame.saveKey", { tool: "HubSpot", key: key.trim(), for: t("Copying your HubSpot") }); keys.refetch(); setKey(""); setOpen(false); onSaved?.(); }
    catch (e) { setErr(e instanceof Error && e.message ? e.message : t("Not saved. Try again.")); }
    setBusy(false);
  };
  const remove = async () => {
    setBusy(true); setErr("");
    try { await runAction("frame.removeKey", { tool: "HubSpot" }); keys.refetch(); }
    catch (e) { setErr(e instanceof Error && e.message ? e.message : t("Not removed. Try again.")); }
    setBusy(false);
  };
  return (
    <div className="flex flex-col gap-3 pb-3 pe-3" data-hubspot-key={saved ? "on" : "off"}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="min-w-0 flex-1 basis-64 text-body-2-regular text-text-secondary">{saved ? t("Copied with your HubSpot key {value1}. It uses no Composio calls", { value1: saved.key }) : t("Large HubSpot? A free HubSpot key copies all of it and uses no Composio calls")}</span>
        {saved && <ConfirmButton label={t("Remove key")} question={t("Remove the HubSpot key?")} disabled={busy} onConfirm={() => void remove()} />}
        <Primary label={open ? t("Close") : saved ? t("Replace key") : t("Use a HubSpot key")} variant="ghost" disabled={busy} onClick={() => setOpen(!open)} />
      </div>
      {open && <>
        <ol className="flex list-decimal flex-col gap-1 ps-5 text-body-2-regular text-text-secondary">
          <li>{t("Ask a HubSpot admin to open Development › Keys › Service keys in HubSpot, then Create service key")}</li>
          <li><span className="inline-flex flex-wrap items-center gap-2">{t("Under Add new scope, add these six, which only read")}<CopyButton label={t("Copy the list")} variant="ghost" text={SCOPES.join("\n")} /></span>
            <code className="block font-mono text-[12px] leading-5 break-words text-text-tertiary">{SCOPES.join(", ")}</code></li>
          <li>{t("Create it, copy the key and paste it here")}</li>
        </ol>
        <div className="flex flex-wrap items-center gap-2">
          <input type="password" aria-label={t("HubSpot key")} autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && key.trim().length >= 8) void save(); }}
            placeholder={t("Paste your key")} className="h-10 min-w-0 flex-1 basis-56 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring placeholder:text-text-tertiary" />
          <Primary label={t("Save key")} busy={busy} disabled={busy || key.trim().length < 8} onClick={() => void save()} />
        </div>
      </>}
      {err && <Warn>{tx(err)}</Warn>}
    </div>
  );
}
