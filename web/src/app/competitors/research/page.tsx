"use client";
// Competitor research (231): one dedicated place to see everything competitors run. At a glance, Ads,
// Messages, Search ads, Landing pages. Every finding has a next step. Data: the weekly ad checks (on by default) into
// the shared warehouse, each picture read once.
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { Shell } from "@/components/shell";
import { Empty, PageHeader } from "@/components/ui";
import { Favicon } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { money, n0 } from "@/lib/ads-format";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

type Tab = "glance" | "ads" | "messages" | "search" | "pages";
const TABS: [Tab, string][] = [["glance", "At a glance"], ["ads", "Ads"], ["messages", "Messages"], ["search", "Search ads"], ["pages", "Landing pages"]];
const PLAT: Record<string, string> = { meta: "Meta", google: "Google", linkedin: "LinkedIn", tiktok: "TikTok" };

export default function Research() {
  const [tab, setTab] = useState<Tab>(() => (typeof window !== "undefined" && (TABS.map((t) => t[0]) as string[]).includes(location.hash.slice(1)) ? location.hash.slice(1) as Tab : "glance"));
  const go = (t: Tab) => { setTab(t); history.replaceState(null, "", `#${t}`); };
  useEffect(() => { const on = () => { const h = location.hash.slice(1); if ((TABS.map((t) => t[0]) as string[]).includes(h)) setTab(h as Tab); }; window.addEventListener("hashchange", on); return () => window.removeEventListener("hashchange", on); }, []);
  return (
    <Shell>
      <PageHeader back={["/competitors", "Competitors"]} title="Competitor research" sub="Every ad they run on Meta, Google, LinkedIn and TikTok, what they say, the keywords they pay for and where they send people · checked every Monday" />
      <div className="seg" role="tablist" style={{ marginBottom: 20 }}>{TABS.map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => go(k)}>{l}</button>)}</div>
      {tab === "glance" && <Glance go={go} />}
      {tab === "ads" && <Ads />}
      {tab === "messages" && <Messages />}
      {tab === "search" && <SearchAds />}
      {tab === "pages" && <Pages />}
    </Shell>
  );
}

function useView<T>(view: string, qs = "") {
  const [d, setD] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/competitors/research?view=${view}${qs}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(j.error ?? "Couldn't load"); else { setErr(""); setD(j); } }).catch(() => setErr("Couldn't load")), [view, qs]);
  useEffect(() => { void load(); }, [load]);
  return { d, err, load };
}
const Loading = ({ err }: { err: string }) => err ? <div className="nudge small" role="alert">{err}</div> : <div className="small dim">Loading…</div>;
const NoComps = () => <Empty icon="users" title="Add your competitors first" text="Add 4 or 5 on Competitors. We find their ads on Meta, Google, LinkedIn and TikTok and check them every Monday." action={<Link className="btn primary" href="/competitors">Add competitors</Link>} />;

type G = { rows: { domain: string; per: Record<string, number>; running: number; fresh: number; stopped: number; longest: { days: number; headline: string | null; platform: string } | null; angle: string | null; offer: string | null; launches: number[] }[];
  weeks: string[]; share: { domain: string; n: number; pct: number }[]; moves: { text: string; domain: string }[]; read: number; total: number };
function Glance({ go }: { go: (t: Tab) => void }) {
  const { d, err } = useView<G>("glance");
  if (!d) return <Loading err={err} />;
  if (!d.rows.length) return <NoComps />;
  const max = Math.max(1, ...d.rows.flatMap((r) => r.launches));
  return (
    <div className="col" style={{ gap: 20 }}>
      <div className="tcard" style={{ padding: 16, background: "var(--acc-soft)" }}>
        <div className="tiny" style={{ fontWeight: 600, letterSpacing: ".06em", textTransform: "uppercase", color: "var(--acc)" }}>This week · what matters</div>
        {d.moves.length ? <ol className="small" style={{ margin: "8px 0 0", paddingLeft: 20 }}>{d.moves.map((m) => <li key={m.text}>{m.text} · <button className="linkbtn small" onClick={() => go("ads")}>See the ads</button></li>)}</ol>
          : <div className="small" style={{ marginTop: 6 }}>Nothing big moved this week. {d.total ? `${n0(d.total)} ads on file, ${n0(d.read)} read.` : "Their ads appear after the first Monday check, or open a competitor and Look for ads."}</div>}
      </div>
      <div className="tcard"><div className="tscroll"><table className="dt ah">
        <thead><tr><th>Competitor</th>{Object.keys(PLAT).map((p) => <th key={p} className="num">{PLAT[p]}</th>)}<th className="num">New / stopped (7d)</th><th>Longest running</th><th>Main message</th><th>Main offer</th></tr></thead>
        <tbody>{d.rows.map((r) => <tr key={r.domain}>
          <td><Link className="row lnk" style={{ gap: 8 }} href={`/competitors/${r.domain}`}><Favicon domain={r.domain} size={16} />{r.domain}</Link>
            <Link className="tiny dim" style={{ display: "block", marginLeft: 24 }} href={`/competitors/${r.domain}`} title="The LinkedIn page, Google advertiser and Facebook page we matched to them, with Change to paste the right one">Pages we matched · Change</Link></td>
          {Object.keys(PLAT).map((p) => <td key={p} className="num">{r.per[p] ? n0(r.per[p]!) : <span className="dim">{p === "tiktok" ? "–" : "0"}</span>}</td>)}
          <td className="num">+{r.fresh} / −{r.stopped}</td>
          <td className="small">{r.longest ? <>{r.longest.days} days <span className="dim">· {PLAT[r.longest.platform]}</span></> : <span className="dim">–</span>}</td>
          <td className="small">{r.angle ?? <span className="dim">–</span>}</td><td className="small">{r.offer ?? <span className="dim">–</span>}</td>
        </tr>)}</tbody>
      </table></div></div>
      <div className="row" style={{ gap: 16, alignItems: "stretch", flexWrap: "wrap" }}>
        <div className="tcard" style={{ padding: 16, flex: "1 1 320px", minWidth: 0 }}>
          <b className="small">Share of ads running</b>
          <div className="row" style={{ height: 12, borderRadius: 99, overflow: "hidden", margin: "10px 0", gap: 0, boxShadow: "var(--ring2)" }}>{d.share.filter((s) => s.n).map((s, i) => <span key={s.domain} title={`${s.domain}: ${s.n} ads (${s.pct}%)`} style={{ width: `${s.pct}%`, height: "100%", background: `color-mix(in srgb, var(--acc) ${100 - i * 15}%, var(--n100))` }} />)}</div>
          <div className="tiny dim">{d.share.filter((s) => s.n).map((s) => `${s.domain} ${s.pct}%`).join(" · ") || "No ads running"} · counted ads, not spend (spend is never public)</div>
        </div>
        <div className="tcard" style={{ padding: 16, flex: "1 1 420px", minWidth: 0 }}>
          <b className="small">When they launch ads (12 weeks)</b>
          <div style={{ display: "grid", gridTemplateColumns: "110px repeat(12, minmax(0, 1fr))", gap: 3, marginTop: 10, alignItems: "center" }}>
            {d.rows.map((r) => [<span key={r.domain} className="tiny" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{r.domain}</span>,
              ...r.launches.map((n, i) => <i key={`${r.domain}${i}`} title={`${n} new in the week of ${d.weeks[i]}`} style={{ height: 14, borderRadius: 3, background: n ? `color-mix(in srgb, var(--acc) ${30 + Math.round((n / max) * 70)}%, var(--n100))` : "var(--n100)" }} />)])}
          </div>
        </div>
      </div>
      <div className="row tiny dim" style={{ gap: 14, flexWrap: "wrap" }}>
        <span>Where we look:</span><span>Meta, Google, LinkedIn · US ads (wrong page matched? “Change” on the competitor)</span><span>TikTok · Europe only (its library shows ads seen in Europe)</span><span>X, Microsoft · Europe only</span><span>Reddit · no public ads library</span>
      </div>
    </div>
  );
}

type A = { ads: { key: string; platform: string; domain: string; format: string | null; headline: string | null; body: string | null; cta: string | null; landing: string | null; library: string | null; picture: string | null; days: number; running: boolean; tags: any }[]; domains: string[]; angles: Record<string, string>; offers: Record<string, string> };
function Ads() {
  const [f, setF] = useState({ platform: "", domain: "", running: "1", angle: "", sort: "longest" });
  const qs = Object.entries(f).filter(([, v]) => v).map(([k, v]) => `&${k}=${encodeURIComponent(v)}`).join("");
  const { d, err } = useView<A>("ads", qs);
  const sel = (k: keyof typeof f, opts: [string, string][], label: string) => <select className="input" aria-label={label} value={f[k]} onChange={(e) => setF({ ...f, [k]: e.target.value })} style={{ width: "auto" }}>{opts.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>;
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        {sel("domain", [["", "Every competitor"], ...(d?.domains ?? []).map((x) => [x, x] as [string, string])], "Competitor")}
        {sel("platform", [["", "Every platform"], ...Object.entries(PLAT)], "Platform")}
        {sel("running", [["1", "Running now"], ["0", "Stopped"], ["", "Running and stopped"]], "Running")}
        {sel("angle", [["", "Any message"], ...Object.entries(d?.angles ?? {}).map(([k, v]) => [k, v] as [string, string])], "Message")}
        {sel("sort", [["longest", "Longest running first"], ["newest", "Newest first"]], "Sort")}
      </div>
      {!d ? <Loading err={err} /> : !d.domains.length ? <NoComps /> : !d.ads.length ? <Empty icon="image" title="No ads match" text="Change the filters, or wait for Monday's check." /> :
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(230px, 1fr))", gap: 12 }}>
          {d.ads.map((a) => (
            <div key={a.key} className="tcard" style={{ overflow: "hidden", display: "flex", flexDirection: "column" }}>
              {a.picture ? <img src={a.picture} alt={a.headline ?? `${a.domain} ad`} loading="lazy" style={{ width: "100%", aspectRatio: "1 / 1", objectFit: "cover", background: "var(--n100)" }} />
                : <div style={{ aspectRatio: "16 / 9", background: "var(--n50)", padding: 12, fontWeight: 600 }} className="small">{a.headline ?? a.body?.slice(0, 120) ?? "Text ad"}</div>}
              <div className="col" style={{ gap: 6, padding: 12 }}>
                <div className="row small" style={{ gap: 6 }}><ToolLogo name={a.platform} size={14} /><b>{a.domain}</b></div>
                {a.headline && a.picture && <div className="small">{a.headline}</div>}
                <div className="tiny dim">{a.running ? "Running" : "Stopped"} · {a.days} day{a.days === 1 ? "" : "s"}{a.days >= 60 ? " · long run" : ""}{a.format ? ` · ${a.format}` : ""}</div>
                {a.tags && <div className="row" style={{ gap: 4, flexWrap: "wrap" }}>{[a.tags.angle && d.angles[a.tags.angle], a.tags.offer && d.offers[a.tags.offer], a.tags.audience].filter(Boolean).map((t: string) => <span key={t} className="tag mute">{t}</span>)}</div>}
                {a.tags?.words && <div className="tiny dim" title="Words on the picture">“{a.tags.words.slice(0, 120)}”</div>}
                <div className="row tiny" style={{ gap: 10, marginTop: 4 }}>{a.library && <a className="lnk" href={a.library} target="_blank" rel="noopener">In their library</a>}{a.landing && <a className="lnk" href={a.landing} target="_blank" rel="noopener">Landing page</a>}
                  <Link className="lnk" href={`/creatives/make?angle=${encodeURIComponent(a.tags?.hook || a.headline || "")}`}>Make an ad on this angle</Link></div>
              </div>
            </div>
          ))}
        </div>}
    </div>
  );
}

type M = { angles: { domain: string; n: number; by: Record<string, number> }[]; offers: { domain: string; n: number; by: Record<string, number> }[]; labels: { angles: Record<string, string>; offers: Record<string, string> }; gaps: string[]; audiences: { domain: string; list: string[] }[]; hooks: { domain: string; list: { hook: string; days: number }[] }[]; read: number };
function Messages() {
  const { d, err } = useView<M>("messages");
  if (!d) return <Loading err={err} />;
  if (!d.angles.length) return <NoComps />;
  if (!d.read) return <Empty icon="sparkles" title="Their ads haven't been read yet" text="Each new ad is read once after the Monday check: the words on the picture, what it's doing and the offer." />;
  const grid = (rows: M["angles"], labels: Record<string, string>, title: string) => (
    <div className="tcard"><div className="tscroll"><table className="dt ah">
      <thead><tr><th>{title}</th>{rows.map((r) => <th key={r.domain} className="num">{r.domain}</th>)}</tr></thead>
      <tbody>{Object.entries(labels).map(([k, l]) => <tr key={k}><td className="small">{l}</td>{rows.map((r) => <td key={r.domain} className="num">{r.by[k] ? <b>{Math.round((r.by[k]! / Math.max(1, r.n)) * 100)}%</b> : <span className="dim">–</span>}</td>)}</tr>)}</tbody>
    </table></div></div>);
  return (
    <div className="col" style={{ gap: 20 }}>
      {d.gaps.length > 0 && <div className="tcard" style={{ padding: 16 }}><b className="small">Angles nobody is using</b><div className="small" style={{ marginTop: 6 }}>{d.gaps.map((g) => d.labels.angles[g]).join(" · ")}</div>
        <div className="row" style={{ gap: 8, marginTop: 10 }}><Link className="btn small" href="/creatives/make">Make an ad on one</Link><Link className="btn ghost small" href="/social/write">Write a LinkedIn post on one</Link></div></div>}
      {grid(d.angles, d.labels.angles, "What their running ads do")}
      {grid(d.offers, d.labels.offers, "What they ask people to do")}
      <div className="tcard"><div className="tscroll"><table className="dt"><thead><tr><th>Competitor</th><th>Who they speak to</th><th>Hooks of their longest-running ads</th></tr></thead>
        <tbody>{d.audiences.map((a) => <tr key={a.domain}><td>{a.domain}</td><td className="small">{a.list.join(" · ") || <span className="dim">–</span>}</td><td className="small">{(d.hooks.find((h) => h.domain === a.domain)?.list ?? []).map((h) => <div key={h.hook}>“{h.hook}” <span className="dim">· {h.days} days</span></div>)}</td></tr>)}</tbody></table></div></div>
    </div>
  );
}

type S = { domains: string[]; read: string[]; rows: { domain: string; keyword: string; cpc: number | null; cost: number | null; volume: number | null }[]; onBrand: { domain: string; keyword: string }[]; contested: { keyword: string; domains: string[] }[] };
function SearchAds() {
  const { d, err, load } = useView<S>("search"); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(""); const [dom, setDom] = useState("");
  if (!d) return <Loading err={err} />;
  if (!d.domains.length) return <NoComps />;
  const read = async () => { setBusy(true); setMsg(""); const r = await fetch("/api/competitors/research", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "read_paid" }) }).catch(() => null); const j = r ? await r.json().catch(() => ({})) : {}; setBusy(false); if (!r?.ok) setMsg(j.error ?? "Couldn't read them"); else void load(); };
  const rows = d.rows.filter((r) => !dom || r.domain === dom);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
        <span className="small">{d.read.length ? `Read for ${d.read.length} of ${d.domains.length} competitors` : "The Google keywords each competitor pays for, with cost per click and monthly cost"}</span>
        <div className="row" style={{ gap: 8 }}>{d.rows.length > 0 && <Link className="btn" href="/ads/keywords">Build my Google Ads plan</Link>}<button className="btn primary" disabled={busy} onClick={read}>{busy ? "Reading…" : d.read.length ? "Read again" : "Read their Google keywords"}</button><span className="tiny dim" style={{ alignSelf: "center" }}>about {money(d.domains.length * 0.3)}</span></div>
      </div>
      {msg && <div className="small" role="alert" style={{ color: "var(--er)" }}>{msg}</div>}
      {d.onBrand.length > 0 && <div className="tcard" style={{ padding: 14 }}><b className="small">Bidding on your name</b><div className="small" style={{ marginTop: 6 }}>{d.onBrand.map((x) => `${x.domain}: "${x.keyword}"`).join(" · ")}</div><Link className="btn small" style={{ marginTop: 8 }} href="/ads/keywords">Protect it with a brand campaign</Link></div>}
      {d.contested.length > 0 && <div className="small dim">Keywords two or more of them pay for: {d.contested.slice(0, 12).map((c) => c.keyword).join(", ")}</div>}
      {d.rows.length > 0 ? <>
        <select className="input" style={{ width: "auto" }} value={dom} onChange={(e) => setDom(e.target.value)} aria-label="Competitor"><option value="">Every competitor</option>{d.read.map((x) => <option key={x}>{x}</option>)}</select>
        <div className="tcard"><div className="tscroll"><table className="dt ah"><thead><tr><th>Keyword</th><th>Competitor</th><th className="num">Searches / mo</th><th className="num">Cost per click</th><th className="num">Est. monthly cost</th></tr></thead>
          <tbody>{rows.slice(0, 300).map((r) => <tr key={`${r.domain}:${r.keyword}`}><td>{r.keyword}</td><td className="small">{r.domain}</td><td className="num">{r.volume != null ? n0(r.volume) : "–"}</td><td className="num">{r.cpc != null ? money(r.cpc) : "–"}</td><td className="num">{r.cost != null ? money(r.cost, "USD", 0) : "–"}</td></tr>)}</tbody></table></div></div>
        <div className="tiny dim">Costs are estimates from a paid-search data provider, not the competitors' real spend.</div>
      </> : <Empty icon="search" title="Not read yet" text="One read per competitor, at cost. The keywords also feed your Google Ads keyword plan." />}
    </div>
  );
}

type Look = { at: string; key: string; sha: string };
type P = { domains: string[]; due: number; withLanding: number;
  pages: { url: string; domain: string; ads: number; running: number; platforms: string[]; offers: string[]; first: string; shots: { now: Look; before: Look | null; changedAt: string | null; looks: number } | null }[] };
const shotSrc = (k: string) => `/api/competitors/research/shot?k=${encodeURIComponent(k)}`;
const day = (iso: string) => new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" });
function Pages() {
  const { d, err, load } = useView<P>("pages");
  const [busy, setBusy] = useState(""); const [msg, setMsg] = useState(""); const [open, setOpen] = useState<P["pages"][number] | null>(null);
  if (!d) return <Loading err={err} />;
  if (!d.domains.length) return <NoComps />;
  if (!d.pages.length) return <Empty icon="file" title="No landing pages yet" text="Meta and LinkedIn ads give the page they send people to; Google's library doesn't. They appear after the Monday check." />;
  const shoot = async (urls?: string[]) => {
    setBusy(urls ? urls[0]! : "all"); setMsg("");
    const r = await fetch("/api/competitors/research", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "shoot_pages", urls }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) { setMsg(j.error ?? "Couldn't take the screenshots"); return; }
    setMsg(j.looked ? `${j.looked} screenshot${j.looked === 1 ? "" : "s"} taken${j.changed ? ` · ${j.changed} page${j.changed === 1 ? "" : "s"} changed` : ""}${j.failed ? ` · ${j.failed} couldn't be read` : ""}` : "Nothing to take: every page was looked at in the last 6 days");
    void load();
  };
  const changed = d.pages.filter((p) => p.shots?.before).length;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap", alignItems: "center" }}>
        <span className="small dim">{changed ? <><b style={{ color: "var(--ink)" }}>{changed} page{changed === 1 ? "" : "s"} changed</b> since we first looked · </> : null}a new page gets its first screenshot in the Monday check</span>
        <span className="row" style={{ gap: 8, alignItems: "center" }}>
          <LiveStatus className="small dim">{msg}</LiveStatus>
          <button className="btn small" disabled={!!busy || !d.due} title={d.due ? "Pages their running ads send people to, not looked at in 6 days" : "Every page was looked at in the last 6 days"} onClick={() => shoot()}>{busy === "all" ? "Taking screenshots…" : `Take ${d.due || ""} screenshot${d.due === 1 ? "" : "s"}`.replace("Take  ", "Take ")}</button>
          {d.due > 0 && <span className="tiny dim" title="At cost">about {money(d.due * 0.002)}</span>}
        </span>
      </div>
      <div className="tcard"><div className="tscroll"><table className="dt ah"><thead><tr><th style={{ width: 132 }}>Looks like</th><th>Page their ads send people to</th><th>Competitor</th><th className="num">Ads running</th><th className="num">Ads in all</th><th>Platforms</th><th>Offer</th><th /></tr></thead>
        <tbody>{d.pages.map((p) => <tr key={p.url}>
          <td>{p.shots ? <button className="lp-thumb" onClick={() => setOpen(p)} aria-label={`See ${p.url} before and after`}><img src={shotSrc(p.shots.now.key)} alt="" loading="lazy" /></button>
            : <button className="btn ghost small" disabled={!!busy} onClick={() => shoot([p.url])} title="One screenshot, about $0.002">{busy === p.url ? "Taking…" : "Take a screenshot"}</button>}</td>
          <td className="small"><a className="lnk" href={p.url} target="_blank" rel="noopener">{p.url.replace(/^https?:\/\/(www\.)?/, "").slice(0, 70)}</a>
            {p.shots && <div className="tiny dim" style={{ marginTop: 2 }}>{p.shots.before ? <><span className="tag warn">Changed {day(p.shots.changedAt!)}</span> <button className="linkbtn tiny" onClick={() => setOpen(p)}>Before and after</button></> : <>Same since {day(p.shots.now.at)}</>}</div>}</td>
          <td className="small">{p.domain}</td><td className="num">{p.running}</td><td className="num">{p.ads}</td>
          <td className="small">{p.platforms.map((x) => PLAT[x]).join(", ")}</td><td className="small">{p.offers.join(", ") || "–"}</td><td><Link className="btn ghost small" href={`/pages/new?from=link&url=${encodeURIComponent(p.url)}`}>Make one like it</Link></td></tr>)}</tbody></table></div></div>
      <div className="tiny dim">"Make one like it" starts a page in the page builder from that page's sections, in your words. Screenshots are at cost, about $0.002 a page.</div>
      {open?.shots && <div className="lp-modal" role="dialog" aria-modal="true" aria-label="Before and after" onClick={(e) => { if (e.target === e.currentTarget) setOpen(null); }}>
        <div className="lp-modal-in">
          <div className="row" style={{ justifyContent: "space-between", gap: 12, alignItems: "center" }}>
            <div style={{ minWidth: 0 }}><b>{open.url.replace(/^https?:\/\/(www\.)?/, "")}</b><div className="tiny dim">{open.domain} · {open.shots.looks} look{open.shots.looks === 1 ? "" : "s"} · {open.running} ads running</div></div>
            <span className="row" style={{ gap: 8 }}><button className="btn ghost small" disabled={!!busy} onClick={() => shoot([open.url])}>{busy === open.url ? "Taking…" : "Look again"}</button><button className="btn ghost small" onClick={() => setOpen(null)} aria-label="Close">✕</button></span>
          </div>
          <div className="lp-ba">
            {open.shots.before && <figure><figcaption className="small"><b>Before</b> <span className="dim">· {day(open.shots.before.at)}</span></figcaption><img src={shotSrc(open.shots.before.key)} alt={`${open.url} before`} /></figure>}
            <figure><figcaption className="small"><b>{open.shots.before ? "Now" : "Latest look"}</b> <span className="dim">· {day(open.shots.now.at)}{open.shots.before ? ` · changed ${day(open.shots.changedAt!)}` : ""}</span></figcaption><img src={shotSrc(open.shots.now.key)} alt={`${open.url} now`} /></figure>
          </div>
          {!open.shots.before && <div className="small dim">No change seen yet. Each Monday check and "Look again" add a look; when the page changes, the two show side by side.</div>}
        </div>
      </div>}
    </div>
  );
}
