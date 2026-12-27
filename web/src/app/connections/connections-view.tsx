"use client";
// Workspace › Connections: every tool the agents use, grouped (Data, Publishing, Sales, AI, Alerts, Saved inspiration).
// Each row says who it's connected as, since when, last sync, which agents use it, and one action. State comes from
// each agent (lib/connections.ts), so connecting here or in an agent's setup is the same thing. Opening a row shows
// what uses it; Disconnect first shows what stops, with "Disconnect after current run".
import { AgentMark } from "@/components/agent-mark";
import Link from "next/link";
import { Fragment, useEffect, useRef, useState } from "react";
import { ToolLogo } from "@/components/tool-logo";
import { Icon } from "@/components/icons";
import { AGENT_LOOK, Glyph, PageHeader, Section, Skel, SkelTable, Status } from "@/components/ui";
import { usePublishTarget } from "@/lib/publish-detect";
import { CRM_SOURCES, GROUPS, useConnections, type Agent, type Dependents, type ToolState } from "@/lib/connections";
import { act, useLoaded, useStore } from "@/lib/store";
import { LinkedInWho } from "./linkedin-who";
import { GscSite } from "./gsc-site";
import { PublishWhere } from "./publish-where";
import { MetaPublish } from "./meta-publish";
import { SyncEvery, SYNC_SOURCE } from "./sync-every";
import { BingKey } from "./bing-key";
import { GoogleAdsAccounts } from "./google-ads-accounts";

// Live: tools nothing reads yet say "Soon" and can't be connected. Remove each one once its uses are built.
// Newsletter: Mailchimp and Kit send; the other newsletter tools are copy and paste from the issue page.
const SOON = new Set(["meta-ads", "gdrive", "onedrive", "beehiiv", "brevo", "campaign-monitor", "mailerlite", "substack"]);
const AGENT_TITLE: Record<string, string> = { search: "Search & AI", social: "LinkedIn", newsletter: "Newsletter", outbound: "Outbound", creatives: "Creatives", abm: "ABM", pr: "PR & Media" };

const GROUP_LINE: Record<string, string> = {
  Data: "Numbers for Home and each agent",
  Publishing: "Where approved work goes",
  Sales: "Your CRM and the tools that send",
  AI: "Your own accounts, so nothing runs on ours",
  Alerts: "Where we tell you something needs you",
  Knowledge: "Files your agents can quote",
  "Saved inspiration": "Bookmarks and saves, brought into Swipe files",
};


/** `agent` shows only the tools that agent uses, with the same rows, actions and choices as the workspace page. */
export function Connections({ agent }: { agent?: Agent } = {}) {
  const loaded = useLoaded(); const s = useStore();
  const { list: all, connect, disconnect, crmAction, loading, deps, live, connectErr, reload } = useConnections();
  const list = agent ? all.filter((t) => t.agents.includes(agent)) : all;
  usePublishTarget(); // live: finds their blog as soon as GitHub or Webflow comes back connected
  // Back from a sign-in that didn't finish (/api/connections/callback?…failed).
  const [failed, setFailed] = useState(false);
  useEffect(() => { setFailed(new URLSearchParams(location.search).has("failed")); }, []);
  const [signing, setSigning] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  // Linked from elsewhere (/connections#smartlead): open that tool and bring it into view once rows exist.
  // Waits for the rows (they render after the saved state loads), then runs once.
  const landed = useRef(false);
  useEffect(() => {
    const h = decodeURIComponent(location.hash.slice(1)); if (!h || landed.current || !loaded || !list.some((t) => t.key === h)) return;
    landed.current = true; setOpen(h);
    const t = setTimeout(() => { const el = document.getElementById(h); el?.scrollIntoView({ block: "center", behavior: "smooth" }); el?.classList.add("flash"); setTimeout(() => el?.classList.remove("flash"), 1700); }, 150);
    return () => clearTimeout(t);
  }, [loaded, list]);
  const [undo, setUndo] = useState<ToolState | null>(null);
  useEffect(() => { if (!undo) return; const t = setTimeout(() => setUndo(null), 10000); return () => clearTimeout(t); }, [undo]);
  const pending = s.connections.pending ?? {};

  const D: Record<string, Dependents> = Object.fromEntries(list.map((t) => [t.key, deps(t.key)]));
  const [addAll, setAddAll] = useState(false);
  const [hashKey, setHashKey] = useState(""); useEffect(() => { setHashKey(decodeURIComponent(location.hash.slice(1))); }, []);
  const playNeed = (t: ToolState) => t.status !== "on" && D[t.key]!.neededBy.some((n) => /play/.test(n));
  const on = list.filter((t) => t.status === "on").length;
  // Connected, needing attention and needed tools first; the rest wait under "Add a tool".
  const main = (t: ToolState) => t.status !== "off" || D[t.key]!.neededBy.length > 0 || pending[t.key] || open === t.key || hashKey === t.key;
  const rest = list.filter((t) => !main(t)).length;
  const attention = list.filter((t) => t.status === "attention").length;
  const forPlays = list.filter(playNeed).length;
  // Within a group: needs attention, then missing but needed, then connected, then the rest.
  const rank = (t: ToolState) => (t.status === "attention" ? 0 : t.status === "off" && D[t.key]!.neededBy.length ? 1 : t.status === "on" ? 2 : 3);

  const signIn = (t: ToolState) => {
    setSigning(t.key);
    // Live: straight to the tool's own sign-in page (the button keeps "Signing in…" until the browser leaves).
    if (live) { void Promise.resolve(connect(t)).finally(() => setTimeout(() => setSigning(null), 4000)); return; }
    setTimeout(() => { connect(t); setSigning(null); }, 1400);
  };
  // Live disconnects are real (the sign-in is removed), so there's no Undo: connecting again means signing in again.
  const disconnectNow = (t: ToolState) => { disconnect(t); act.setPendingDisconnect(t.key); setAsking(null); if (!live) setUndo(t); };

  if (!loaded) return <div className="conn col" style={{ gap: 20 }}><Skel w={200} h={28} /><Skel w={260} /><SkelTable rows={5} cols={3} /><SkelTable rows={4} cols={3} /></div>;
  return (
    <div className="conn">
      <PageHeader title="Connections" sub={<span>{agent ? `Tools ${AGENT_TITLE[agent] ?? "this agent"} uses · ` : ""}{on} of {list.length} connected
        {attention ? <> · <span className="conn-warn">{attention} needs attention</span></> : null}
        {forPlays ? <> · <span title={list.filter(playNeed).map((t) => t.name).join(", ")}>{forPlays} needed by your plays</span></> : null}</span>} />
      {(failed || connectErr) && <p className="small bad" role="alert" style={{ marginBottom: 12 }}>{connectErr || "That sign-in didn't finish · try Connect again"}</p>}
      {undo && (
        <div className="conn-undo" role="status">
          <span>{undo.name} disconnected</span>
          <button className="btn small" onClick={() => { connect(undo); setUndo(null); }}>Undo</button>
        </div>
      )}
      {GROUPS.map((grp) => {
        const rows = list.filter((t) => t.group === grp && (addAll || main(t))).sort((a, b) => rank(a) - rank(b));
        if (!rows.length) return null;
        return (
          <Section key={grp} title={<span>{grp}<span className="conn-gline">{GROUP_LINE[grp]}</span></span>}>
            <div className="lst conn-list">
              {rows.map((t) => {
                const d = D[t.key]!; const isOpen = open === t.key; const later = pending[t.key];
                const needed = t.status !== "on" && d.neededBy.length > 0;
                return (
                  <Fragment key={t.key}>
                    <div id={t.key} className={`conn-row ${t.status} ${isOpen ? "open" : ""}`}>
                      <button className="conn-open" aria-expanded={isOpen} aria-label={`What uses ${t.name}`} onClick={() => setOpen(isOpen ? null : t.key)}>{t.key === "image-gen" && t.status !== "on" ? <Glyph icon="image" tint="var(--n500)" size={32} /> : <ToolLogo name={t.logo} size={32} />}</button>
                      <button className="conn-main" onClick={() => setOpen(isOpen ? null : t.key)} aria-expanded={isOpen}>
                        <span className="conn-name">{t.name}<Icon name="chevron" size={12} /></span>
                        <span className="conn-meta">
                          {signing === t.key ? <span className="row" style={{ gap: 8 }}><span className="spin" />Signing in to {t.name.replace(/^Your /, "")}…</span>
                            : later ? <span>Disconnects {later}</span>
                            : t.status === "attention" ? <span className="conn-warn">{t.detail}</span>
                            : t.status === "off" ? <span>{needed ? <><span className="conn-need">Needed by</span> {d.neededBy.join(", ")}</> : t.detail ?? t.why}</span>
                            : <span title={t.asHover}>{[t.as, t.since && `since ${t.since}`, t.sync, d.running].filter(Boolean).join(" · ")}</span>}
                        </span>
                      </button>
                      <Agents list={t.agents} why={t.why} />
                      <div className="conn-act">
                        {later ? (
                          <button className="btn ghost small" onClick={() => act.setPendingDisconnect(t.key)}>Keep connected</button>
                        ) : t.status === "on" ? (
                          <>
                            <Status tone="good">{t.importOnly ? "Imported" : "Connected"}</Status>
                            {t.key === "linkedin" ? <Link className="btn ghost small" href="/social/people">People</Link> : null}
                            {live && CRM_SOURCES[t.key] ? <button className="btn ghost small" title={t.detail === "paused" ? "Start reading your CRM again" : "Stop reading for now · what was read stays"} onClick={() => void crmAction(t.key, t.detail === "paused" ? "resume" : "pause")}>{t.detail === "paused" ? "Resume reading" : "Pause reading"}</button> : null}
                            {t.href ? <Link className="btn ghost small" href={t.href}>{t.importOnly ? "Import again" : "Manage"}</Link> : null}
                            {!t.importOnly && <button className="btn ghost small" onClick={() => { setAsking(t.key); setOpen(null); }}>Disconnect</button>}
                          </>
                        ) : t.key === "bing-webmaster" ? (
                          <button className={`btn small${t.status === "attention" ? " primary" : ""}`} onClick={() => setOpen(isOpen ? null : t.key)}>{t.status === "attention" ? "Paste new key" : "Add API key"}</button>
                        ) : live && SOON.has(t.key) ? (
                          <span className="tag mute" title="Coming soon · nothing uses this yet">Soon</span>
                        ) : t.status === "attention" ? (
                          <button className="btn small primary" disabled={!!signing} onClick={() => signIn(t)}>Reconnect</button>
                        ) : t.href ? (
                          <Link className="btn small" href={t.href}>{t.importOnly ? "Import" : "Connect"}</Link>
                        ) : (
                          <button className="btn small" disabled={!!signing || t.detail === "Checking…" || t.detail === "Outbound is offline"} title={t.detail === "Outbound is offline" ? "Start Outbound to connect this" : undefined} onClick={() => signIn(t)}>{signing === t.key ? "Connecting…" : "Connect"}</button>
                        )}
                      </div>
                    </div>
                    {t.key === "linkedin" && t.status === "on" && !later && <LinkedInWho />}
                    {t.key === "search-console" && t.status === "on" && live && !later && <GscSite />}
                    {t.key === "bing-webmaster" && !later && asking !== t.key && (t.status === "on" || isOpen) && <BingKey on={t.status === "on"} live={live} onDone={() => { setOpen(null); void reload(); }} />}
                    {(t.key === "github" || t.key === "webflow") && t.status === "on" && live && !later && <PublishWhere kind={t.key} />}
                    {t.key === "google-ads" && t.status === "on" && live && !later && asking !== t.key && <GoogleAdsAccounts onDone={() => void reload()} />}
                    {SYNC_SOURCE[t.key] && t.status === "on" && !t.importOnly && !later && asking !== t.key && <SyncEvery tool={t.key} live={live} />}
                    {asking === t.key && <Impact t={t} d={d} onNow={() => disconnectNow(t)} onLater={(w) => { act.setPendingDisconnect(t.key, w); setAsking(null); }} onCancel={() => setAsking(null)} />}
                    {isOpen && asking !== t.key && <Detail t={t} d={d} />}
                  </Fragment>
                );
              })}
              {loading && grp === "Sales" && rows.length === 0 && [0, 1].map((i) => <div key={i} className="conn-row"><Skel w={32} h={32} r={8} /><Skel w="40%" /></div>)}
            </div>
          </Section>
        );
      })}
      {!agent && <MetaPublish />}
      {rest > 0 && <button className="btn conn-addall" aria-expanded={addAll} onClick={() => setAddAll(!addAll)}><Icon name={addAll ? "chevron" : "plus"} size={14} />{addAll ? "Show only what's in use" : `Add a tool · ${rest} more`}</button>}
      <p className="tiny dim conn-foot">You sign in on each tool&apos;s own page. We never see your passwords, and you can disconnect at any time.</p>
    </div>
  );
}

/** Open a row: what uses it, what it's doing now, and its health. */
function Detail({ t, d }: { t: ToolState; d: Dependents }) {
  return (
    <div className="conn-detail">
      <div className="conn-dcol">
        <span className="conn-dhead">{t.status === "on" ? "Used by" : "Would be used by"}</span>
        {d.uses.length ? d.uses.map(([a, what], i) => <span key={i} className="conn-use"><AgentIcon a={a} /><b>{agentName(a)}</b><span>{what}</span></span>)
          : <span className="dim">Nothing uses this yet</span>}
      </div>
      <div className="conn-dcol">
        <span className="conn-dhead">Now</span>
        {t.status === "attention" ? <span className="conn-warn">{t.detail}</span>
          : t.status === "off" ? <span className="dim">{t.importOnly ? "Not imported" : "Not connected"}</span>
          : <>
            {t.sync && <span>{t.sync}</span>}
            {d.running && <span>{d.running}</span>}
            {d.inUse && <span>{d.inUse}</span>}
            {!t.sync && !d.running && !d.inUse && <span className="dim">Idle</span>}
          </>}
      </div>
    </div>
  );
}

/** Before disconnecting: what stops, and when it's safe. */
function Impact({ t, d, onNow, onLater, onCancel }: { t: ToolState; d: Dependents; onNow: () => void; onLater: (when: string) => void; onCancel: () => void }) {
  const nothing = !d.impact.length && !d.uses.length;
  const stops = d.impact.length ? `Disconnecting ${t.name.replace(/^Your /, "your ")}: ${d.impact.map((x) => x.charAt(0).toLowerCase() + x.slice(1)).join(" · ")}.` : "";
  return (
    <div className="conn-impact" role="alertdialog" aria-label={`Disconnect ${t.name}?`}>
      {nothing ? <span>Nothing uses this · safe to disconnect.</span> : <>
        {d.inUse && <span className="conn-warn">{d.inUse}.</span>}
        <span>{stops}</span>
        {d.safeAfter && <span className="dim">Safe after {d.safeAfter}.</span>}
      </>}
      <span className="conn-iact">
        <button className="btn small danger" onClick={onNow}>Disconnect now</button>
        {d.safeAfter && <button className="btn small" onClick={() => onLater(d.safeAfter!)}>Disconnect after current run</button>}
        <button className="btn ghost small" onClick={onCancel}>Cancel</button>
      </span>
    </div>
  );
}

const agentName = (a: Agent) => (a === "home" ? "Home" : a === "swipe" ? "Swipe files" : AGENT_LOOK[a]?.name ?? a);
function AgentIcon({ a }: { a: Agent }) {
  if (a === "home") return <span className="conn-agent" style={{ color: "var(--n500)" }}><Icon name="home" size={12} /></span>;
  if (a === "swipe") return <span className="conn-agent" style={{ color: "var(--n500)" }}><Icon name="bookmark" size={12} /></span>;
  return <span className="conn-agent" style={{ color: AGENT_LOOK[a]?.tint }}><Icon name={AGENT_LOOK[a]?.icon ?? "grid"} size={12} /></span>;
}

/** Small agent icons, with names on hover: "Search & AI · Home numbers". */
function Agents({ list, why }: { list: Agent[]; why: string }) {
  const names = list.map((a) => (a === "home" ? "Home numbers" : agentName(a)));
  // Which agents, as their icons; names and why in the hover.
  return <span className="conn-agents conn-agicons" title={`Used by ${names.join(" · ")}\n${why}`} aria-label={`Used by ${names.join(", ")}`}>{list.map((a) => a === "home" || a === "swipe" ? <AgentIcon key={a} a={a} /> : <AgentMark key={a} agent={a} size={18} />)}</span>;
}
