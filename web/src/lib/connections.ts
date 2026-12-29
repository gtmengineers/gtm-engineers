"use client";
// Workspace › Connections: one list of every tool the agents use. Each row reads the state the agent already keeps,
// so connecting here or in an agent's own setup is the same thing:
//   Search: Search Console, Claude, publishing (lib/store.tsx connections)
//   LinkedIn: the founder's profile, the company page, teammates (lib/gtm.tsx social)
//   Newsletter: Mailchimp or Kit (lib/gtm.tsx newsletter.tool)
//   Creatives: the image generator (lib/gtm.tsx creatives.imageGen)
//   Outbound: Slack, sequencers, CRM (pipeline/outbound/settings.ts via /api/outbound/setup)
// Tools no agent stores yet (Analytics, ads, LinkedIn Ads) live in connections.tools. Customers only ever see the
// tool's own name.
import { useEffect, useState } from "react";
import { everyVisible } from "./poll";
import { isLive } from "./mode";
import { act, useStore } from "@/lib/store";
import { gtm, slotLabel, team, useGtm, type Gtm } from "@/lib/gtm";
import { me } from "@/lib/access";
import { useSwipe } from "@/lib/swipe";
import type { State } from "@/lib/types";
import { aiCachedView, aiWriter } from "@/lib/ai-connections";
import { abm, useAbm } from "@/lib/abm";
import { genKeysNow, PROVIDER_NAME, removeGenKeys, useGenKeys, type GenProvider } from "@/lib/ad-pay";
import { DEFAULT_ARTICLE_FOLDER } from "@/lib/article";

export type Group = "Data" | "Publishing" | "Sales" | "AI" | "Alerts" | "Knowledge" | "Saved inspiration";
export const GROUPS: Group[] = ["Data", "Publishing", "Sales", "AI", "Alerts", "Knowledge", "Saved inspiration"];
export type Agent = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm" | "home" | "swipe";
export type Tool = {
  key: string; name: string; logo: string; group: Group; agents: Agent[]; why: string;
  /** Outbound's own key, when Outbound keeps this connection on the server. */
  outbound?: "slack" | "smartlead" | "instantly" | "hubspot" | "salesforce" | "claude";
  /** Opens another page instead of signing in here (a picker that lives with its agent). */
  href?: string;
  /** Import only: no live sign-in, the user brings a file (Instagram's own data download). */
  importOnly?: boolean;
};

export const TOOLS: Tool[] = [
  { key: "search-console", name: "Google Search Console", logo: "Search Console", group: "Data", agents: ["search", "home"], why: "Real searches, clicks and positions" },
  { key: "analytics", name: "Google Analytics", logo: "Google Analytics", group: "Data", agents: ["search", "home"], why: "Visits and sign-ups from each page" },
  // The customer's own API key, pasted on this page (app/connections/bing-key.tsx).
  { key: "bing-webmaster", name: "Bing Webmaster Tools", logo: "Bing", group: "Data", agents: ["search"], why: "Bing searches and clicks, and the sitemaps you gave Bing" },
  { key: "google-ads", name: "Google Ads", logo: "Google Ads", group: "Data", agents: ["home"], why: "Spend, clicks and cost per lead" },
  { key: "meta-ads", name: "Meta Ads", logo: "Meta Ads", group: "Data", agents: ["home"], why: "Spend and results on Facebook and Instagram" },
  { key: "linkedin-ads", name: "LinkedIn Ads", logo: "LinkedIn", group: "Data", agents: ["abm", "home"], why: "Spend and leads from LinkedIn campaigns; ABM runs its tier campaigns here" },
  // ABM: the website tag and the customer's own visitor identification (Snitcher, Dealfront, RB2B…), on
  // Connections › Website (/connections/website).
  { key: "visitor-id", name: "Website visitors", logo: "Website visitors", group: "Data", agents: ["abm"], why: "The website tag and your own visitor identification: which companies visit your site", href: "/connections/website" },
  { key: "linkedin", name: "LinkedIn", logo: "LinkedIn", group: "Publishing", agents: ["social", "home"], why: "Posts and results for you, your team and the company page" },
  { key: "webflow", name: "Webflow", logo: "Webflow", group: "Publishing", agents: ["search"], why: "Publishes approved pages to a collection" },
  { key: "github", name: "GitHub", logo: "GitHub", group: "Publishing", agents: ["search"], why: "A pull request for each approved page" },
  { key: "mailchimp", name: "Mailchimp", logo: "Mailchimp", group: "Publishing", agents: ["newsletter", "home"], why: "Your list, issues and their results" },
  { key: "kit", name: "Kit", logo: "Kit", group: "Publishing", agents: ["newsletter", "home"], why: "Your list, issues and their results" },
  // The same newsletter tools as Newsletter setup (lib/gtm-kit.ts NL_TOOLS).
  { key: "calendly", name: "Calendly", logo: "Calendly", group: "Sales", agents: ["home"], why: "Demos and calls booked" },
  { key: "cal-com", name: "Cal.com", logo: "Cal.com", group: "Sales", agents: ["home"], why: "Demos and calls booked" },
  { key: "instagram-business", name: "Instagram", logo: "Instagram", group: "Publishing", agents: ["social"], why: "Your posts and how they did (Business or Creator accounts)" },
  { key: "beehiiv", name: "beehiiv", logo: "beehiiv", group: "Publishing", agents: ["newsletter", "home"], why: "Your list, issues and their results" },
  { key: "brevo", name: "Brevo", logo: "Brevo", group: "Publishing", agents: ["newsletter", "home"], why: "Your list, issues and their results" },
  { key: "campaign-monitor", name: "Campaign Monitor", logo: "Campaign Monitor", group: "Publishing", agents: ["newsletter", "home"], why: "Your list, issues and their results" },
  { key: "mailerlite", name: "MailerLite", logo: "MailerLite", group: "Publishing", agents: ["newsletter", "home"], why: "Your list and issues; no clicks per link" },
  { key: "substack", name: "Substack", logo: "Substack", group: "Publishing", agents: ["newsletter"], why: "No connection: we give you each issue to paste" },
  // PR & Media: pitches, follow-ups and request answers go from the customer's own mailbox, never ours.
  { key: "gmail", name: "Gmail", logo: "Gmail", group: "Publishing", agents: ["pr"], why: "Sends approved pitches and ABM emails from your own mailbox, and reads journalist request digests" },
  { key: "outlook", name: "Outlook", logo: "Outlook", group: "Publishing", agents: ["pr"], why: "Sends approved pitches and ABM emails from your own mailbox, and reads journalist request digests" },
  { key: "hubspot", name: "HubSpot", logo: "HubSpot", group: "Sales", agents: ["outbound", "abm", "home"], why: "Customers to skip, and deals from replies; ABM reads owners and deals and writes the ABM card", outbound: "hubspot" },
  { key: "zoho-crm", name: "Zoho CRM", logo: "Zoho CRM", group: "Sales", agents: ["outbound", "home"], why: "Accounts and deals, kept up to date" },
  { key: "salesforce", name: "Salesforce", logo: "Salesforce", group: "Sales", agents: ["outbound", "home"], why: "Customers to skip, and deals from replies", outbound: "salesforce" },
  { key: "smartlead", name: "Smartlead", logo: "Smartlead", group: "Sales", agents: ["outbound"], why: "Coming soon for sending: Outbound sends through Instantly for now", outbound: "smartlead" },
  { key: "instantly", name: "Instantly", logo: "Instantly", group: "Sales", agents: ["outbound"], why: "Sends approved messages from your inboxes", outbound: "instantly" },
  { key: "claude", name: "Your AI · Claude or ChatGPT", logo: "Claude", group: "AI", agents: ["search", "social", "newsletter", "outbound", "pr"], why: "Writes everything, on your own plan. Connect one or both", outbound: "claude" },
  { key: "image-gen", name: "Your own image & video key", logo: "fal", group: "AI", agents: ["creatives"], why: "Optional: make pictures and video on your own fal or Higgsfield account instead of the wallet", href: "/creatives/connections#who-pays" },
  { key: "slack", name: "Slack", logo: "Slack", group: "Alerts", agents: ["outbound", "abm", "home"], why: "Alerts for replies, reviews and competitor changes; ABM hand-offs to each rep", outbound: "slack" },
  // Knowledge: Drive folders and files the agents read, added on Company › Knowledge.
  { key: "gdrive", name: "Google Drive", logo: "Google Drive", group: "Knowledge", agents: ["search", "social", "newsletter", "outbound"], why: "Case studies, decks and docs every agent can quote", href: "/company/brain#knowledge" },
  { key: "onedrive", name: "OneDrive and SharePoint", logo: "OneDrive", group: "Knowledge", agents: ["search", "social", "newsletter", "outbound"], why: "Case studies, decks and docs every agent can quote", href: "/company/brain#knowledge" },
  { key: "x", name: "X bookmarks", logo: "X", group: "Saved inspiration", agents: ["swipe"], why: "Your X bookmarks, imported into Swipe files and kept in sync", href: "/swipe?import=x" },
  { key: "instagram", name: "Instagram saved posts", logo: "Instagram", group: "Saved inspiration", agents: ["swipe"], why: "Import from your data download", href: "/swipe?import=instagram", importOnly: true },
];

/** The demo workspace starts with Analytics connected and Google Ads expired, so every state shows. */
const SEED: Record<string, { as: string; at: string; expired?: boolean; lost?: string } | null> = isLive() ? {} : {
  analytics: { as: "ana@fernway.io", at: "2026-09-02" },
  "google-ads": { as: "ana@fernway.io", at: "2026-06-11", expired: true, lost: "2026-10-28" },
};

export type ToolState = Tool & {
  status: "on" | "off" | "attention";
  as?: string; /** Live: more on who it is, in the hover (organizations, sites). */ asHover?: string; since?: string; sync?: string; detail?: string;
};

const fmt = (d?: string) => (d ? new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : undefined);

/** Tools that connect through Composio in live mode (pipeline/connections/tools.ts ROUTES with via "composio"). */
export const COMPOSIO_KEYS = new Set(["search-console", "analytics", "meta-ads", "linkedin", "webflow", "github",
  "mailchimp", "kit", "instagram-business", "calendly", "cal-com", "hubspot", "salesforce", "smartlead", "instantly", "slack", "gdrive", "onedrive"]);
type Live = Record<string, { status: string; by: string; at: string | null; checked: string | null; error?: string | null; account?: { label?: string; hover?: string | null }; people?: { person: string; name: string; status: string }[] }>;
/** CRMs read through Nango: Connections key → warehouse source. */
export const CRM_SOURCES: Record<string, string> = { "zoho-crm": "zoho_crm" };
type Crm = { status: string; enabled: boolean; at: string | null; error: string | null; accounts: number; deals: number; connected: boolean };
const ago = (iso: string | null) => { if (!iso) return ""; const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? "updated just now" : m < 60 ? `updated ${m} min ago` : m < 1440 ? `updated ${Math.round(m / 60)} h ago` : `updated ${fmt(iso)}`; };
const n0 = (n: number) => n.toLocaleString("en-US");

/** Every tool with its state, plus connect/disconnect that write to wherever that agent keeps it. */
export function useConnections() {
  const s = useStore(); const g = useGtm(); const sw = useSwipe(); const ab = useAbm(); useGenKeys();  // re-render when the own keys load or change
  const [ob, setOb] = useState<Record<string, boolean> | null | "offline">(null);
  useEffect(() => {
    let live = true;
    fetch("/api/outbound/setup", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => live && setOb(j.connections ?? {})).catch(() => live && setOb("offline"));
    return () => { live = false; };
  }, []);
  // Live: each tool's status from the server (Composio), refreshed when the page opens.
  const live = isLive();
  const [srv, setSrv] = useState<Live | null>(null);
  const [connectErr, setConnectErr] = useState("");
  const loadSrv = () => fetch("/api/connections", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setSrv(Object.fromEntries((j.connections ?? []).map((c: { key: string }) => [c.key, c]))) ).catch(() => setSrv({}));
  useEffect(() => { if (live) void loadSrv(); }, [live]);
  // ABM's website tag, from the server (live): installed, and when a page last sent a visit.
  const [tag, setTag] = useState<{ installedAt: string | null; lastSeenAt: string | null; lastSeenUrl: string | null } | null>(null);
  useEffect(() => { if (live) void fetch("/api/abm/tag", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setTag(j.tag ?? { installedAt: null, lastSeenAt: null, lastSeenUrl: null })).catch(() => setTag({ installedAt: null, lastSeenAt: null, lastSeenUrl: null })); }, [live]);
  // CRMs through Nango: their state, checked often only while a sign-in is under way (another tab) or a first read runs.
  const [crm, setCrm] = useState<Record<string, Crm> | null>(null);
  const [waitingCrm, setWaitingCrm] = useState<string | null>(null);
  const loadCrm = (waiting = false) => fetch(`/api/connections/crm${waiting ? "?waiting=1" : ""}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setCrm(j.crms ?? {})).catch(() => setCrm((c) => c ?? {}));
  useEffect(() => { if (live) void loadCrm(); }, [live]);
  const firstRead = !!crm && Object.values(crm).some((c) => c.enabled && c.status === "loading_history");
  useEffect(() => {
    if (!live || (!waitingCrm && !firstRead)) return;
    const stopAt = Date.now() + 10 * 60_000;
    return everyVisible(() => { if (waitingCrm && Date.now() > stopAt) { setWaitingCrm(null); return; } void loadCrm(!!waitingCrm); }, waitingCrm ? 4000 : 30_000);
  }, [live, waitingCrm, firstRead]);
  useEffect(() => { if (waitingCrm && crm?.[CRM_SOURCES[waitingCrm]!]?.enabled) setWaitingCrm(null); }, [crm, waitingCrm]);
  const crmAction = (key: string, action: "pause" | "resume" | "disconnect") =>
    fetch("/api/connections/crm", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ source: CRM_SOURCES[key], action }) })
      .then(async (r) => { if (!r.ok) setConnectErr((await r.json().catch(() => ({}))).error ?? "Couldn't do that · try again"); }).catch(() => setConnectErr("Couldn't do that · try again")).finally(() => loadCrm());
  const plays = usePlays();
  const tools = { ...SEED, ...s.connections.tools };
  const who = me(s).email;
  const people = team(g);

  const state = (t: Tool): ToolState => {
    if (live && CRM_SOURCES[t.key]) {
      if (!crm) return { ...t, status: "off", detail: "Checking…" };
      if (waitingCrm === t.key) return { ...t, status: "off", detail: "Finish signing in to Zoho in the other tab…" };
      const c = crm[CRM_SOURCES[t.key]!];
      if (!c || !c.connected) return { ...t, status: "off" };
      const counts = `${n0(c.accounts)} accounts · ${n0(c.deals)} deals`;
      if (!c.enabled) return { ...t, status: "on", as: `Paused · ${counts}`, detail: "paused" };
      if (c.status === "failing" && /signed out|connect it again|not connected/i.test(c.error ?? "")) return { ...t, status: "attention", detail: "Reconnect: signed out · your CRM stopped updating" };
      if (c.status === "failing") return { ...t, status: "on", as: `${counts} · ${c.error ?? "trying again soon"}` };
      if (c.status === "loading_history" || c.status === "new") return { ...t, status: "on", as: `First read · ${counts} so far` };
      return { ...t, status: "on", as: `Reading your CRM · ${counts}`, sync: ago(c.at) || undefined };
    }
    // Bing is a pasted key (provider native), shown from the same /api/connections rows.
    if (live && t.key === "bing-webmaster") {
      if (!srv) return { ...t, status: "off", detail: "Checking…" };
      const c = srv[t.key];
      if (c?.status === "active") return { ...t, status: "on", as: c.account?.label, asHover: c.account?.hover ?? undefined, since: fmt(c.at ?? undefined) };
      if (c?.status === "expired") return { ...t, status: "attention", detail: "Reconnect: Bing refused the key · paste a new one" };
      return { ...t, status: "off", detail: "Paste your API key from Bing Webmaster Tools" };
    }
    // ABM: LinkedIn Ads is our own LinkedIn app; the server says whether an ad account is picked.
    if (live && t.key === "linkedin-ads") {
      if (!srv) return { ...t, status: "off", detail: "Checking…" };
      const c = srv[t.key];
      if (c?.status === "active") return { ...t, status: "on", as: c.account?.label, since: fmt(c.at ?? undefined) };
      if (c?.status === "initiated") return { ...t, status: "attention", since: fmt(c.at ?? undefined), detail: "Pick the ad account ABM may use · ABM › Connections" };
      if (c?.status === "expired") return { ...t, status: "attention", since: fmt(c.at ?? undefined), detail: "Reconnect: LinkedIn signed us out · campaigns stopped updating" };
      return { ...t, status: "off" };
    }
    // Google Ads is our own Google app (provider native): signed in, then the ad accounts picked below the row.
    if (live && t.key === "google-ads") {
      if (!srv) return { ...t, status: "off", detail: "Checking…" };
      const c = srv[t.key];
      if (c?.status === "active") return { ...t, status: "on", as: c.account?.label, asHover: c.account?.hover ?? undefined, since: fmt(c.at ?? undefined) };
      if (c?.status === "expired") return { ...t, status: "attention", since: fmt(c.at ?? undefined), detail: "Reconnect: Google signed us out · numbers stopped updating" };
      return { ...t, status: "off" };
    }
    if (live && COMPOSIO_KEYS.has(t.key)) {
      if (!srv) return { ...t, status: "off", detail: "Checking…" };
      const c = srv[t.key];
      if (!c) return { ...t, status: "off" };
      const since = fmt(c.at ?? undefined);
      // Who it's connected as ("Connected as …"). LinkedIn is one row for everyone ("3 people connected"), each
      // person listed in its own block below the row.
      const lp = t.key === "linkedin" ? c.people ?? [] : null;
      const liOn = lp?.filter((p) => p.status === "active").length ?? 0; const liOut = lp?.filter((p) => p.status !== "active" && p.status !== "initiated" && p.status !== "revoked").length ?? 0;
      const as = lp?.length ? [`${liOn} ${liOn === 1 ? "person" : "people"} connected`, liOut ? `${liOut} signed out` : ""].filter(Boolean).join(" · ") : c.account?.label;
      const asHover = lp?.length ? lp.map((p) => `${p.name || "LinkedIn member"}${p.status === "active" ? "" : " (signed out)"}`).join(", ") : c.account?.hover ?? undefined;
      if (c.status === "active") return { ...t, status: "on", as, asHover, since, sync: c.checked ? `Checked ${fmt(c.checked)}` : undefined };
      if (c.status === "initiated") return { ...t, status: "off", detail: "Sign-in not finished" };
      // our own plain reason when there is one ("LinkedIn stopped accepting this connection on Dec 2",
      // "You didn't finish signing in"); the connector's own words never reach the screen.
      const why = c.error && /^(LinkedIn stopped accepting|You didn't finish signing in)/.test(c.error) ? c.error : null;
      if (why && /didn't finish/.test(why) && c.status !== "active") return { ...t, status: "off", detail: why };
      if (c.status === "expired" || c.status === "failed") return { ...t, status: "attention", since, detail: why ?? `Reconnect: ${c.status === "expired" ? "sign-in expired" : "sign-in failed"} · it stopped updating` };
      return { ...t, status: "off" };
    }
    // PR & Media's live step isn't built yet: no pretend connection in live.
    if (live && (t.key === "gmail" || t.key === "outlook")) return { ...t, status: "off", detail: "Comes with PR & Media" };
    // Live: the tag and the provider are set up on Connections › Website.
    if (live && t.key === "visitor-id") {
      // The tag's real install state: seen on the site, or installed and waiting for a first visit.
      if (!tag) return { ...t, status: "off", detail: "Checking…" };
      if (tag.lastSeenAt) return { ...t, status: "on", as: `Tag seen on your site${tag.lastSeenUrl ? ` · ${tag.lastSeenUrl.replace(/^https?:\/\//, "").slice(0, 40)}` : ""}`, sync: ago(tag.lastSeenAt) || undefined, detail: "Connect your visitor identification on the Website page" };
      if (tag.installedAt) return { ...t, status: "on", as: "Tag installed · no visits seen yet", since: fmt(tag.installedAt) };
      return { ...t, status: "off", detail: "Install the tag, then connect your provider" };
    }
    if (!live && t.key === "visitor-id") { const v = ab.tag.provider; return v ? { ...t, name: v.name, logo: v.name, status: "on", as: `${v.name} · ${v.via === "mcp" ? "MCP" : "API key"}`, since: fmt(v.at) } : { ...t, status: "off", detail: "Snitcher, Dealfront, RB2B, Warmly, HubSpot or your own" }; }
    if (!live && t.key === "linkedin-ads" && ab.settings.linkedin) return { ...t, status: "on", as: ab.settings.linkedin.account, since: fmt(ab.settings.linkedin.at), sync: "Synced 20 min ago" };
    if (live && t.key === "claude") {
      // One row for Claude and ChatGPT, saying which is connected.
      const w = aiWriter(); const v = aiCachedView();
      const on = (p: "claude" | "chatgpt") => v?.[p].status === "connected";
      const both = [on("claude") && "Claude", on("chatgpt") && "ChatGPT"].filter(Boolean).join(" and ");
      const missing = !on("claude") ? "Claude" : !on("chatgpt") ? "ChatGPT" : "";
      if (w === "key" && v?.key) return { ...t, status: "on", as: `${({ anthropic: "Anthropic", openai: "OpenAI", openrouter: "OpenRouter" } as const)[v.key.provider]} API key connected${both ? ` · ${both} signed in too` : ""}`, detail: "Each person connects their own · Settings › Your AI" };
      return w ? { ...t, status: "on", as: `${both || (w === "claude" ? "Claude" : "ChatGPT")} connected${missing ? ` · add ${missing} in Settings › Your AI` : ""}`, detail: "Each person connects their own · Settings › Your AI" } : { ...t, status: "off", detail: "Connect Claude or ChatGPT in Settings › Your AI" };
    }
    const local = tools[t.key];
    const base = { as: local?.as, since: fmt(local?.at) };
    switch (t.key) {
      case "search-console": return s.connections.searchConsole ? { ...t, status: "on", as: base.as ?? who, since: base.since, sync: "Synced 12 min ago" } : { ...t, status: "off" };
      case "github": case "webflow": {
        const p = s.connections.publish;
        return p?.kind === t.key ? { ...t, status: "on", as: t.key === "github" ? p.repo : p.site, since: base.since, detail: "Where approved pages go" } : { ...t, status: "off" };
      }
      case "linkedin": {
        const a = g.social.accounts; const mates = people.filter((p) => p.id !== "profile");
        const on = a.profile.connected || a.page.connected;
        const n = people.filter((p) => p.connected).length;
        const parts = [`${n} ${n === 1 ? "person" : "people"} connected`, a.page.connected && `${a.page.name} page`, mates.some((p) => !p.connected) && `${mates.filter((p) => !p.connected).length} to connect`].filter(Boolean);
        return on || n ? { ...t, status: "on", as: parts.join(" · "), asHover: people.filter((p) => p.connected).map((p) => p.name).join(", "), sync: "Synced 1 h ago" } : { ...t, status: "off" };
      }
      case "mailchimp": case "kit": case "beehiiv": case "brevo": case "campaign-monitor": case "mailerlite": case "substack": {
        const n = g.newsletter.tool;
        return n && n.name === t.name ? { ...t, status: "on", as: `${n.audience} · ${n.count.toLocaleString("en-US")} people`, sync: "Synced 3 h ago" } : { ...t, status: "off" };
      }
      case "image-gen": {
        // The real keys (Creatives › Settings).
        const ks = genKeysNow(); const on = Object.entries(ks?.keys ?? {}) as [GenProvider, { last4: string; at: string }][];
        if (!on.length) return { ...t, status: "off", detail: "fal or Higgsfield · optional, the wallet works without it" };
        const names = on.map(([p]) => PROVIDER_NAME[p]);
        return { ...t, name: names.join(" + "), logo: names[0]!, status: "on", as: `${on.map(([p, k]) => `${PROVIDER_NAME[p]} …${k.last4}`).join(" · ")}${ks?.pay && ks.pay !== "credits" ? " · default" : ""}`, since: fmt(on[0]![1].at) };
      }
      case "gdrive": case "onedrive": {
        const list = (s.knowledge ?? []).filter((k) => k.via === t.key);
        return list.length ? { ...t, status: "on", as: `${list.length} ${list.length === 1 ? "source" : "sources"} on Company › Knowledge` } : { ...t, status: "off", detail: "Add a link on Brand › Knowledge" };
      }
      case "x": {
        const n = sw.items.filter((i) => (i.source as string) === "x").length;
        if (!local) return { ...t, status: "off" };
        return { ...t, status: local.expired ? "attention" : "on", as: local.as, since: base.since, sync: n ? `${n} bookmarks imported · synced daily` : "Synced daily", detail: local.expired ? "X removed access · bookmarks stopped syncing" : undefined };
      }
      case "instagram": {
        const items = sw.items.filter((i) => (i.source as string) === "instagram");
        const at = local?.at ?? (items.length ? new Date(Math.max(...items.map((i) => i.at))).toISOString().slice(0, 10) : undefined);
        return items.length || local ? { ...t, status: "on", as: `Imported ${fmt(at)} · ${(items.length || Number(local?.as?.match(/\d+/)?.[0] ?? 0)).toLocaleString("en-US")} posts` } : { ...t, status: "off", detail: "Not imported" };
      }
      case "claude": {
        // One answer to "is your AI connected": the same flag Home, Settings and every agent read.
        const on = !!s.connections.claude;
        const seats = (s.members ?? []).length || 1;
        return on ? { ...t, status: "on", as: `${who} · 1 of ${seats} seat${seats === 1 ? "" : "s"}` } : { ...t, status: "off" };
      }
    }
    if (t.outbound) {
      if (ob === null) return { ...t, status: "off", detail: "Checking…" };
      const on = ob !== "offline" && !!ob[t.outbound];
      return on ? { ...t, status: "on", as: base.as ?? who, since: base.since, sync: "Synced 5 min ago" } : { ...t, status: "off", detail: ob === "offline" ? "Outbound is offline" : undefined };
    }
    if (!local) return { ...t, status: "off" };
    const by = t.key.startsWith("google") || t.key === "search-console" || t.key === "analytics" ? "Google" : t.key.startsWith("meta") ? "Meta" : t.key.startsWith("linkedin") ? "LinkedIn" : t.name;
    const lost = fmt((local as { lost?: string }).lost);
    return local.expired ? { ...t, status: "attention", as: local.as, since: base.since, detail: `Reconnect: ${by} removed access${lost ? ` on ${lost}` : ""} · numbers stopped updating` } : { ...t, status: "on", as: local.as, since: base.since, sync: "Synced 20 min ago" };
  };

  const setOutbound = (app: string, on: boolean) => {
    setOb((cur) => (cur && cur !== "offline" ? { ...cur, [app]: on } : cur));
    return fetch("/api/outbound/setup", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "connect", app, on }) }).catch(() => {});
  };

  /** Connect (or reconnect) one tool, writing to the agent that owns it. */
  const connect = (t: Tool) => {
    if (live && (t.key === "gmail" || t.key === "outlook" || t.key === "visitor-id")) return;
    if (!live && t.key === "linkedin-ads") { abm.connectLinkedIn(true); return; }
    // LinkedIn Ads is our own LinkedIn app, not Composio: LinkedIn's consent page, then pick the ad account in ABM.
    if (live && t.key === "linkedin-ads") { window.location.assign("/api/abm/linkedin/start"); return; }
    if (live && t.key === "google-ads") { window.location.assign("/api/connections/google-ads/start"); return; }
    if (live && t.key === "claude") { window.location.assign("/settings/your-ai"); return; }
    // CRMs through Nango: its sign-in page opens in a new tab (it doesn't come back here); this row waits for it.
    if (live && CRM_SOURCES[t.key]) {
      setConnectErr("");
      const tab = window.open("about:blank", "_blank");
      return fetch("/api/connections/crm", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ source: CRM_SOURCES[t.key], action: "connect" }) })
        .then(async (r) => { const j = await r.json().catch(() => ({})); if (r.ok && /^https:\/\//.test(j.url ?? "")) { if (tab) tab.location.href = j.url; else window.location.assign(j.url); setWaitingCrm(t.key); } else { tab?.close(); setConnectErr(j.error ?? "Couldn't start connecting · try again"); } })
        .catch(() => { tab?.close(); setConnectErr("Couldn't start connecting · try again"); });
    }
    if (live && COMPOSIO_KEYS.has(t.key)) {
      setConnectErr("");
      return fetch("/api/connections/connect", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ tool: t.key }) })
        .then(async (r) => { const j = await r.json().catch(() => ({})); if (r.ok && /^https:\/\//.test(j.url ?? "")) window.location.assign(j.url); else setConnectErr(j.error ?? "Couldn't start connecting · try again"); })
        .catch(() => setConnectErr("Couldn't start connecting · try again"));
    }
    const at = new Date().toISOString().slice(0, 10);
    switch (t.key) {
      case "search-console": act.connect("searchConsole", true); act.setTool(t.key, { as: who, at }, SEED); return;
      case "github": act.setPublish({ kind: "github", repo: s.connections.publish?.repo ?? "fernway/website", folder: DEFAULT_ARTICLE_FOLDER, branch: "main", merger: "" }); act.setTool(t.key, { as: who, at }, SEED); return;
      case "webflow": act.setPublish({ kind: "webflow", site: s.context?.site ?? "fernway.io", collection: "Blog" }); act.setTool(t.key, { as: who, at }, SEED); return;
      case "linkedin": gtm.connectLinkedIn("profile"); return;
      case "mailchimp": case "kit": case "beehiiv": case "brevo": case "campaign-monitor": case "mailerlite": case "substack": gtm.connectTool(t.name); return;
      case "claude": act.connect("claude", true); void setOutbound("claude", true); return;
    }
    if (t.outbound) { void setOutbound(t.outbound, true); act.setTool(t.key, { as: who, at }, SEED); return; }
    act.setTool(t.key, { as: who, at }, SEED);
  };

  const disconnect = (t: Tool) => {
    if (live && t.key === "claude") { window.location.assign("/settings/your-ai"); return; }
    if (live && CRM_SOURCES[t.key]) return crmAction(t.key, "disconnect");
    if (live && t.key === "bing-webmaster") return fetch("/api/connections/bing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ disconnect: true }) }).then(() => loadSrv()).catch(() => {});
    if (live && t.key === "google-ads") return fetch("/api/connections/google-ads", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ disconnect: true }) }).then(() => loadSrv()).catch(() => {});
    if (live && t.key === "linkedin-ads") return fetch("/api/abm/linkedin", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ disconnect: true }) }).then(() => loadSrv()).catch(() => {});
    if (live && COMPOSIO_KEYS.has(t.key)) {
      return fetch("/api/connections/disconnect", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ tool: t.key }) }).then(() => loadSrv()).catch(() => {});
    }
    switch (t.key) {
      case "search-console": act.connect("searchConsole", false); return;
      case "github": case "webflow": act.setPublish({ kind: "export" }); return;
      case "linkedin": gtm.disconnectLinkedIn("profile"); gtm.disconnectLinkedIn("page"); return;
      case "mailchimp": case "kit": case "beehiiv": case "brevo": case "campaign-monitor": case "mailerlite": case "substack": gtm.disconnectTool(); return;
      case "image-gen": void removeGenKeys(); return;
      case "visitor-id": abm.disconnectProvider(); return;
      case "linkedin-ads": if (!live) { abm.connectLinkedIn(false); return; } break;
      case "claude": act.connect("claude", false); void setOutbound("claude", false); return;
    }
    if (t.outbound) { void setOutbound(t.outbound, false); return; }
    act.setTool(t.key, null, SEED);
  };

  const list = TOOLS.map(state);
  const deps = (key: string) => dependents(key, { s, g, plays, live: Object.fromEntries(list.map((t) => [t.key, t.status === "on"])) });
  return { list, connect, disconnect, crmAction, loading: ob === null, deps, plays, live, connectErr, /** re-read after a pasted key */ reload: loadSrv };
}

// ---- What depends on what ------------------------------------------------------------------------------------------

/** A live Outbound play and the tools it needs: its sequencer, Slack channel and CRM (simple keys, shared with Outbound). */
export type PlayNeeds = { id: string; name: string; needs: string[]; queued: number; nextRun?: string; running: boolean };

/** Live plays with what they send through. Reads the plays list, then each live play's destinations. */
export function usePlays(): PlayNeeds[] | null {
  const [plays, setPlays] = useState<PlayNeeds[] | null>(null);
  useEffect(() => {
    let on = true;
    (async () => {
      try {
        const list: any[] = await fetch("/api/outbound/plays", { cache: "no-store" }).then((r) => (r.ok ? r.json() : []));
        const liveOnes = list.filter((p) => p.status === "live" && !p.finder);
        const out = await Promise.all(liveOnes.map(async (p) => {
          let needs: string[] = Array.isArray(p.needs) ? p.needs : [];
          if (!needs.length) {
            const d = await fetch(`/api/outbound/plays/${p.id}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
            const dest: any[] = d?.play?.live_spec?.destinations ?? d?.play?.spec?.destinations ?? [];
            needs = dest.map((x) => (x.type === "slack" ? "slack" : String(x.config?.app ?? "").toLowerCase())).filter(Boolean);
          }
          return { id: p.id, name: p.name, needs: [...new Set(needs)], queued: Number(p.to_review ?? 0), nextRun: p.next_run_at ?? undefined, running: p.last_run_status === "running" };
        }));
        if (on) setPlays(out);
      } catch { if (on) setPlays([]); }
    })();
    return () => { on = false; };
  }, []);
  return plays;
}

export type Dependents = {
  /** What uses it today, in plain words, grouped by agent: [agent, what]. */
  uses: [Agent, string][];
  /** What it's doing right now. */
  running?: string;
  /** What stops if it's disconnected now. */
  impact: string[];
  /** When it's safe: shown with "Disconnect after current run". */
  safeAfter?: string;
  /** Work in progress that needs it this minute. */
  inUse?: string;
  /** For a tool that isn't connected: what's waiting for it. */
  neededBy: string[];
};

const when = (iso?: string) => (iso ? new Date(iso).toLocaleString("en-US", { weekday: "short", hour: "numeric", minute: "2-digit" }) : undefined);
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Everything that depends on one tool. Pure: give it the stores and the live plays. */
export function dependents(key: string, ctx: { s: State; g: Gtm; plays: PlayNeeds[] | null; live?: Record<string, boolean> }): Dependents {
  const { s, g } = ctx; const plays = ctx.plays ?? [];
  const tiles = s.home?.tiles ?? ["pipeline", "meetings", "conversions", "clicks", "spend", "cpa"];
  const tile = (id: string, label: string): [Agent, string][] => (tiles.includes(id as never) ? [["home", label]] : []);
  const d: Dependents = { uses: [], impact: [], neededBy: [] };
  const using = plays.filter((p) => p.needs.includes(key));
  const nextRun = using.map((p) => p.nextRun).filter(Boolean).sort()[0];
  switch (key) {
    case "search-console":
      d.uses = [...tile("clicks", "Organic clicks"), ["search", "Performance, Content audit, Rank changes"]];
      d.impact = ["Rank and click numbers stop updating"];
      d.neededBy = ["Home organic clicks", "Search & AI performance"];
      break;
    case "bing-webmaster":
      d.uses = [["search", "Bing numbers on Performance · your Bing sitemaps in the content audit and AI readiness"]];
      d.impact = ["Bing numbers stop updating"];
      break;
    case "analytics":
      d.uses = [...tile("conversions", "Conversions"), ["search", "Which pages bring sign-ups"]];
      d.impact = ["Conversions stop updating"];
      d.neededBy = ["Home conversions"];
      break;
    case "google-ads": case "meta-ads": case "linkedin-ads": {
      const name = key === "google-ads" ? "Google" : key === "meta-ads" ? "Meta" : "LinkedIn";
      d.uses = [...(key !== "linkedin-ads" ? [...tile("spend", "Ad spend"), ...tile("cpa", "Cost per conversion")] : []), ["creatives", `Which ${name} ads win, for new variants`]];
      d.impact = [`${name} ad numbers stop updating`];
      if (key === "linkedin-ads") { d.uses.push(["abm", "Tier campaigns, company targeting and results per company"]); d.impact.push("ABM campaigns can't launch"); }
      d.neededBy = key === "linkedin-ads" ? ["Creatives ad results", "ABM ads"] : ["Home ad spend and cost per conversion"];
      break;
    }
    case "linkedin": {
      const sched = g.social.posts.filter((p) => p.state === "scheduled").sort((a, b) => String(a.slot).localeCompare(String(b.slot)));
      const people = team(g).filter((p) => p.connected).length;
      d.uses = [["social", `Posting for ${plural(people, "person", "people")}${g.social.accounts.page.connected ? " and the company page" : ""} · Analytics · Engage`], ...tile("reach", "LinkedIn reach")];
      if (sched.length) { d.running = `${plural(sched.length, "post")} scheduled · next ${slotLabel(sched[0]!.slot)}`; d.impact.push(`${plural(sched.length, "scheduled post")} won't go out`); d.safeAfter = `after the ${slotLabel(sched[0]!.slot)} post goes out`; }
      d.impact.push("Post results stop updating");
      d.neededBy = ["LinkedIn posting", "LinkedIn analytics"];
      break;
    }
    case "webflow": case "github": {
      const waiting = s.pages.filter((p) => p.state === "approved").length; const pr = s.pages.filter((p) => p.state === "pr").length;
      d.uses = [["search", "Publishes approved pages"]];
      if (pr) d.inUse = `${plural(pr, "pull request")} open`;
      if (waiting) d.impact.push(`${plural(waiting, "approved page")} will wait to publish`);
      d.impact.push("New pages export as files instead");
      d.neededBy = ["Publishing approved pages"];
      break;
    }
    case "mailchimp": case "kit": case "beehiiv": case "brevo": case "campaign-monitor": case "mailerlite": case "substack": {
      const next = g.newsletter.issues.filter((i) => i.state === "scheduled").sort((a, b) => a.sendAt.localeCompare(b.sendAt))[0];
      d.uses = [["newsletter", "Your list, sending and results"], ...tile("nlclicks", "Newsletter click rate")];
      const mine = !!g.newsletter.tool && g.newsletter.tool.name.toLowerCase().replace(/ /g, "-") === key;
      if (next && mine) { d.running = `Issue #${next.no} scheduled · ${when(next.sendAt)}`; d.impact.push(`Issue #${next.no} won't send`); d.safeAfter = `after issue #${next.no} sends, ${when(next.sendAt)}`; }
      d.impact.push("Issue results stop updating");
      // Only one newsletter tool sends: the others are not "needed" once one is connected.
      if (!g.newsletter.tool) d.neededBy = ["Newsletter sending"];
      break;
    }
    case "visitor-id": {
      d.uses = [["abm", "Companies visiting your site · account scores and plays"]];
      d.impact = ["Visits stop counting toward account scores", "Visit-based plays stop"];
      d.neededBy = ["ABM signals"];
      break;
    }
    case "gmail": case "outlook": {
      d.uses = [["pr", "Sends approved pitches, the one follow-up and request answers · reads request digests"], ["abm", "Sends approved ABM emails"]];
      d.impact = ["Approved pitches wait until a mailbox is connected", "Requests stop arriving"];
      d.neededBy = ["PR & Media sending", "ABM emails"];
      break;
    }
    case "hubspot": case "salesforce": {
      const goal = s.home?.goal === "meetings" ? "Home meetings goal" : "Home pipeline goal";
      d.uses = [["home", `${goal.replace("Home ", "")}, Pipeline and Meetings`], ["outbound", "Skips your customers · deals from replies"]];
      for (const p of using) d.uses.push(["outbound", `${p.name} adds leads to it`]);
      d.impact = ["The goal bar and pipeline numbers stop", "Outbound can't check who's already a customer"];
      d.neededBy = [goal, ...(using.length ? [plural(using.length, "Outbound play")] : [])];
      break;
    }
    case "zoho-crm": {
      d.uses = [["home", "Your accounts and deals, kept up to date"], ["outbound", "Who's already a customer, and where deals came from"]];
      d.impact = ["Accounts and deals stop updating (what was read stays)"];
      break;
    }
    case "smartlead": case "instantly": {
      const queued = using.reduce((a, p) => a + p.queued, 0);
      d.uses = using.length ? [["outbound", `${plural(using.length, "live play")} send through it (${using.map((p) => p.name).join(", ")})`]] : [];
      if (using.length) {
        d.running = [using.some((p) => p.running) ? "A play is sending now" : null, nextRun ? `next send ${when(nextRun)}` : null].filter(Boolean).join(" · ") || undefined;
        d.impact.push(`Pauses ${plural(using.length, "play")}`);
        if (queued) d.impact.push(`stops ${plural(queued, "queued message")}`);
        d.safeAfter = "today's sends finish at 17:00";
      }
      d.neededBy = using.length ? [plural(using.length, "Outbound play")] : [];
      break;
    }
    case "slack":
      d.uses = using.length ? [["outbound", `Alerts for ${plural(using.length, "play")} (${using.map((p) => p.name).join(", ")})`]] : [];
      if (using.length) d.impact.push(`Alerts for ${plural(using.length, "play")} stop`);
      d.neededBy = using.length ? [`Alerts for ${plural(using.length, "play")}`] : [];
      break;
    case "claude": {
      const pages = s.pages.filter((p) => p.state === "writing" || p.state === "researching").length;
      const posts = g.social.posts.filter((p) => p.state === "writing").length;
      const issues = g.newsletter.issues.filter((i) => i.state === "writing").length;
      const n = pages + posts + issues;
      d.uses = [["search", "Writes pages"], ["social", "Writes posts and replies"], ["newsletter", "Writes issues"], ["outbound", "Writes first lines"], ["pr", "Writes pitches"]];
      if (n) { d.inUse = `In use: ${plural(n, "draft")} being written`; d.safeAfter = "the drafts being written finish"; }
      d.impact = ["Nothing new gets written until a Claude is connected"];
      d.neededBy = ["Every draft"];
      break;
    }
    case "image-gen": {
      const sets = g.creatives.campaigns.length;
      d.uses = [["creatives", `Make an ad, Creative sets${sets ? ` (${sets})` : ""}, Talking-head video`], ["social", "Infographics"]];
      d.impact = ["Pictures and video go back to the wallet · everything made stays"];
      d.neededBy = [];
      break;
    }
    case "x":
      d.uses = [["swipe", "Imports your X bookmarks daily"]];
      d.impact = ["The daily import stops · bookmarks already saved stay"];
      break;
    case "instagram":
      d.uses = [["swipe", "Saved posts you imported"]];
      d.impact = ["Imported posts stay in Swipe files"];
      break;
  }
  // Only flag "needed" when something is actually waiting: not when an alternative already covers it.
  const live = ctx.live ?? {};
  const covered = (alts: string[]) => alts.some((a) => a !== key && live[a]);
  if (["mailchimp", "kit"].includes(key) && covered(["mailchimp", "kit"])) d.neededBy = [];
  if (["hubspot", "salesforce", "zoho-crm"].includes(key) && covered(["hubspot", "salesforce", "zoho-crm"])) d.neededBy = d.neededBy.filter((n) => /play/.test(n));
  if (["webflow", "github"].includes(key)) d.neededBy = !covered(["webflow", "github"]) && s.pages.some((p) => p.state === "approved") ? d.neededBy : [];
  if (["google-ads", "meta-ads"].includes(key) && covered(["google-ads", "meta-ads"])) d.neededBy = [];
  if (key === "linkedin-ads") d.neededBy = [];
  if (key === "smartlead" || key === "instantly") { if (covered(["smartlead", "instantly"]) && !using.length) d.neededBy = []; }
  return d;
}
