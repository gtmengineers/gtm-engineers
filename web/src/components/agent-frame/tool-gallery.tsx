"use client";
// Connections: find a tool, or pick one from the cards. The ones the app reads by itself come first, then every other one
// with Show more. One gallery for Settings, Get set up and Plays.
import { useState, type ReactNode } from "react";
import { runAction, useFrame, useView } from "@/components/agent-ui/kit";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { msg, t, tx } from "@/lib/i18n";
import { AllTools } from "./all-tools";
import { BingRow } from "./bing-row";
import { ClarityRow } from "./clarity-row";
import { HubspotKey, useHubspotKey } from "./hubspot-key";
import { ConnectButton } from "./live-jobs";
import { AdApps, MetaRow } from "./live-onboard";
import { EveryOf, ToolTile } from "./tool-tile";
import { LoadFailed, Primary, Skeleton } from "./ui";

const AI_ROW = /^(claude|chatgpt|codex|openai)\b/i;
const FIRST = ["hubspot", "gads", "analytics", "gsc", "linkedin", "salesforce", "calendly"];
const LINES: Record<string, string> = {
  hubspot: msg("Your deals, contacts and companies"), salesforce: msg("Your deals, contacts and companies"), gsc: msg("What people search before they find you"),
  linkedin: msg("Post as you, and see how posts do"), github: msg("Publish pages to your site"), "instagram-business": msg("How your posts do"), mailchimp: msg("Send your newsletter and see who reads it"),
  slack: msg("Updates and approvals where you chat"), analytics: msg("Visits and sign-ups, page by page"), calendly: msg("The calls people book with you"), "cal-com": msg("The calls people book with you"),
  webflow: msg("Publish pages to your site"), kit: msg("Send your newsletter and see who reads it"), claude: msg("Writes for every agent"),
};
const PICTURES: Record<string, string> = { calendly: "https://logos.composio.dev/api/calendly", "cal-com": "https://logos.composio.dev/api/cal" };

function OwnTool({ c }: { c: { id: string; tool: string; state: string; used: string } }) {
  const { openSettings } = useFrame();
  const key = useHubspotKey();
  const [busy, setBusy] = useState(false); const [manage, setManage] = useState(false);
  const off = async () => { setBusy(true); await runAction("frame.removeConnection", { id: c.id }).catch((e: Error) => toast(t("Couldn't disconnect: {value1}", { value1: e.message || "try again" }))); setBusy(false); setManage(false); };
  const hub = c.id === "hubspot", keyed = hub && !!key, on = c.state === "on", again = c.state === "failing" || c.state === "signedout";
  const line = on ? undefined : keyed ? t("Connected with your key") : again ? t("Needs a new sign-in") : c.state === "soon" ? t("Coming soon") : LINES[c.id] ? tx(LINES[c.id]!) : tx(c.used);
  const more = [manage && on && <span key="off" className="self-start"><ConfirmButton label={t("Disconnect")} question={t("Disconnect {value1}?", { value1: c.tool })} disabled={busy} onConfirm={() => void off()} /></span>,
    hub && manage && <HubspotKey key="key" />, keyed && !on && manage && <span key="also" className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary">{t("To let agents add to HubSpot too, connect it")}<ConnectButton id={c.id} variant="secondary" /></span>].filter(Boolean);
  return (
    <ToolTile name={c.tool} src={PICTURES[c.id]} line={line} on={on || keyed} busy={again} foot={on || keyed ? <EveryOf name={c.tool} /> : undefined} below={more.length ? <>{more}</> : undefined}>
      {AI_ROW.test(c.tool) ? <Primary compact label={t("Open Your AI")} variant="ghost" onClick={() => openSettings("ai")} />
        : on || keyed ? <Primary compact label={manage ? t("Close") : t("Manage")} variant="ghost" onClick={() => setManage(!manage)} />
        : c.state === "soon" ? null
        : <>{hub && <Primary compact label={manage ? t("Close") : t("Use a key")} title={t("A HubSpot key copies all of a large HubSpot without using Composio calls")} variant="ghost" onClick={() => setManage(!manage)} />}<ConnectButton id={c.id} variant="secondary" /></>}
    </ToolTile>
  );
}

export function ToolGallery({ onChange, action }: { onChange?: () => void; action?: ReactNode }) {
  const q = useView("frame.connections"); const d = q.data;
  if (!d) return q.error ? <LoadFailed what={t("connections")} onRetry={q.refetch} /> : <Skeleton rows={4} />;
  const at = (id: string) => (FIRST.includes(id) ? FIRST.indexOf(id) : FIRST.length);
  // Clarity first: it needs nothing turned on.
  const own: { id: string; name: string; node: ReactNode }[] = [
    { id: "clarity", name: "Microsoft Clarity", node: <ClarityRow onChange={onChange} /> },
    ...[...d.rows].sort((a, b) => at(a.id) - at(b.id)).map((c) => ({ id: c.id, name: c.tool,
      // Google Ads and LinkedIn Ads: the company's own app (how-to, sign-in address, scopes), never a broken consent page.
      node: c.id === "gads" || c.id === "lads" ? <AdApps only={c.id === "gads" ? "google-ads" : "linkedin"} /> : c.id === "meta-ads" ? <MetaRow /> : <OwnTool c={c} /> })),
    { id: "bing", name: "Bing Webmaster Tools", node: <BingRow /> },
  ];
  return <AllTools own={own} action={action} first={1 + FIRST.length} onChange={() => { onChange?.(); q.refetch(); }} />;
}
