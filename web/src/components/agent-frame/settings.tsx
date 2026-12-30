"use client";
import { walletOn } from "@/lib/mode";
import { LiveAiKey, LiveUseFromAi } from "./live-ai";
// Settings as BoardUI's settings modal over the frame (frame Q7): the same shell recipe as
// components/agent-ui/application/settings/settings-modal.tsx (rail of groups, fixed title row, grouped cards), with
// our tabs (flows.md §0, F13–F19). `tab:variant` opens a state, e.g. "team:invite" or "wallet:payment-failed".
import { RiImage2Line, RiEyeLine, RiBookOpenLine, RiBrainLine, RiBrushLine, RiFocus3Line, RiKey2Line, RiPlugLine, RiShoppingBag3Line, RiUserSearchLine } from "@remixicon/react";
import {
  RiBankCardLine, RiBellLine, RiBuilding2Line, RiCloseLine, RiCodeSSlashLine, RiDatabase2Line, RiLayoutGridLine, RiPaletteLine,
  RiRobot2Line, RiTeamLine, RiUser3Line, RiListCheck3, RiCloudLine, RiMailLine, RiArchiveLine, RiGlobalLine, RiDownload2Line,
} from "@remixicon/react";
import { useEffect, useState, type ComponentType, type ReactNode } from "react";
import dynamic from "next/dynamic";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { cx } from "@/components/agent-ui/utils/cx";
import { ConfirmButton, Dialog } from "@/components/agent-ui/kit/a11y";
import { peekView, useView } from "@/components/agent-ui/kit";
import { liveCompany, session, useSession } from "./frame-api";
import { runAction } from "@/components/agent-ui/kit";
import { LiveCompany, LiveConnections, LiveKeys } from "./live-setup";
import { AlwaysOn, DataSources, SetupChecklist, LiveAccount } from "./live-onboard";
import { MacAis } from "./mac-ais";
import { Backups, hasBackups } from "./backups";
import { PublicAddress } from "./public-address";
import { Needs247, TeamOnServer, useDesktop } from "./always-on";
import { BringCompany } from "./bring-company";
import { EmailFiles } from "./email-files";
import { LiveDevelopers, LiveWallet } from "./live-wallet";
import { msg, t, tx, tn } from "@/lib/i18n";
import { LanguagePicker } from "./language";
import { Notifications } from "./notifications";
import { WhatIWatch } from "./watch";
import { Bar, Card, CopyButton, DemoAct, DemoChoice, Done, Group, Line, Primary, Row, Status, Toggle, ToolLogo, Warn } from "./ui";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
export const SETTINGS_TABS: [string, string, Icon][] = [
  ["setup", msg("Get set up"), RiListCheck3], ["alwayson", msg("Always on"), RiCloudLine], ["backups", msg("Backups"), RiArchiveLine], ["public", msg("Public address"), RiGlobalLine], ["bring", msg("Import your company"), RiDownload2Line],
  ["account", msg("Account"), RiUser3Line], ["appearance", msg("Appearance"), RiPaletteLine], ["notifications", msg("Notifications"), RiBellLine], ["watch", msg("What I watch"), RiEyeLine],
  ["ai", msg("Your AI"), RiRobot2Line], ["team", msg("Team"), RiTeamLine], ["wallet", walletOn() ? msg("Wallet & budgets") : msg("Spend & budgets"), RiBankCardLine],
  ["providers", msg("Data providers"), RiDatabase2Line], ["pictures", msg("Media"), RiImage2Line], ["install", msg("Email and files"), RiMailLine], ["org", msg("Organization and workspaces"), RiBuilding2Line], ["workspaces", msg("Workspaces"), RiLayoutGridLine],
  ["developers", msg("Developers"), RiCodeSSlashLine],
  ["keys", msg("All keys"), RiKey2Line],
  ["products", msg("Products"), RiShoppingBag3Line],
];
// Settings › Media: the company's own picture and video key (fal or Higgsfield), the one the chat makes
// pictures and videos with. The same panel as Creatives › Who pays, loaded only when opened.
const PictureKeys = dynamic(() => import("@/app/agent/creatives/_ui/live").then((m) => () => <m.LivePays bare />), { loading: () => null });
// Company profile (Brand; ICPs; Knowledge and Style were URL-only): each row opens that section
// of the Company page in the right panel, the same page Organization's "Company › Brand" points at. Connections too.
const COMPANY_LINKS: [string, string, Icon, string][] = [
  ["company-brain", msg("Company brain"), RiBrainLine, "company:brain"], ["company-brand", msg("Brand"), RiPaletteLine, "company:brand"], ["company-icps", "ICPs", RiFocus3Line, "company:icps"],
  ["company-competitors", msg("Competitors"), RiUserSearchLine, "company:competitors"], ["company-knowledge", msg("Knowledge"), RiBookOpenLine, "company:knowledge"], ["company-style", msg("Style"), RiBrushLine, "company:style"], ["connections", msg("Connections"), RiPlugLine, "flows:connections"],
];
// Grouped so every key lives in one group (audit minor 14: keys were in four places): Your AI, data, tool sign-ins and the
// list of all keys sit together. Workspaces shows inside Organization; Always on is a row in Get set up (both ids still open).
const GROUPS: [string, string[]][] = [[msg("Start here"), ["setup", "connections", "backups", "public", "bring"]], [msg("You"), ["account", "appearance", "notifications", "watch"]],
  [msg("AI, data and keys"), ["ai", "providers", "pictures", "keys", "install"]], [msg("Company profile"), [...COMPANY_LINKS.filter((x) => x[0] !== "connections").map((x) => x[0]), "products"]],
  [msg("Company"), ["team", "wallet", "org", "developers"]]];

export function SettingsModal({ open, onClose, initial = "account" }: { open: boolean; onClose: () => void; initial?: string }) {
  useSession(); useView("frame.team"); useView("frame.company");
  const [t0, v0] = initial.split(":");
  const [tab, setTab] = useState(t0 || "account");
  const [variant, setVariant] = useState<string | undefined>(v0);
  const [scrolled, setScrolled] = useState(false);
  // Already open, and asked for another page from inside: the frame's own copy of the page may not have changed.
  useEffect(() => {
    const f = (e: Event) => { const [id, v] = String((e as CustomEvent<string>).detail).split(":"); setTab(id || "account"); setVariant(v); setScrolled(false); };
    window.addEventListener("agent-frame:settings-page", f); return () => window.removeEventListener("agent-frame:settings-page", f);
  }, []);
  if (!open) return null;
  const go = (id: string) => { setTab(id); setVariant(undefined); setScrolled(false); };
  // On a real company, Connections and the Company profile show here, inside Settings (their own title on top).
  const inPanel = liveCompany() ? COMPANY_LINKS.find((x) => x[0] === tab) : undefined;
  return (
    <Dialog label={t("Settings")} onClose={onClose} overlayClassName="fixed inset-0 z-[80] flex items-center justify-center bg-black/40 p-0 sm:p-4" className="relative flex h-dvh w-full overflow-clip bg-background-full shadow-xs sm:h-[614px] sm:max-h-[calc(100dvh-32px)] sm:w-[871px] sm:max-w-[calc(100vw-32px)] sm:rounded-3xl">
        <nav aria-label={t("Settings sections")} className="flex w-14 shrink-0 flex-col gap-5 overflow-y-auto border-e border-separator-border bg-background-secondary-default p-2 pt-[max(0.5rem,env(safe-area-inset-top))] sm:w-48 sm:p-2.5 lg:w-60">
          {/* Company › Competitors is a real company's; the demo's settings stay as they were. */}
          {GROUPS.map(([g, all]) => { const ids = (liveCompany() ? all : all.filter((x) => x !== "company-competitors")).filter((x) => !["backups", "public", "bring"].includes(x) || hasBackups()); return (
            <div key={g} className="flex flex-col gap-1.5 pt-1">
              <span className="hidden ps-2 text-body-medium text-text-secondary sm:block">{tx(g)}</span>
              <div className="flex flex-col gap-1">
                {ids.map((id) => { const link = COMPANY_LINKS.find((x) => x[0] === id); const [, label, I] = link ?? SETTINGS_TABS.find((x) => x[0] === id)!; const on = tab === id; return (
                  <button key={id} type="button" aria-label={tx(label)} title={tx(label)} aria-current={on ? "page" : undefined} onClick={() => { if (link && !liveCompany()) { onClose(); window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: link[3] })); } else go(id); }}
                    className={cx("flex min-h-11 w-full cursor-pointer items-center gap-2 rounded-[10px] p-2 text-start lg:min-h-9 lg:py-1.5 outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring", on ? "bg-background-secondary-hover" : "hover:bg-background-secondary-hover/60")}>
                    <I className="size-5 shrink-0 text-foreground-icon-secondary" aria-hidden />
                    <span className={cx("hidden min-w-0 text-body-medium [overflow-wrap:anywhere] sm:block", on ? "text-text-primary" : "text-text-secondary")}>{tx(label)}</span>
                  </button>
                ); })}
              </div>
            </div>
          ); })}
        </nav>
        <div className="flex min-w-0 flex-1 flex-col">
          <div className={cx("flex shrink-0 items-center justify-between border-b px-4 pt-[max(1.25rem,env(safe-area-inset-top))] pb-3 sm:px-8 sm:pt-8", scrolled ? "border-separator-border" : "border-transparent")}>
            {/* Every page has its title here, beside ✕ (Connections, Brand, Company brain had a blank row). */}
            <h2 className="text-title-3-medium text-text-primary">{tx(inPanel?.[1] ?? SETTINGS_TABS.find((x) => x[0] === tab)?.[1] ?? "")}</h2>
            <button type="button" aria-label={t("Close settings")} onClick={onClose} className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover sm:size-6"><RiCloseLine className="size-4" aria-hidden /></button>
          </div>
          <div key={tab} onScroll={(e) => setScrolled(e.currentTarget.scrollTop > 0)} className="min-h-0 flex-1 overflow-y-auto px-4 pt-1 pb-8 sm:px-8">
            <div className="flex flex-col gap-5">{inPanel ? (inPanel[3] === "flows:connections" ? <LiveConnections /> : <LiveCompany section={inPanel[3].split(":")[1]} />) : tab === "setup" ? <SetupChecklist go={go} close={onClose} /> : tab === "providers" ? <DataSources /> : tab === "pictures" ? <PictureKeys /> : tab === "alwayson" ? <AlwaysOn /> : tab === "backups" ? <Backups /> : tab === "public" ? <PublicTab /> : tab === "bring" ? <BringCompany /> : tab === "install" ? <EmailFiles /> : tab === "org" ? <>{page("org", variant, setVariant)}<p className="px-1 pt-2 text-body-medium text-text-secondary">{t("Workspaces")}</p>{page("workspaces", variant, setVariant)}</> : page(tab, variant, setVariant)}</div>
            <LegalNotice />
          </div>
        </div>
    </Dialog>
  );
}

/** The license notice at the foot of every Settings page. ADDITIONAL-TERMS.md: a changed version keeps it and adds
 *  "Based on GTM Engineers"; SOURCE must point to the source of the version people are using (AGPL section 13). */
const SOURCE = "https://github.com/gtmengineers/gtm-engineers";
function LegalNotice() {
  const link = "underline underline-offset-2 hover:text-text-secondary";
  return (
    <p className="mt-8 px-1 text-body-2-regular text-text-tertiary">
      {"© 2026 GTM Engineers"} · {t("Free to use and share, with credit. No warranty.")}{" "}
      <a className={link} href={`${SOURCE}#license`} target="_blank" rel="noreferrer">{t("License")}</a> · <a className={link} href={SOURCE} target="_blank" rel="noreferrer">{t("Source code")}</a>
    </p>
  );
}

/** Settings › Public address: on the desktop the do-it-yourself tunnel isn't shown; we set it up on a call. */
function PublicTab() {
  const { desktop } = useDesktop();
  return desktop ? <Needs247 /> : <PublicAddress />;
}

type Page = (v: string | undefined, set: (v: string | undefined) => void) => ReactNode;
const page = (tab: string, v: string | undefined, set: (v: string | undefined) => void) => ((liveCompany() && LIVE_PAGES[tab]) || PAGES[tab])?.(v, set);
const Field = ({ label, value, placeholder, error }: { label: string; value?: string; placeholder?: string; error?: string }) => (
  <label className="flex flex-col gap-1.5">
    <span className="text-body-2-medium text-text-secondary">{label}</span>
    <input defaultValue={value} placeholder={placeholder} aria-invalid={!!error} className={cx("h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 focus:ring-2 focus:ring-border-focus-ring lg:h-10", error ? "ring-red-500" : "ring-transparent")} />
    {error && <span className="text-body-2-regular text-text-secondary">{tx(error)}</span>}
  </label>
);

// The pages are plain render functions called by SettingsModal, which subscribes to these views (so they re-render).
const ME_ = () => session().me;
const team = () => peekView("frame.team");
// A real company (live): the tabs that held the demo's Fernway show the company's own facts, or say what isn't set up
// yet and the step that does it.
const LIVE_PAGES: Record<string, Page> = {
  account: () => <LiveAccount />,
  ai: () => (
    <>
      <MacAis />
      <Group title={t("Or an API key")}>
        <LiveAiKey />
      </Group>
      <LiveUseFromAi />
      <Group title={t("Skills")}><Row label={t("Teach your agents something new.")} sub={t("Skills you save show up here")} /></Group>
    </>
  ),
  org: () => {
    const s = peekView("frame.session")?.summary;
    return <Group><Row label={t("Name")} value={s?.company.name ?? ""} /><Row label={t("Website")} value={s?.company.site || t("Not added yet")} /><Row label={t("Owner")} value={s?.role === "owner" ? (s.me.name || s.me.email) : t("Someone else")} /></Group>;
  },
  workspaces: () => {
    const s = peekView("frame.session")?.summary;
    const all = (s?.groups ?? []).flatMap((g) => g.companies);
    const pick = (id: string) => void runAction("frame.switchCompany", { companyId: id }).then(() => window.location.reload());
    return <Group>{all.map((c) => <Row key={c.id} label={c.name} sub={c.current ? t("This workspace") : c.role} value={c.current ? t("Current") : undefined}>{!c.current && <Primary label={t("Switch")} variant="ghost" onClick={() => pick(c.id)} />}</Row>)}</Group>;
  },
  team: () => <LiveTeam />,
  keys: () => <LiveKeys />,
  wallet: () => <LiveWallet />,
  developers: () => <LiveDevelopers />,
  products: () => <LiveProducts />,
};

/** Settings › Products on a real company: what Company brain holds (re-test: it said "Add what you sell" while
 *  Company brain listed the product the site read saved). Edits stay in Company brain, one place. */
function LiveProducts() {
  const list = (useView("frame.company").data?.summary as { products?: { name?: string; line?: string }[] } | undefined)?.products ?? [];
  const edit = () => window.location.assign("/agent?open=company:brain");
  return (
    <>
      <Line>{t("Every agent reads these: Search writes about them, Outbound and ABM pitch them, Creatives shows them.")}</Line>
      <Group title={t("What you sell")} action={list.length ? <Primary label={t("Edit in Company brain")} variant="ghost" onClick={edit} /> : undefined}>
        {list.length ? list.map((p, i) => <Row key={i} label={p.name || t("Product")} sub={p.line} />)
          : <Row label={t("Add what you sell")} sub={t("Every agent talks about it the way you describe it.")}><Primary label={t("Add a product")} variant="ghost" onClick={edit} /></Row>}
      </Group>
    </>
  );
}

/** Settings › Team on a real company: owners invite by email (frame.invite: their role here and a one-use join link
 *  for 7 days). Email on: "Invite sent". Email off or failed: the join link to copy and send yourself. */
function LiveTeam() {
  const s = peekView("frame.session")?.summary;
  const [email, setEmail] = useState(""); const [role, setRole] = useState<"editor" | "owner" | "viewer">("editor");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [sent, setSent] = useState<{ to: string; link?: string; note?: string } | null>(null);
  const [copied, setCopied] = useState(false);
  const owner = s?.role === "owner";
  const { desktop } = useDesktop();
  const send = async () => {
    setBusy(true); setErr("");
    try { const r = await runAction("frame.invite", { email: email.trim(), role }); setSent({ to: email.trim(), link: r.emailed ? undefined : r.link, note: r.note }); setEmail(""); }
    catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't invite · try again")); }
    setBusy(false);
  };
  const ROLES = [["editor", msg("Editor"), msg("Works with the agents")], ["owner", msg("Owner"), msg("Everything, plus money and team")], ["viewer", msg("Viewer"), msg("Sees everything, changes nothing")]] as const;
  return (
    <>
      {/* The desktop app: a join link points at this laptop, which a teammate can't open. */}
      {desktop ? <TeamOnServer /> : !owner ? <Line>{t("Only owners can invite people.")}</Line> : (
        <Card title={t("Invite a teammate")}>
          <div className="flex flex-col gap-3">
            <label className="flex flex-col gap-1.5">
              <span className="text-body-2-medium text-text-secondary">{t("Work email")}</span>
              <input type="email" aria-label={t("Work email")} autoComplete="email" spellCheck={false} autoCapitalize="off" value={email} onChange={(e) => setEmail(e.target.value)} placeholder={t("alex@yourcompany.com")} aria-invalid={!!err} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring" />
              {err && <span role="alert" className="text-body-2-regular text-text-secondary">{err}</span>}
            </label>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
              {ROLES.map(([id, r, sub]) => (
                <button key={id} type="button" aria-pressed={role === id} onClick={() => setRole(id)} className={cx("flex cursor-pointer flex-col gap-0.5 rounded-xl p-3 text-start ring-1 ring-inset", role === id ? "bg-accent-500/8 ring-accent-500" : "bg-background-secondary-default ring-transparent")}><span className="text-body-medium text-text-primary">{tx(r)}</span><span className="text-body-2-regular text-text-tertiary">{tx(sub)}</span></button>
              ))}
            </div>
            <div className="flex gap-2"><Primary label={t("Send invite")} busy={busy} disabled={busy || !email.trim()} onClick={() => void send()} /></div>
            {sent && (sent.link ? (
              <>
                <Warn>{t("We couldn't email the invite. Copy the link and send it to {value1} yourself. It works once, for 7 days.", { value1: sent.to })}</Warn>
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                  <code className="min-w-0 flex-1 truncate rounded-lg bg-background-secondary-default px-2 py-1.5 text-body-2-regular text-text-secondary">{sent.link}</code>
                  <Primary label={copied ? t("Copied") : t("Copy join link")} variant="secondary" onClick={() => { void navigator.clipboard?.writeText(sent.link!).then(() => setCopied(true), () => {}); }} />
                </div>
              </>
            ) : <Done>{t("Invite sent to {value1} · expires in 7 days", { value1: sent.to })}</Done>)}
          </div>
        </Card>
      )}
      <TeamPeople me={s?.me.email ?? ""} owner={owner} />
    </>
  );
}

/** Everyone on the company: owners change roles and remove people (the last owner stays). */
/** A pending invite (demo): resend or cancel it; "View as" means nothing for someone who hasn't joined. */
function InviteActions() {
  const [said, setSaid] = useState("");
  if (said) return <span className="text-body-2-regular text-text-tertiary">{tx(said)}</span>;
  return <span className="flex gap-1"><Primary label={t("Resend invite")} variant="ghost" onClick={() => setSaid(t("Sent again · expires in 7 days"))} /><Primary label={t("Cancel invite")} variant="ghost" onClick={() => setSaid(t("Invite canceled"))} /></span>;
}

function TeamPeople({ me, owner }: { me: string; owner: boolean }) {
  const q = useView("frame.team"); const rows = q.data?.rows ?? [];
  const [messageText, setMsg] = useState("");
  const RAW = { Owner: "owner", Member: "editor", Viewer: "viewer" } as Record<string, "owner" | "editor" | "viewer">;
  const run = async (f: () => Promise<unknown>, ok: string) => { setMsg(""); try { await f(); setMsg(ok); } catch (e) { setMsg((e as Error).message || t("Try again")); } };
  return (
    <Group title={t("People · {value1}", { value1: rows.length })}>
      <Status className="px-1 text-body-2-regular text-text-secondary">{tx(messageText)}</Status>
      {rows.map((m) => { const you = m.email === me;
        // No name set (audit minor 13): "You" or the email, never the email's first part ("owner").
        const named = !!m.name && m.name !== m.email.split("@")[0];
        const local = /@gtm-engineers\.local$/i.test(m.email);
        const label = named ? m.name : you ? t("You") : m.email;
        return <Row key={m.id} label={label} sub={[local ? t("On this computer") : label === m.email ? "" : m.email, m.state === "invited" ? t("invited, hasn't signed in yet") : "", you && named ? "you" : ""].filter(Boolean).join(" · ") || undefined}>
          {owner ? <span className="flex items-center gap-1">
            <select className="rounded-lg bg-background-secondary-default px-2 py-1 text-body-2-regular" aria-label={t("Role for {value1}", { value1: m.email })} value={RAW[m.role] ?? "editor"}
              onChange={(e) => void run(() => runAction("frame.setRole", { userId: m.id, role: e.target.value as "editor" }), e.target.value === "editor" ? t("{email} is now an editor", { email: m.email }) : e.target.value === "owner" ? t("{email} is now an owner", { email: m.email }) : t("{email} is now a viewer", { email: m.email }))}>
              <option value="owner">{t("Owner")}</option><option value="editor">{t("Editor")}</option><option value="viewer">{t("Viewer")}</option>
            </select>
            {!you && <ConfirmButton label={m.state === "invited" ? t("Cancel invite") : t("Remove")} question={m.state === "invited" ? t("Cancel {value1}'s invite?", { value1: m.email }) : t("Remove {label}? Their access ends now.", { label })} onConfirm={() => void run(() => runAction("frame.removeMember", { userId: m.id }), t("Removed {value1} · their access ended now", { value1: m.email }))} />}
          </span> : <span className="text-body-2-regular text-text-secondary">{tx(m.role)}</span>}
        </Row>; })}
    </Group>
  );
}

const PAGES: Record<string, Page> = {
  account: (v, set) => (
    <>
      <Group><Row label={t("Name")} value={ME_().name} /><Row label={t("Email")} value={ME_().email} /><Row label={t("Password")} value={t("Change")} /><Row label={t("Time zone")} value="New York" sub={t("Only for your own emails")} /><Row label={t("Language")}><LanguagePicker /></Row></Group>
      {v === "deleted" ? <Done onUndo={() => set(undefined)}>{t("Your account will be deleted within 7 days")}</Done>
        : v === "delete" ? <Card title={t("Delete my account?")} footer={<><Primary label={t("Delete my account")} variant="danger" onClick={() => set("deleted")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></>}><Line>{t("We delete your account within 7 days. Your company's work stays.")}</Line></Card>
        : <Group><Row label={t("Delete my account")} sub={t("Your company's work stays")}><Primary label={t("Delete my account")} variant="ghost" onClick={() => set("delete")} /></Row></Group>}
    </>
  ),
  appearance: () => (
    <Group><Row label={t("Theme")}><SegmentedControl aria-label={t("Theme")} defaultSelectedKeys={new Set(["light"])}><SegmentedControlItem id="light">{t("Light")}</SegmentedControlItem><SegmentedControlItem id="dark">{t("Dark")}</SegmentedControlItem><SegmentedControlItem id="system">{t("Match my computer")}</SegmentedControlItem></SegmentedControl></Row></Group>
  ),
  // The same screen on the demo and a real company: the agents' suggestions, quiet hours, the morning brief.
  notifications: () => <Notifications />,
  // Every watcher, or one agent's (watch:<agent>, from that agent's ⋯ menu).
  watch: (v) => <WhatIWatch agent={v} />,
  ai: (v, set) => (
    <>
      {v === "limit" && <Warn>{t("Claude says your plan's limit is reached until 3:00 pm. Drafts wait and continue then.")}</Warn>}
      <MacAis />
      <Group title={t("Writes for every agent")}>
        <Row label={<span className="flex items-center gap-2"><ToolLogo name="Claude" size={24} />Claude</span>} sub={"sarah@fernway.io · connected Nov 12"}><DemoAct label={t("Disconnect")} done={t("Disconnected")} /></Row>
        {v === "both" ? <Row label={<span className="flex items-center gap-2"><ToolLogo name="ChatGPT" size={24} />{"ChatGPT"}</span>} sub={t("API key · ends in …4f2a")}><DemoAct label={t("Disconnect")} done={t("Disconnected")} /></Row> : <Row label={<span className="flex items-center gap-2"><ToolLogo name="ChatGPT" size={24} />{"ChatGPT"}</span>} sub={t("Not connected")}><Primary label={t("Connect")} variant="secondary" onClick={() => set("both")} /></Row>}
        {v === "both" && <Row label={t("Writes first")} value="Claude" />}
      </Group>
      <Group title={t("Use from your AI")}>
        <Row label={t("MCP address")} sub="https://app.example.com/mcp"><CopyButton text="https://app.example.com/mcp" /></Row>
        <Row label={t("Your app")} value="Claude Code" sub={t("Setup prompt ready to copy")}><CopyButton label={t("Copy setup prompt")} text={t("Add the GTM Engineers MCP server at https://app.example.com/mcp, sign in with my work email, then list my agents.")} /></Row>
        {v === "noapps" ? <Row label={t("No apps connected yet.")} /> : <Row label={"Claude Code on Sarah's laptop"} sub={t("Can make drafts · used today 9:14")}><DemoAct label={t("Disconnect")} done={t("Disconnected")} /></Row>}
      </Group>
      <Group title={t("Skills")}><Row label={"Fernway voice"} sub={t("Ours · used by Search, LinkedIn")}><CopyButton label={t("Copy prompt")} text={"Write in Fernway's voice: plain, warm and exact. Short sentences, real numbers, no hype."} /></Row><Row label={t("Write a carousel")} sub="GTM Engineers"><CopyButton label={t("Copy prompt")} text={"Write a LinkedIn carousel: 8 to 12 portrait slides, one idea per slide, a strong first slide and a clear last step."} /></Row></Group>
    </>
  ),
  team: (v, set) => (
    <>
      {v === "viewas" && <p className="bg-background-secondary-default text-text-secondary flex items-center justify-between rounded-xl px-3 py-2 text-body-2-medium">{"Viewing as Marcus · read-only"} <button type="button" onClick={() => set(undefined)} className="cursor-pointer underline">{t("Back to you")}</button></p>}
      {(v === "invite" || v === "free-email" || v === "already" || v === "email-failed" || v === "invited") ? (
        <Card title={t("Invite a teammate")}>
          <div className="flex flex-col gap-3">
            <Field label={t("Work email")} value={v === "free-email" ? "marcus@gmail.com" : v === "already" ? "marcus@fernway.io" : "alex@fernway.io"} error={v === "free-email" ? "Use a work email; personal email domains can't join by domain." : v === "already" ? "marcus@fernway.io is already on Fernway." : undefined} />
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
              {([[msg("Editor"), msg("Works with the agents you pick")], [msg("Owner"), msg("Everything, plus money and team")], [msg("Viewer"), msg("Sees everything, changes nothing")]] as const).map(([r, s], i) => (
                <button key={r} type="button" className={cx("flex cursor-pointer flex-col gap-0.5 rounded-xl p-3 text-start ring-1 ring-inset", i === 0 ? "bg-accent-500/8 ring-accent-500" : "bg-background-secondary-default ring-transparent")}><span className="text-body-medium text-text-primary">{tx(r)}</span><span className="text-body-2-regular text-text-tertiary">{tx(s)}</span></button>
              ))}
            </div>
            <Group title={t("Per agent")}>{[msg("Search & AI answers"), "ABM", msg("Outbound"), "LinkedIn"].map((a, i) => <Row key={a} label={tx(a)}><div className="max-w-full overflow-x-auto [scrollbar-width:none]"><SegmentedControl aria-label={tx(a)} defaultSelectedKeys={new Set([i === 0 ? "approve" : i === 3 ? "edit" : "none"])}><SegmentedControlItem id="none">{t("None")}</SegmentedControlItem><SegmentedControlItem id="view">{t("View")}</SegmentedControlItem><SegmentedControlItem id="edit">{t("Edit")}</SegmentedControlItem><SegmentedControlItem id="approve">{t("Can approve")}</SegmentedControlItem></SegmentedControl></div></Row>)}</Group>
            {v === "email-failed" ? <><Warn>{t("The email didn't send. Copy the join link and send it yourself.")}</Warn><div><CopyButton label={t("Copy join link")} variant="primary" text="https://app.example.com/join/fernway-7Qx2" /></div></>
              : v === "invited" ? <Done>{t("Invited · expires in 7 days")}</Done>
              : <div className="flex gap-2"><Primary label={t("Send invite")} onClick={() => set("invited")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></div>}
          </div>
        </Card>
      ) : <div><Primary label={t("Invite a teammate")} onClick={() => set("invite")} /></div>}
      {v === "remove" && <Card title={"Remove Marcus?"} footer={<><Primary label={"Remove Marcus"} variant="danger" onClick={() => set("removed")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></>}><Line>{t("He loses access now. His drafts stay.")}</Line></Card>}
      {v === "removed" && <Done onUndo={() => set(undefined)}>{"Removed Marcus. His drafts stay."}</Done>}
      <Group title={tn(team()?.summary.total ?? 0, "{count} person", "{count} people")}>
        {(team()?.rows ?? []).filter((m) => !(v === "removed" && m.name.startsWith("Marcus"))).map((m) => <Row key={m.id} label={m.name} sub={`${m.email} · ${m.role}${m.state ? " · invited, expires in 7 days" : ""} · ${m.access}`}>{m.role !== "Owner" && (m.state ? <InviteActions /> : <span className="flex gap-1"><Primary label={t("View as")} variant="ghost" onClick={() => set("viewas")} /><Primary label={t("Remove")} variant="ghost" onClick={() => set("remove")} /></span>)}</Row>)}
      </Group>
    </>
  ),
  wallet: (v, set) => (
    <>
      {!walletOn() ? <Group title={t("Spend")}><Row label={t("Spent this month")} value="$412.30" sub={t("See every run in Activity")} /></Group> : <>
      {v === "payment-failed" && <Warn>{t("The payment didn't go through (card declined). Nothing was added.")}</Warn>}
      {v === "off" && <Warn>{t("Payments aren't switched on yet. Contact your GTM Engineers team.")}</Warn>}
      <Group title={t("Wallet")}>
        <Row label={t("Balance")} value={v === "empty" ? "$0.04" : v === "added" ? "$187.70" : "$87.70"} sub={v === "empty" ? t("Paid runs wait until you add money") : t("About 18 days at this month's pace")}>{v === "teammate" ? <DemoAct label={"Ask Sarah to add money"} variant="secondary" done={"Asked Sarah"} /> : v === "off" ? null : v === "added" ? <Done onUndo={() => set(undefined)}>{t("Added $100")}</Done> : <Primary label={t("Add money")} onClick={() => set("added")} />}</Row>
        <Row label={t("Top up automatically")} sub={t("Add $100 when it drops below $10")}><Toggle label={t("Top up automatically")} on={false} /></Row>
        <Row label={t("Spent this month")} value="$412.30" sub={t("See every run in Activity")} />
      </Group>
      </>}
      {v === "budget-ask" && <Card title={"Marcus asks $50 more on Outbound"} meta={"Outbound $300 of $300"} footer={<DemoChoice options={[{ label: "Give $50 once", done: "Gave Marcus $50 once on Outbound" }, { label: "Raise the limit", done: "Outbound limit raised to $350 a month" }, { label: "Decline", variant: "ghost", done: "Declined. Marcus gets a note." }]} />}><Line>{t("“The legal-ops play is booking meetings; I'd like 500 more contacts this month.”")}</Line></Card>}
      {v === "new-budget" ? (
        <Card title={t("New budget")}>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <Field label={t("Name")} placeholder={t("e.g. Events")} /><Field label={t("Per month")} placeholder="$500" />
            <Field label={t("Alert at")} value="80%" /><Field label={t("People")} placeholder={t("Who can spend from it")} />
            <Field label={t("Areas")} placeholder={t("Search, LinkedIn…")} /><Field label={t("Ad cap")} placeholder={t("Optional")} />
          </div>
          <div className="flex gap-2 pt-3"><Primary label={t("Save budget")} onClick={() => set(undefined)} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></div>
        </Card>
      ) : null}
      <Group title={t("Team budgets")} action={<Primary label={t("New budget")} variant="ghost" onClick={() => set("new-budget")} />}>
        {(team()?.summary.budgets ?? []).map((b) => (
          <Row key={b.id} label={b.name} sub={`${b.state === "used" ? "Used up for December · " : b.state === "alert" ? "At 80% · " : ""}${b.people} · ${b.resets}`}>
            <span className="flex w-full items-center gap-3 sm:w-56">
              <Bar value={b.used} max={b.cap} tone={b.state === "used" ? "red" : b.state === "alert" ? "amber" : "blue"} />
              <span className="shrink-0 text-body-2-medium text-text-primary tabular-nums">{t("${value1} of ${value2}", { value1: b.used, value2: b.cap })}</span>
            </span>
            {v === "delete" && b.id === "g2" && <span className="flex w-full items-center gap-2"><span className="text-body-2-regular text-text-secondary">{t("Deleted ‘Outbound’. Runs will use Everything else.")}</span><Primary label={t("Undo")} variant="ghost" onClick={() => set(undefined)} /></span>}
          </Row>
        ))}
      </Group>
    </>
  ),
  providers: (v) => (
    <>
      {v === "member" && <Warn>{t("Only owners and admins change providers.")}</Warn>}
      <Group title={t("One row per job · tool names shown")}>
        <Row label={t("Keyword ideas")} sub={t("Try next on a miss: on · $0.02–$0.05")} value="Best pick (DataForSEO)" />
        <Row label={t("Backlinks")} sub={t("Try next on a miss: on")} value="Ahrefs" />
        <Row label={t("People and emails")} sub={t("Try next on a miss: on · $0.08–$0.12 each")} value="Apollo" />
        <Row label={t("Company data")} sub={t("Try next on a miss: off")} value="Clearbit" />
        <Row label={t("Pictures")} sub={t("$0.04–$0.08 each")} value="GPT Image" />
      </Group>
    </>
  ),
  org: (v, set) => (
    <>
      <Group><Row label={t("Name")} value="Fernway, Inc." /><Row label={t("Logo")} sub={t("Uses Company › Brand")} value="F" /><Row label={t("Owner")} value={ME_().name}><Primary label={t("Transfer ownership")} variant="ghost" onClick={() => set("transfer")} /></Row></Group>
      {v === "transfer" && <Card title={"Make Jordan the owner of every Fernway workspace?"} footer={<><Primary label={"Make Jordan the owner"} onClick={() => set("transferred")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></>}><Line>{t("You stay an admin.")}</Line></Card>}
      {v === "transferred" && <Done onUndo={() => set(undefined)}>{"Jordan is the owner now. You're an admin."}</Done>}
    </>
  ),
  workspaces: (v, set) => (
    <>
      {v === "switching" && <p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-regular text-text-secondary">{t("Switching to Acme…")}</p>}
      <Group><Row label={"Fernway"} sub={t("This workspace · 5 people")} value="Current" /><Row label={"Fernway EU"} sub={t("2 people")}><Primary label={t("Switch")} variant="ghost" onClick={() => set("switching")} /></Row>{v === "created" && <Row label={t("New workspace")} sub={t("Just you")}><Primary label={t("Switch")} variant="ghost" onClick={() => set("switching")} /></Row>}</Group>
      {v === "new" ? (
        <Card title={t("Create a workspace")} footer={<><Primary label={t("Create workspace")} onClick={() => set("created")} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></>}><Field label={t("Name")} placeholder={"e.g. Fernway EU"} /></Card>
      ) : <div><Primary label={t("Create a workspace")} variant="secondary" onClick={() => set("new")} /></div>}
    </>
  ),
  // The workspace's own keys for tools billed to you directly (demo only): masked, who added it, last used, Replace / Remove.
  keys: (v, set) => <KeysPage v={v} set={set} />,
  // Company › Products: what you sell, read by every agent.
  products: () => (
    <>
      <Line>{t("Every agent reads these: Search writes about them, Outbound and ABM pitch them, Creatives shows them.")}</Line>
      <DemoProducts />
      <Group title={t("Who it's for")}><Row label={t("Legal and ops teams of 2–20 people")} sub={t("US mid-market: hospitals, banks, logistics")} /></Group>
    </>
  ),
  developers: (v, set) => (
    <>
      {v === "key" && <Card title={t("Your new API key")} footer={<CopyButton label={t("Copy key")} variant="primary" text={"gtme_live_demo_key_7Qx2"} />}><div className="flex flex-col gap-2"><code className="rounded-xl bg-background-secondary-default px-3 py-2 font-mono text-body-2-regular text-text-primary">{t("gtme_live_••••••••••••••••••••7Qx2")}</code><Warn>{t("Copy it now. You won't see it again.")}</Warn></div></Card>}
      <Group title={t("API keys")} action={<Primary label={t("New key")} variant="ghost" onClick={() => set("key")} />}>
        <Row label={t("Zapier")} sub={t("Read and edit · expires Mar 1 · last used yesterday")}><DemoAct label={t("Revoke")} done={t("Revoked")} /></Row>
        <Row label={t("Reporting sheet")} sub={t("Read only · never expires · last used Dec 2")}><DemoAct label={t("Revoke")} done={t("Revoked")} /></Row>
      </Group>
    </>
  ),
};


function KeysPage({ v, set }: { v?: string; set: (v: string | undefined) => void }) {
  const [gone, setGone] = useState<Set<string>>(new Set());
  const [replaced, setReplaced] = useState<Set<string>>(new Set());
  const shown = (useView("frame.keys").data?.rows ?? []).filter((k) => !gone.has(k.tool));
  return (
    <>
      {v && v.startsWith("replace:") && (
        <Card title={t("Replace the {value1} key", { value1: v.slice(8) })} footer={<><Primary label={t("Save the new key")} onClick={() => { setReplaced(new Set([...replaced, v.slice(8)])); set(undefined); }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => set(undefined)} /></>}>
          <div className="flex flex-col gap-2"><Field label={t("New key")} placeholder={t("Paste the key from your account")} /><Line>{t("The old key stops working here as soon as you save. Runs in progress finish first.")}</Line></div>
        </Card>
      )}
      <Group title={t("Keys for tools billed to you directly")}>
        {shown.map((k) => (
          <Row key={k.tool} label={k.tool} sub={t("{value1} · last used {value2} · {value3}", { value1: replaced.has(k.tool) ? "Replaced just now" : `Added by ${k.by}`, value2: k.used, value3: k.for })}
            value={<code className="font-mono text-body-2-regular text-text-secondary">{k.key}</code>}>
            <Primary label={t("Replace")} variant="ghost" onClick={() => set(`replace:${k.tool}`)} />
            <Primary label={t("Remove")} variant="ghost" onClick={() => setGone(new Set([...gone, k.tool]))} />
          </Row>
        ))}
        {shown.length === 0 && <Row label={t("No keys")} sub={t("Add one when a tool asks for it")} />}
      </Group>
      <Line>{t("Keys are stored encrypted and only used for the tool they belong to. We never show a key again after you save it.")}</Line>
    </>
  );
}

/** Settings › Products on the demo: add one or edit one in place (local only). */
function DemoProducts() {
  const products = peekView("frame.company")?.summary.products ?? [];
  const [added, setAdded] = useState<string[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const [name, setName] = useState("");
  return (
    <>
      {editing !== null && (
        <Card title={editing ? t("Edit {editing}", { editing }) : t("Add a product")} footer={<><Primary label={editing ? t("Save product") : t("Add product")} disabled={!editing && !name.trim()} onClick={() => { if (!editing) setAdded([...added, name.trim()]); setSaved(editing || name.trim()); setEditing(null); setName(""); }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setEditing(null)} /></>}>
          <div className="flex flex-col gap-3">
            {editing ? <Field label={t("What it does")} value={products.find((p) => p.name === editing)?.line} /> : (
              <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Name")}</span><input value={name} onChange={(e) => setName(e.target.value)} placeholder={"e.g. Fernway Sign"} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring lg:h-10" /></label>
            )}
            {!editing && <Field label={t("What it does")} placeholder={t("One line, in your words")} />}
          </div>
        </Card>
      )}
      {saved && editing === null && <Done>{t("Saved {saved}", { saved })}</Done>}
      <Group title={t("What you sell")} action={<Primary label={t("Add a product")} variant="ghost" onClick={() => { setSaved(null); setEditing(""); }} />}>
        {products.map((p) => <Row key={p.name} label={p.name} sub={`${p.line} · ${p.url}`} value={p.price}><Primary label={t("Edit")} variant="ghost" onClick={() => { setSaved(null); setEditing(p.name); }} /></Row>)}
        {added.map((n) => <Row key={n} label={tx(n)} sub={t("Added just now")} />)}
      </Group>
    </>
  );
}
