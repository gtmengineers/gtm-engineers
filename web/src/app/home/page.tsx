"use client";
// Home: period · Waiting for you · goal bar (pipeline or meetings this quarter) · six numbers, each against the last
// period with the one agent action that moves it · What changed · Agents. Numbers only show for connected tools; the
// rest fold into one line.
import { AgentHomeHead, StartCards, type StartCard } from "@/components/agent-home";
import { TurnList } from "@/components/turn-list";
import { SetupChecklist, SetupLine, SetupPill, useSetup } from "@/components/home-setup";
import { isLive } from "@/lib/mode";
import { AgentMark } from "@/components/agent-mark";
import { useLocked } from "@/components/credits";
import { turnCounts, useYourTurn } from "@/lib/your-turn";
import Link from "next/link";
import { useEffect, useState } from "react";
import { Shell, today } from "@/components/shell";
import { Icon } from "@/components/icons";
import { AGENT_LOOK, Glyph, List, Row, Section } from "@/components/ui";
import { useSummary } from "@/components/outbound-pages";
import { useWatch } from "@/components/watch";
import { Delta, Favicon, Spark } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { act, useStore } from "@/lib/store";
import { nameOf } from "@/lib/competitors";
import { timeAgo } from "@/lib/watch";
import { can } from "@/lib/access";
import { useGtm } from "@/lib/gtm";
import { usePr } from "@/lib/pr";
import { useAbm } from "@/lib/abm";
import { useAbmFlow } from "@/lib/abm-flow-store";
import { useConnections } from "@/lib/connections";
import { pullSiteChanges } from "@/lib/site-read-client";
import { HOME_QUARTER, homeNumbers } from "@/lib/demo-lazy";
import type { HomeTile } from "@/lib/types";
import { homeRange, liveTile, type LiveTile } from "@/lib/home-live";
import { money as resultsMoney, type ResultsData } from "@/lib/results";

type TileDef = { id: HomeTile; label: string; tools: string[]; from: string; fmt: (n: number) => string; better: "up" | "down" | "neutral"; action: [string, string]; agent: keyof typeof AGENT_LOOK; note?: (n: number) => string; hint: string };

const money = (n: number) => (n >= 10000 ? `$${(n / 1000).toFixed(n >= 100000 ? 0 : 1)}k` : `$${n.toLocaleString("en-US")}`);
const num = (n: number) => n.toLocaleString("en-US");
const TILES: TileDef[] = [
  { id: "pipeline", label: "Pipeline created", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: money, better: "up", action: ["Find more accounts", "/outbound/find"], agent: "outbound", hint: "New deals created in your CRM this period" },
  { id: "meetings", label: "Meetings booked", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: num, better: "up", action: ["Review play copy", "/outbound/plays"], agent: "outbound", hint: "First meetings logged in your CRM" },
  { id: "conversions", label: "Conversions", tools: ["analytics"], from: "Google Analytics", fmt: num, better: "up", action: ["Fix top landing page", "/audit"], agent: "search", hint: "Demo requests and sign-ups (your key events)" },
  { id: "clicks", label: "Organic clicks", tools: ["search-console"], from: "Search Console", fmt: num, better: "up", action: ["Refresh decaying pages", "/recommendations"], agent: "search", hint: "Clicks from Google search" },
  { id: "spend", label: "Ad spend", tools: ["google-ads", "meta-ads", "linkedin-ads"], from: "Meta Ads", fmt: money, better: "neutral", action: ["Make new ad variants", "/creatives/sets?new=1"], agent: "creatives", note: () => `of ${money(HOME_QUARTER.budget)} budget`, hint: "Google Ads and Meta Ads together" },
  { id: "cpa", label: "Cost per conversion", tools: ["google-ads", "meta-ads", "linkedin-ads"], from: "Meta Ads", fmt: (n) => `$${n}`, better: "down", action: ["Make new ad variants", "/creatives/sets?new=1"], agent: "creatives", note: () => `target $${HOME_QUARTER.targetCpa}`, hint: "Ad spend divided by conversions from ads" },
  { id: "reach", label: "LinkedIn reach", tools: ["linkedin"], from: "LinkedIn", fmt: num, better: "up", action: ["Write this week's posts", "/social/write"], agent: "social", hint: "Impressions across your team's posts" },
  { id: "nlclicks", label: "Newsletter click rate", tools: ["mailchimp", "kit"], from: "Mailchimp", fmt: (n) => `${n}%`, better: "up", action: ["Review next issue", "/newsletter"], agent: "newsletter", hint: "Clicks per delivered email" },
  { id: "replies", label: "Positive reply rate", tools: ["smartlead", "instantly"], from: "Smartlead", fmt: (n) => `${n}%`, better: "up", action: ["Review play copy", "/outbound/plays"], agent: "outbound", hint: "Interested replies per message sent" },
  // Everything else the connected tools give: pick any of them in Edit numbers.
  { id: "won", label: "Revenue won", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: money, better: "up", action: ["Find more accounts", "/outbound/find"], agent: "outbound", hint: "Closed-won deals this period" },
  { id: "newdeals", label: "New deals", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: num, better: "up", action: ["Find more accounts", "/outbound/find"], agent: "outbound", hint: "Deals created in your CRM" },
  { id: "winrate", label: "Win rate", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: (n) => `${n}%`, better: "up", action: ["Review play copy", "/outbound/plays"], agent: "outbound", hint: "Won deals out of closed deals" },
  { id: "dealsize", label: "Average deal size", tools: ["hubspot", "salesforce", "zoho-crm"], from: "HubSpot", fmt: money, better: "up", action: ["Find target accounts", "/outbound/find/companies"], agent: "outbound", hint: "Average amount of won deals" },
  { id: "sessions", label: "Website sessions", tools: ["analytics"], from: "Google Analytics", fmt: num, better: "up", action: ["Plan new pages", "/recommendations"], agent: "search", hint: "Visits to your website" },
  { id: "visitors", label: "Website visitors", tools: ["analytics"], from: "Google Analytics", fmt: num, better: "up", action: ["Plan new pages", "/recommendations"], agent: "search", hint: "People who visited your website" },
  { id: "convrate", label: "Conversion rate", tools: ["analytics"], from: "Google Analytics", fmt: (n) => `${n}%`, better: "up", action: ["Fix top landing page", "/audit"], agent: "search", hint: "Conversions per session" },
  { id: "impressions", label: "Search impressions", tools: ["search-console"], from: "Search Console", fmt: num, better: "up", action: ["Plan new pages", "/recommendations"], agent: "search", hint: "Times your pages showed in Google" },
  { id: "ctr", label: "Search CTR", tools: ["search-console"], from: "Search Console", fmt: (n) => `${n}%`, better: "up", action: ["Rewrite titles", "/audit"], agent: "search", hint: "Clicks per impression in Google" },
  { id: "position", label: "Average position", tools: ["search-console"], from: "Search Console", fmt: (n) => `${n}`, better: "down", action: ["Refresh decaying pages", "/recommendations"], agent: "search", hint: "Your average rank in Google" },
  { id: "adclicks", label: "Ad clicks", tools: ["google-ads", "meta-ads", "linkedin-ads"], from: "Meta Ads", fmt: num, better: "up", action: ["Make new ad variants", "/creatives/sets?new=1"], agent: "creatives", hint: "Clicks on your ads" },
  { id: "roas", label: "Return on ad spend", tools: ["google-ads", "meta-ads", "linkedin-ads"], from: "Meta Ads", fmt: (n) => `${n}x`, better: "up", action: ["Make new ad variants", "/creatives/sets?new=1"], agent: "creatives", hint: "Revenue per dollar spent on ads" },
  { id: "liengage", label: "LinkedIn engagement rate", tools: ["linkedin"], from: "LinkedIn", fmt: (n) => `${n}%`, better: "up", action: ["Write this week's posts", "/social/write"], agent: "social", hint: "Reactions, comments and shares per impression" },
  { id: "followers", label: "LinkedIn followers", tools: ["linkedin"], from: "LinkedIn", fmt: num, better: "up", action: ["Write this week's posts", "/social/write"], agent: "social", hint: "Followers of your company page" },
  { id: "subscribers", label: "Newsletter subscribers", tools: ["mailchimp", "kit"], from: "Mailchimp", fmt: num, better: "up", action: ["Review next issue", "/newsletter"], agent: "newsletter", hint: "People on your list" },
  { id: "nlopen", label: "Newsletter open rate", tools: ["mailchimp", "kit"], from: "Mailchimp", fmt: (n) => `${n}%`, better: "up", action: ["Review next issue", "/newsletter"], agent: "newsletter", hint: "Opens per delivered email" },
  { id: "sent", label: "Emails sent", tools: ["smartlead", "instantly"], from: "Smartlead", fmt: num, better: "neutral", action: ["Launch an outbound play", "/outbound/plays"], agent: "outbound", hint: "Cold emails sent" },
  { id: "replyrate", label: "Reply rate", tools: ["smartlead", "instantly"], from: "Smartlead", fmt: (n) => `${n}%`, better: "up", action: ["Review play copy", "/outbound/plays"], agent: "outbound", hint: "Replies per email sent" },
  { id: "bounce", label: "Bounce rate", tools: ["smartlead", "instantly"], from: "Smartlead", fmt: (n) => `${n}%`, better: "down", action: ["Check emails before sending", "/outbound/plays"], agent: "outbound", hint: "Emails that didn't arrive" },
  { id: "visitorcos", label: "Companies on your website", tools: ["visitor-id"], from: "Website tag", fmt: num, better: "up", action: ["Reach out to them", "/outbound"], agent: "outbound", hint: "Companies the website tag recognized" },
];
/** Edit numbers groups them by where they come from. */
const GROUPS: [string, string[]][] = [["CRM", ["hubspot", "salesforce", "zoho-crm"]], ["Website", ["analytics", "visitor-id"]], ["Google search", ["search-console"]], ["Ads", ["google-ads", "meta-ads", "linkedin-ads"]], ["LinkedIn", ["linkedin"]], ["Newsletter", ["mailchimp", "kit"]], ["Cold email", ["smartlead", "instantly"]]];
/** Ways to start, one per picked agent (pictures from the agents' own start cards). */
const HOME_START: (StartCard & { agent: string })[] = [
  { agent: "search", href: "/content", icon: "pen", label: "Plan a page", line: "Search & AI · your AI writes it", img: "/cards/se-plan.jpg", cta: "Plan a page" },
  { agent: "social", href: "/social/write", icon: "pen", label: "Write a post", line: "LinkedIn · in your voice", img: "/cards/li-write.jpg", cta: "Write a post" },
  { agent: "newsletter", href: "/newsletter", icon: "mail", label: "Plan an issue", line: "Newsletter", img: "/cards/nl-plan.jpg", cta: "Plan an issue" },
  { agent: "outbound", href: "/outbound", icon: "send", label: "Find leads", line: "Outbound · accounts that fit", img: "/cards/ob-leads.jpg", cta: "Find leads" },
  { agent: "creatives", href: "/creatives/sets?new=1", icon: "image", label: "Make a creative set", line: "Creatives · on your brand", img: "/cards/cr-ad.jpg", cta: "Make a set" },
  { agent: "abm", href: "/abm", icon: "target", label: "Work your accounts", line: "ABM", img: "/cards/abm-accounts.jpg", cta: "Open ABM" },
  { agent: "pr", href: "/pr/angles", icon: "mic", label: "Find a story angle", line: "PR & Media", img: "/cards/pr-pitch.jpg", cta: "See angles" },
];
const DEFAULT: HomeTile[] = ["pipeline", "meetings", "conversions", "clicks", "spend", "cpa"];
const TOOL_NAME: Record<string, string> = { hubspot: "HubSpot", salesforce: "Salesforce", "zoho-crm": "Zoho CRM", analytics: "Google Analytics", "search-console": "Search Console", "google-ads": "Google Ads", "meta-ads": "Meta Ads", "linkedin-ads": "LinkedIn Ads", linkedin: "LinkedIn", mailchimp: "Mailchimp", kit: "Kit", smartlead: "Smartlead", instantly: "Instantly", "visitor-id": "Website tag" };

export default function Home() {
  const s = useStore(); useGtm(); const locked = useLocked(); usePr(); useAbm(); useAbmFlow(); const { s: ob } = useSummary(30_000); const w = useWatch(); const c = useConnections();
  const [editing, setEditing] = useState(false); const setup = useSetup(); const [setupOpen, setSetupOpen] = useState(false);
  const prefs = s.home ?? {}; const range = prefs.range ?? 28;
  const tiles = (prefs.tiles ?? DEFAULT).map((id) => TILES.find((t) => t.id === id)!).filter(Boolean);
  const nums: ReturnType<typeof homeNumbers> = isLive() ? {} : homeNumbers(range);   // the demo's numbers; live reads the warehouse below
  // Live (fixes 47–48): the warehouse numbers Results reads, for the picked 7 / 28 / 90 days.
  const [wh, setWh] = useState<ResultsData | null>(null);
  useEffect(() => {
    if (!isLive()) return; let on = true; setWh(null);
    fetch(`/api/results?range=${homeRange(range)}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { if (on && j?.data) setWh(j.data); }).catch(() => {});
    return () => { on = false; };
  }, [range]);

  // Which tools count as live: the real state, or the demo's preview of none / partial / full.
  const status = Object.fromEntries(c.list.map((t) => [t.key, t.status]));
  // The demo opens with everything connected so every number shows; "As connected" previews the real mix.
  // Live mode: only real connections count, and there are no previews.
  const live = (key: string) => (isLive() ? status[key] === "on" : prefs.preview === "partial" ? status[key] === "on" : prefs.preview !== "none");
  const liveFrom = (t: TileDef) => t.tools.filter(live);

  const shown = tiles.filter((t) => liveFrom(t).length);
  const none = shown.length === 0;
  const picked = (s.onboard?.agents ?? []).filter((a) => !locked.has(a as never)) as string[];
  // Older workspaces have no saved pick: fall back to every agent they can use, so this never shows empty.
  const startAll = HOME_START.filter((x) => !locked.has(x.agent as never));
  // Only the agents picked in setup (Creatives; PR & Media though not picked").
  const start = startAll.filter((x) => !picked.length || picked.includes(x.agent)).map(({ agent: _a, ...x }) => x);

  return (
    <Shell>
      <AgentHomeHead agent="home" name="Home" extra={`${s.context?.company ?? (isLive() ? "Your workspace" : "Fernway")} · ${today(s).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })}`}
        actions={<>{!setup.needDone && <SetupPill open={setupOpen} onClick={() => setSetupOpen(!setupOpen)} />}<div className="chips" title="Compared with the period before">{([7, 28, 90] as const).map((r) => <button key={r} className={range === r ? "on" : ""} onClick={() => act.setHome({ range: r })}>{r} days</button>)}</div></>} />

      {/* The picture cards stay, smaller, in one row, with "Your turn" right under them, so both are on the first
         screen. Setup is a small pill in the header (needed steps only); it opens the checklist. */}
      {!setup.needDone && setupOpen && <div className="ah-setpop"><SetupChecklist /></div>}
      {setup.needDone && <SetupLine />}
      {start.length > 0 && <StartCards items={start} />}
      <TurnList max={5} />

      {none ? null : <>
        <Section title="Numbers" action={<span className="row" style={{ gap: 12 }}><span className="small dim" title={isLive() ? "From your connected tools, refreshed every day" : undefined}>{`vs previous ${range} days`}</span>{!editing && <button className="btn ghost small" onClick={() => setEditing(true)}>Edit numbers</button>}</span>}>
          {editing && <TilePicker chosen={tiles.map((t) => t.id)} live={(t) => liveFrom(t).length > 0} done={() => setEditing(false)} />}
          <div className="hmtiles">{shown.map((t) => (isLive() ? <LiveTileView key={t.id} t={t} x={liveTile(t.id, wh)} from={liveFrom(t)} /> :<Tile key={t.id} t={t} n={nums[t.id]!} from={liveFrom(t)} />))}</div>
        </Section>
      </>}

      {/* Website and competitor changes show even before any data tool is connected; tool lines only when live. */}
      <Changed live={live} w={w} />

      <Agents ob={ob} />
    </Shell>
  );
}

/** Live: the warehouse number (fix 47), or "–" with why (not synced yet, first sync running, failing, not read here). */
function LiveTileView({ t, x, from }: { t: TileDef; x: LiveTile; from: string[] }) {
  if (x.state === "ok") {
    const cur = x.n.currency;
    // Dollars keep Home's short form ($48.2k); other currencies show their own sign.
    const fmt = cur && cur !== "USD" ? (v: number) => resultsMoney(v, cur) : t.fmt;
    return <Tile t={{ ...t, fmt, note: undefined }} n={x.n} from={from} />;
  }
  return (
    <div className="hmtile" title={t.hint}>
      <span className="hmlabel">{t.label}<span className="hmsrc" title={`From ${from.map((k) => TOOL_NAME[k]).join(" and ")}`}>{from.map((k) => <ToolLogo key={k} name={TOOL_NAME[k]!} size={14} />)}</span></span>
      <span className="hmvalue dim">–</span>
      {x.href ? <Link className={`hmline small ${x.state === "failing" ? "errtext" : "dim"}`} href={x.href}>{x.why}</Link> : <span className="hmline small dim">{x.why}</span>}
    </div>
  );
}

function Tile({ t, n, from }: { t: TileDef; n: { now: number; prev: number | null; series: number[] }; from: string[] }) {
  const pct = n.prev ? Math.round(((n.now - n.prev) / n.prev) * 100) : 0;
  const L = AGENT_LOOK[t.agent]!;
  return (
    <div className="hmtile" title={t.hint}>
      <span className="hmlabel">{t.label}<span className="hmsrc" title={`From ${from.map((k) => TOOL_NAME[k]).join(" and ")}`}>{from.map((k) => <ToolLogo key={k} name={TOOL_NAME[k]!} size={14} />)}</span></span>
      <span className="hmvalue">{t.fmt(n.now)}</span>
      <span className="hmline">{n.prev === null ? <span className="dim">No earlier period to compare</span> : <>{t.better === "neutral" ? <span className="delta" title="Spend is neither good nor bad on its own">{pct > 0 ? "+" : ""}{pct}%</span> : <Delta n={pct} pct better={t.better} signed={t.better === "down"} />}<span className="dim">{t.note ? t.note(n.now) : `was ${t.fmt(n.prev)}`}</span></>}<span className="grow" />{n.series.length >= 2 && <Spark data={n.series} w={72} h={20} tone="var(--n400)" />}</span>
      <a className="hmact" href={t.action[1]}><Glyph icon={L.icon} tint={L.tint} size={18} />{t.action[0]}</a>
    </div>
  );
}

/** Up to three things that moved, each with the fix. Only from connected tools; competitor moves from monitoring. */
function Changed({ live, w }: { live: (k: string) => boolean; w: ReturnType<typeof useWatch> }) {
  const s = useStore();
  // Changes the weekly website re-read found while you were away: pulled once, applied to the Brain.
  useEffect(() => { void pullSiteChanges(); }, []);
  const lines: { icon: React.ReactNode; text: string; meta: string; fix: string; href: string }[] = [];
  const sc = s.siteChanges?.[0];
  if (sc) lines.push({ icon: <Favicon domain={sc.domain} size={18} />, text: `Your website changed · ${sc.pages.length} page${sc.pages.length === 1 ? "" : "s"}`, meta: `${sc.pages.slice(0, 2).map((u) => u.replace(/^https?:\/\/[^/]+/, "") || "/").join(", ")} · ${sc.facts.length} new fact${sc.facts.length === 1 ? "" : "s"} in Company › Knowledge`, fix: "See in Knowledge", href: "/company/brain" });
  if (live("search-console") && !isLive()) lines.push({ icon: <ToolLogo name="Search Console" size={18} />, text: "Clicks to /features/renewals down 18%", meta: "Search Console · position 6 → 9", fix: "Refresh page", href: "/audit" });
  if ((live("meta-ads") || live("google-ads")) && !isLive()) lines.push({ icon: <ToolLogo name="Meta Ads" size={18} />, text: "Meta cost per conversion up 30%", meta: "Meta Ads · the 'Renewals' ad set", fix: "Make new ad variants", href: "/creatives/sets?new=1" });
  const ch = w.changes.filter((x) => x.worth)[0] ?? w.changes[0];
  if (ch) lines.push({ icon: <Favicon domain={ch.domain} size={18} />, text: ch.text, meta: `${nameOf(ch.domain)} · ${ch.source} · ${timeAgo(ch.at, w.now)}`, fix: "See change", href: `/competitors/${ch.domain}?tab=changes` });
  if (!lines.length) return null;
  return <Section title="What changed"><List>{lines.slice(0, 3).map((l) => <Row key={l.text} href={l.href}  icon={<span className="hmicon">{l.icon}</span>} title={l.text} meta={l.meta} right={<a className="btn small" href={l.href} onClick={(e) => e.stopPropagation()}>{l.fix}</a>} />)}</List></Section>;
}

/** One compact tile per agent: running, waiting on you, or not set up. */
function Agents({ ob }: { ob: ReturnType<typeof useSummary>["s"] }) {
  const s = useStore(); const g = useGtm(); const by = turnCounts(useYourTurn()).by; const locked = useLocked(); const abmf = useAbmFlow();
  // Live PR: its own setup's next step (What you sell, topics, press desk), the same words as PR's Overview.
  const [prNext, setPrNext] = useState<string | null>(null); const prLocked = locked.has("pr");
  useEffect(() => {
    if (!isLive() || prLocked) return;
    fetch("/api/pr/overview", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { const n = (j?.setup ?? []).find((x: { done: boolean }) => !x.done) as { label: string } | undefined; setPrNext(n && !(j?.topics ?? []).length ? `Set up: ${n.label}` : null); }).catch(() => {});
  }, [prLocked]);
  const setUp: Record<string, boolean> = { search: true, social: g.social.setup === "done", newsletter: g.newsletter.setup === "done", outbound: !!ob?.setup?.done, creatives: true, pr: true, abm: !isLive() };  // Creatives and PR have no setup step: they work from the site on day one
  // Agents picked and answered in onboarding count as set up: their first plan is waiting, not a setup screen.
  const picked = new Set(s.onboard?.agents ?? []);
  for (const id of picked) setUp[id] = true;
  // One status rule: LinkedIn and the Newsletter are set up when their own setup says so, as on their pages.
  setUp.social = g.social.setup === "done"; setUp.newsletter = g.newsletter.setup === "done";
  // Outbound and ABM have their own setup: "Running" only once it's done.
  setUp.outbound = !!ob?.setup?.done; setUp.abm = abmf.setup.done;
  const href: Record<string, string> = { search: "/search", social: "/social", newsletter: "/newsletter", outbound: "/outbound", creatives: "/creatives", pr: "/pr", abm: "/abm" };
  return (
    <Section title="Agents">
      <div className="hmagents">{(["search", "social", "newsletter", "outbound", "abm", "creatives", "pr"] as const).filter((id) => can(s, id, "view") && (!picked.size || picked.has(id))).map((id) => {
        const L = AGENT_LOOK[id]!; const n = by[id] ?? 0;   // the same count as the sidebar badge
        // Live: an agent is only running once what it needs is connected; otherwise say what to connect.
        const needs: Record<string, string | null> = isLive() ? {
          search: s.connections.claude ? null : "Connect your AI",
          social: g.social.accounts.profile.connected || g.social.accounts.page.connected ? (s.connections.claude ? null : "Connect your AI") : "Connect LinkedIn",
          newsletter: g.newsletter.tool ? (s.connections.claude ? null : "Connect your AI") : "Connect Mailchimp or Kit",
          outbound: null,
          creatives: null,  // credits always work; the customer's own key is optional
          pr: prNext,
          abm: null,
        } : {};
        const st = !setUp[id] ? ["mute", "Not set up"] : needs[id] ? ["mute", needs[id]!] : n ? ["warn", `${n} waiting on you`] : ["good", "Running"];
        if (locked.has(id)) return <a key={id} className="hmagent" href={href[id]} title="Ask your GTM Engineers contact to unlock it"><AgentMark agent={L.mark} size={28} muted /><span className="col" style={{ minWidth: 0 }}><b>{L.name}</b><span className="tiny hmst mute">Locked · Request access</span></span><Icon name="lock" size={12} /></a>;
        return <a key={id} className="hmagent" href={href[id]}><AgentMark agent={L.mark} size={28} /><span className="col" style={{ minWidth: 0 }}><b>{L.name}</b><span className={`tiny hmst ${st[0]}`} title={needs[id] ? `Not set up · ${needs[id]}` : undefined}>{st[1]}</span></span></a>;
      })}</div>
    </Section>
  );
}

/** Edit numbers: every number the tools give, grouped by tool; tick any to show it. Numbers from tools that aren't
 * connected sit grayed with Connect. Order on Home follows the order you tick them in. */
function TilePicker({ chosen, live, done }: { chosen: HomeTile[]; live: (t: TileDef) => boolean; done: () => void }) {
  const flip = (id: string) => { const next = chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id]; if (next.length) act.setHome({ tiles: next }); };
  return (
    <div className="hmpicker">
      <div className="spread"><span className="small dim">{chosen.length} shown</span><span className="row" style={{ gap: 6 }}><button className="btn ghost small" onClick={() => act.setHome({ tiles: DEFAULT })}>Reset</button><button className="btn small" onClick={done}>Done</button></span></div>
      <div className="hmgroups">{GROUPS.map(([name, tools]) => {
        const items = TILES.filter((t) => t.tools.some((k) => tools.includes(k))  && t.tools[0] && tools.includes(t.tools[0]));
        const on = items.some(live);
        return <div key={name} className="hmgroup">
          <div className="spread"><b className="small">{name}</b>{!on && <Link className="linkbtn small" href="/connections">Connect</Link>}</div>
          {items.map((t) => <label key={t.id} className={`hmpick ${live(t) ? "" : "off"}`} title={live(t) ? t.hint : `Connect ${t.tools.map((k) => TOOL_NAME[k]).join(" or ")}`}>
            <input type="checkbox" checked={chosen.includes(t.id)} disabled={!live(t)} onChange={() => flip(t.id)} /><span>{t.label}</span></label>)}
        </div>;
      })}</div>
    </div>
  );
}
