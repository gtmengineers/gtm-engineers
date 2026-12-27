"use client";
import { everyVisible } from "@/lib/poll";
// Competitors in live mode. Up to 50 competitors, each a full row
// with its logo, name and a few real numbers (website visits, keywords, ads running, LinkedIn followers) and its latest
// move. A row opens the competitor's own page; Edit lives there. You're pinned on top for reference.
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { Shell } from "@/components/shell";
import { competitorMarket } from "@/lib/site-read";
import { Empty, PageHeader, Skel } from "@/components/ui";
import { Delta, Favicon } from "@/components/datatable";
import { CreditTag } from "@/components/credits";
import { RunChecklist, type Progress } from "@/components/ask-ui";
import { COMPETITOR_LIMIT, useStore } from "@/lib/store";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { nameOf } from "@/lib/competitors";
import { AddCompetitor, presetNow, Tracking, useTracking, type Comp } from "@/components/competitor-tracking";
import { AccountsGrid } from "@/components/competitor-accounts";

type M = { traffic: number; nonbrand: number; brandShare: number; keywords: number; top10: number; refDomains: number | null; authority: number | null; source?: string };
type Site = { domain: string; mine: boolean; at: string; metrics: M; prev: M | null };
type Data = { period: string | null; previous: string | null; running: boolean; progress?: Progress | null; markets: { market: string; sites: Site[] }[] };

const n = (v: number | null | undefined) => (v === null || v === undefined ? "–" : Math.round(v).toLocaleString("en-US"));
const short = (v: number | null | undefined) => (v === null || v === undefined ? "–" : v >= 1e6 ? `${Math.round(v / 1e5) / 10}M` : v >= 1e4 ? `${Math.round(v / 1e3)}K` : v >= 1e3 ? `${Math.round(v / 100) / 10}K` : String(Math.round(v)));
const month = (p: string | null) => (p ? new Date(`${p}-15`).toLocaleDateString("en-US", { month: "long", year: "numeric" }) : "");
const ago = (at: string) => { const d = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 864e5)); return d === 0 ? "today" : d === 1 ? "yesterday" : d < 30 ? `${d} days ago` : new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric" }); };
/** The name a competitor goes by: what their site calls itself, else from the domain. */
export const displayName = (domain: string, name?: string | null) => (name && name.length <= 40 ? name : nameOf(domain));

export function CompetitorsLive() {
  const s = useStore();
  const [d, setD] = useState<Data | null>(null);
  const [err, setErr] = useState("");
  const [asked, setAsked] = useState(false);
  const tr = useTracking(); const [adding, setAdding] = useState(false);
  // Overview (the numbers) or Accounts (where each competitor's LinkedIn; ads and people are set).
  const [tab, setTab] = useState<"overview" | "accounts">("overview"); const [focus, setFocus] = useState<string | null>(null);
  useEffect(() => { const u = new URLSearchParams(location.search); if (u.get("tab") === "accounts") setTab("accounts"); setFocus(u.get("focus")); }, []);
  const go = (t: "overview" | "accounts", f: string | null = null) => { setTab(t); setFocus(f); history.replaceState(null, "", t === "accounts" ? `?tab=accounts${f ? `&focus=${encodeURIComponent(f)}` : ""}` : location.pathname); };
  const load = useCallback(() => fetch("/api/search/competitors", { cache: "no-store" }).then((r) => r.ok ? r.json() : Promise.reject(r.status)).then(setD).catch(() => setErr("Couldn't load competitors. Try again in a moment.")), []);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => { if (!d?.running && !asked) return; return everyVisible(() => void load(), 2000); }, [d?.running, asked, load]);
  useEffect(() => { if (d && !d.running && asked && d.period) setAsked(false); }, [d, asked]);
  const refresh = async () => { setAsked(true); await fetch("/api/search/competitors", { method: "POST", headers: { "content-type": "application/json" }, body: "{}" }).catch(() => {}); void load(); };
  const market = competitorMarket(s.context) ?? "a country you pick";
  const busy = d?.running || asked;
  const list = s.competitors.filter((c) => c.on || c.mine);
  const active = s.competitors.filter((c) => c.on).length;
  const sites = d?.markets[0]?.sites ?? [];
  const siteOf = (domain: string) => sites.find((x) => x.domain === domain);
  const compOf = (domain: string) => tr.d?.competitors.find((c) => c.domain === domain);
  const full = active >= COMPETITOR_LIMIT;
  // Added here but not on the server's list yet (it's saved a moment later): shown as "Finding…" and read again until
  // it arrives.
  const finding = tr.d ? s.competitors.filter((c) => c.on && c.mine && !tr.d!.competitors.some((x) => x.domain === c.domain.replace(/^www\./, ""))).map((c) => c.domain) : [];
  const { load: trLoad } = tr;
  useEffect(() => { if (!finding.length) return; return everyVisible(() => void trLoad(), 2000); }, [finding.length, trLoad]);
  const me = sites.find((x) => x.mine);
  const order = [...list].sort((a, b) => (siteOf(b.domain)?.metrics.nonbrand ?? -1) - (siteOf(a.domain)?.metrics.nonbrand ?? -1));
  const action = <>
    <Link className="btn" href="/competitors/research" title="Every ad they run, what they say, the keywords they pay for and their landing pages">Ad research</Link>
    {d?.period && <Link className="btn" href="/competitors/compare" title="Every number side by side, and site structure section by section">Compare</Link>}
    <button className="btn primary" disabled={!tr.d || full} title={full ? `${COMPETITOR_LIMIT} is the most · remove one to add another` : undefined} onClick={() => setAdding(true)}><Icon name="plus" size={13} />Add competitor</button>
  </>;
  return (
    <Shell>
      <PageHeader title="Competitors" sub={<span>{active} of {COMPETITOR_LIMIT} competitors · {market}{d?.period ? ` · Google data ${month(d.period)}` : ""}</span>} actions={action} />
      {adding && tr.d && <AddCompetitor data={tr.d} reload={async () => { await tr.load(); void load(); }} onClose={(d) => { setAdding(false); void tr.load(); if (d) go("accounts", d); }} />}
      {tr.d && list.length > 0 && <div style={{ marginBottom: 16 }}><Tracking data={tr.d} reload={tr.load} /></div>}
      {d?.progress && <div style={{ marginBottom: 16 }}><RunChecklist title="Reading competitors in Google" doneText="Competitor data read" p={d.progress} /></div>}
      {err ? <Empty title="Competitors didn't load" text={err} />
        : !d ? <div className="cl">{[0, 1, 2, 3].map((i) => <div key={i} className="cl-row"><Skel w={40} h={40} r={10} /><Skel w="60%" /><Skel w="40%" /></div>)}</div>
        : !list.length ? <Empty icon="users" title="Add your competitors" text={`Up to ${COMPETITOR_LIMIT}. Add a website and we find their LinkedIn, ads and leaders for you.`} action={tr.d ? <button className="btn primary" onClick={() => setAdding(true)}><Icon name="plus" size={13} />Add a competitor</button> : null} />
        : <>
          <div className="tabs" style={{ marginBottom: 16 }}>{([["overview", "Overview"], ["accounts", "Accounts"]] as const).map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => go(k)}>{l}</button>)}</div>
          {tab === "accounts" ? (tr.d ? <AccountsGrid data={tr.d} reload={tr.load} focus={focus} finding={finding} /> : <Skel w="100%" h={160} />) : <>
          {!d.period && !busy && <div className="cl-note small"><span className="grow">Their Google numbers haven&apos;t been read yet.</span><button className="btn small" onClick={refresh}>Read them now<CreditTag action="search.competitor_research" units={active + 1} /></button></div>}
          <div className="cl" role="list">
            {s.context?.site && <Row you domain={s.context.site} name={s.context.company} site={me} />}
            {order.map((c) => <Row key={c.domain} domain={c.domain} site={siteOf(c.domain)} comp={compOf(c.domain)} paused={!c.on} reading={!!busy && !siteOf(c.domain)} trackingOn={!!tr.d && presetNow(tr.d) !== "off"} />)}
          </div>
          <div className="row tiny dim" style={{ marginTop: 10, gap: 12, flexWrap: "wrap" }}>
            <span>Website visits are estimates from each site&apos;s top {n(400)} searches, like any SEO tool{me?.metrics.source === "search_console" ? "; yours are real, from Search Console" : ""}.</span>
            {d.period && <button className="linkbtn tiny" disabled={busy} onClick={refresh}>{busy ? "Reading…" : "Read Google data again"}</button>}
          </div>
          </>}
        </>}
    </Shell>
  );
}

/** One competitor: logo, name, the numbers that matter, its latest move; the whole row opens its page. */
function Row({ domain, name, site, comp, paused, reading, you, trackingOn }: { domain: string; name?: string; site?: Site; comp?: Comp; paused?: boolean; reading?: boolean; you?: boolean; trackingOn?: boolean }) {
  const m = site?.metrics; const delta = m && site?.prev ? Math.round(((m.nonbrand - site.prev.nonbrand) / Math.max(1, site.prev.nonbrand)) * 100) : null;
  const ads = comp ? [["linkedin", comp.adsRunning?.linkedin], ["google", comp.adsRunning?.google], ["meta", comp.adsRunning?.meta]].filter(([, v]) => (v as number) > 0) as [string, number][] : [];
  // "Tracked" only when tracking actually runs for them (not just switched on with every schedule off).
  const tracked = trackingOn && comp && !paused ? Object.values(comp.track).filter(Boolean).length : 0;
  const inner = <>
    <span className="cl-logo"><Favicon domain={domain} size={28} /></span>
    <span className="cl-who">
      <span className="row" style={{ gap: 8 }}><b className="cl-name">{you ? (name || nameOf(domain)) : displayName(domain, comp?.name)}</b>{you ? <span className="tag acc">You</span> : paused ? <span className="tag mute">Paused</span> : tracked ? <span className="tag ok">Tracked</span> : null}</span>
      <span className="small dim">{domain}</span>
    </span>
    <Stat area="s1" label="Website visits / mo" tip="Estimated visits from Google searches that don't name them, the part you can win">
      {reading ? <Skel w={56} /> : m ? <><b>{short(m.nonbrand)}</b>{delta !== null && <Delta n={delta} pct />}</> : <span className="dim">Not read yet</span>}
    </Stat>
    <Stat area="s2" label="Keywords" tip="Google searches they rank for; top 10 in brackets">{reading ? <Skel w={48} /> : m ? <><b>{short(m.keywords)}</b><span className="dim small">({short(m.top10)} top 10)</span></> : <span className="dim">–</span>}</Stat>
    <Stat area="s3" label="Ads running" tip="On LinkedIn, Google and Meta, from their ad libraries">{you ? <span className="dim">–</span> : ads.length ? <span className="cl-ads">{ads.map(([p, v]) => <span key={p} className="row" style={{ gap: 4 }}><ToolLogo name={p} size={14} /><b>{short(v)}</b></span>)}</span> : <span className="dim">{comp?.lookedAt ? "None" : "–"}</span>}</Stat>
    <Stat area="s4" label="LinkedIn followers">{comp?.show.linkedin.followers ? <b>{short(comp.show.linkedin.followers)}</b> : <span className="dim">–</span>}</Stat>
    <span className="cl-latest small">{you ? <span className="dim">Your site, for reference</span> : comp?.latest ? <><span className="dim">Latest:</span> {comp.latest.text} <span className="dim">· {ago(comp.latest.at)}</span></> : <span className="dim">No changes seen yet</span>}</span>
    <Icon name="chevron" size={16} />
  </>;
  return <Link role="listitem" href={`/competitors/${domain}`} className={`cl-row${you ? " you" : ""}${paused ? " off" : ""}`}>{inner}</Link>;
}
function Stat({ label, tip, children, area }: { label: string; tip?: string; children: React.ReactNode; area: string }) {
  return <span className="cl-stat" title={tip} style={{ gridArea: area }}><span className="cl-num">{children}</span><span className="tiny dim">{label}</span></span>;
}
