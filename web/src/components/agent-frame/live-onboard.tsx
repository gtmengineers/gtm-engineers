"use client";
// Getting set up on your own accounts: Settings › Get set up (a checklist that never blocks),
// Settings › Data providers (treg recommended, Composio Instant, Firecrawl Alexandria; more choices per kind of
// data) and Settings › Always on (run on a small server while the laptop sleeps). Same Group/Row/Primary kit as the rest
// of Settings.
import { EveryOf, ToolTile, useInGallery } from "./tool-tile";
import { liveCompany } from "./frame-api";
import { RiArrowRightUpLine, RiCheckLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { runAction, useView } from "@/components/agent-ui/kit";
import { useAis } from "./ai-models";
import { Chip } from "@/components/agent-ui/base/badges/chip";
import { Logo } from "@/components/agent-ui/kit/logo";
import { MacAis } from "./mac-ais";
import { ComposioKey, ConnectionsInline } from "./flows-modal";
import { ConnectButton, OPEN_SIGNINS } from "./live-jobs";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { BookCall } from "./always-on";
import { Bar, CopyButton, Group, Line, Primary, Row, Status, ToolLogo } from "./ui";
import { t, tx, msg } from "@/lib/i18n";
import { LanguagePicker } from "./language";

const inputCls = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
type Source = "treg" | "composio" | "firecrawl" | "cloudflare" | "dataforseo" | "crawl4ai";
type DataKind = "pages" | "search" | "seo" | "ai";
const KIND_LABEL: Record<DataKind, string> = { pages: msg("Reading websites"), search: msg("Web search"), seo: msg("Keywords, rankings, backlinks"), ai: msg("AI answers") };
// Only treg is wired so far; Composio Instant and Firecrawl show as Soon until tested on a real account.

function useKeys() { return (useView("frame.keys").data?.rows ?? []) as { tool: string; key: string }[]; }
const has = (keys: { tool: string }[], t: string) => keys.some((k) => k.tool.toLowerCase() === t);

/** One option in a list, like a Settings row: a radio, a name, one short line, a quiet note on the right. Details on
 *  hover (`more`). The picked row opens its own `children` (a key box, a step) underneath. */
function Choice({ on, onPick, disabled, logo, domain, title, tag, sub, note, more, children }: { on: boolean; onPick: () => void; disabled?: boolean; logo?: string; domain?: string; title: string; tag?: string; sub: string; note?: string; more?: string; children?: ReactNode }) {
  return (
    <div className="flex flex-col border-b border-separator-border last:border-b-0">
      <button type="button" role="radio" aria-checked={on} onClick={onPick} title={tx(more ?? "")} disabled={disabled}
        className="flex min-h-14 disabled:cursor-default disabled:opacity-60 w-full cursor-pointer items-center gap-3 py-3 pe-3 text-start outline-none hover:bg-background-secondary-hover/50 focus-visible:ring-2 focus-visible:ring-border-focus-ring">
        <span aria-hidden className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-2", on ? "ring-accent-500" : "ring-border-button-default")}>{on && <span className="size-2.5 rounded-full bg-accent-500" />}</span>
        {(logo || domain) && <Logo name={logo ?? title} domain={domain} size={24} />}
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex flex-wrap items-center gap-2 text-body-medium text-text-primary">{tx(title)}{tag && <Chip variant="caption" color={tag === "Recommended" ? "blue" : "soft"}>{tx(tag)}</Chip>}</span>
          <span className="truncate text-body-2-regular text-text-secondary">{tx(sub)}</span>
        </span>
        {note && <span className="hidden shrink-0 text-body-2-regular text-text-tertiary sm:block">{tx(note)}</span>}
      </button>
      {on && children && <div className="flex flex-col gap-2.5 pb-4 ps-8 pe-3">{children}</div>}
    </div>
  );
}

function StepDot({ n, done, next }: { n: number; done: boolean; next: boolean }) {
  if (done) return <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-accent-500 text-white"><RiCheckLine className="size-4" aria-hidden /></span>;
  return <span className={cx("flex size-7 shrink-0 items-center justify-center rounded-full text-caption-1-medium ring-2", next ? "text-text-primary ring-accent-500" : "text-text-tertiary ring-border-button-default")}>{n}</span>;
}

// ---- Settings › Get set up ----------------------------------------------------------------------------------------------
// Each step opens in place with its real controls.
type StepId = "ai" | "company" | "data" | "tools" | "ads";

/** The one set-up list's progress: Settings › Get set up, the first-run card and anything else that counts
 *  set-up read it here, so they always say the same "n of 4". Ad accounts are optional and not counted. */
export function useSetupProgress() {
  const keys = useKeys();
  const { ais, source } = useAis();
  const s = useView("frame.session").data?.summary as { company?: { name?: string; site?: string } } | undefined;
  // Only an AI the Mac app found counts here; in a browser the server's own AI is not "yours".
  const ai = source === "mac" ? ais.find((a) => a.installed && a.signedIn) ?? null : null;
  const aiKey = ["anthropic", "openai", "openrouter"].find((t) => has(keys, t));
  // treg is the main source (everything); the others only cover websites and web search, so treg's key finishes this step.
  const dataOn = has(keys, "treg");
  const toolsOn = has(keys, "composio");
  const done = { ai: !!(ai || aiKey), company: !!s?.company?.site, data: dataOn, tools: toolsOn };
  const count = Object.values(done).filter(Boolean).length;
  return { ai, aiKey, dataOn, toolsOn, company: s?.company, done, count, total: 4 };
}

export function SetupChecklist({ go, close }: { go: (tab: string) => void; close?: () => void }) {
  const { ai, aiKey, dataOn, toolsOn, company } = useSetupProgress();
  const s = { company };
  const steps: { id: StepId; title: string; sub: string; done: boolean; open: string; logo?: [string, string?]; optional?: boolean; body: ReactNode }[] = [
    { id: "ai", title: msg("Your AI"), sub: ai ? t("{value1} on this computer", { value1: ai.name }) : aiKey ? t("Your {value1} key", { value1: aiKey === "openai" ? "OpenAI" : aiKey === "openrouter" ? "OpenRouter" : "Anthropic" }) : msg("Claude Code, Codex or a key"), done: !!(ai || aiKey), open: ai || aiKey ? msg("Change") : msg("Set up"), logo: ai ? [ai.name] : undefined,
      body: <><MacAis /><Row label={<span className="flex items-center gap-2"><Logo name="Anthropic" size={24} />{t("Or an API key")}</span>} sub={t("Anthropic, OpenAI or OpenRouter, billed to you there")}><Primary label={t("Add API key")} variant="secondary" onClick={() => go("ai")} /></Row></> },
    { id: "company", title: msg("Your company"), sub: s?.company?.site || msg("Your website"), done: !!s?.company?.site, open: s?.company?.site ? msg("Edit") : msg("Add website"), logo: s?.company?.site ? [s.company.name ?? "", s.company.site] : undefined,
      body: <Row label={t("What every agent knows about you")} sub={t("Products, buyers, competitors, style")}><Primary label={t("Open Company brain")} variant="secondary" onClick={() => { if (liveCompany()) { go("company-brain"); return; } close?.(); window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "company:brain" })); }} /></Row> },
    { id: "data", title: msg("Data providers"), sub: dataOn ? "treg" : msg("Keywords, rankings and people · 2 min"), done: dataOn, open: dataOn ? msg("Change") : msg("Choose a source"), logo: dataOn ? ["treg", "treg.to"] : undefined,
      body: <DataSources bare /> },
    { id: "tools", title: msg("Connect your tools"), sub: toolsOn ? msg("Search Console, HubSpot") : msg("Search Console, HubSpot · 5 min"), done: toolsOn, open: toolsOn ? msg("Open") : msg("Connect your tools"),
      body: <ConnectionsInline /> },
    { id: "ads", title: msg("Ad accounts"), sub: msg("Meta and Google in minutes · LinkedIn approval takes days"), done: false, open: t("Show the steps"), optional: true,
      body: <AdApps /> },
  ];
  // The demo company is a set-up workspace (its agents are running): every step shows done, never "1 of 5".
  if (!liveCompany()) for (const st of steps) st.done = true;
  const done = steps.filter((x) => x.done && !x.optional).length;
  const total = steps.filter((x) => !x.optional).length;
  // Count = numbered rows: the optional step sits under Optional, not in the "n of 4" list.
  const main = steps.filter((x) => !x.optional), extra = steps.filter((x) => x.optional);
  const next = main.findIndex((x) => !x.done);
  const [open, setOpen] = useState<StepId | null>(() => typeof window !== "undefined" && /[?&](gads|lads)=/.test(window.location.search) ? "ads" : null);
  return (
    <>
      <div className="flex items-center gap-3"><Bar value={done} max={total} className="flex-1" /><span className="text-body-2-medium text-text-secondary">{done} {t("of")} {total} {t("done")}</span></div>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default">
        {main.map((x, i) => { const isOpen = open === x.id; return (
          <div key={x.id} className="flex flex-col border-b border-separator-border last:border-b-0">
            <div className="flex min-h-14 items-center gap-3 px-3 py-2.5">
              {x.done && x.logo ? <span className="relative"><Logo name={x.logo[0]} domain={x.logo[1]} size={28} /><span className="absolute -end-1 -bottom-1 flex size-3.5 items-center justify-center rounded-full bg-accent-500 text-white ring-2 ring-background-secondary-default"><RiCheckLine className="size-2.5" aria-hidden /></span></span> : <StepDot n={i + 1} done={x.done} next={i === next} />}
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="flex flex-wrap items-center gap-2 text-body-medium text-text-primary">{tx(x.title)}{x.optional && <Chip variant="caption" color="soft">{t("When you run ads")}</Chip>}</span>
                <span className="truncate text-body-2-regular text-text-secondary">{tx(x.sub ?? "")}</span>
              </span>
              <Primary label={isOpen ? t("Close") : x.open} variant={!isOpen && i === next ? "primary" : "ghost"} onClick={() => setOpen(isOpen ? null : x.id)} />
            </div>
            {isOpen && <div className="flex flex-col gap-4 px-3 pb-4">{x.body}</div>}
          </div>
        ); })}
      </div>
      <Group title={t("Optional")}>
        {extra.map((x) => { const isOpen = open === x.id; return (
          <div key={x.id} className="flex flex-col">
            <Row label={tx(x.title)} sub={tx(x.sub ?? "")}><Primary label={isOpen ? t("Close") : x.open} variant="ghost" onClick={() => setOpen(isOpen ? null : x.id)} /></Row>
            {isOpen && <div className="flex flex-col gap-4 px-3 pb-4">{x.body}</div>}
          </div>
        ); })}
        <Row label={t("Keep working while your laptop sleeps")} sub={t("We set up a small server with you")}>
          <BookCall topic="Keep the agents working while my laptop sleeps" />
        </Row>
      </Group>
    </>
  );
}

// ---- Ad accounts on the company's own developer apps ----------------------------------------------------------------------
type Link = [string, string];
// Steps from each platform's own docs. Google: since Sep 2026 access belongs to the Cloud
// project (no developer token, no manager account); a service account skips the sign-in page and its 7-day expiry.
const AD_APPS: { id: "google-ads" | "linkedin"; name: string; logo: string; sub: string; open: Link; fields: [string, string][]; back?: string; connect?: string; steps: [string, Link?][]; appSteps?: [string, Link?][]; scopes: string; note?: string }[] = [
  { id: "google-ads", name: "Google Ads", logo: "Google Ads", sub: msg("A key file from your Google Cloud project · about 30 minutes"), open: [msg("Open Google Cloud"), "https://console.cloud.google.com/"],
    fields: [["client_id", msg("OAuth client ID")], ["client_secret", msg("OAuth client secret")]], back: "/api/connections/google-ads/callback", connect: "gads",
    scopes: "https://www.googleapis.com/auth/adwords, openid, email",
    appSteps: [
      [msg("Make a Google Cloud project with billing on (not the free trial) and turn on the Google Ads API"), [msg("Turn it on"), "https://console.cloud.google.com/apis/library/googleads.googleapis.com"]],
      [msg("On the project's Google Ads API page, apply for Explorer access · usually approved in minutes"), [msg("Google Ads API page"), "https://console.cloud.google.com/google/ads-apis/overview"]],
      [msg("Clients › Create client › Web application · add the sign-in address below as a redirect URI"), [msg("Open OAuth clients"), "https://console.cloud.google.com/auth/clients"]],
      [msg("Audience › Publish the app (or sign-ins end after 7 days)"), [msg("Audience"), "https://console.cloud.google.com/auth/audience"]],
      [msg("Paste the client ID and secret below, then Connect. If Google says it hasn't verified the app: Advanced › Go to your app")],
    ],
    steps: [
      [msg("Make a Google Cloud project with billing on (not the free trial) and turn on the Google Ads API"), [msg("Turn it on"), "https://console.cloud.google.com/apis/library/googleads.googleapis.com"]],
      [msg("On the project's Google Ads API page, apply for Explorer access · usually approved in minutes"), [msg("Google Ads API page"), "https://console.cloud.google.com/google/ads-apis/overview"]],
      [msg("Service accounts › Create, then Keys › Add key › JSON · a file downloads"), [msg("Service accounts"), "https://console.cloud.google.com/iam-admin/serviceaccounts"]],
      [msg("In Google Ads › Admin › Access and security, add the service account's email as a user (Standard)"), [msg("Open Google Ads"), "https://ads.google.com/aw/accountaccess/users"]],
      [msg("Paste the file below")],
    ],
    note: msg("Keyword Planner needs Basic access: verify your brand on the same project, then apply (minutes).") },
  { id: "linkedin", name: "LinkedIn Ads", logo: "LinkedIn Ads", sub: msg("An app LinkedIn approves · start early, review takes days to weeks"), open: [msg("Open LinkedIn Developers"), "https://www.linkedin.com/developers/apps"],
    fields: [["client_id", msg("Client ID")], ["client_secret", msg("Client secret")]], back: "/api/abm/linkedin/callback", connect: "lads",
    scopes: "r_ads, rw_ads, r_ads_reporting, w_organization_social",
    steps: [
      [msg("You need your company's LinkedIn Page and a work email (personal emails are refused)")],
      [msg("Create an app linked to your Page · a Page super admin verifies it from the app's Settings tab"), [msg("Create app"), "https://www.linkedin.com/developers/apps/new"]],
      [msg("Products › Advertising API › Request access · give your legal name, address and website, and answer LinkedIn's survey within 21 days")],
      [msg("Wait for LinkedIn's yes (days to weeks) · for ABM audience lists, also request Matched Audiences on the same app")],
      [msg("Auth tab: add the sign-in address below, then paste the Client ID and secret")],
    ],
    note: msg("Your app can read all your ad accounts and change up to 5. Posting to your Page needs a separate app (LinkedIn's rule).") },
];
const linkCls = "inline-flex items-center gap-0.5 text-text-primary underline-offset-2 hover:underline";
function StepList({ steps }: { steps: [string, Link?][] }) {
  return (
    <ol className="flex flex-col gap-1.5">
      {steps.map(([t, l], i) => (
        <li key={i} className="flex gap-2 text-body-2-regular text-text-secondary">
          <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-background-primary-default text-caption-medium text-text-primary">{i + 1}</span>
          <span>{tx(t)}{l && <> · <a href={l[1]} target="_blank" rel="noopener noreferrer" className={linkCls}>{tx(l[0])}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a></>}</span>
        </li>
      ))}
    </ol>
  );
}
/** Where Google and LinkedIn send people back: the address this page is on; in the desktop app its port on
 *  `localhost` (the server uses the same, see the server's desktop_signin), since the consent page opens in the browser. */
export function signInOrigin(): string {
  if (typeof window === "undefined") return "";
  const o = window.location.origin;
  return (window as { gtmDesktop?: unknown }).gtmDesktop ? o.replace(/^http:\/\/(127\.0\.0\.1|\[::1\])(?=[:/]|$)/, "http://localhost") : o;
}
/** Google Ads and LinkedIn Ads on the company's own app (Settings › Get set up › Ad accounts; one of them in
 *  Settings › Connections with `only`). Our own sign-in app shows only where the server has one (`configured` with no
 *  app of the company's); otherwise the person's own app is the only way in, so nobody lands on a broken consent page. */
export function AdApps({ only }: { only?: "google-ads" | "linkedin" } = {}) {
  const kv = useView("frame.keys"); const keys = (kv.data?.rows ?? []) as { tool: string; key: string }[];
  // Google Ads signs in through Composio in one click: pressed before Composio is connected, that step opens and
  // Google's page follows by itself once it is.
  const signIns = has(keys, "composio"); const wantGoogle = useRef(false);
  const [open, setOpen] = useState<string | null>(null);
  const [vals, setVals] = useState<Record<string, string>>({}); const [say, setSay] = useState(""); const [busy, setBusy] = useState(false);
  const origin = signInOrigin();
  const apps = only ? AD_APPS.filter((a) => a.id === only) : AD_APPS;
  // Back from Google's or LinkedIn's sign-in page: say how it went, once.
  const [back, setBack] = useState<{ say: string } | null>(null);
  useEffect(() => {
    const u = new URLSearchParams(window.location.search); const g = u.get("gads"), l = u.get("lads"); const r = g ?? l; if (!r) return;
    const name = g ? "Google Ads" : "LinkedIn Ads";
    const say: Record<string, string> = { connected: t("{name} is connected", { name }), pick: t("{name} is signed in. Pick the ad account below.", { name }), denied: t("You said no on {name}'s page. Connect again when ready.", { name: name.split(" ")[0] }),
      expired: t("That sign-in took too long. Press Connect again."), signin: t("Sign in here first, then press Connect again."), no_scope: t("Tick Google Ads on Google's page, then Connect again."),
      not_ready: t("Add your {name} app first.", { name }), failed: t("{name} didn't accept the sign-in. Check the app's codes and its sign-in address, then Connect again.", { name: name.split(" ")[0] }) };
    setBack({ say: say[r] ?? say.failed! });
    u.delete("gads"); u.delete("lads"); window.history.replaceState(null, "", `${window.location.pathname}?${u}`);
  }, []);
  // Signed in yet, and which ad account: read from each platform once its app is saved.
  type Acc = { id: string; name: string; manager?: boolean };
  type St = { state: string; accounts?: Acc[]; name?: string; error?: string | null; serviceAccount?: string | null; configured?: boolean };
  const [gMode, setGMode] = useState<"key" | "app">("app"); const [saFile, setSaFile] = useState("");
  const [st, setSt] = useState<Record<string, St>>({});
  const read = async (id: string) => {
    const url = id === "google-ads" ? "/api/connections/google-ads" : "/api/abm/linkedin?accounts=1";
    try {
      const j = await (await fetch(url, { cache: "no-store" })).json();
      const name = id === "google-ads" ? (j.picked ?? []).map((x: Acc) => x.name).join(", ") : j.adAccount?.name;
      setSt((o) => ({ ...o, [id]: { state: j.state === "pick_accounts" ? "pick_account" : j.state, accounts: (j.accounts ?? []).filter((x: Acc) => !x.manager), name, error: j.error, serviceAccount: j.serviceAccount ?? null, configured: !!j.configured } }));
    } catch { /* stays as "app saved" */ }
  };
  const pick = async (id: string, acc: string) => {
    const r = id === "google-ads" ? await fetch("/api/connections/google-ads", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ accounts: [acc] }) })
      : await fetch("/api/abm/linkedin", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ adAccount: acc }) });
    if (!r.ok) setSay(((await r.json().catch(() => ({}))) as { error?: string }).error ?? t("Couldn't pick that account")); else { setBack(null); void read(id); }
  };
  const savedIds = AD_APPS.filter((a) => keys.some((k) => k.tool.toLowerCase() === ({ "google-ads": "google ads app", linkedin: "linkedin app" } as const)[a.id])).map((a) => a.id).join(",");
  // Both are read every time: a service account needs no saved app, and the server may have its own sign-in app.
  // Again when the window comes back to the front: the desktop finishes a sign-in in the browser.
  useEffect(() => {
    const all = () => { for (const a of apps) void read(a.id); };
    all();
    const front = () => { if (document.visibilityState === "visible") all(); };
    window.addEventListener("focus", front); document.addEventListener("visibilitychange", front);
    return () => { window.removeEventListener("focus", front); document.removeEventListener("visibilitychange", front); };
  }, [savedIds, only, signIns]); // eslint-disable-line react-hooks/exhaustive-deps
  const connectKey = async () => {
    setBusy(true); setSay("");
    try {
      const r = await fetch("/api/connections/google-ads", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ serviceAccount: saFile }) });
      const j = await r.json().catch(() => ({})) as { error?: string; email?: string; accounts?: number; picked?: boolean };
      if (!r.ok) setSay(j.error ?? t("Not connected. Try again."));
      else { setSaFile(""); setOpen(null); setSay(j.accounts ? (j.picked ? t("Google Ads is connected") : t("Connected · pick the ad account")) : t("Connected · now add {value1} as a user in Google Ads, then press Check", { value1: j.email })); }
      await read("google-ads");
    } catch { setSay(t("Not connected. Try again.")); }
    setBusy(false);
  };
  const save = async (a: typeof AD_APPS[number]) => {
    setBusy(true); setSay("");
    try { await runAction("frame.saveAdApp", { platform: a.id, values: vals }); setVals({}); setOpen(null); kv.refetch(); setSay(t("{value1} app saved. Press Connect to sign in.", { value1: a.name })); }
    catch (e) { setSay(e instanceof Error && e.message ? e.message : t("Not saved. Try again.")); }
    setBusy(false);
  };
  const connect = async (tool: string) => {
    setSay("");
    try {
      const r = await runAction("frame.connectTool", { id: tool }) as { state: string; url?: string; say?: string };
      if (r.state !== "link" || !r.url) { setSay(r.say ?? t("Not ready yet")); return; }
      // One click: the sign-in page itself, in the browser; this row reads again when you come back.
      if (/^https:/.test(r.url)) { window.open(r.url, "_blank", "noopener"); setSay(t("Finish in your browser, then come back here.")); return; }
      // The desktop app: Google's and LinkedIn's pages open in the browser; the sign-in finishes there.
      if ((window as { gtmDesktop?: unknown }).gtmDesktop) {
        const j = await (await fetch(`${r.url}?json=1`, { cache: "no-store" })).json().catch(() => ({})) as { url?: string; error?: string };
        if (!j.url) { setSay(j.error === "not_ready" ? t("Add your app first.") : t("That didn't work")); return; }
        window.open(j.url, "_blank", "noopener"); setSay(t("Finish in your browser, then come back here."));
        return;
      }
      window.location.assign(r.url);
    }
    catch (e) { setSay(e instanceof Error ? e.message : t("That didn't work")); }
  };
  const connectRef = useRef(connect); connectRef.current = connect;
  useEffect(() => { if (signIns && wantGoogle.current) { wantGoogle.current = false; void connectRef.current("gads"); } }, [signIns]);
  const google = () => { if (signIns) { void connect("gads"); return; } wantGoogle.current = true; window.dispatchEvent(new Event(OPEN_SIGNINS)); };
  // Get set up has no Composio box of its own: it opens right here, above the accounts, when one of them needs it.
  const [ask, setAsk] = useState(false); const gallery = useInGallery();
  useEffect(() => { if (only) return; const f = () => setAsk(true); window.addEventListener(OPEN_SIGNINS, f); return () => window.removeEventListener(OPEN_SIGNINS, f); }, [only]);
  return (
    <div className={gallery ? "contents" : "flex flex-col"}>
      {!only && ask && !signIns && <div className="py-3 pe-3"><ComposioKey start /></div>}
      {back && !gallery && <Row label={tx(back.say)}><Primary label={t("Close")} variant="ghost" onClick={() => setBack(null)} /></Row>}
      {apps.map((a) => { const sa = a.id === "google-ads" ? st[a.id]?.serviceAccount : null;
        const own = keys.some((k) => k.tool.toLowerCase() === ({ "google-ads": "google ads app", linkedin: "linkedin app" } as const)[a.id]);
        // Our own sign-in app, only where this server has one; else the person's own app is the only way.
        const builtIn = !own && !sa && !!st[a.id]?.configured;
        const saved = !!sa || own || builtIn || (st[a.id]?.state ?? "not_connected") !== "not_connected"; const isOpen = open === a.id;
        const noAccounts = !!sa && st[a.id]?.state === "pick_account" && !st[a.id]?.accounts?.length; return (
        <div key={a.id} className={gallery ? "contents" : "flex flex-col border-b border-separator-border last:border-b-0"}>
          <ToolTile name={a.name} logo={a.logo} on={st[a.id]?.state === "ready"} busy={saved && st[a.id]?.state !== "ready" && st[a.id]?.state !== "not_connected" && !!st[a.id]}
            line={!saved ? (a.id === "google-ads" ? t("Your campaigns, spend and results") : a.sub) : noAccounts ? <span className="flex flex-wrap items-center gap-1">{t("Add {sa} as a user in Google Ads › Admin › Access and security ", { sa })}<CopyButton text={sa!} /></span> : st[a.id]?.state === "ready" ? t("Connected · {value1}", { value1: st[a.id]!.name || "account picked" }) : st[a.id]?.state === "pick_account" ? t("Signed in · pick the ad account") : st[a.id]?.state === "reconnect" ? (st[a.id]!.error || t("Signed out · connect again")) : builtIn ? t("Your campaigns, spend and results") : t("Your app is saved · connect to sign in")}
            foot={gallery && st[a.id]?.state === "ready" ? <EveryOf name={a.name} /> : undefined}
            below={isOpen || (gallery && (say || back)) ? <>
          {isOpen && (
            <div className="flex flex-col gap-2.5 pb-1">
              {a.id === "google-ads" && gMode === "key" ? (<>
                <StepList steps={a.steps} />
                <textarea aria-label={t("Service account key file")} placeholder={"{ \"type\": \"service_account\", … }"} autoComplete="off" spellCheck={false} rows={4} value={saFile} onChange={(e) => setSaFile(e.target.value)}
                  className={cx(inputCls, "h-auto min-h-24 py-2 font-mono text-caption-regular")} />
                <span className="flex flex-wrap items-center gap-2">
                  <label className="cursor-pointer text-body-2-regular text-text-primary underline-offset-2 hover:underline">{t("Choose the file")}<input type="file" accept=".json,application/json" className="sr-only" onChange={(e) => void e.target.files?.[0]?.text().then(setSaFile)} /></label>
                  <span className="flex-1" />
                  <Primary label={t("Use a sign-in app instead")} variant="ghost" onClick={() => setGMode("app")} />
                  <Primary label={t("Connect Google Ads")} busy={busy} disabled={busy || !saFile.trim()} onClick={() => void connectKey()} />
                </span>
                {a.note && <span className="text-body-2-regular text-text-tertiary">{tx(a.note ?? "")}</span>}
              </>) : (<>
                <StepList steps={a.appSteps ?? a.steps} />
                {a.id === "google-ads" && <span><Primary label={t("Use a key file instead")} variant="ghost" onClick={() => setGMode("key")} /></span>}
                {a.back && <span className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary">{t("Sign-in address to add in the app:")} <span className="min-w-0 max-w-[22rem] truncate rounded-md bg-background-primary-default px-2 py-1 text-text-primary" title={`${origin}${a.back}`}>{origin}{a.back}</span><CopyButton text={`${origin}${a.back}`} /></span>}
                <span className="text-body-2-regular text-text-secondary" title={t("What the app asks permission for on the sign-in page")}>{t("Scopes:")} <span className="font-mono text-caption-regular text-text-primary">{a.scopes}</span></span>
                <div className="flex flex-wrap items-center gap-2">
                  {a.fields.map(([f, label]) => <input key={f} type={f.includes("id") ? "text" : "password"} aria-label={tx(label)} placeholder={tx(label)} autoComplete="off" value={vals[f] ?? ""} onChange={(e) => setVals({ ...vals, [f]: e.target.value })} className={cx(inputCls, "flex-1 basis-44")} />)}
                  <Primary label={t("Save app keys")} busy={busy} disabled={busy || a.fields.some(([f]) => !(vals[f] ?? "").trim())} onClick={() => void save(a)} />
                </div>
                {a.note && a.id === "linkedin" && <span className="text-body-2-regular text-text-tertiary">{tx(a.note ?? "")}</span>}
                <a href={a.open[1]} target="_blank" rel="noopener noreferrer" className={cx(linkCls, "self-start text-body-2-regular")}>{tx(a.open[0])}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a>
              </>)}
            </div>
          )}
              {gallery && back && <span className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary">{tx(back.say)}<Primary compact label={t("Close")} variant="ghost" onClick={() => setBack(null)} /></span>}
              {gallery && say && <Status className="text-body-2-regular text-text-secondary">{tx(say)}</Status>}
            </> : undefined}>
            <span className="flex items-center gap-1">
              {noAccounts && <Primary label={t("Check")} variant="secondary" onClick={() => void read(a.id)} />}
              {saved && a.connect && st[a.id]?.state === "pick_account" && !noAccounts && (
                <select aria-label={t("{value1} account", { value1: a.name })} defaultValue="" onChange={(e) => e.target.value && void pick(a.id, e.target.value)} className={cx(inputCls, "w-52")}>
                  <option value="" disabled>{st[a.id]!.accounts?.length ? t("Pick an account") : t("No ad accounts found")}</option>
                  {st[a.id]!.accounts?.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
                </select>
              )}
              {saved && !sa && a.connect && (st[a.id]?.state === "not_connected" || st[a.id]?.state === "reconnect" || !st[a.id]) && <Primary label={st[a.id]?.state === "reconnect" ? t("Connect again") : t("Connect")} onClick={() => void connect(a.connect!)} />}
              {!saved && !isOpen && a.id === "google-ads" && <Primary compact label={t("Connect")} variant={gallery ? "secondary" : "ghost"} onClick={google} />}
              {/* Google Ads just says Connect. Its own-app set-up shows only to whoever already has one, and
                  LinkedIn Ads has no other way in, so there it opens from Connect. */}
              {(isOpen || sa || own || (a.id === "linkedin" && !saved)) && <Primary label={isOpen ? t("Close") : sa ? t("Change key") : own ? t("Change app") : t("Connect")} title={t("Your own {name} app: its client ID and secret, kept sealed on this computer", { name: a.name })} compact variant={gallery && !isOpen && !sa && !own ? "secondary" : "ghost"} onClick={() => { setOpen(isOpen ? null : a.id); setSay(""); setVals({}); }} />}
            </span>
          </ToolTile>
        </div>
      ); })}
      {!only && <MetaRow />}
      {!gallery && <Status className="px-3 pt-2 text-body-2-regular text-text-tertiary">{tx(say)}</Status>}
    </div>
  );
}

/** Meta Ads on the company's own Meta Business: a system-user key pasted once, then the ad account and Page. Ads go up
 *  paused; turning one on waits for a person (pipeline/meta/publish.ts). */
type MetaV = { connected: boolean; status?: string; adAccount?: { id: string; name: string | null } | null; page?: { id: string; name: string | null } | null; lastError?: string | null; admin?: boolean };
type Opt = { id: string; name: string | null };
export function MetaRow() {
  const [v, setV] = useState<MetaV | null>(null); const [say, setSay] = useState(""); const [busy, setBusy] = useState(false);
  const [accounts, setAccounts] = useState<Opt[]>([]); const [acc, setAcc] = useState(""); const [pages, setPages] = useState<Opt[]>([]); const [page, setPage] = useState("");
  const load = async () => { const j = await (await fetch("/api/meta", { cache: "no-store" })).json().catch(() => null); if (j && typeof j.connected === "boolean") setV(j); return j as MetaV | null; };
  const opts = async (account?: string) => {
    const j = await (await fetch(`/api/meta?options=1${account ? `&account=${encodeURIComponent(account)}` : ""}`, { cache: "no-store" })).json().catch(() => ({}));
    if (j.options?.error) { setSay(j.options.error); return; }
    if (!account) setAccounts(j.options?.accounts ?? []); else setPages(j.options?.pages ?? []);
  };
  const look = () => void load().then((j) => { if (j?.connected && !j.adAccount) void opts(); });
  // Again on coming back from Meta's sign-in page in the browser.
  useEffect(() => { look(); window.addEventListener("focus", look); return () => window.removeEventListener("focus", look); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const act = async (body: object) => {
    setBusy(true); setSay("");
    const r = await fetch("/api/meta", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({})); setBusy(false);
    if (!r.ok) { setSay(j.error ?? t("That didn't work")); return false; }
    return true;
  };
  const picking = !!v?.connected && !v.adAccount; const gallery = useInGallery();
  const sub = !v?.connected ? t("Reads your results and uploads ads, paused") : v.status === "expired" || v.lastError ? (v.lastError ?? t("Meta signed us out · paste a new key"))
    : v.adAccount ? t("Connected · {value1}{value2}", { value1: v.adAccount.name ?? v.adAccount.id, value2: v.page?.name ? ` · ${v.page.name}` : "" }) : t("Key saved · pick the ad account and Page");
  return (
    <div className={gallery ? "contents" : "flex flex-col border-b border-separator-border last:border-b-0"}>
      <ToolTile name={t("Meta Ads")} line={tx(sub)} on={!!v?.connected && !!v.adAccount && v.status !== "expired" && !v.lastError} busy={!!v?.connected} foot={gallery && v?.connected ? <EveryOf name="Meta Ads" /> : undefined} below={picking || say ? <>
      {picking && (
        <div className="flex flex-wrap items-center gap-2 pb-1">
          <select aria-label={t("Meta ad account")} value={acc} onChange={(e) => { setAcc(e.target.value); setPage(""); setPages([]); if (e.target.value) void opts(e.target.value); }} className={cx(inputCls, "flex-1 basis-44")}>
            <option value="" disabled>{accounts.length ? t("Ad account") : t("No ad accounts on this key")}</option>
            {accounts.map((a) => <option key={a.id} value={a.id}>{a.name ?? a.id}</option>)}
          </select>
          <select aria-label={t("Facebook Page")} value={page} disabled={!acc} onChange={(e) => setPage(e.target.value)} className={cx(inputCls, "flex-1 basis-44")}>
            <option value="" disabled>{acc && !pages.length ? t("No Pages on this account") : t("Page the ads run as")}</option>
            {pages.map((p) => <option key={p.id} value={p.id}>{p.name ?? p.id}</option>)}
          </select>
          <Primary label={t("Use this account and Page")} busy={busy} disabled={busy || !acc || !page} onClick={async () => { if (await act({ action: "choose", adAccountId: acc, pageId: page })) void load(); }} />
        </div>
      )}
        {say && <Status className="text-body-2-regular text-text-tertiary">{tx(say)}</Status>}
      </> : undefined}>
        {v?.connected && v.adAccount
          ? <ConfirmButton label={t("Disconnect")} question={t("Disconnect Meta Ads?")} onConfirm={() => void act({ action: "disconnect" }).then((ok) => { if (ok) void load(); })} />
          : !picking && <ConnectButton id="meta-ads" variant={gallery ? "secondary" : "ghost"} />}
      </ToolTile>
    </div>
  );
}

// ---- Settings › Data providers -------------------------------------------------------------------------------------
const SOURCES: { id: Source; name: string; tag?: string; sub: string; note: string; more: string; get: [string, string]; help: string; tool: string; domain: string; covers: string }[] = [ // data-ok: the choices on screen, not records
  { id: "treg", name: "treg", tag: msg("Recommended"), sub: msg("Everything your agents look up, one key"), note: msg("Pay as you go"), more: msg("Keywords, rankings, backlinks, AI answers, people and emails, ad libraries, pictures"), get: [msg("Get a key"), "https://treg.to"], help: msg("Settings › API keys in treg"), tool: "treg", domain: "treg.to", covers: msg("Everything") },
  { id: "firecrawl", name: "Firecrawl", sub: msg("Reading websites and web search"), note: msg("1,000 free a month"), more: msg("Reads pages and runs web searches on your Firecrawl credits"), get: [msg("Get a key"), "https://www.firecrawl.dev/app/api-keys"], help: msg("API keys in your Firecrawl dashboard"), tool: "Firecrawl", domain: "firecrawl.dev", covers: msg("Websites, web search") },
  { id: "dataforseo", name: "DataForSEO", sub: msg("Keywords, rankings, backlinks and AI answers, one login"), note: msg("$1 free to try"), more: msg("Google results with AI Overviews, keyword volumes and ideas, backlinks, and ChatGPT, Gemini, Claude and Perplexity answers, on your DataForSEO balance"), get: [msg("Get API access"), "https://app.dataforseo.com/api-access"], help: msg("Your API login and API password from DataForSEO › API access"), tool: "dataforseo", domain: "dataforseo.com", covers: msg("Keywords, rankings, backlinks, AI answers") },
  { id: "crawl4ai", name: "Crawl4AI", sub: msg("Reading websites on your own server, free"), note: msg("Open source"), more: msg("Run it with Docker on any server (docker run -p 11235:11235 unclecode/crawl4ai), then add its address here"), get: [msg("How to run it"), "https://docs.crawl4ai.com/core/docker-deployment/"], help: msg("Your Crawl4AI server's address, and its token if you set one"), tool: "crawl4ai", domain: "crawl4ai.com", covers: msg("Websites") },
  { id: "composio", name: "Composio Instant", sub: msg("Reading websites, from your Composio balance"), note: msg("$2 free"), more: msg("Paid from your Composio balance at the provider's price. Switch on Instant Toolkits in Composio first."), get: [msg("Open Composio"), "https://platform.composio.dev"], help: msg("Composio › Settings › API keys; switch on Instant Toolkits"), tool: "Composio", domain: "composio.dev", covers: msg("Websites") },
  { id: "cloudflare", name: "Cloudflare", sub: msg("Reading websites with Browser Run"), note: msg("Free tier"), more: msg("Needs an API token with Browser Run · Edit, and your account ID"), get: [msg("Make a token"), "https://dash.cloudflare.com/profile/api-tokens"], help: msg("API token with Browser Run · Edit, plus the account ID from your account's Overview"), tool: "Cloudflare", domain: "cloudflare.com", covers: msg("Websites") },
];
type SourcesView = { sources: Record<DataKind, Source>; supports: Record<DataKind, Source[]>; keys: Record<Source, boolean>; said?: string };

export function DataSources({ bare = false }: { bare?: boolean }) {
  const [v, setV] = useState<SourcesView | null>(null);
  const [open, setOpen] = useState<Source | null>(null);
  const [key, setKey] = useState(""); const [acct, setAcct] = useState(""); const [say, setSay] = useState(""); const [busy, setBusy] = useState(false);
  const load = () => fetch("/api/b/data-sources", { cache: "no-store" }).then((r) => r.json()).then((j) => j?.sources && setV(j)).catch(() => {});
  useEffect(() => { void load(); }, []);
  const post = async (body: object) => {
    const r = await fetch("/api/b/data-sources", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({})); if (!r.ok) throw new Error(j.error ?? t("Not saved. Try again.")); setV(j);
  };
  const save = async (x: typeof SOURCES[number]) => {
    setBusy(true); setSay("");
    try {
      if (x.id === "dataforseo") { await post({ dataforseo: `${acct.trim()}:${key.trim()}` }); setKey(""); setAcct(""); setOpen(null); setSay(t("DataForSEO connected")); setBusy(false); return; }
      if (x.id === "crawl4ai") { await post({ crawl4aiUrl: acct.trim(), crawl4aiToken: key.trim() }); setKey(""); setAcct(""); setOpen(null); setSay(t("Crawl4AI connected")); setBusy(false); return; }
      if (x.id === "cloudflare") await post({ cloudflareAccount: acct });
      await runAction("frame.saveKey", { tool: x.tool, key: key.trim(), for: t("Data providers") });
      setKey(""); setAcct(""); setOpen(null); await load(); setSay(t("{value1} key saved", { value1: x.name }));
    } catch (e) { setSay(e instanceof Error && e.message ? e.message : t("Not saved. Try again.")); }
    setBusy(false);
  };
  const pickKind = async (kind: DataKind, source: Source) => { setSay(""); try { await post({ kind, source }); } catch (e) { setSay((e as Error).message); } };
  const name = (id: Source) => SOURCES.find((x) => x.id === id)!.name;
  const source = (x: typeof SOURCES[number]) => { const saved = !!v?.keys[x.id]; const isOpen = open === x.id; return (
      <div key={x.id} className="flex flex-col border-b border-separator-border last:border-b-0">
        <Row label={<span className="flex items-center gap-2"><Logo name={x.name} domain={x.domain} size={24} />{x.name}{x.tag && <Chip variant="caption" color="blue">{tx(x.tag)}</Chip>}</span>}
      sub={<span title={tx(x.more)}>{saved ? t("Saved · covers {value1}", { value1: tx(x.covers).toLowerCase() }) : `${tx(x.sub)} · ${tx(x.note)}`}</span>}>
      <Primary label={isOpen ? t("Close") : saved ? t("Replace key") : t("Add key")} variant={saved ? "ghost" : x.id === "treg" ? "primary" : "secondary"} onClick={() => { setOpen(isOpen ? null : x.id); setKey(""); setAcct(""); setSay(""); }} />
        </Row>
        {isOpen && (
      <div className="flex flex-col gap-2.5 pb-4 ps-3 pe-3">
        <span className="flex flex-wrap items-center gap-x-2 text-body-2-regular text-text-secondary">{tx(x.help)}
          <a href={x.get[1]} target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-0.5 text-text-primary underline-offset-2 hover:underline">{tx(x.get[0])}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a>
        </span>
        <div className="flex flex-wrap items-center gap-2">
          {x.id === "dataforseo" && <input aria-label={t("DataForSEO API login")} autoComplete="off" value={acct} onChange={(e) => setAcct(e.target.value)} placeholder={t("API login (an email)")} className={cx(inputCls, "flex-1 basis-44")} />}
          {x.id === "crawl4ai" && <input aria-label={t("Crawl4AI server address")} autoComplete="off" value={acct} onChange={(e) => setAcct(e.target.value)} placeholder="http://localhost:11235" className={cx(inputCls, "flex-1 basis-44")} />}
          {x.id === "cloudflare" && <input aria-label={t("Cloudflare account ID")} autoComplete="off" value={acct} onChange={(e) => setAcct(e.target.value)} placeholder={t("Account ID")} className={cx(inputCls, "flex-1 basis-44")} />}
          <input type="password" aria-label={t("{value1} key", { value1: x.name })} autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} placeholder={x.id === "cloudflare" ? t("API token") : x.id === "dataforseo" ? t("API password") : x.id === "crawl4ai" ? t("Token (if you set one)") : t("Paste your key")} className={cx(inputCls, "flex-1 basis-56")} />
          <Primary label={t("Save key")} busy={busy} disabled={busy || (x.id === "crawl4ai" ? !acct.trim() : key.trim().length < (x.id === "dataforseo" ? 4 : 8)) || ((x.id === "cloudflare" || x.id === "dataforseo") && !acct.trim())} onClick={() => void save(x)} />
        </div>
      </div>
        )}
      </div>
    );
  };
  return (
    <>
      {/* Says what a provider is, which one to take and what it costs, before asking for a key. */}
      <div className="flex flex-col gap-1 rounded-2xl bg-background-primary-default p-4 ring-1 ring-border-button-default">
        <span className="text-body-medium text-text-primary">{t("What is a data provider?")}</span>
        <span className="text-body-2-regular text-text-secondary">{t("Your agents look things up for you: keywords, rankings, competitors, companies and people. That data comes from a data provider.")}</span>
        <span className="text-body-2-regular text-text-secondary">{t("The easiest is treg: one key covers all of it. There's no monthly plan. You add money there and pay only for what your agents look up. We don't add anything on top.")}</span>
      </div>
      <Group title={t("Start here")}>{SOURCES.filter((x) => x.id === "treg").map(source)}</Group>
      <Group title={t("Or use one you already have")}>{SOURCES.filter((x) => x.id !== "treg").map(source)}</Group>
      <Group title={t("Which provider each kind of data uses")}>
        {(["pages", "search", "seo", "ai"] as const).map((k) => (
          <Row key={k} label={tx(KIND_LABEL[k])} sub={v && v.sources[k] !== "treg" && !v.keys[v.sources[k]] ? t("Add your {value1} key above", { value1: name(v.sources[k]) }) : undefined}>
            <select aria-label={t("{value1} from", { value1: KIND_LABEL[k] })} value={v?.sources[k] ?? "treg"} disabled={!v} onChange={(e) => void pickKind(k, e.target.value as Source)} className={cx(inputCls, "w-48")}>
              {(v?.supports[k] ?? ["treg"]).map((id) => <option key={id} value={id}>{name(id)}</option>)}
            </select>
          </Row>
        ))}
        <Row label={t("People, companies, ads")} value={<span title={t("Only treg covers these for now")}>{"treg"}</span>} />
        <Row label={t("Pictures and videos")} value={<span title={t("Settings › Media: treg, or your own fal or Higgsfield key")}>{t("treg or your own key")}</span>} />
      </Group>
      <Status className="text-body-2-regular text-text-tertiary">{tx(say)}</Status>
    </>
  );
}

// ---- Settings › Always on -----------------------------------------------------------------------------------------------
// Where the code lives: your own copy on GitHub (each host builds from it). Set once the public repo exists.
const REPO = process.env.NEXT_PUBLIC_REPO_URL || "";
type Host = { id: string; name: string; tag?: string; note: string; domain: string; open: [string, string]; steps: string[] };
const HOSTS: Host[] = [
  { id: "railway", name: "Railway", tag: msg("Recommended"), note: msg("$5 a month"), domain: "railway.com", open: [msg("Open Railway"), "https://railway.com/new"],
    steps: [msg("New project › Deploy from GitHub repo › your copy of the code (it reads railway.json)"), msg("Variables › Raw editor › paste the settings below"), msg("Settings › Networking › Generate domain, then put it in APP_URL")] },
  { id: "render", name: "Render", note: msg("$7 a month"), domain: "render.com", open: [msg("Open Render"), "https://dashboard.render.com/blueprints"],
    steps: [msg("New Blueprint › your copy of the code (it reads render.yaml)"), msg("Fill in the values it asks for from the settings below"), msg("Copy the onrender.com address into APP_URL")] },
  { id: "do", name: "DigitalOcean", note: msg("$5 a month"), domain: "digitalocean.com", open: [msg("Open DigitalOcean"), "https://cloud.digitalocean.com/apps/new"],
    steps: [msg("Create App › GitHub › your copy of the code (it reads .do/deploy.template.yaml)"), msg("Environment variables › Bulk editor › paste the settings below"), msg("Copy the ondigitalocean.app address into APP_URL")] },
  { id: "aws", name: "AWS Lightsail", note: msg("$7 a month"), domain: "aws.amazon.com", open: [msg("Open Lightsail"), "https://lightsail.aws.amazon.com/ls/webapp/create/instance"],
    steps: [msg("Create instance › Linux › Ubuntu › $7 plan"), msg("Connect › run: git clone <your copy> app && cd app/deploy && nano .env (paste the settings below)"), msg("Run: docker compose up -d, then add a static IP and point your domain at it")] },
  { id: "azure", name: "Azure", note: msg("$35 a month"), domain: "azure.microsoft.com", open: [msg("Open Azure"), "https://portal.azure.com/#create/Microsoft.VirtualMachine"],
    steps: [msg("Create a virtual machine › Ubuntu 24.04 › B2s"), msg("Connect › run: git clone <your copy> app && cd app/deploy && nano .env (paste the settings below)"), msg("Run: docker compose up -d, then point your domain at the machine's IP")] },
];
type AoState = { copy: { state: string; step: string; tables: number; done: number; rows: number; error?: string }; handover: boolean };
const post = async (body: object) => {
  const r = await fetch("/api/b/always-on", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  return r.json().catch(() => ({}));
};
const Step = ({ n, title, done, children }: { n: number; title: string; done?: boolean; children: ReactNode }) => (
  <Group title={<span className="flex items-center gap-2"><span className={cx("flex size-5 items-center justify-center rounded-full text-caption-1-medium", done ? "bg-accent-500 text-white" : "bg-background-secondary-hover text-text-secondary")}>{done ? <RiCheckLine className="size-3.5" aria-hidden /> : n}</span>{tx(title)}</span>}>{children}</Group>
);

/** Settings › Always on: we set the server up for you. The step-by-step set-up below stays for our own team's use, not shown. */
export function AlwaysOn() {
  return (
    <Group>
      <Row label={t("Keep your agents working while your laptop sleeps")} sub={t("We set up a small server for you and move your data there")}>
        <BookCall topic="Always on: a server for my agents" variant="primary" />
      </Row>
    </Group>
  );
}

export function AlwaysOnSetup() {
  const [db, setDb] = useState(""); const [dbSay, setDbSay] = useState(""); const [dbOk, setDbOk] = useState(false);
  const [st, setSt] = useState<AoState | null>(null);
  const [ai, setAi] = useState<"key" | "claude">("key");
  const [host, setHost] = useState("railway"); const h = HOSTS.find((x) => x.id === host)!;
  const [env, setEnv] = useState<{ env: Record<string, string>; pair: string; sameSecrets: boolean } | null>(null);
  const [server, setServer] = useState(""); const [srvSay, setSrvSay] = useState(""); const [srvOk, setSrvOk] = useState<string | null>(null);
  const [busy, setBusy] = useState("");
  const load = () => fetch("/api/b/always-on", { cache: "no-store" }).then((r) => r.json()).then((j) => j?.copy && setSt(j)).catch(() => {});
  useEffect(() => { void load(); }, []);
  useEffect(() => { if (st?.copy.state !== "running") return; const t = setTimeout(() => void load(), 1500); return () => clearTimeout(t); }, [st]);
  const copied = st?.copy.state === "done";
  const check = async () => { setBusy("check"); setDbSay(""); const j = await post({ action: "test", url: db.trim() }); setBusy(""); setDbOk(!!j.ok);
    setDbSay(j.ok ? (j.companies ? t("Reachable, but it already has companies in it. Use an empty project.") : t("Ready · Postgres {value1}{value2}", { value1: String(j.version).split(" ")[0], value2: j.vector ? "" : t(" · vector search is off: Database › Extensions › vector") })) : j.error ?? t("Couldn't check it")); };
  const copy = async () => { setBusy("copy"); const j = await post({ action: "copy", url: db.trim() }); setBusy(""); if (j.error) setDbSay(j.error); else void load(); };
  const makeEnv = async () => { setBusy("env"); const j = await post({ action: "env", url: db.trim(), ai }); setBusy(""); if (j.env) setEnv(j); };
  const block = env ? Object.entries(env.env).map(([k, v]) => `${k}=${v}`).join("\n") : "";
  const ping = async () => { setBusy("ping"); setSrvSay(""); const j = await post({ action: "ping", url: server.trim() }); setBusy(""); setSrvOk(j.ok ? j.address : null); setSrvSay(j.ok ? t("Your server is up") : j.error ?? t("It didn't answer")); };
  const open = () => {
    const d = (window as unknown as { gtmDesktop?: { useServer?: (url: string, code: string) => Promise<unknown> } }).gtmDesktop;
    if (d?.useServer && srvOk && env) void d.useServer(srvOk, env.pair);
    else if (srvOk) window.open(`${srvOk}/auth/pair${env ? `#code=${encodeURIComponent(env.pair)}` : ""}`, "_blank", "noopener");
  };
  const copyPct = st?.copy.tables ? Math.round((st.copy.done / st.copy.tables) * 100) : 0;
  return (
    <>
      <Line>{t("Your agents keep working while your laptop sleeps: a small server and a free database, on your own accounts. About 15 minutes.")}</Line>
      <Step n={1} title={t("Database")} done={copied}>
        <Row label={<span className="flex items-center gap-2"><Logo name="Supabase" domain="supabase.com" size={24} />{t("Supabase, free")}</span>}
          sub={<span>{t("New project › Connect › Session pooler ·")} <a href="https://supabase.com/dashboard/new" target="_blank" rel="noopener noreferrer" className="text-text-primary underline-offset-2 hover:underline">{t("Open Supabase")}</a></span>} />
        <div className="flex flex-wrap items-center gap-2 pb-3 ps-3 pe-3">
          <input type="password" aria-label={t("Database address")} autoComplete="off" value={db} onChange={(e) => { setDb(e.target.value); setDbOk(false); setDbSay(""); }} placeholder={"postgresql://postgres.…:password@…pooler.supabase.com:5432/postgres"} className={cx(inputCls, "flex-1 basis-72")} />
          <Primary label={t("Check")} busy={busy === "check"} variant="secondary" disabled={!db.trim() || !!busy} onClick={() => void check()} />
          <Primary label={st?.copy.state === "running" ? t("Copying… {copyPct}%", { copyPct }) : copied ? t("Copied") : t("Copy my data there")} disabled={!dbOk || !!busy || st?.copy.state === "running" || copied} onClick={() => void copy()} />
        </div>
        <Status className="ps-3 pb-3 text-body-2-regular text-text-secondary">
          {st?.copy.state === "running" ? t("{value1} · {value2} rows so far", { value1: st.copy.step, value2: st.copy.rows.toLocaleString() }) : copied ? t("Everything from this copy is there ({value1} rows)", { value1: st!.copy.rows.toLocaleString() }) : st?.copy.state === "failed" ? st.copy.error : dbSay}
        </Status>
      </Step>
      <Step n={2} title={t("AI while you're away")}>
        <div role="radiogroup" aria-label={t("AI while you're away")}>
          <Choice on={ai === "key"} onPick={() => { setAi("key"); setEnv(null); }} logo="Anthropic" title={t("An AI key")} tag={msg("Recommended")} sub={t("Anthropic, OpenAI or OpenRouter, added in the settings")} note={t("Pay per use")} />
          <Choice on={ai === "claude"} onPick={() => { setAi("claude"); setEnv(null); }} logo="Claude" title={t("Claude Code, always on")} sub={t("Sign in once with your Claude plan; it keeps going while your laptop sleeps")} note={t("Your plan")} />
        </div>
      </Step>
      <Step n={3} title={t("Where it runs")}>
        <div role="radiogroup" aria-label={t("Where it runs")}>
          {HOSTS.map((x) => (
            <Choice key={x.id} on={host === x.id} onPick={() => setHost(x.id)} domain={x.domain} title={x.name} tag={x.tag} sub={x.steps[0]!.split(" › ")[0]!} note={tx(x.note ?? "")}>
              <ol className="flex list-decimal flex-col gap-1 ps-5 text-body-2-regular text-text-secondary">
                {!REPO && <li>{t("Put your copy of the code on GitHub (Fork on the code's page)")}</li>}
                {x.steps.map((t) => <li key={t}>{tx(t)}</li>)}
              </ol>
              <a href={x.open[1]} target="_blank" rel="noopener noreferrer" className="inline-flex w-fit items-center gap-0.5 text-body-2-medium text-text-primary underline-offset-2 hover:underline">{tx(x.open[0])}<RiArrowRightUpLine className="size-3.5" aria-hidden /></a>
            </Choice>
          ))}
        </div>
      </Step>
      <Step n={4} title={t("Settings for your server")} done={!!env}>
        {!env ? (
          <Row label={t("What your server needs")} sub={copied ? t("Uses your database and this copy's keys, so everything you saved still opens") : t("Do step 1 first, so the server starts with your data")}>
            <Primary label={t("Show the settings")} busy={busy === "env"} variant="secondary" disabled={!!busy} onClick={() => void makeEnv()} />
          </Row>
        ) : (
          <div className="flex flex-col gap-2 pb-3 ps-3 pe-3">
            <pre className="max-h-56 overflow-auto rounded-lg bg-background-primary-default p-3 text-caption-1-regular text-text-primary ring-1 ring-inset ring-border-button-default">{Object.entries(env.env).map(([k, v]) => `${k}=${/SECRET|KEY|PAIR|DATABASE/.test(k) && !v.startsWith("<") && !v.startsWith("postgresql://…") ? `${v.slice(0, 4)}••••` : v}`).join("\n")}</pre>
            <span className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary"><CopyButton text={block} />{t(" Paste these into {value1}. Put your server's address in APP_URL once {value2} gives you one.", { value1: h.name, value2: h.name })}{!env.sameSecrets && t(" New keys: things saved here won't open there.")}</span>
          </div>
        )}
      </Step>
      <Step n={5} title={t("Connect")} done={!!srvOk}>
        <div className="flex flex-wrap items-center gap-2 pb-3 ps-3 pe-3">
          <input aria-label={t("Server address")} type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" value={server} onChange={(e) => { setServer(e.target.value); setSrvOk(null); }} placeholder="https://your-app.up.railway.app" className={cx(inputCls, "flex-1 basis-64")} />
          <Primary label={t("Check")} busy={busy === "ping"} variant="secondary" disabled={!server.trim() || !!busy} onClick={() => void ping()} />
          <Primary label={t("Open it here")} disabled={!srvOk} onClick={open} />
        </div>
        <Status className="ps-3 pb-3 text-body-2-regular text-text-secondary">{srvSay ? `${srvSay}${srvOk && !env ? t(" · you'll need the PAIR_CODE from its settings") : ""}` : ""}</Status>
      </Step>
    </>
  );
}

// ---- Settings › Account (a real company) ---------------------------------------------------------------------------------
/** Who you are, and your phone: a one-time sign-in link as a QR code (15 minutes), once your copy has an address a phone
 *  can reach (Always on). */
export function LiveAccount() {
  const { openSettings } = useFrame();
  const ses = useView("frame.session");
  const me = (ses.data?.summary as { me?: { name?: string; email?: string } } | undefined)?.me;
  // The desktop app's one person has a stand-in address: never shown as their email.
  const email = me?.email && !/@gtm-engineers\.local$/i.test(me.email) ? me.email : "";
  const [name, setName] = useState<string | null>(null); const [say, setSay] = useState("");
  const shown = name ?? me?.name ?? "";
  const changed = name !== null && name.trim() !== (me?.name ?? "") && !!name.trim();
  const saveName = async () => {
    setSay("");
    try { await runAction("frame.saveMe", { name: name!.trim() }); await ses.refetch(); setName(null); setSay(t("Saved")); }
    catch (e) { setSay(e instanceof Error ? e.message : t("Couldn't save · try again")); }
  };
  const [qr, setQr] = useState<{ qr: string; reachable: boolean } | null>(null); const [busy, setBusy] = useState(false);
  const make = async () => { setBusy(true); const j = await (await fetch("/api/b/phone-link", { method: "POST" })).json().catch(() => null); setBusy(false); if (j?.qr) setQr(j); };
  return (
    <>
      <Group>
        <Row label={t("Your name")} sub={say || t("How your agents and your team see you")}>
          <span className="flex items-center gap-2">
            <input aria-label={t("Your name")} value={shown} placeholder={t("Your name")} onChange={(e) => { setName(e.target.value); setSay(""); }} onKeyDown={(e) => { if (e.key === "Enter" && changed) void saveName(); }}
              className="h-9 w-48 rounded-lg bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
            {changed && <Primary label={t("Save name")} onClick={() => void saveName()} />}
          </span>
        </Row>
        <Row label={t("Signed in as")} value={email || t("You, on this computer")} />
        <Row label={t("Language")}><LanguagePicker /></Row>
      </Group>
      <Group title={t("Your phone")}>
        {!qr ? (
          <Row label={t("Use it on your phone")} sub={t("Scan a code with your phone's camera to sign in there")}><Primary label={t("Show the code")} busy={busy} variant="secondary" disabled={busy} onClick={() => void make()} /></Row>
        ) : !qr.reachable ? (
          <Row label={t("Not on your phone yet")} sub={t("GTM Engineers runs on this computer only. Always on lets your phone open it too.")}><Primary label={t("Set up Always on")} variant="secondary" onClick={() => openSettings("alwayson")} /></Row>
        ) : (
          <div className="flex items-center gap-4 p-3">
            {/* eslint-disable-next-line @next/next/no-img-element -- a data image made on our server, nothing to optimise */}
            <img src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(qr.qr)}`} alt={t("Sign-in code for your phone")} className="size-[200px] shrink-0 rounded-lg bg-white p-2" />
            <span className="flex flex-col gap-2 text-body-2-regular text-text-secondary">{t("Point your phone's camera at it and tap the link. Works once, for 15 minutes.")}<Primary label={t("New code")} variant="ghost" onClick={() => void make()} /></span>
          </div>
        )}
      </Group>
      {!("gtmDesktop" in window) && <Group><Row label={t("Sign out of this device")}><Primary label={t("Sign out")} variant="ghost" href="/auth/signout" /></Row></Group>}
    </>
  );
}
