"use client";
// Competitor watching: the pieces the workspace Competitors pages, Search and Home share. A feed of changes
// grouped by day, an ad library (cards + side panel), the first check after adding one, adding one, and the settings.
import { SaveToSwipe } from "./swipe-save";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Drawer, today } from "./shell";
import { Favicon } from "./datatable";
import { ToolLogo } from "./tool-logo";
import { Icon } from "./icons";
import { Empty, ErrorLine, Glyph, List, Row, Section, Skel, Status, StepLine } from "./ui";
import { act, useStore, watchSettings } from "@/lib/store";
import { actionOf, brandOf, dayLabel, daysRunning, PLATFORMS, shortDate, TIKTOK_NOTE, timeAgo, WATCH_STEPS, watchOf, watchStep, type Ad, type Change, type Platform, type Watch } from "@/lib/watch";
import { nameOf } from "@/lib/competitors";
import type { Competitor } from "@/lib/types";
import { SearchCost } from "./search-cost";
import { charge, refundCharge, settleCharge } from "@/components/credits";

/** Everything watched, from the shared competitor list (adding one anywhere adds it everywhere). */
export function useWatch() {
  const s = useStore();
  const reading = s.competitors.filter((c) => c.on && c.reading);
  // Redraw while a first check runs, so its steps fill in.
  const [, tick] = useState(0);
  const live = reading.some((c) => !c.reading!.failed);
  useEffect(() => { if (!live) return; const t = setInterval(() => tick((n) => n + 1), 500); return () => clearInterval(t); }, [live]); // local-only
  const now = Math.floor(today(s).getTime() / 60_000) * 60_000;
  const key = s.competitors.filter((c) => c.on && !c.reading).map((c) => c.domain).join(",");
  const list = useMemo(() => key ? key.split(",").map((d) => watchOf(d, now)) : [], [key, now]);
  const dismissed = new Set(watchSettings(s).dismissed);
  const changes = list.flatMap((w) => w.changes).filter((c) => !dismissed.has(c.id)).sort((a, b) => b.at - a.at);
  return { s, now, list, reading, changes };
}

const SOURCE_GLYPH: Record<string, string> = { Website: "globe", Social: "at", "Hiring & news": "file", Hiring: "users", News: "file" };
/** A source as a logo (platforms) or a small glyph (website, hiring, news). TikTok carries its region note. */
export function SourceIcon({ source, size = 16 }: { source: string; size?: number }) {
  const inner = SOURCE_GLYPH[source] ? <Glyph icon={SOURCE_GLYPH[source]!} tint="var(--n600)" size={size} /> : <ToolLogo name={source} size={size} />;
  return <span className="wsrc" title={source === "TikTok" ? `TikTok · ${TIKTOK_NOTE}` : source}>{inner}</span>;
}

/** One change: who, what, where from, when, and one button. Website changes open to show before → after. A new page or
 *  topic turns straight into a Search brief; × dismisses it, with Undo in the feed. */
function ChangeRow({ c, now, showName, isNew, onDismiss }: { c: Change; now: number; showName: boolean; isNew?: boolean; onDismiss?: (id: string) => void }) {
  const [open, setOpen] = useState(false); const router = useRouter();
  const a = actionOf(c); const diff = !!c.before;
  const toBrief = () => { const id = act.addOwn(a.idea!, { plan: true }); if (id) { act.startPage(id); act.notify(`Brief started: “${a.idea}”`, `/content/${id}`); router.push(`/content/${id}`); } };
  // One action per row: a before/after change opens in place; a new page or topic becomes a brief.
  const btn = a.idea ? <button className="btn small" title={`Plans “${a.idea}” in Search and starts the brief`} onClick={toBrief}>Turn into brief<SearchCost /></button>
    : diff ? <button className="btn small" aria-expanded={open} onClick={(e) => { e.stopPropagation(); setOpen(!open); }}>{open ? "Hide change" : "See change"}</button>
    : a.out ? <a className="btn small" href={a.href} target="_blank" rel="noopener">{a.label}</a>
    : <Link className="btn small" href={a.href!}>{a.label}</Link>;
  return <>
    <Row onClick={diff ? () => setOpen(!open) : undefined} icon={<span className="wfav"><Favicon domain={c.domain} size={22} /><span className="wbadge"><SourceIcon source={c.source} size={14} /></span></span>}
      title={<>{c.text}{isNew && <span className="tag acc wworth" title="Since you last marked changes seen">New</span>}{c.worth && <span className="tag mute wworth" title="Bigger than the usual change">Worth a look</span>}</>}
      meta={<>{showName ? `${nameOf(c.domain)} · ` : ""}{c.source} · {timeAgo(c.at, now)}</>}
      right={<>{btn}<button className="btn ghost small" title="Dismiss" aria-label="Dismiss" onClick={() => { act.dismissChange(c.id); onDismiss?.(c.id); }}><Icon name="x" size={12} /></button></>} />
    {open && diff && <div className="wdiff"><del>{c.before}</del><Icon name="arrow" size={13} /><ins>{c.after}</ins></div>}
  </>;
}

/** Changes grouped by day: Today, Yesterday, Mon 26 Oct… `since` marks the ones newer than the last "Mark seen". */
export function ChangeFeed({ changes, now, showName = true, empty, flat, since }: { changes: Change[]; now: number; showName?: boolean; empty?: ReactNode; flat?: boolean; since?: number }) {
  const [undo, setUndo] = useState<string | null>(null);
  const bar = undo && <div className="row small dim wundo">Dismissed<button className="linkbtn" onClick={() => { act.undismissChange(undo); setUndo(null); }}>Undo</button></div>;
  if (!changes.length) return <>{bar}{empty ?? <Empty icon="check2" title="No changes this week" text="Next check tomorrow 07:00" />}</>;
  const row = (c: Change) => <ChangeRow key={c.id} c={c} now={now} showName={showName} isNew={since !== undefined && c.at > since} onDismiss={setUndo} />;
  if (flat) return <>{bar}<List>{changes.map(row)}</List></>;
  const days: [string, Change[]][] = [];
  for (const c of changes) { const d = dayLabel(c.at, now); const last = days.at(-1); if (last && last[0] === d) last[1].push(c); else days.push([d, [c]]); }
  return <div className="wfeed">{bar}{days.map(([d, cs]) => <div key={d}><div className="wday">{d}</div><List>{cs.map(row)}</List></div>)}</div>;
}

/** The ad's creative, drawn in the competitor's colors (we show the idea, not their files). */
function Creative({ ad, big }: { ad: Ad; big?: boolean }) {
  if (ad.format === "Text") return <div className={`wcr text ${big ? "big" : ""}`}><span className="tiny dim">Sponsored · {ad.landing.split("/")[0]}</span><b>{ad.headline}</b><span className="small dim">{ad.body}</span></div>;
  const [a, b] = brandOf(ad.domain);
  return <div className={`wcr ${big ? "big" : ""}`} style={{ background: `linear-gradient(135deg, ${a}, ${b})` }}>
    <span className="wcrfav"><Favicon domain={ad.domain} size={16} /></span><b>{ad.headline}</b><span className="wcrcta">{ad.cta}</span>
    {ad.format === "Video" && <span className="wplay"><Icon name="play" size={big ? 22 : 16} /></span>}
  </div>;
}

function AdCard({ ad, now, onOpen }: { ad: Ad; now: number; onOpen: () => void }) {
  const isNew = now - ad.firstSeen < 7 * 86_400_000; const d = daysRunning(ad);
  return (
    <button className="wad" onClick={onOpen}>
      <Creative ad={ad} />
      <span className="wadbody">
        <span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={ad.domain} size={14} /><span className="small grow" style={{ fontWeight: 500 }}>{nameOf(ad.domain)}</span><SourceIcon source={ad.platform} size={16} /></span>
        <span className="wadh">{ad.headline}</span>
        <span className="tiny dim wadl">{ad.landing}</span>
        <span className="tiny dim">{ad.running ? `First seen ${shortDate(ad.firstSeen)} · ${d} day${d > 1 ? "s" : ""}` : `Stopped ${shortDate(ad.lastSeen)} · ran ${d} days`}</span>
        <span className="row" style={{ gap: 4 }}>{isNew && <span className="tag acc">New</span>}{ad.running && d >= 60 && <span className="tag good" title="Long runs usually mean it works">Running 60+ days</span>}{!ad.running && <span className="tag mute">Stopped</span>}</span>
      </span>
    </button>
  );
}

/** The ad library: filters (competitor, platform), a grid of cards, and a side panel per ad. */
export function AdLibrary({ list, now, domain }: { list: Watch[]; now: number; domain?: string }) {
  const [pl, setPl] = useState<Platform | "all">("all"); const [who, setWho] = useState(domain ?? "all"); const [open, setOpen] = useState<Ad | null>(null);
  const all = list.flatMap((w) => w.ads).sort((a, b) => b.firstSeen - a.firstSeen);
  const ads = all.filter((a) => (pl === "all" || a.platform === pl) && (who === "all" || a.domain === who));
  const running = ads.filter((a) => a.running).length, fresh = ads.filter((a) => now - a.firstSeen < 7 * 86_400_000).length;
  return <>
    <div className="rbar">
      <div className="row">
        <div className="chips">{(["all", ...PLATFORMS] as const).map((p) => <button key={p} className={pl === p ? "on" : ""} title={p === "TikTok" ? TIKTOK_NOTE : undefined} onClick={() => setPl(p)} style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>{p !== "all" && <ToolLogo name={p} size={14} />}{p === "all" ? "All" : p}</button>)}</div>
        {!domain && <select aria-label="Who" className="input" style={{ width: 180 }} value={who} onChange={(e) => setWho(e.target.value)}><option value="all">All competitors</option>{list.map((w) => <option key={w.domain} value={w.domain}>{w.name}</option>)}</select>}
      </div>
      <span className="small dim">{running} running · {fresh} new this week</span>
    </div>
    {ads.length === 0 ? <Empty icon="megaphone" title={pl === "all" ? "No ads found" : `No ads found on ${pl}`} text={pl === "TikTok" ? TIKTOK_NOTE : "Checked daily"} />
      : <div className="wgrid">{ads.map((a) => <AdCard key={a.id} ad={a} now={now} onOpen={() => setOpen(a)} />)}</div>}
    {open && <AdPanel ad={open} onClose={() => setOpen(null)} />}
  </>;
}

function AdPanel({ ad, onClose }: { ad: Ad; onClose: () => void }) {
  const d = daysRunning(ad);
  const idea = `${nameOf(ad.domain)} ${ad.platform} ad: ${ad.headline}`;
  const rows: [string, ReactNode][] = [["Platform", <span key="p" className="row" style={{ gap: 8 }}><SourceIcon source={ad.platform} size={16} />{ad.platform}</span>], ["Format", ad.format], ["Landing page", <a key="l" className="lnk" href={`https://${ad.landing}`} target="_blank" rel="noopener">{ad.landing}</a>], ["First seen", shortDate(ad.firstSeen)], [ad.running ? "Running" : "Stopped", ad.running ? `${d} day${d > 1 ? "s" : ""}` : `${shortDate(ad.lastSeen)} · ran ${d} days`], ["Shown in", <span key="c" title={ad.platform === "TikTok" ? TIKTOK_NOTE : undefined}>{ad.countries}</span>], ["Versions", ad.versions]];
  return (
    <Drawer onClose={onClose}>
      <div className="spread"><span className="row" style={{ gap: 8 }}><Favicon domain={ad.domain} size={18} /><b>{nameOf(ad.domain)}</b>{ad.running ? <Status tone="good">Running</Status> : <Status tone="mute">Stopped</Status>}</span><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <Creative ad={ad} big />
      <div className="col" style={{ gap: 4 }}><b>{ad.headline}</b><span className="small dim">{ad.body}</span><span className="tag mute" style={{ width: "fit-content" }}>{ad.cta}</span></div>
      <dl className="wdl">{rows.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      <div className="row">
        <Link className="btn primary" href={`/creatives?idea=${encodeURIComponent(idea)}`} title="Takes the idea, never their words">Make one like it</Link>
        <a className="btn" href={`https://${ad.landing}`} target="_blank" rel="noopener">Open page</a>
        <SaveToSwipe url={`https://${ad.domain}/ads/${ad.id}`} title={`${nameOf(ad.domain)}: ${ad.headline}`} text={`${ad.body} · ${ad.cta}`} type="ad" folder="Ads we like" tags={[ad.platform.toLowerCase()]} />
      </div>
    </Drawer>
  );
}

/** The first check after adding a competitor: each source as it's read, skeleton cards meanwhile. */
export function FirstCheck({ c, now, rows = true }: { c: Competitor; now: number; rows?: boolean }) {
  if (c.reading?.failed) return <ErrorLine onRetry={() => act.retryCompetitor(c.domain)}>Couldn't read {c.domain}. Check the address, or try again.</ErrorLine>;
  const step = watchStep(c.reading?.at ?? 0, Date.now());
  return <div className="col" style={{ gap: 16 }}>
    <StepLine steps={WATCH_STEPS.map((l, k) => [l, k < step ? "done" : k === step ? "run" : "wait"] as [string, "done" | "run" | "wait"])} />
    {rows && <div className="wgrid">{[0, 1, 2, 3].map((i) => <div key={i} className="wad wskel"><Skel h={140} r={8} /><span className="wadbody"><Skel w="60%" /><Skel w="90%" /><Skel w="40%" /></span></div>)}</div>}
    <span className="tiny dim">First check takes about a minute · changes show from the next check · {shortDate(now)}</span>
  </div>;
}

/** Add a competitor: the same list Search uses, with its inline errors. */
// `primary` only where it is the page's main move (the Competitors tab); plain beside another primary (the intro).
export function AddCompetitor({ primary = false, onDone, autoFocus, initial = "" }: { primary?: boolean; onDone?: () => void; autoFocus?: boolean; initial?: string }) {
  const [v, setV] = useState(initial); const [err, setErr] = useState("");
  const add = async () => { const c = await charge("competitors.monitor_check", { settle: false, ref: v }); if (!c.ok) return; const e = act.addCompetitor(v); setErr(e); if (e) void refundCharge(c.id); else { void settleCharge(c.id); setV(""); onDone?.(); } };
  return <div className="col" style={{ gap: 4 }}>
    <div className="row" style={{ flexWrap: "nowrap", maxWidth: "100%" }}><input aria-label="Competitor's website" autoFocus={autoFocus} className="input" style={{ width: 240, minWidth: 0, flex: "0 1 240px" }} placeholder="competitor.com" value={v} onChange={(e) => { setV(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter" && v.trim()) add(); }} /><button className={`btn${primary ? " primary" : ""}`} disabled={!v.trim()} onClick={add}>Add competitor</button></div>
    {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
  </div>;
}

/** How often each source is checked, and where alerts go. */
export function WatchSettingsSection() {
  const s = useStore(); const w = watchSettings(s);
  const onOff = (on: boolean, set: (v: boolean) => void) => <div className="chips">{[true, false].map((x) => <button key={String(x)} className={on === x ? "on" : ""} onClick={() => set(x)}>{x ? "On" : "Off"}</button>)}</div>;
  return <>
    <Section title="How often">
      <List>{WATCH_STEPS.map((src) => <Row key={src} icon={<SourceIcon source={src === "Social" ? "Social" : src} size={22} />} title={<span title={src === "TikTok" ? TIKTOK_NOTE : undefined}>{src}</span>}
        right={<div className="chips">{(["Daily", "Weekly"] as const).map((f) => <button key={f} className={(w.freq[src] ?? "Weekly") === f ? "on" : ""} onClick={() => act.setWatch({ freq: { ...w.freq, [src]: f } })}>{f}</button>)}</div>} />)}</List>
    </Section>
    <Section title="Alerts">
      <List>
        <Row icon={<Glyph icon="mail" />} title="Monday email" meta="Top 5 changes" right={onOff(w.email, (v) => act.setWatch({ email: v }))} />
        <Row icon={<ToolLogo name="Slack" size={28} />} title="Slack" meta="Worth a look only" right={onOff(w.slack, (v) => act.setWatch({ slack: v }))} />
        <Row icon={<Glyph icon="home" />} title="Top change on Home" right={onOff(w.home, (v) => act.setWatch({ home: v }))} />
      </List>
    </Section>
  </>;
}

/** Watched sources as small chips (logos), with any that failed today. */
export function SourceChips({ w }: { w: Watch }) {
  return <span className="row" style={{ gap: 4, flexWrap: "nowrap" }}>{w.sources.map((src) => <SourceIcon key={src} source={src} size={16} />)}{w.failed.length > 0 && <span className="tiny" style={{ color: "var(--wn)", marginLeft: 4 }} title={`Couldn't read their ${w.failed.join(", ")} today. Trying again tomorrow.`}>{w.failed.join(", ")} failed</span>}</span>;
}

/** Home's one line: the biggest change this week ("Worth a look" first). */
export function TopChange() {
  const { s, changes, now } = useWatch();
  // Ties go to pricing > ad burst > new product page > hiring > the rest.
  const rank = (k: string) => ["pricing", "ads", "page", "hiring"].indexOf(k) >>> 0;
  const top = changes.filter((c) => c.worth && now - c.at < 7 * 86_400_000).sort((a, b) => rank(a.kind) - rank(b.kind) || b.at - a.at)[0];
  if (!top || !watchSettings(s).home) return null;
  const more = changes.filter((c) => c.worth && now - c.at < 7 * 86_400_000).length - 1;
  return <Section title="Competitors" action={<Link href="/competitors" className="small">{more > 0 ? `${more} more worth a look` : "All changes"}</Link>}><List><ChangeRow c={top} now={now} showName /></List></Section>;
}
