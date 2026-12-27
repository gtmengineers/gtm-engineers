"use client";
// A competitor's own page, live.
// Header: their logo, name, site, and Edit (their accounts and people) and Pause. A strip of their numbers. Tabs:
// Overview (latest moves, the accounts we follow), Google (top pages, keywords), Ads, LinkedIn, Changes, Site structure.
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, SkelTable } from "@/components/ui";
import { Delta, Favicon } from "@/components/datatable";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { StructureTab } from "@/components/site-structure";
import { act } from "@/lib/store";
import { nameOf } from "@/lib/competitors";
import { AccountLines, type Comp } from "@/components/competitor-tracking";

type Kw = { k: string; sv: number; kd: number | null; pos: number; t: number; url: string };
type One = {
  domain: string; mine: boolean; onList: boolean; paused: boolean; comp: Comp | null;
  google: { period: string; market: string; at: string; metrics: any; prev: any; pages: { url: string; t: number; keywords: number; top: string }[]; keywords: Kw[] } | null;
  linkedin: { url: string | null; followers: number | null; perWeek: number | null; avgEng: number | null; posts: { text: string; url: string; at: string; likes: number; comments: number; format: string }[] } | null;
  ads: { platform: string; headline: string | null; body: string | null; picture: string | null; url: string | null; format: string | null; running: boolean; first_seen: string; last_seen: string }[];
  /** Ads we've read that still run, by channel: the one count every tile and tab shows. */ adCounts?: Record<string, number>;
  changes: { kind: string; text: string; before: string | null; after: string | null; url: string | null; at: string }[];
};
type Tab = "overview" | "google" | "ads" | "linkedin" | "changes" | "structure";

const n = (v: number | null | undefined) => (v === null || v === undefined ? "–" : Math.round(v).toLocaleString("en-US"));
const path = (u: string) => { try { const x = new URL(u); return x.pathname === "/" ? "/" : x.pathname; } catch { return u; } };
const day = (at: string) => new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric" });
const month = (p: string) => new Date(`${p}-15`).toLocaleDateString("en-US", { month: "long", year: "numeric" });
const PLATFORM: Record<string, string> = { linkedin: "LinkedIn", google: "Google", meta: "Facebook, Instagram" };
const KIND_ICON: Record<string, string> = { ads: "image", ads_stopped: "image", pricing: "zap", home: "home", page: "file", removed: "x", post: "at" };

export function CompetitorPage({ domain }: { domain: string }) {
  const [d, setD] = useState<One | null>(null); const [err, setErr] = useState("");
  const [tab, setTab] = useState<Tab>("overview");
  const load = useCallback(async () => { const r = await fetch(`/api/competitors/one?domain=${encodeURIComponent(domain)}`, { cache: "no-store" }).catch(() => null); if (r?.ok) setD(await r.json()); else setErr("Couldn't load this competitor. Try again."); }, [domain]);
  useEffect(() => { void load(); const t = new URLSearchParams(location.search).get("tab"); if (t) setTab(t as Tab); }, [load]);
  const c = d?.comp; const g = d?.google; const m = g?.metrics;
  const name = d?.mine ? "Your site" : c?.name && c.name.length <= 40 ? c.name : nameOf(domain);
  // One count source: the ads we've read and still see running, per channel. The library's own
  // total (often far bigger, every country) is only in the hover.
  const running = (p: string) => d?.adCounts?.[p] ?? (d?.ads ?? []).filter((a) => a.platform === p && a.running).length;
  const adsFound = c ? { linkedin: running("linkedin"), google: running("google"), meta: running("meta") } : { linkedin: 0, google: 0, meta: 0 };
  const libTotal = c ? { linkedin: c.show.li_ads?.n, google: c.show.g_ads?.n, meta: c.show.meta_ads?.n } as Record<string, number | null | undefined> : {};
  const adsTip = (["linkedin", "google", "meta"] as const).map((p) => `${PLATFORM[p]}: ${n(adsFound[p])} running we've read${libTotal[p] && libTotal[p]! > adsFound[p] ? ` · ${n(libTotal[p])} in its ad library, all countries` : ""}`).join("\n");
  const delta = m && g?.prev ? Math.round(((m.nonbrand - g.prev.nonbrand) / Math.max(1, g.prev.nonbrand)) * 100) : null;
  const tabs: [Tab, string, number?][] = d?.mine ? [["google", "Google"]] : [["overview", "Overview"], ["google", "Google"], ["ads", "Ads", adsFound.linkedin + adsFound.google + adsFound.meta], ["linkedin", "LinkedIn"], ["changes", "Changes", d?.changes.length], ["structure", "Site structure"]];
  const cur: Tab = d?.mine && tab !== "google" ? "google" : tab;
  const go = (t: Tab) => { setTab(t); history.replaceState(null, "", `?tab=${t}`); window.scrollTo({ top: 0, behavior: "smooth" }); };
  return (
    <Shell>
      <PageHeader back={["/competitors", "Competitors"]} icon={<span className="cp-logo"><Favicon domain={domain} size={32} /></span>} title={name}
        sub={<span className="row" style={{ gap: 8 }}><a href={`https://${domain}`} target="_blank" rel="noreferrer" className="trk-out">{domain}<Icon name="out" size={11} /></a>{d?.paused && <span className="tag mute">Paused</span>}</span>}
        actions={c ? <>
          <Link className="btn" href={`/competitors?tab=accounts&focus=${encodeURIComponent(domain)}`}><Icon name="pen" size={13} />Edit accounts</Link>
          <button className="btn ghost" onClick={() => { act.toggleCompetitor(domain); setTimeout(() => void load(), 1500); }}>{d?.paused ? "Resume" : "Pause"}</button>
        </> : null} />
      {err ? <Empty title="Couldn't load this competitor" text={err} /> : !d ? <SkelTable rows={5} cols={4} /> : <>
        <div className="cp-stats">
          <Big label="Website visits / mo" tip="Estimated visits from Google searches that don't name them">{m ? <>{n(m.nonbrand)}{delta !== null && <Delta n={delta} pct />}</> : <span className="dim">Not read yet</span>}</Big>
          <Big label="Keywords">{m ? <>{n(m.keywords)}<span className="cp-sub">{n(m.top10)} in the top 10</span></> : <span className="dim">–</span>}</Big>
          <Big label="Linking sites">{m?.refDomains != null ? n(m.refDomains) : <span className="dim">–</span>}</Big>
          {!d.mine && <Big label="Ads running" tip={adsTip}>{adsFound.linkedin || adsFound.google || adsFound.meta ? <span className="cp-ads">{(["linkedin", "google", "meta"] as const).filter((p) => adsFound[p]).map((p) => <span key={p} aria-label={`${PLATFORM[p]} ${adsFound[p]}`}><ToolLogo name={p} size={16} />{n(adsFound[p])}<span className="cp-sub">{p === "meta" ? "Meta" : PLATFORM[p]}</span></span>)}</span> : <span className="dim">{c?.lookedAt ? "None" : "–"}</span>}</Big>}
          {!d.mine && <Big label="LinkedIn followers">{d.linkedin?.followers ?? c?.show.linkedin.followers ? <>{n(d.linkedin?.followers ?? c?.show.linkedin.followers)}{d.linkedin?.perWeek ? <span className="cp-sub">{d.linkedin.perWeek} posts a week</span> : null}</> : <span className="dim">–</span>}</Big>}
        </div>
        {g && <div className="tiny dim" style={{ margin: "-6px 0 16px" }}>Google data for {g.market}, {month(g.period)} · estimates from their top 400 searches{m?.source === "search_console" ? " (yours: real clicks from Search Console)" : ""}</div>}
        {tabs.length > 1 && <div className="tabs" style={{ marginBottom: 18 }}>{tabs.map(([k, l, c2]) => <button key={k} className={cur === k ? "on" : ""} onClick={() => { setTab(k); history.replaceState(null, "", `?tab=${k}`); }}>{l}{c2 ? <span className="dim"> {c2}</span> : null}</button>)}</div>}

        {/* Overview: every level at a glance, each a preview that opens its tab. */}
        {cur === "overview" && c && <div className="col" style={{ gap: 28 }}>
          <Sec title="Ads" onOpen={() => go("ads")} more="See all ads"
            right={<span className="cp-adcounts">{(["linkedin", "google", "meta"] as const).map((p) => <button key={p} className="cp-adcount" onClick={() => go("ads")} title={`${PLATFORM[p]} ads running, that we've read${libTotal[p] && libTotal[p]! > adsFound[p] ? ` · ${n(libTotal[p])} in its ad library` : ""}`}><ToolLogo name={p} size={14} />{adsFound[p] ? n(adsFound[p]) : <span className="dim">0</span>}</button>)}</span>}>
            {d.ads.length ? <AdCards list={d.ads.filter((a) => a.running).slice(0, 4)} c={c} />
              : <div className="cp-empty small dim">{c.lookedAt ? "No ads running on LinkedIn, Google or Meta right now." : "Their ads show here once tracking checks their ad libraries."}</div>}
          </Sec>
          <div className="cp-two">
            <Sec title="LinkedIn" onOpen={() => go("linkedin")} more="Open LinkedIn">
              {d.linkedin?.posts.length ? <div className="cp-posts">{d.linkedin.posts.slice(0, 2).map((p, i) => <a key={i} className="cp-post" href={p.url || d.linkedin!.url || undefined} target="_blank" rel="noreferrer"><span className="small clamp3">{p.text}</span><span className="tiny dim">{p.at ? day(p.at) : ""}{p.likes ? ` · ${n(p.likes)} reactions` : ""}</span></a>)}</div>
                : <div className="cp-empty small dim">{c.show.linkedin.url ? "Their posts show here once tracking reads their page." : "We haven't found their LinkedIn page yet."}</div>}
              {(c.people ?? []).some((p) => p.on) && <span className="small dim">Following {c.people.filter((p) => p.on).map((p) => p.name).join(", ")}</span>}
            </Sec>
            <Sec title="Google" onOpen={() => go("google")} more="Open Google">
              {g?.keywords.length ? <div className="tcard"><table className="dt"><thead><tr><th>Search that brings them visits</th><th className="num">Position</th><th className="num">Visits</th></tr></thead>
                <tbody>{g.keywords.slice(0, 5).map((k) => <tr key={k.k} className="click" onClick={() => go("google")}><td className="clamp1" style={{ maxWidth: 260 }}>{k.k}</td><td className="num">#{k.pos}</td><td className="num">{n(k.t)}</td></tr>)}</tbody></table></div>
                : <div className="cp-empty small dim">Their Google data shows here once it's read.</div>}
            </Sec>
          </div>
          <div className="cp-two">
            <Sec title="Latest moves" count={d.changes.length} onOpen={() => go("changes")} more="All changes">
              {d.changes.length ? <Changes list={d.changes.slice(0, 5)} /> : <div className="cp-empty small dim">Nothing yet. New ads, pricing and page changes, and their leaders&apos; posts show here once tracking runs.</div>}
            </Sec>
            <Sec title="What we follow" onOpen={() => location.assign(`/competitors?tab=accounts&focus=${encodeURIComponent(domain)}`)} more="Edit in Accounts">
              <AccountLines c={c} readOnly onChanged={() => void load()} />
            </Sec>
          </div>
        </div>}

        {cur === "google" && (!g ? <Empty icon="search" title="Not read yet" text="Their Google data is read when tracking runs, or from Competitors › Read Google data again." /> : <div className="cp-two">
          <section className="col" style={{ gap: 10, minWidth: 0 }}><b>Top pages</b>
            <div className="tcard"><table className="dt"><thead><tr><th>Page</th><th className="num">Visits / mo</th><th>Top search</th></tr></thead>
              <tbody>{g.pages.slice(0, 15).map((p) => <tr key={p.url}><td className="clamp1" style={{ maxWidth: 280 }}><a href={p.url} target="_blank" rel="noreferrer" title={p.url}>{path(p.url)}</a></td><td className="num">{n(p.t)}</td><td className="small dim clamp1" style={{ maxWidth: 220 }}>{p.top}</td></tr>)}</tbody></table></div>
          </section>
          <section className="col" style={{ gap: 10, minWidth: 0 }}><b>Searches that bring them visits</b>
            <div className="tcard"><table className="dt"><thead><tr><th>Search</th><th className="num">Position</th><th className="num">SV</th><th className="num">KD</th><th className="num">Visits</th></tr></thead>
              <tbody>{g.keywords.slice(0, 30).map((k) => <tr key={k.k}><td className="clamp1" style={{ maxWidth: 260 }} title={k.url}>{k.k}</td><td className="num">#{k.pos}</td><td className="num">{n(k.sv)}</td><td className="num">{k.kd ?? "–"}</td><td className="num">{n(k.t)}</td></tr>)}</tbody></table></div>
          </section>
        </div>)}

        {cur === "ads" && c && <Ads list={d.ads} c={c} />}

        {cur === "linkedin" && <div className="cp-two">
          <section className="col" style={{ gap: 10, minWidth: 0 }}>
            <div className="spread"><b>Their LinkedIn page</b>{d.linkedin?.url && <a className="trk-out small" href={d.linkedin.url} target="_blank" rel="noreferrer">Open<Icon name="out" size={11} /></a>}</div>
            {d.linkedin?.posts.length ? <div className="cp-posts">{d.linkedin.posts.map((p, i) => <a key={i} className="cp-post" href={p.url || d.linkedin!.url || undefined} target="_blank" rel="noreferrer">
              <span className="small clamp3">{p.text}</span><span className="tiny dim">{p.at ? day(p.at) : ""}{p.likes ? ` · ${n(p.likes)} reactions` : ""}{p.comments ? ` · ${n(p.comments)} comments` : ""}</span></a>)}</div>
              : <div className="cp-empty small dim">{c?.show.linkedin.url ? "Their posts are read when tracking runs." : "We haven't found their LinkedIn page. Add it in Competitors › Accounts."}</div>}
          </section>
          <section className="col" style={{ gap: 10, minWidth: 0 }}>
            <b>People we follow</b>
            {c && (c.people ?? []).length ? <div className="ct-accs">{c.people.map((p) => <div key={p.url} className="ct-acc-line"><span className="ct-acc-logo"><Icon name="user" size={15} /></span><span className="ct-acc-what"><a className="trk-out" href={p.url} target="_blank" rel="noreferrer">{p.name}<Icon name="out" size={11} /></a>{p.title ? <span className="dim"> · {p.title}</span> : null}</span><span className={`tag ${p.on ? "ok" : "mute"}`}>{p.on ? "Following" : "Off"}</span></div>)}</div>
              : <div className="cp-empty small dim">No one yet. Add their founders or leaders in Competitors › Accounts.</div>}
            {d.changes.some((x) => x.kind === "post") && <><b style={{ marginTop: 8 }}>Their latest posts</b><Changes list={d.changes.filter((x) => x.kind === "post").slice(0, 6)} /></>}
          </section>
        </div>}

        {cur === "changes" && (d.changes.length ? <Changes list={d.changes} /> : <Empty icon="clock" title="No changes yet" text="Pricing, home page and new pages, new or stopped ads, and their leaders' posts show here as tracking finds them." />)}
        {cur === "structure" && <StructureTab domain={domain} />}
      </>}
    </Shell>
  );
}

/** One level of the Overview: a title that opens its tab, a count, and a preview. */
function Sec({ title, count, onOpen, more, right, children }: { title: string; count?: number; onOpen: () => void; more: string; right?: React.ReactNode; children: React.ReactNode }) {
  return <section className="col" style={{ gap: 10, minWidth: 0 }}>
    <div className="cp-sechead"><button className="cp-sectitle" onClick={onOpen}>{title}{count ? <span className="dim"> {count}</span> : null}</button>{right}<span className="grow" /><button className="linkbtn small" onClick={onOpen}>{more} ›</button></div>
    {children}
  </section>;
}
function AdCards({ list, c }: { list: One["ads"]; c: Comp }) {
  const lib = { linkedin: c.show.li_ads?.link, google: c.show.g_ads?.link, meta: c.show.meta_ads?.link } as Record<string, string | undefined>;
  return <div className="cp-adgrid">{list.map((a, i) => <a key={i} className={`cp-ad${a.running ? "" : " off"}`} href={a.url ?? lib[a.platform] ?? undefined} target="_blank" rel="noreferrer">
    {a.picture ? <span className="cp-adimg"><img src={a.picture} alt="" loading="lazy" style={{ objectFit: "contain" }} /></span> : <span className="cp-adimg none"><ToolLogo name={a.platform} size={18} /><span className="tiny dim">Open to see it</span></span>}
    {(a.headline || a.body) && <span className="small clamp3">{a.headline ?? a.body}</span>}
    <span className="tiny dim row" style={{ gap: 6 }}><ToolLogo name={a.platform} size={12} />{a.running ? `Running · seen since ${day(a.first_seen)}` : `Stopped · last seen ${day(a.last_seen)}`}</span>
  </a>)}</div>;
}
function Big({ label, tip, children }: { label: string; tip?: string; children: React.ReactNode }) {
  return <div className="cp-stat" title={tip}><span className="tiny dim">{label}</span><span className="cp-val">{children}</span></div>;
}
function Changes({ list }: { list: One["changes"] }) {
  return <div className="cp-changes">{list.map((x, i) => <div key={i} className="cp-change">
    <span className="cp-ico"><Icon name={KIND_ICON[x.kind] ?? "zap"} size={14} /></span>
    <span className="col" style={{ gap: 2, minWidth: 0 }}><span className="small">{x.url ? <a href={x.url} target="_blank" rel="noreferrer">{x.text}</a> : x.text}</span>
      {(x.before || x.after) && <span className="tiny dim clamp2">{x.before ? `“${x.before}” → ` : ""}{x.after ? `“${x.after}”` : ""}</span>}</span>
    <span className="tiny dim" style={{ whiteSpace: "nowrap" }}>{day(x.at)}</span>
  </div>)}</div>;
}
function Ads({ list, c }: { list: One["ads"]; c: Comp }) {
  const [p, setP] = useState<string>("all");
  const shown = list.filter((a) => p === "all" || a.platform === p);
  const lib = { linkedin: c.show.li_ads?.link, google: c.show.g_ads?.link, meta: c.show.meta_ads?.link } as Record<string, string | undefined>;
  return <div className="col" style={{ gap: 14 }}>
    <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
      <div className="chips">{["all", "linkedin", "google", "meta"].map((k) => <button key={k} className={p === k ? "on" : ""} onClick={() => setP(k)}>{k === "all" ? "All" : <span className="row" style={{ gap: 6 }}><ToolLogo name={k} size={13} />{PLATFORM[k]}</span>}</button>)}</div>
      <span className="grow" />{p !== "all" && lib[p] && <a className="trk-out small" href={lib[p]} target="_blank" rel="noreferrer">See every ad on {p === "google" ? "Google's Ads Transparency" : p === "meta" ? "Meta's Ad Library" : "LinkedIn's Ad Library"}<Icon name="out" size={11} /></a>}
    </div>
    {shown.length ? <AdCards list={shown} c={c} /> : <Empty icon="image" title="No ads seen yet" text="Ads show here once their ad libraries are checked. Turn ads on in Tracking." action={<Link className="btn small" href={`/competitors?tab=accounts&focus=${encodeURIComponent(c.domain)}`}>Open Accounts</Link>} />}
  </div>;
}
