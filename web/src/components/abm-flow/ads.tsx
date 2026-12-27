"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM › Campaigns, Creatives and Pages: the page header, metric strip, tabs, tables and the shared personalised-page
// preview. The account page's Ads and Assets tabs are here too. A page that is also a play step is approved once.
import Link from "next/link";
import { useEffect, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { Hero } from "@/components/abm-page-preview";
import { MetricStrip } from "@/components/datatable";
import { Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { STAGES, STAGE_LABEL, WEEKS, fmtDay, justStarted, quarterWeek, type Account, type Creative, type LandingPage, type Stage } from "@/lib/abm-flow";
import { accById, flow, useAbmFlow } from "@/lib/abm-flow-store";
import { Frame, Logo, StagePill } from "./ui";
import { KV } from "./account";
import { NewCampaign } from "./campaign";
import { useSite } from "./li-setup";
import { HostedPages } from "./lp";
import { LandsOnCell } from "@/components/lands-on";
import { OneAdPage, OneAds } from "./oneads";
import { DesignStrip } from "@/components/lp-pages/design-strip";
import { isLive } from "@/lib/mode";
import { sourceLabel } from "@/lib/report";

// Not running yet is one status: a draft, started from its page.
const STATUS: Record<string, ["good" | "warn" | "mute", string]> = { live: ["good", msg("Live")], ready: ["mute", msg("Draft")], off: ["mute", msg("Draft")], approved: ["good", msg("Approved")], waiting: ["warn", msg("Waiting for you")], paused: ["mute", msg("Paused")] };
export const St = ({ s }: { s: string }) => <Status tone={STATUS[s]![0]}>{tx(STATUS[s]![1])}</Status>;
const pagePreview = (p: LandingPage, on: boolean, dom: string) => <Hero site={`${dom || "yoursite.com"}${p.accountId ? ` · ${p.name}` : ""}`} h1={p.h1} sub={p.sub} logos={[]} proof={p.proof} cta={p.cta} on={on} />;

/** Write a creative: stage, headline and the line under it, shown as the card will look. */
function NewCreative({ close }: { close: () => void }) {
  const [stage, setStage] = useState<Stage>("target"); const [headline, setHeadline] = useState(""); const [line, setLine] = useState("");
  const ok = headline.trim().length > 2;
  return (
    <div className="card" style={{ marginBottom: 16 }}>
      <div className="spread" style={{ marginBottom: 12 }}><b>{t("New creative")}</b><button className="btn ghost small" onClick={close}>{t("Cancel")}</button></div>
      <div className="col" style={{ gap: 10, maxWidth: 520 }}>
        <label className="small">{t("For stage")} <select className="input" style={{ width: "auto", marginLeft: 8, display: "inline-block" }} value={stage} onChange={(e) => setStage(e.target.value as Stage)}>{STAGES.filter((x) => x !== "won").map((x) => <option key={x} value={x}>{tx(STAGE_LABEL[x])}</option>)}</select></label>
        <label className="small">{t("Headline")}<input className="input" value={headline} maxLength={70} placeholder={t("Write your headline")} onChange={(e) => setHeadline(e.target.value)} /></label>
        <label className="small">{t("Line under it")} <span className="dim">{t("optional")}</span><input className="input" value={line} maxLength={90} placeholder={t("Write your text")} onChange={(e) => setLine(e.target.value)} /></label>
        <div className="row" style={{ gap: 8 }}><button className="btn primary" disabled={!ok} title={ok ? undefined : t("Write a headline")} onClick={() => { flow.addCreative({ stage, headline, sub: line }); close(); }}>{t("Add creative")}</button>
          <span className="tiny dim">{t("You wrote it, so it’s approved and ready to pick in a campaign.")}</span></div>
      </div>
    </div>
  );
}

/** A creative: its image (the Creatives agent's), name, and approve or where it runs. */
export function CreativeCard({ c, used }: { c: Creative; used?: number }) {
  return (
    <div className="card" style={{ padding: 0, overflow: "hidden" }}>
      <Link href={`/abm/creatives/${c.id}`} style={{ display: "block", color: "inherit" }} aria-label={t("Open {name}", { name: c.name })}>{c.img ? <img src={c.img} alt={c.headline} style={{ width: "100%", aspectRatio: "1200/627", objectFit: "cover", display: "block" }} />
        : <div style={{ background: c.tint, color: "#fff", padding: 16, minHeight: 110, display: "flex", alignItems: "flex-end", fontWeight: 600, fontSize: "var(--t-lg)", lineHeight: 1.25 }}>{c.headline}</div>}</Link>
      <div style={{ padding: "10px 12px" }}><div className="small"><Link className="lnk" href={`/abm/creatives/${c.id}`}><b>{c.name}</b></Link></div><div className="tiny dim">{c.sub}</div>
        <div className="spread" style={{ marginTop: 8 }}><St s={c.status} />{c.status === "waiting" ? <button className="btn primary small" onClick={() => flow.approveCreative(c.id)}>{t("Approve")}</button> : <span className="tiny dim">{used ? t("In {used} campaign{value2}", { used, value2: used > 1 ? "s" : "" }) : t("Not in a campaign")}</span>}</div></div>
    </div>
  );
}

/** Campaigns (with Results by account) at /abm/ads; Creatives is its own page, /abm/creatives, so the sidebar marks the
 *  right item and each page has its own header. */
export function AbmAds({ view }: { view?: "creatives" }) {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter();
  const tab = view ?? (sp.get("tab") === "accounts" ? "accounts" : "campaigns") as "campaigns" | "creatives" | "accounts";
  const go = (itemText: string) => router.replace(`/abm/ads${itemText === "campaigns" ? "" : `?tab=${itemText}`}`, { scroll: false });
  const inStage = (c: (typeof s.campaigns)[number]) => c.accountId ? 1 : s.accounts.filter((a) => a.stage === c.stage && !s.campaigns.some((x) => x.accountId === a.id)).length;
  const spend = s.campaigns.reduce((n, c) => n + c.spend, 0), clicks = s.campaigns.reduce((n, c) => n + c.clicks, 0), imp = s.campaigns.reduce((n, c) => n + c.impressions, 0);
  const live = new Set(s.campaigns.filter((c) => c.status === "live" && !c.accountId).map((c) => c.stage));
  const reached = s.accounts.filter((a) => live.has(a.stage) || s.campaigns.some((c) => c.accountId === a.id && c.status === "live")).length;
  const waiting = s.creatives.filter((c) => c.status === "waiting").length;
  // Moved a stage within 14 days after its first ad click, in the last 30 days.
  const afterAd = s.accounts.filter((a) => { const ad = (a.signals ?? []).filter((x) => x.kind === "ad" && !x.ignored).map((x) => new Date(x.at).getTime()).sort()[0];
    return ad !== undefined && a.history.some((m) => { const itemText = new Date(m.at).getTime(); return itemText >= ad && itemText - ad <= 14 * 864e5 && Date.now() - itemText < 30 * 864e5; }); }).length;
  const isNew = sp.get("new") === "1";
  const [writing, setWriting] = useState(sp.get("write") === "1");
  // Old links (?tab=creatives) go to the Creatives page.
  useEffect(() => { if (!view && sp.get("tab") === "creatives") router.replace(`/abm/creatives${sp.get("write") ? "?write=1" : ""}`); }, [view, sp, router]);
  if (tab === "creatives") return (
    <Frame tabs="campaigns" title={t("Creatives")} sub={t("For LinkedIn Ads · {value1}", { value1: waiting ? t("{waiting} to approve", { waiting }) : t("{length} approved", { length: s.creatives.length }) })}
      actions={<button className="btn primary" onClick={() => setWriting(true)}>{t("New creative")}</button>}>
      <OneAds />
      {writing && <NewCreative close={() => setWriting(false)} />}
      {!s.creatives.length && !writing && <Empty icon="image" title={t("No creatives yet")} text={t("Write one per stage; campaigns pick from these.")} action={<button className="btn primary" onClick={() => setWriting(true)}>{t("New creative")}</button>} />}
      <div className="grid3" style={{ marginTop: writing ? 16 : 0 }}>{s.creatives.map((c) => <CreativeCard key={c.id} c={c} used={s.campaigns.filter((x) => x.creativeId === c.id).length} />)}</div>
      <div className="small dim" style={{ marginTop: 12 }}>{t("Made by the Creatives agent in your brand. 1:1 creatives can name the account; never a competitor without your yes.")} <Link href="/creatives/sets">{t("Creative sets")}</Link></div>
    </Frame>
  );
  return (
    <Frame tabs="campaigns" title={t("Campaigns")} sub={s.setup.connected.linkedin ? t("LinkedIn Ads · one campaign per stage, 1:1 for big accounts") : t("LinkedIn Ads isn’t connected: ad steps wait")}
      actions={!s.setup.connected.linkedin ? (isLive() ? <a className="btn primary" href="/api/abm/linkedin/start">{t("Connect LinkedIn Ads")}</a> : <button className="btn primary" onClick={() => flow.connect("linkedin")}>{t("Connect LinkedIn Ads")}</button>) : <button className="btn primary" onClick={() => router.replace("/abm/ads?new=1", { scroll: false })}>{t("New campaign")}</button>}>
      {isNew && <NewCampaign close={() => router.replace("/abm/ads", { scroll: false })} done={(id) => router.push(`/abm/ads/${id}`)} />}
      <MetricStrip items={[
        { label: t("Spend"), value: `$${spend.toLocaleString("en-US")}`, sub: <SpendNote /> },
        { label: t("Accounts reached"), value: t("{reached} of {length}", { reached, length: s.accounts.length }), sub: t("by a live campaign") },
        { label: t("Clicks"), value: clicks, sub: imp ? t("{value1}% of {value2} views", { value1: ((clicks / imp) * 100).toFixed(2), value2: imp.toLocaleString("en-US") }) : "–" },
        { label: t("Moved a stage after an ad"), value: afterAd, sub: t("last 30 days") },
      ]} />
      <div className="chips" style={{ margin: "24px 0 16px" }}>
        <button className={tab === "campaigns" ? "on" : ""} onClick={() => go("campaigns")}>{t("Campaigns")} <span className="dim">{s.campaigns.length}</span></button>
        <button className={tab === "accounts" ? "on" : ""} onClick={() => go("accounts")}>{t("Results by account")}</button>
      </div>
      {tab === "campaigns" && !s.campaigns.length && <Empty icon="megaphone" title={t("No campaigns yet")} text={t("One campaign per stage, plus 1:1 for your biggest accounts.")} action={<button className="btn primary" onClick={() => router.replace("/abm/ads?new=1", { scroll: false })}>{t("New campaign")}</button>} />}
      {tab === "campaigns" && s.campaigns.length > 0 && (<>
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>{t("Campaign")}</th><th>{t("For stage")}</th><th className="num" title={t("LinkedIn needs 300+ people, so small accounts share their stage’s campaign; accounts move between campaigns when their stage changes")}>{t("Accounts")}</th><th>{t("Creative")}</th><th>{t("Lands on")}</th><th className="num">{t("Daily")}</th><th className="num">{t("Clicks")}</th><th>{t("Status")}</th><th /></tr></thead>
          <tbody>{s.campaigns.map((c) => { const cr = s.creatives.find((x) => x.id === c.creativeId); return (
            <tr key={c.id} className="click" onClick={() => router.push(`/abm/ads/${c.id}`)}>
              <td><Link className="lnk" href={`/abm/ads/${c.id}`} onClick={(e) => e.stopPropagation()}>{c.name}</Link></td><td><StagePill s={c.stage} /></td><td className="num">{inStage(c)}</td>
              <td>{cr ? <>{cr.name}{cr.status === "waiting" && <span className="tag warn" style={{ marginLeft: 6 }}>{c.status === "live" ? t("new version to approve") : t("approve first")}</span>}</> : <span className="sub">—</span>}</td>
              <td onClick={(e) => e.stopPropagation()}><LandsOnCell url={String(c.li?.ad.url ?? "")} /></td>
              <td className="num">${c.daily}</td><td className="num">{c.clicks || <span className="sub">—</span>}</td><td><St s={c.status} /></td>
              <td className="num" onClick={(e) => e.stopPropagation()}>{c.status === "live" ? <button className="btn ghost small" onClick={() => flow.setCampaign(c.id, "ready")}>{t("Pause")}</button> : <Link className="btn small" href={`/abm/ads/${c.id}`}>{t("Review and start")}</Link>}</td>
            </tr>); })}</tbody>
        </table></div>
      </>)}
      {tab === "accounts" && (
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>{t("Account")}</th><th>{t("Stage")}</th><th>{t("Campaign")}</th><th>{t("Page")}</th><th>{t("Latest")}</th></tr></thead>
          <tbody>{s.accounts.map((a) => { const c = s.campaigns.find((x) => x.accountId === a.id) ?? s.campaigns.find((x) => !x.accountId && x.stage === a.stage); const pg = s.pages.find((p) => p.accountId === a.id);
            return <tr key={a.id} className="click" onClick={() => router.push(`/abm/accounts/${a.id}?tab=ads`)}><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} /><Link className="lnk" href={`/abm/accounts/${a.id}?tab=ads`} onClick={(e) => e.stopPropagation()}>{a.name}</Link></span></td><td><StagePill s={a.stage} /></td>
              <td>{c ? <>{c.name} <span className="sub">· {tx(STATUS[c.status]![1])}</span></> : <span className="sub">—</span>}</td><td>{pg ? t("{visits} visits", { visits: pg.visits }) : <span className="sub">{t("Shared page")}</span>}</td><td className="sub">{a.latest}</td></tr>; })}</tbody>
        </table></div>
      )}
    </Frame>
  );
}

export function AbmPages() {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter(); const site = useSite();
  const sel = s.pages.find((p) => p.id === sp.get("p")) ?? s.pages.find((p) => p.status === "waiting") ?? s.pages[0];
  const dom = site.domain || t("your site");
  return (
    <Frame tabs="campaigns" title={t("Pages")} sub={isLive() ? t("A version of each page for every target company · hosted on your subdomain") : t("{dom}, personalized by the website tag · same address, your normal page for everyone else", { dom })}
      actions={<Link className={isLive() ? "btn primary" : "btn"} href="/pages/new?from=abm">{t("New page")}</Link>}>
      {isLive() && <HostedPages />}
      {isLive() && s.pages.length > 0 && <h3 style={{ margin: "28px 0 12px", fontSize: "var(--t-md)" }}>{t("Pages on your own site")}</h3>}
      {!s.pages.length ? (isLive() ? null : <DesignStrip title={t("Start from a design")} sub={t("A version for each target company · click one to start")} then="companies" />) : (
        <div className="acctgrid" style={{ gridTemplateColumns: "minmax(0,1fr) minmax(0,1.3fr)" }}>
          <div className="tcard" style={{ alignSelf: "start" }}><table className="dt ah">
            <thead><tr><th>{t("Page")}</th><th>{t("Stage")}</th><th>{t("For")}</th><th>{t("Status")}</th><th className="num">{t("Visits")}</th></tr></thead>
            <tbody>{s.pages.map((p) => (
              <tr key={p.id} className={`click ${p.id === sel?.id ? "sel" : ""}`} onClick={() => router.replace(`/abm/pages?p=${p.id}`, { scroll: false })}>
                <td><button type="button" className="cursor-pointer text-start" aria-current={p.id === sel?.id || undefined} onClick={(e) => { e.stopPropagation(); router.replace(`/abm/pages?p=${p.id}`, { scroll: false }); }}><b>{p.name}</b></button></td><td><StagePill s={p.stage} /></td><td title={p.kind === "1:few" ? tn(p.accounts, "{count} account", "{count} accounts") : undefined}>{p.kind === "1:1" ? "1:1" : p.kind === "1:few" ? t("1:few · {accounts}", { accounts: p.accounts }) : t("Default")}</td><td style={{ whiteSpace: "nowrap" }}><St s={p.status} /></td><td className="num">{p.visits || <span className="sub">—</span>}</td>
              </tr>))}</tbody>
          </table></div>
          {sel && <PageDetail key={sel.id} p={sel} site={site} />}
        </div>
      )}
    </Frame>
  );
}

/** One page: its address, the whole page, what changes from your normal page and where each part came from, where it's
 *  used, who came, and edit / pause. */
function PageDetail({ p, site }: { p: LandingPage; site: { domain: string; installed: boolean } }) {
  const s = useAbmFlow();
  const acc = p.accountId ? accById(s, p.accountId) : undefined;
  const base = s.pages.find((x) => x.kind === "default" && x.id !== p.id);
  const [edit, setEdit] = useState<null | { h1: string; sub: string; proof: string; cta: string }>(null);
  const addr = site.domain ? `https://${site.domain}/` : "";
  const parts: [string, keyof Pick<LandingPage, "h1" | "sub" | "proof" | "cta">][] = [[t("Headline"), "h1"], [t("Line under it"), "sub"], [t("Proof"), "proof"], [t("Button"), "cta"]];
  // Where each research fact on the page came from: the account's report, with its source.
  const facts = acc?.report ? [acc.report.business, acc.report.motion, acc.report.gaps, ...acc.report.signals] : [];
  const srcOf = (u: string) => facts.find((f) => f.text && (f.text.includes(u.slice(0, 40)) || u.includes(f.text.slice(0, 40))))?.source;
  const camps = s.campaigns.filter((c) => (p.accountId ? c.accountId === p.accountId : !c.accountId && c.stage === p.stage) || (addr && String(c.li?.ad.url ?? "").startsWith(addr)));
  const plays = p.accountId ? s.plays.filter((pl) => pl.cells[p.accountId!]?.page) : [];
  return (
    <aside className="col" style={{ gap: 12 }}>
      <div className="card col" style={{ padding: 16, gap: 12 }}>
        <div className="spread"><span className="row" style={{ gap: 8 }}><b>{p.name}</b><StagePill s={p.stage} /><St s={p.status} /></span>
          <span className="row" style={{ gap: 6 }}>
            {p.status === "waiting" && <button className="btn primary small" onClick={() => flow.approvePage(p.id)}>{t("Approve page")}</button>}
            {!edit && <button className="btn small" onClick={() => setEdit({ h1: p.h1, sub: p.sub, proof: p.proof, cta: p.cta })}>{t("Edit text")}</button>}
            {p.status === "live" && p.kind !== "default" && <button className="btn ghost small" onClick={() => flow.pausePage(p.id, false)}>{t("Pause page")}</button>}
            {p.status === "paused" && <button className="btn small" onClick={() => flow.pausePage(p.id, true)}>{t("Turn back on")}</button>}
          </span></div>
        <div className="row small" style={{ gap: 8, flexWrap: "wrap" }}><span className="dim">{t("Address")}</span>
          {addr ? <><code>{addr}</code><a className="btn ghost small" href={addr} target="_blank" rel="noreferrer">{t("Open")}</a><button className="btn ghost small" onClick={() => navigator.clipboard?.writeText(addr)}>{t("Copy link")}</button></> : <Link className="lnk" href="/connections/website">{t("Add your site on the website tag")}</Link>}
          <span className="tiny dim">{p.kind === "default" ? t("what everyone on the list sees") : t("the same address; the tag shows {value1} this version", { value1: p.kind === "1:1" ? p.name : t("these {accounts} accounts", { accounts: p.accounts }) })}</span></div>
        {!site.installed && <div className="small warnt">{t("The website tag isn’t seen on your site yet, so nobody sees this page.")} <Link className="lnk" href="/connections/website">{t("Check the tag")}</Link></div>}
        <Hero site={`${site.domain || "yoursite.com"}${p.accountId ? ` · ${p.name}` : ""}`} h1={edit?.h1 ?? p.h1} sub={edit?.sub ?? p.sub} logos={[]} proof={edit?.proof ?? p.proof} cta={edit?.cta ?? p.cta} on={p.kind !== "default"} />
        {edit && <div className="col" style={{ gap: 8 }}>
          {parts.map(([l, k]) => <label key={k} className="small col" style={{ gap: 4 }}>{tx(l)}<input className="input" value={edit[k]} onChange={(e) => setEdit({ ...edit, [k]: e.target.value })} /></label>)}
          <div className="row" style={{ gap: 8 }}><button className="btn primary small" disabled={!edit.h1.trim()} onClick={() => { flow.editPage(p.id, edit); setEdit(null); }}>{t("Save page")}</button><button className="btn ghost small" onClick={() => setEdit(null)}>{t("Cancel")}</button></div></div>}
      </div>
      {p.kind !== "default" && <div className="card" style={{ padding: 16 }}><b className="small">{t("What changes")}</b> <span className="tiny dim">{t("this page next to {value}", { value: base ? t("your normal page") : t("your page as it is") })}</span>
        <table className="dt" style={{ marginTop: 8 }}><thead><tr><th>{t("Part")}</th><th>{t("This page")}</th><th>{t("Everyone else")}</th></tr></thead>
          <tbody>{parts.map(([l, k]) => <tr key={k}><td className="small">{tx(l)}</td><td className="small">{p[k] || <span className="sub">—</span>}</td><td className="small dim">{base?.[k] || t("as on your site")}</td></tr>)}</tbody></table></div>}
      <div className="card" style={{ padding: 16 }}><b className="small">{t("From research")}</b>
        {p.uses.length ? p.uses.map((u) => { const src = srcOf(u); return <div key={u} className="small" style={{ marginTop: 6 }}>· {u}{src && <> <a className="lnk tiny" href={src} target="_blank" rel="noreferrer">{sourceLabel(src)}</a></>}</div>; }) : <div className="small dim">{t("Nothing from research on this page.")}</div>}
        {acc?.report?.angle?.text && <div className="small" style={{ marginTop: 8 }}><span className="dim">{"Angle:"}</span> {acc.report.angle.text}</div>}
        <div className="tiny dim" style={{ marginTop: 8 }}>{t("Written by your Claude · you approve it")}{acc ? <> · <Link href={`/abm/accounts/${acc.id}?tab=research`}>{t("Open the research")}</Link></> : null}</div></div>
      <div className="card" style={{ padding: 16 }}><b className="small">{t("Where it’s used")}</b>
        {camps.length || plays.length ? <>{camps.map((c) => <div key={c.id} className="small" style={{ marginTop: 6 }}>{t("Campaign ·")} <Link className="lnk" href={`/abm/ads/${c.id}`}>{c.name}</Link> <span className="dim">· {c.status === "live" ? t("live") : t("not live yet")}</span></div>)}
          {plays.map((pl) => <div key={pl.id} className="small" style={{ marginTop: 6 }}>{t("Play step ·")} <Link className="lnk" href={`/abm/plays/${pl.id}`}>{pl.name}</Link></div>)}</>
          : <div className="small dim" style={{ marginTop: 6 }}>{t("Not linked from a campaign or play yet. People still see it when they come to your site.")}</div>}</div>
      <div className="card" style={{ padding: 16 }}><b className="small">{t("Who came")}</b> <span className="tiny dim">{p.visits ? t("{visits} visits", { visits: p.visits }) : t("no visits yet")}</span>
        {p.visitors.length > 0 ? <KV rows={p.visitors.map((v) => [t("{visits} visits", { visits: v.visits }), <>{v.name}{v.title ? ` · ${v.title}` : ""} <span className="dim">· {fmtDay(v.at)}</span></>])} />
          : <div className="small dim" style={{ marginTop: 6 }}>{t("Visits show here a few minutes after they happen.")}</div>}</div>
    </aside>
  );
}

export function AccountAds({ a }: { a: Account }) {
  const s = useAbmFlow();
  const one = s.campaigns.find((c) => c.accountId === a.id); const shared = s.campaigns.find((c) => !c.accountId && c.stage === a.stage);
  const c = one ?? shared; const cr = c ? s.creatives.find((x) => x.id === c.creativeId) : undefined;
  const reach = a.employees * 8;
  return (
    <div className="col" style={{ gap: 20 }}>
      <div className="covmeter"><span className="small"><b>{t("LinkedIn ads")}</b> {t("· reach about {value} people", { value: reach.toLocaleString("en-US") })}</span><span className="grow" />
        {!one && <button className="btn small" title={t("A campaign just for this account")} onClick={() => flow.oneToOne(a.id)}>{t("Run 1:1 campaign")}</button>}
        <Link className="btn ghost small" href="/abm/ads">{t("All campaigns")}</Link></div>
      {c ? (
        <div className="grid2">
          <div className="card"><b className="small">{t("Campaign")}</b><KV rows={[[msg("Name"), <Link key="n" href={`/abm/ads/${c.id}`}>{c.name}</Link>], [msg("Status"), <St key="s" s={c.status} />], [msg("Budget"), t("${daily} a day", { daily: c.daily })], [msg("Who sees it"), one ? t("The buying group at {name}", { name: a.name }) : t("Everyone in {value1}", { value1: tx(STAGE_LABEL[a.stage]) })], ...(one ? [[msg("Last 30 days"), t("{value1} views · {clicks} clicks", { value1: c.impressions.toLocaleString("en-US"), clicks: c.clicks })] as [string, string]] : [])]} /></div>
          {cr && <CreativeCard c={cr} used={s.campaigns.filter((x) => x.creativeId === cr.id).length} />}
        </div>
      ) : <Empty icon="megaphone" title={t("No campaign for {value1} yet", { value1: tx(STAGE_LABEL[a.stage]) })} action={<Link className="btn small" href="/abm/ads?new=1">{t("New campaign")}</Link>} />}
    </div>
  );
}

/** Account › Assets: the page this account sees (its own, or its stage's / the default), approve, who visited. */
export function AccountAssets({ a }: { a: Account }) {
  const s = useAbmFlow();
  const pg = s.pages.find((p) => p.accountId === a.id) ?? s.pages.find((p) => !p.accountId && p.stage === a.stage) ?? s.pages.find((p) => p.kind === "default");
  const own = pg?.accountId === a.id; const site = useSite();
  return (
    <div className="col" style={{ gap: 20 }}>
      <div className="covmeter"><span className="small"><b>{t("Page")}</b> · {own ? t("{value1} for {name}", { value1: site.domain || t("your site"), name: a.name }) : pg ? `shared: ${pg.name}` : t("none yet")}</span><span className="grow" />
        {own && pg!.status === "waiting" && <button className="btn primary small" onClick={() => flow.approvePage(pg!.id)}>{t("Approve page")}</button>}
        {!own && <button className="btn small" onClick={() => flow.personalise(a.id)}>{t("Personalize for {name}", { name: a.name })}</button>}
        {pg && <Link className="btn ghost small" href={`/abm/pages?p=${pg.id}`}>{t("Open in Pages")}</Link>}</div>
      {pg && <div className="grid2" style={{ gridTemplateColumns: "minmax(0,1.3fr) minmax(0,1fr)" }}>
        {pagePreview(pg, own, site.domain)}
        <div className="col" style={{ gap: 12 }}>
          <div className="card" style={{ padding: 16 }}><b className="small">{t("Uses from research")}</b>{pg.uses.map((u) => <div key={u} className="small dim" style={{ marginTop: 4 }}>· {u}</div>)}</div>
          {own && <Section title={t("Who visited")}>{pg.visitors.length ? <List>{pg.visitors.map((v) => <Row key={v.name} icon={<Logo a={a} />} title={v.name} meta={`${v.title || a.name} · ${fmtDay(v.at)}`} right={<span className="small">{t("{visits} visits", { visits: v.visits })}</span>} />)}</List> : <div className="small dim">{t("No visits yet.")}</div>}</Section>}
        </div>
      </div>}
    </div>
  );
}

/** Spend against the quarter so far: flags under- or over-spending; the budget is spread evenly over 13 weeks. */
export function spendPace(s: ReturnType<typeof useAbmFlow>) {
  const spend = s.campaigns.reduce((n, c) => n + c.spend, 0), budget = s.plan.goal.budget, week = quarterWeek(s);
  const expected = Math.round((budget * week) / WEEKS); const ratio = expected ? spend / expected : 1;
  const none = !s.campaigns.some((c) => c.status === "live" || c.spend > 0);   // nothing has run: no pace to judge
  const state: "under" | "over" | "ok" = none || justStarted(s) ? "ok" : ratio < 0.6 ? "under" : ratio > 1.3 ? "over" : "ok";
  const daily = s.campaigns.filter((c) => c.status === "live").reduce((n, c) => n + c.daily, 0);
  return { spend, budget, expected, state, daily, note: state === "under" ? t("Under pace · ${value1} expected by week {week}", { value1: expected.toLocaleString("en-US"), week }) : state === "over" ? t("Over pace · ${value1} expected by week {week}", { value1: expected.toLocaleString("en-US"), week }) : none ? t("${value1} budget a quarter · nothing running yet", { value1: budget.toLocaleString("en-US") }) : t("On pace · ${value1} a quarter", { value1: budget.toLocaleString("en-US") }) };
}
function SpendNote() { const s = useAbmFlow(); const p = spendPace(s); return <span className={p.state === "ok" ? "" : "warnt"} title={t("Live campaigns spend ${daily} a day", { daily: p.daily })}>{p.note}</span>; }

/** A creative's own page: every card opens here. The 1:1 ads made from one design have their own page (OneAdPage). */
export function AbmCreativePage({ id }: { id: string }) {
  const s = useAbmFlow(); const c = s.creatives.find((x) => x.id === id);
  if (!c) return <OneAdPage id={id} />;
  const a = c.accountId ? s.accounts.find((x) => x.id === c.accountId) : undefined;
  const uses = s.campaigns.filter((x) => x.creativeId === c.id);
  return (
    <div className="abmp">
      <PageHeader back={["/abm/creatives", t("Creatives")]} title={c.name} sub={<>{a ? t("Made for {name}", { name: a.name }) : t("Made for {value1}", { value1: tx(STAGE_LABEL[c.stage]) })} · <St s={c.status} /></>}
        actions={c.status === "waiting" ? <button className="btn primary" onClick={() => flow.approveCreative(c.id)}>{t("Approve creative")}</button> : undefined} />
      <div className="ncpage">
        <div className="card ncfeed" style={{ maxWidth: 560 }}>
          {c.img ? <img src={c.img} alt="" width={1200} height={627} style={{ width: "100%", height: "auto", display: "block" }} /> : <div className="ncpic" style={{ background: c.tint, fontSize: "var(--t-xl)" }}>{c.headline.replace(/[“”]/g, "")}</div>}
          <div className="col" style={{ gap: 6, padding: 16 }}><b>{c.headline.replace(/[“”]/g, "")}</b>{c.intro && <span className="small">{c.intro}</span>}</div>
        </div>
        <aside className="card col ncpageside" style={{ gap: 10 }}>
          <b className="small">{t("Where it runs")}</b>
          {uses.length ? uses.map((u) => <Link key={u.id} className="lnk small" href={`/abm/ads/${u.id}`}>{u.name} · {u.status === "live" ? t("Live") : t("Draft")}</Link>) : <span className="small dim">{t("Not in a campaign yet")}</span>}
          <Link className="btn small" href="/abm/ads?new=1">{t("Use it in a new campaign")}</Link>
        </aside>
      </div>
    </div>
  );
}
