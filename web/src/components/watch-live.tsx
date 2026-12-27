"use client";
// Competitors on live: your list (add, remove), the ones found on your site (one click to add), and what the research
// read about each (visits from Google, keywords, top pages). Reading costs money, so it runs only on the button.
// Adding one asks "Watch for changes?" with How often (Daily · Twice a week · Weekly · Every 2 weeks), the cost and the
// first check; the same How often sits above the list once anything is watched. A Changes feed (pricing, new pages,
// homepage) shows newest first by day, with filters and Mark seen; a new page can become a Search brief.
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import Link from "next/link";
import { Favicon } from "./datatable";
import { Icon } from "./icons";
import { Empty, List, PageHeader, Row, Section, Skel } from "./ui";
import { localTz } from "./schedules";
import { SearchCost } from "./search-cost";
import { act, useStore } from "@/lib/store";
import { nameOf } from "@/lib/competitors";
import { everyVisible } from "@/lib/poll";
import { dayLabel, timeAgo } from "@/lib/watch";
import { cents, money } from "@/lib/money";

type Site = { domain: string; mine: boolean; at: string; metrics: { nonbrand: number; keywords: number; traffic: number; refDomains?: number | null }; pages: { url: string; t?: number }[] };
type Research = { period: string | null; running: boolean; markets: { market: string; sites: Site[] }[] };
type Kind = "pricing" | "page" | "home" | "removed";
type Change = { id: string; domain: string; kind: Kind; text: string; before: string | null; after: string | null; url: string | null; at: string; seen: boolean; idea: string | null };
type Watched = { domain: string; alerts: boolean; checkedAt: string | null; note: string | null; status: string | null };
type Often = "night" | "2xweek" | "week" | "2weeks";
type WatchData = { watch: Watched[]; changes: Change[]; perCheck?: number; perMonth: number; schedule: { on: boolean; nextAt: string | null; every?: Often; weekday?: number; time?: string; locked?: boolean; ever?: boolean } | null };
const OFTEN: [Often, string][] = [["night", "Daily"], ["2xweek", "Twice a week"], ["week", "Weekly"], ["2weeks", "Every 2 weeks"]];
const RUNS: Record<Often, number> = { night: 30, "2xweek": 9, week: 4, "2weeks": 2 };   // checks a month, for the cost
const DAY = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const clockOf = (t = "07:00") => { const [h, m] = t.split(":").map(Number); return `${((h ?? 7) % 12) || 12}:${String(m ?? 0).padStart(2, "0")} ${(h ?? 7) < 12 ? "AM" : "PM"}`; };
/** "every day at 7:00 AM", "every Monday and Thursday at 7:00 AM", "every other Monday at 7:00 AM". */
function whenWords(e: Often, wd = 1, time = "07:00") {
  const at = clockOf(time);
  return e === "night" ? `every day at ${at}` : e === "2xweek" ? `every ${DAY[wd]} and ${DAY[(wd + 3) % 7]} at ${at}` : e === "week" ? `every ${DAY[wd]} at ${at}` : `every other ${DAY[wd]} at ${at}`;
}
const nf = (n: number) => Math.round(n).toLocaleString("en-US");
const PER_SITE = 0.22;   // usual cost in dollars a site per market (search.competitor_research)
const FILTERS: [Kind | "all", string][] = [["all", "All"], ["pricing", "Pricing"], ["page", "New pages"], ["home", "Homepage"]];

export function CompetitorsWorkspaceLive() {
  const s = useStore();
  const [d, setD] = useState<Research | null>(null);
  const [w, setW] = useState<WatchData | null>(null);
  const [v, setV] = useState(""); const [err, setErr] = useState(""); const [asked, setAsked] = useState(false);
  const [f, setF] = useState<Kind | "all">("all"); const [busy, setBusy] = useState("");
  const load = useCallback(() => fetch("/api/search/competitors", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j && setD(j)).catch(() => {}), []);
  const loadW = useCallback(() => fetch("/api/competitors/watch", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j && !j.error && setW(j)).catch(() => {}), []);
  useEffect(() => { void load(); void loadW(); }, [load, loadW]);
  const running = !!d?.running || asked;
  useEffect(() => (running ? everyVisible(() => void load(), 5000) : undefined), [running, load]);
  useEffect(() => { if (asked && d && !d.running) { const t = setTimeout(() => setAsked(false), 6000); return () => clearTimeout(t); } }, [asked, d]);

  const on = s.competitors.filter((c) => c.on);
  const found = s.competitors.filter((c) => !c.on);
  const markets = d?.markets ?? [];
  const facts = (domain: string) => markets.map((m) => ({ m: m.market, x: m.sites.find((x) => x.domain === domain) })).filter((r) => r.x) as { m: string; x: Site }[];
  const unread = on.filter((c) => !facts(c.domain).length);
  const [added, setAdded] = useState<string | null>(null);   // just added: ask "Watch for changes?"
  const add = (domain: string) => { const e = act.addCompetitor(domain); setErr(e); if (!e) { setV(""); setAdded(domain.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "")); } };
  const read = async (domains: string[]) => {
    setAsked(true);
    await fetch("/api/search/competitors", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domains }) }).catch(() => {});
    void load();
  };

  // Daily alerts
  const watchOf = (domain: string) => w?.watch.find((x) => x.domain === domain.replace(/^www\./, ""));
  const alertsOn = on.filter((c) => watchOf(c.domain)?.alerts);
  const firstLook = alertsOn.some((c) => !watchOf(c.domain)?.checkedAt);
  useEffect(() => (firstLook ? everyVisible(() => void loadW(), 5000) : undefined), [firstLook, loadW]);
  const toggle = async (domain: string, next: boolean, every?: Often, start = false) => {
    setBusy(domain);
    setW((x) => x && ({ ...x, watch: [...x.watch.filter((y) => y.domain !== domain), { domain, alerts: next, checkedAt: x.watch.find((y) => y.domain === domain)?.checkedAt ?? null, note: null, status: null }] }));
    await fetch("/api/competitors/watch", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ domain, alerts: next, tz: localTz(), ...(every ? { every } : {}), ...(start ? { start: true } : {}) }) }).catch(() => {});
    setBusy(""); void loadW();
  };
  // How often every watched competitor is checked (one schedule for the company). A first-timer starts on Weekly.
  const every: Often = (w?.schedule?.ever && w.schedule.every) || "week";
  const [pick, setPick] = useState<Often | null>(null);
  const setEvery = async (e: Often) => {
    setW((x) => x && x.schedule ? ({ ...x, schedule: { ...x.schedule, every: e, ever: true } }) : x);
    await fetch("/api/competitors/watch", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ every: e, tz: localTz() }) }).catch(() => {});
    void loadW();
  };
  const changes = (w?.changes ?? []).filter((c) => f === "all" || c.kind === f);
  const fresh = (w?.changes ?? []).filter((c) => !c.seen).length;
  const seen = async () => { setW((x) => x && ({ ...x, changes: x.changes.map((c) => ({ ...c, seen: true })) })); await fetch("/api/competitors/watch", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ seen: true }) }).catch(() => {}); };
  const perCheck = w?.perCheck ?? (w?.perMonth ?? 18) / 30;
  const perMonth = perCheck * RUNS[every];
  const wd = w?.schedule?.weekday ?? 1, at = w?.schedule?.time ?? "07:00";
  const locked = !!w?.schedule?.locked;
  const next = w?.schedule?.on && w.schedule.nextAt ? new Date(w.schedule.nextAt) : null;
  const showFeed = alertsOn.length > 0 || (w?.changes.length ?? 0) > 0;

  const feed = showFeed && <Section title={<div className="chips">{FILTERS.map(([k, l]) => <button key={k} className={f === k ? "on" : ""} onClick={() => setF(k)}>{l}</button>)}</div>}
    action={<Link className="small" href={`/activity#${encodeURIComponent("competitors.watch_daily")}`}>See runs</Link>}>
    {changes.length ? <ChangeFeed changes={changes} />
      : <Empty icon="check2" title={f === "all" ? (firstLook ? "Taking a first look" : "No changes yet") : `No ${FILTERS.find(([k]) => k === f)![1].toLowerCase()} changes`}
        text={firstLook ? "Changes show from the next check" : next ? `Next check ${next.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" })}, ${next.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })}` : `Checked ${whenWords(every, wd, at)}`} />}
  </Section>;

  return <>
    <PageHeader title="Competitors" sub={`${on.length} on your list${alertsOn.length ? ` · ${alertsOn.length} watched for changes` : ""}${d?.period ? ` · read ${new Date(`${d.period}-01T00:00:00Z`).toLocaleDateString("en-US", { month: "short", year: "numeric", timeZone: "UTC" })}` : ""}`}
      actions={<>
        {fresh > 0 && <button className="btn" title="Clears the New tags; the changes stay in the feed" onClick={() => void seen()}>Mark {fresh} seen</button>}
        {unread.length > 0 && <button className={`btn${added ? "" : " primary"}`} disabled={running} title={`about ${money(PER_SITE)} a site per market`} onClick={() => read(unread.map((c) => c.domain))}>{running ? "Reading…" : `Read ${unread.length} new competitor${unread.length === 1 ? "" : "s"}`}</button>}
      </>} />

    {alertsOn.length > 0 && feed}

    {added && w && on.some((c) => c.domain.replace(/^www\./, "") === added) && !watchOf(added)?.alerts && (() => {
      const e = pick ?? every; const others = alertsOn.length;
      return <div className="wadded" role="region" aria-label={`Watch ${nameOf(added)} for changes`}>
        <div className="row" style={{ gap: 10, alignItems: "center" }}><Favicon domain={added} size={22} /><b className="grow">{nameOf(added)} added. Watch it for changes?</b>
          <button className="btn ghost small" aria-label="Close" onClick={() => { setAdded(null); setPick(null); }}><Icon name="x" size={12} /></button></div>
        <div className="small dim">We check their home page, pricing and new pages, and tell you what changed.</div>
        <div className="wadded-f"><span className="small">How often</span>
          <div className="seg" role="radiogroup" aria-label="How often">{OFTEN.map(([k, l]) => <button key={k} type="button" role="radio" aria-checked={e === k} className={e === k ? "on" : ""} disabled={locked} onClick={() => setPick(k)}>{l}</button>)}</div></div>
        <div className="small dim">First check now, then {whenWords(e, wd, at)} · about {cents(perCheck * RUNS[e])} a month{others ? ` · same schedule for the ${others} you already watch` : ""}</div>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn primary" disabled={busy === added} onClick={async () => { await toggle(added, true, !locked && (e !== every || !w.schedule?.ever) ? e : undefined, true); setAdded(null); setPick(null); }}>{busy === added ? "Starting…" : "Start watching · automatic"}</button>
          <button className="btn ghost" onClick={() => { setAdded(null); setPick(null); }}>Not now</button>
        </div>
      </div>;
    })()}

    <Section title="Your competitors" action={<div className="col" style={{ gap: 4 }}>
      <div className="row" style={{ flexWrap: "nowrap", gap: 8 }}>
        <input className="input" aria-label="Competitor website" placeholder="competitor.com" style={{ width: 240 }} value={v}
          onChange={(e) => { setV(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter" && v.trim()) add(v); }} />
        <button className="btn" disabled={!v.trim()} onClick={() => add(v)}>Add competitor</button>
      </div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
    </div>}>
      {alertsOn.length > 0 && <div className="woften">
        <span className="small">Check for changes</span>
        <div className="seg" role="radiogroup" aria-label="How often competitors are checked">{OFTEN.map(([k, l]) => <button key={k} type="button" role="radio" aria-checked={every === k} className={every === k ? "on" : ""} disabled={locked} onClick={() => void setEvery(k)}>{l}</button>)}</div>
        <span className="small dim">{locked ? "Set by your GTM Engineers team · " : ""}{next ? `Next ${next.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" })}, ${next.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })}` : whenWords(every, wd, at)} · <Link href={`/activity#${encodeURIComponent("competitors.watch_daily")}`}>Change time</Link></span>
      </div>}
      {!on.length ? <Empty icon="users" title="No competitors yet" text={found.length ? "Add one above, or pick from the suggestions below" : "Add their website above"} />
        : <List>{on.map((c) => {
          const fx = facts(c.domain);
          const meta = !fx.length ? (running ? "Reading…" : "Traffic not checked yet")
            : fx.map(({ m, x }) => `${m}: ${nf(x.metrics.nonbrand)} visits a month from Google (not brand), ${nf(x.metrics.keywords)} keywords`).join(" · ");
          const wt = watchOf(c.domain); const al = !!wt?.alerts;
          const checked = al ? (wt?.checkedAt ? ` · changes checked ${timeAgo(Date.parse(wt.checkedAt), Date.now())}${wt.status === "failed" ? " (couldn't read it)" : ""}` : " · first change check running") : "";
          return <Row key={c.domain} icon={<Favicon domain={c.domain} size={22} />} title={nameOf(c.domain)} meta={<span title={c.why}>{meta}{checked}</span>}
            right={<>
              {fx[0]?.x.pages?.[0] && <span className="small dim wtop" title={fx[0].x.pages.slice(0, 5).map((p) => p.url).join("\n")}>Top page: {fx[0].x.pages[0].url.replace(/^https?:\/\/(www\.)?[^/]+/, "") || "/"}</span>}
              {w && <label className="sched-sw small wsw" title={`Home page, pricing and new pages, checked ${whenWords(every, wd, at)} · about ${cents(perMonth)} a month for ${nameOf(c.domain)}; nothing when their site can't be read`}>
                <span>Watch changes</span>
                <input type="checkbox" role="switch" aria-label={`Watch ${nameOf(c.domain)} for changes`} checked={al} disabled={busy === c.domain} onChange={(e) => { const d0 = c.domain.replace(/^www\./, ""); if (e.target.checked && !w.schedule?.ever) { setAdded(d0); return; } void toggle(d0, e.target.checked); }} />
              </label>}
              {w && <span className="tiny dim wsw">{cents(perMonth, "mo")}</span>}
              <button className="btn ghost small" aria-label={`Remove ${nameOf(c.domain)}`} title="Remove" onClick={() => act.removeCompetitor(c.domain)}><Icon name="x" size={12} /></button>
            </>} />;
        })}</List>}
    </Section>

    {!alertsOn.length && feed}

    {found.length > 0 && <Section title={<span className="col" style={{ gap: 2 }} title="Sites that rank for the same searches as you, or that sell the same thing"><span>Suggested competitors</span><span className="small dim" style={{ fontWeight: 400 }}>From searches your buyers make</span></span>}>
      <List>{found.map((c) => <Row key={c.domain} icon={<Favicon domain={c.domain} size={22} />} title={nameOf(c.domain)} meta={<span>{c.why.replace(/ · found by web search$/, "")}</span>}
        right={<button className="btn small" onClick={() => add(c.domain)}>Add</button>} />)}</List>
    </Section>}

    {!d && <Skel w={240} />}
  </>;
}

/** Changes by day, newest first: Today, Yesterday, Mon 9 Nov. */
function ChangeFeed({ changes }: { changes: Change[] }) {
  const now = Date.now();
  const days: [string, Change[]][] = [];
  for (const c of changes) { const l = dayLabel(Date.parse(c.at), now); const last = days.at(-1); if (last && last[0] === l) last[1].push(c); else days.push([l, [c]]); }
  return <div className="wfeed">{days.map(([l, cs]) => <div key={l}><div className="wday">{l}</div><List>{cs.map((c) => <ChangeRow key={c.id} c={c} now={now} />)}</List></div>)}</div>;
}

const KIND_ICON: Record<Kind, string> = { pricing: "hash", page: "plus", home: "home", removed: "x" };
function ChangeRow({ c, now }: { c: Change; now: number }) {
  const [open, setOpen] = useState(false); const router = useRouter();
  const diff = !!(c.before || c.after);
  const toBrief = () => { const id = act.addOwn(c.idea!, { plan: true }); if (id) { act.startPage(id); act.notify(`Brief started: “${c.idea}”`, `/content/${id}`); router.push(`/content/${id}`); } };
  // One button per row: a new page becomes a brief; a before → after opens in place; else the page itself.
  const btn = c.idea ? <button className="btn small" title={`Plans “${c.idea}” in Search and starts the brief`} onClick={(e) => { e.stopPropagation(); toBrief(); }}>Turn into brief<SearchCost /></button>
    : diff ? <button className="btn small" aria-expanded={open} onClick={(e) => { e.stopPropagation(); setOpen(!open); }}>{open ? "Hide change" : "See change"}</button>
    : c.url && c.kind !== "removed" ? <a className="btn small" href={c.url} target="_blank" rel="noopener noreferrer" onClick={(e) => e.stopPropagation()}>Open page</a> : null;
  return <>
    <Row onClick={diff ? () => setOpen(!open) : undefined} icon={<span className="wfav"><Favicon domain={c.domain} size={22} /><span className="wbadge"><Icon name={KIND_ICON[c.kind] ?? "globe"} size={10} /></span></span>}
      title={<>{c.text}{!c.seen && <span className="tag acc wworth" title="Since you last marked changes seen">New</span>}</>}
      meta={<>{nameOf(c.domain)} · {timeAgo(Date.parse(c.at), now)}</>}
      right={btn} />
    {open && diff && <div className="wdiff">
      {c.before && <del style={{ whiteSpace: "pre-line" }}>{c.before}</del>}
      {c.before && c.after && <Icon name="arrow" size={13} />}
      {c.after && <ins style={{ whiteSpace: "pre-line" }}>{c.after}</ins>}
    </div>}
  </>;
}
