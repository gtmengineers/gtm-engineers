"use client";
// Ads › Keyword plan (230; 232): competitors in, paused campaigns out. Set it up and build (cost shown),
// watch it build, then four steps: 1 Pick keywords (To review / In your plan / Discarded; tick, then Add to plan or Discard), 2 Group them
// (ad groups on the left, move/rename/take out), 3 Write the ads (and a page per group), 4 Create in Google Ads.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { Shell } from "@/components/shell";
import { Empty, PageHeader } from "@/components/ui";
import { Favicon, Spark, useSort } from "@/components/datatable";
import { AgentMark } from "@/components/agent-mark";
import { everyVisible } from "@/lib/poll";
import { money, n0 } from "@/lib/ads-format";

type Pile = "keep" | "check" | "drop";
type Kw = { k: string; text: string; volume: number | null; low: number | null; high: number | null; competition?: string | null; trend?: number[]; from: string[]; bidders: string[]; icp?: number; rung?: string; pile: Pile; why?: string };
type Group = { name: string; promise: string; keywords: string[]; landing: string; needsPage: string };
type Ad = { adGroup: string; headlines: string[]; descriptions: string[]; path1: string; path2: string };
type Pushed = { account: string; accountName: string; at: string; campaigns: { name: string; resource: string }[]; counts: Record<string, number> };
type Plan = { keywords: Kw[]; campaigns: { name: string; rung: string; adGroups: Group[] }[]; negatives: { text: string; match: string; level: string; why: string }[]; unplaced: string[];
  spent: { what: string; usd: number; n: number }[]; grouped: "not_yet" | "done" | "no_ai" | "failed"; groupError?: string; decided: Record<string, Pile>;
  ads?: Ad[]; pages?: Record<string, { id: string; url: string; status: string }>; pushed?: Pushed[];
  busy?: { what: "group" | "names" | "ads" | "pages"; at: string } | null; jobError?: string; name?: string;
  forecast?: { at: string; dailyBudget: number; days: number; total: { clicks: number; cost: number; cpc: number | null }; campaigns: { name: string; clicks: number; cost: number; cpc: number | null; error?: string }[] } };
type Row = { id: string; state: "running" | "ready" | "failed"; step: string | null; inputs: { site: string; competitors: string[]; country: string }; result: Plan | null; error: string | null; cost: number; created_at: string };
type Data = { plan: Row | null; inputs: { site: string; brand: string; competitors: string[]; country: string; seeds: string[] }; google: boolean; accounts: { id: string; name: string; currency: string; test: boolean }[]; estimate: number; countries: string[] };

const bid = (k: Kw) => (k.low !== null || k.high !== null ? `${k.low !== null ? money(k.low) : "?"}–${k.high !== null ? money(k.high) : "?"}` : "–");

export default function KeywordPlan() {
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState(""); const [fresh, setFresh] = useState(false);
  const load = useCallback(() => fetch("/api/ads/keyword-plan", { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(j.error ?? "Couldn't load"); else setD(j); }).catch(() => setErr("Couldn't load")), []);
  useEffect(() => { void load(); }, [load]);
  const working = d?.plan?.state === "running" || !!d?.plan?.result?.busy;
  useEffect(() => (working ? everyVisible(() => void load(), 3000) : undefined), [working, load]);
  const p = d?.plan;
  return (
    <Shell>
      {!(p?.state === "ready" && p.result && !fresh) && <PageHeader icon={<AgentMark agent="ads" size={28} />} title="Keyword plan" sub="From what your competitors bid on to paused campaigns in Google Ads" />}
      {err && <div className="nudge small" role="alert" style={{ marginBottom: 16 }}>{err}</div>}
      {!d ? <div className="small dim">Loading…</div>
        : !p || fresh || p.state === "failed" ? <Setup d={d} failed={!fresh && p?.state === "failed" ? p.error : null} onStarted={() => { setFresh(false); void load(); }} />
        : p.state === "running" ? <Building step={p.step} />
        : p.result ? <Review row={p} d={d} onChange={(r) => setD({ ...d, plan: { ...p, result: r } })} onNew={() => setFresh(true)} /> : null}
    </Shell>
  );
}

function Setup({ d, failed, onStarted }: { d: Data; failed: string | null; onStarted: () => void }) {
  const [comps, setComps] = useState<string[]>(d.inputs.competitors); const [add, setAdd] = useState(""); const [country, setCountry] = useState(d.inputs.country);
  const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(failed ?? "");
  // A build that fails fast arrives after this form is open: show it whenever it changes.
  useEffect(() => { if (failed) setMsg(failed); }, [failed]);
  const est = Math.round((comps.length * 0.3 + (d.google ? 0 : (comps.length + 1) * 0.09) + 0.17) * 100) / 100;
  const addOne = () => { const v = add.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, ""); if (v && v.includes(".") && !comps.includes(v) && comps.length < 8) setComps([...comps, v]); setAdd(""); };
  const start = async () => {
    setBusy(true); setMsg("");
    const r = await fetch("/api/ads/keyword-plan", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ competitors: comps, country }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setBusy(false);
    if (!r?.ok) { setMsg(j.error ?? "Couldn't start · try again"); return; }
    onStarted();
  };
  return (
    <div className="tcard" style={{ padding: 20, maxWidth: 760 }}>
      <div className="col" style={{ gap: 18 }}>
        <div><div className="tiny dim">Your site</div><div className="row" style={{ gap: 8 }}><b>{d.inputs.site || "Not set"}</b><Link className="lnk small" href="/company">Change</Link></div></div>
        <div>
          <div className="tiny dim" style={{ marginBottom: 6 }}>Competitors · we read what each one bids on</div>
          <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
            {comps.map((c) => <span key={c} className="chip">{c}<button className="btn ghost small" aria-label={`Remove ${c}`} onClick={() => setComps(comps.filter((x) => x !== c))}>✕</button></span>)}
            {comps.length < 8 && <input className="input" style={{ width: 200 }} placeholder="Add a competitor's site" value={add} onChange={(e) => setAdd(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") addOne(); }} onBlur={addOne} />}
          </div>
          {!comps.length && <div className="tiny dim" style={{ marginTop: 6 }}>Add 3 to 5. Without competitors we start from what you sell{d.inputs.seeds.length ? ` (${d.inputs.seeds.slice(0, 3).join(", ")})` : ""}.</div>}
        </div>
        <div><div className="tiny dim" style={{ marginBottom: 6 }}>Where you advertise</div>
          <select className="input" style={{ width: 220 }} value={country} onChange={(e) => setCountry(e.target.value)}>{d.countries.map((c) => <option key={c}>{c}</option>)}</select></div>
        <div className="small dim">{d.google ? "Keyword Planner reads from your Google Ads account (free)." : <>Keyword Planner data is bought for this plan. <Link className="lnk" href="/ads">Connect Google Ads</Link> to get it free.</>} Your AI groups the keywords; that's on your plan.</div>
        {msg && <div className="small" role="alert" style={{ color: "var(--er)" }}>{msg}</div>}
        <div className="row" style={{ gap: 10 }}><button className="btn primary" disabled={busy || (!comps.length && !d.inputs.seeds.length) || !d.inputs.site} onClick={start}>{busy ? "Starting…" : "Build my keyword list"}</button><span className="tiny dim" title="At cost; settled at what the data calls really cost">about {money(est)}</span></div>
      </div>
    </div>
  );
}

const STEPS = ["Reading what your competitors bid on", "Reading Keyword Planner for each site", "Expanding with Google's suggestions", "Getting searches and cost per click", "Sorting"];
function Building({ step }: { step: string | null }) {
  const at = Math.max(0, STEPS.findIndex((s) => (step ?? "").startsWith(s)));
  return (
    <div className="tcard" style={{ padding: 20, maxWidth: 560 }}>
      <div className="col" style={{ gap: 10 }}>
        {STEPS.map((s, i) => <div key={s} className="row small" style={{ gap: 10, opacity: i > at ? 0.45 : 1 }}>{i < at ? <span style={{ color: "var(--ok)" }}>✓</span> : i === at ? <span className="spin" /> : <span style={{ width: 14 }} />}<span>{i === at && step ? step : s}</span></div>)}
        <div className="tiny dim" style={{ marginTop: 6 }}>Usually 2 to 4 minutes. You can leave this page.</div>
      </div>
    </div>
  );
}

// ---- the four steps ---------------------------------------------------------------------------------------------------
// The plan's tabs copy Google Keyword Planner's (Keyword ideas, Organize keywords, Negative keywords) plus ours for the
// ads and pages; "Create campaign" (top right, as in Keyword Planner) opens the create view.
type Step = "ideas" | "organize" | "forecast" | "ads" | "negatives" | "create";
const STEPS4: [Step, string][] = [["ideas", "Keyword ideas"], ["organize", "Organize keywords"], ["forecast", "Forecast"], ["ads", "Ads and pages"], ["negatives", "Negative keywords"]];
/** Plain names for the kind of search; the campaign's Google name shows on hover and in the file. */
const KIND: Record<string, string> = { brand: "Your brand", high_intent: "Ready to buy", competitor: "Competitors' names", problem: "Has the problem", research: "Researching", junk: "Unrelated" };
const CAMPAIGN: Record<string, string> = { brand: "People searching your name", high_intent: "People looking for a tool like yours", competitor: "People searching your competitors", problem: "People with the problem you solve", research: "People researching the topic" };
const campaignLabel = (c: { name: string; rung: string }) => CAMPAIGN[c.rung] ?? c.name;
const COMP: Record<string, [string, string]> = { low: ["Low", "good"], medium: ["Medium", "warn"], high: ["High", "bad"] };

type Post = (b: object, what: string) => Promise<any>;
/** What your AI is doing right now, how long it usually takes, and that you can leave. */
function Working({ job, since, n }: { job: "group" | "names" | "ads" | "pages"; since: string; n: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => everyVisible(() => setNow(Date.now()), 1000), []);
  const s = Math.max(0, Math.round((now - new Date(since).getTime()) / 1000));
  const what = job === "group" ? `Organizing ${n} keywords into ad groups` : job === "names" ? "Your AI is naming the ad groups, writing their promises and picking their pages" : job === "ads" ? `Your AI is writing an ad for each of your ${n} ad groups` : "Your AI is drafting the pages";
  return <div className="nudge small" role="status" style={{ marginBottom: 12, alignItems: "center" }}><span className="spin" /><span><b>{what}</b> · {job === "group" ? "a few seconds" : job === "names" ? `${n > 30 ? "a few minutes for this many ad groups" : "usually under a minute"} · you can already move keywords` : "usually 1 to 4 minutes"} · {Math.floor(s / 60)}:{String(s % 60).padStart(2, "0")} so far · you can leave this page</span></div>;
}
function Review({ row, d, onChange, onNew }: { row: Row; d: Data; onChange: (p: Plan) => void; onNew: () => void }) {
  const plan = row.result!;
  const [sending, setBusy] = useState(""); const [msg, setMsg] = useState("");
  // While your AI works in the background, every button waits; the job's name doubles as the busy label.
  // Naming runs after the groups exist; you can already move and rename while it does.
  const job = plan.busy?.what; const busy = sending || (job && job !== "names" ? `job:${job}` : "");
  const was = useRef(job);
  useEffect(() => { if (was.current === "group" && job !== "group" && plan.campaigns.length) go("organize"); was.current = job; }, [job]);   // eslint-disable-line react-hooks/exhaustive-deps
  const firstStep = (): Step => (plan.pushed?.length ? "create" : plan.ads?.length ? "ads" : plan.campaigns.length ? "organize" : "ideas");
  const [step, setStepS] = useState<Step>(firstStep);
  useEffect(() => { const read = () => { const h = location.hash.slice(1) as Step; if (h === "create" || STEPS4.some(([k]) => k === h)) setStepS(h); }; read(); window.addEventListener("hashchange", read); return () => window.removeEventListener("hashchange", read); }, []);
  const go = (s: Step) => { setStepS(s); history.replaceState(null, "", `#${s}`); window.scrollTo({ top: 0 }); };
  const post: Post = async (body, what) => {
    setBusy(what); setMsg("");
    const r = await fetch("/api/ads/keyword-plan", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id: row.id, ...body }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) { setMsg(j.error ?? "Couldn't save · try again"); return null; } if (j.result) onChange(j.result); return j;
  };
  const picked = plan.keywords.filter((x) => plan.decided[x.k] === "keep");
  const spent = plan.spent.reduce((s, x) => s + x.usd, 0);
  const groupsN = plan.campaigns.reduce((s, c) => s + c.adGroups.length, 0);
  const ready = groupsN > 0 && (plan.ads?.length ?? 0) > 0;
  // One blue button per screen: "Create campaign" is blue only where the tab has none of its own (Negative keywords, or
  // Ads and pages once every ad group has its ad and page).
  const allGroups = plan.campaigns.flatMap((c) => c.adGroups);
  const adsDone = allGroups.length > 0 && allGroups.every((g) => plan.ads?.some((a) => a.adGroup === g.name) && (g.landing || plan.pages?.[g.name]));
  const headPrimary = ready && (step === "negatives" || (step === "ads" && adsDone));
  const when = new Date(row.created_at).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" });
  const title = plan.name || `${d.inputs.brand || row.inputs.site} · plan from ${when}`;
  const [naming, setNaming] = useState<string | null>(null);
  const saveName = async () => { if (naming === null) return; const j = await post({ action: "rename_plan", name: naming }, "rename_plan"); if (j) setNaming(null); };
  return (
    <>
      <div className="kp-head">
        <div className="tiny"><span className="dim">Ads ›</span> <button className="lnk" style={{ border: 0, background: "none", padding: 0, cursor: "pointer", font: "inherit" }} onClick={onNew} title="Start a new plan from your competitors">Keyword plan ›</button></div>
        <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap", alignItems: "center" }}>
          {naming !== null
            ? <span className="row" style={{ gap: 6 }}><input className="input" autoFocus onFocus={(e) => e.currentTarget.select()} style={{ width: 360 }} value={naming} maxLength={80} onChange={(e) => setNaming(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void saveName(); if (e.key === "Escape") setNaming(null); }} aria-label="Plan name" /><button className="btn small" disabled={!!busy} onClick={saveName}>Save</button><button className="btn ghost small" onClick={() => setNaming(null)}>Cancel</button></span>
            : <h1 className="kp-title">{title} <button className="btn ghost small" aria-label="Edit plan name" title="Edit plan name" onClick={() => setNaming(title)}><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M12 20h9" /><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z" /></svg></button></h1>}
          <div className="row" style={{ gap: 10, alignItems: "center" }}>
            <span className="tiny dim" title={plan.spent.map((s) => `${s.what}: ${money(s.usd, "USD", 4)} (${s.n} calls)`).join("\n")}>{row.inputs.country} · data cost {money(spent, "USD", 2)}</span>
            {groupsN > 0 && <a className="btn ghost small" href={`/api/ads/keyword-plan/export?id=${row.id}`} title="Download for Google Ads Editor" aria-label="Download for Google Ads Editor">Download</a>}
            <button className="btn ghost small" onClick={onNew}>New plan</button>
            <button className={`btn ${headPrimary ? "primary" : ""}`} disabled={!groupsN} title={groupsN ? undefined : "Organize your keywords into ad groups first"} onClick={() => go("create")}>Create campaign</button>
          </div>
        </div>
        <nav className="kp-tabs" role="tablist" aria-label="Plan">
          {STEPS4.map(([k, l]) => <button key={k} role="tab" aria-selected={step === k} className={step === k ? "on" : ""} disabled={k !== "ideas" && !groupsN && !(k === "organize" && picked.length)} onClick={() => go(k)}>{l}{k === "negatives" && plan.negatives.length ? ` ${plan.negatives.length}` : ""}</button>)}
        </nav>
      </div>
      {msg && <div className="nudge small" role="alert" style={{ marginBottom: 12 }}>{msg}</div>}
      {job && <Working job={job} since={plan.busy!.at} n={job === "group" ? picked.length : groupsN} />}
      {!job && plan.jobError && <div className="nudge small" role="alert" style={{ marginBottom: 12 }}>{plan.jobError}</div>}
      {step === "ideas" && <Pick row={row} plan={plan} busy={busy} post={post} next={() => go("organize")} />}
      {step === "organize" && <GroupStep row={row} plan={plan} busy={busy} post={post} next={() => go("ads")} back={() => go("ideas")} />}
      {step === "ads" && <AdsStep row={row} plan={plan} busy={busy} post={post} />}
      {step === "negatives" && <Negatives plan={plan} />}
      {step === "forecast" && <ForecastStep d={d} plan={plan} busy={busy} post={post} />}
      {step === "create" && <CreateStep row={row} d={d} plan={plan} busy={busy} post={post} />}
    </>
  );
}

/** Negative keywords: the searches no ad shows for (Keyword Planner's own tab). */
function Negatives({ plan }: { plan: Plan }) {
  if (!plan.negatives.length) return <Empty icon="filter" title="No negative keywords yet" text="They come when your keywords are organized into ad groups." />;
  return <div className="tcard"><div className="tscroll"><table className="dt ah"><thead><tr><th>Negative keyword</th><th>Match type</th><th>Where</th><th>Why</th></tr></thead>
    <tbody>{plan.negatives.map((x) => <tr key={`${x.level}:${x.text}`}><td>{x.text}</td><td>{x.match === "exact" ? "Exact" : "Phrase"}</td><td>{x.level === "account" ? "Every campaign" : campaignLabel(plan.campaigns.find((c) => c.name === x.level) ?? { name: x.level, rung: "" })}</td><td className="dim">{x.why}</td></tr>)}</tbody></table></div></div>;
}

/** Step 1: every keyword found, in three tabs: To review, In your plan, Discarded. Ticking only selects; the bar
 *  then adds to the plan or discards. Junk and off-ICP keywords start in Discarded, with the reason. */
type Tab = "review" | "plan" | "discarded";
function Pick({ row, plan, busy, post, next }: { row: Row; plan: Plan; busy: string; post: Post; next: () => void }) {
  const placed = useMemo(() => new Set(plan.campaigns.flatMap((c) => c.adGroups.flatMap((g) => g.keywords.map((t) => t.toLowerCase())))), [plan]);
  const where = (x: Kw): Tab => { const d = plan.decided[x.k]; return d === "keep" || placed.has(x.text.toLowerCase()) ? "plan" : d === "drop" || (!d && x.pile === "drop") ? "discarded" : "review"; };
  const n = { review: 0, plan: 0, discarded: 0 }; plan.keywords.forEach((x) => n[where(x)]++);
  const [tab, setTab] = useState<Tab>(n.review ? "review" : "plan"); const [onlyBid, setOnlyBid] = useState(false); const [find, setFind] = useState(""); const [more, setMore] = useState(300);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const comps = row.inputs.competitors;
  const hasTrend = plan.keywords.some((x) => x.trend?.length);
  const rows = useMemo(() => plan.keywords.map((x) => ({ x, text: x.text, volume: x.volume ?? -1, bid: x.high ?? x.low ?? -1, comp: x.competition === "high" ? 3 : x.competition === "medium" ? 2 : x.competition === "low" ? 1 : 0, nb: x.bidders.length, fit: x.pile === "drop" ? -1 : x.icp ?? 0.5,
    growth: x.trend?.length ? (x.trend.slice(-3).reduce((a, b) => a + b, 0) + 1) / (x.trend.slice(0, 3).reduce((a, b) => a + b, 0) + 1) : 0 })), [plan.keywords]);
  const { sorted, Th } = useSort(rows, "volume");
  const shown = sorted.filter((r) => where(r.x) === tab && (!onlyBid || r.x.bidders.length > 0) && (!find || r.x.k.includes(find.toLowerCase().trim())));
  const inPlan = plan.keywords.filter((x) => where(x) === "plan");
  const searches = inPlan.reduce((s, x) => s + (x.volume ?? 0), 0);
  const withBid = inPlan.filter((x) => x.high !== null || x.low !== null);
  const avgBid = withBid.length ? withBid.reduce((s, x) => s + ((x.low ?? x.high!) + (x.high ?? x.low!)) / 2 * Math.max(1, x.volume ?? 1), 0) / withBid.reduce((s, x) => s + Math.max(1, x.volume ?? 1), 0) : null;
  const notPlaced = plan.campaigns.length ? inPlan.filter((x) => !placed.has(x.text.toLowerCase())).length : 0;
  const goodToReview = plan.keywords.filter((x) => where(x) === "review" && x.pile === "keep");
  const act = async (keys: string[], pile: Pile) => { const j = await post({ keys, pile }, `act:${pile}`); if (j) setSel(new Set()); };
  const toggle = (k: string) => { const s2 = new Set(sel); if (s2.has(k)) s2.delete(k); else s2.add(k); setSel(s2); };
  const allOn = shown.length > 0 && shown.every((r) => sel.has(r.x.k));
  const switchTab = (t: Tab) => { setTab(t); setSel(new Set()); setMore(300); };
  const fitTag = (x: Kw) => {
    const pct = x.icp !== undefined ? ` · ${Math.round(x.icp * 100)}% fit` : "";
    return x.pile === "keep" ? <span className="tag good" title={`Fits your ICP${pct}`}>Good fit</span>
      : x.pile === "check" ? <span className="tag warn" title={`${x.why ?? "Unsure"}${pct}`}>Maybe</span>
      : <span className="tag mute" title={`${x.why ?? "Not for us"}${pct}`}>{x.why && /Junk|nobody|long/.test(x.why) ? x.why.replace(/ \(.*\)$/, "") : "Not for us"}</span>;
  };
  const actions = tab === "review" ? <><button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} disabled={!!busy} onClick={() => act([...sel], "drop")}>Discard</button><button className="btn" disabled={!!busy} onClick={() => act([...sel], "keep")}>{busy === "act:keep" ? "Adding…" : `Add ${sel.size} to plan`}</button></>
    : tab === "plan" ? <><button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} disabled={!!busy} onClick={() => act([...sel], "check")}>Back to review</button><button className="btn" disabled={!!busy} onClick={() => act([...sel], "drop")}>Remove from plan</button></>
    : <><button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} disabled={!!busy} onClick={() => act([...sel], "check")}>Back to review</button><button className="btn" disabled={!!busy} onClick={() => act([...sel], "keep")}>{`Add ${sel.size} to plan`}</button></>;
  return (
    <div>
      <div className="row" style={{ gap: 12, marginBottom: 12, flexWrap: "wrap", justifyContent: "space-between" }}>
        <div className="seg" role="tablist">
          {([["review", "To review"], ["plan", "In your plan"], ["discarded", "Discarded"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => switchTab(k)}>{l} {n0(n[k])}</button>)}
        </div>
        <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          {comps.length > 0 && <label className="row small" style={{ gap: 6, cursor: "pointer" }} title={`Only keywords ${comps.join(", ")} pay for`}><input type="checkbox" checked={onlyBid} onChange={(e) => setOnlyBid(e.target.checked)} />Competitors bid on it</label>}
          <input className="input" style={{ width: 220 }} placeholder="Find a keyword" value={find} onChange={(e) => setFind(e.target.value)} />
        </div>
      </div>
      {tab === "review" && goodToReview.length > 0 && <div className="nudge small" style={{ marginBottom: 12, alignItems: "center", justifyContent: "space-between" }}>
        <span>{goodToReview.length} of these fit your ICP well. Add them in one go, then go through the rest.</span>
        <button className="btn small" disabled={!!busy} onClick={() => act(goodToReview.map((x) => x.k), "keep")}>Add {goodToReview.length} good fits</button>
      </div>}
      {tab === "discarded" && <div className="small dim" style={{ marginBottom: 10 }}>Junk words, keywords almost nobody searches and searches that don't fit your ICP start here. Hover the tag for why.</div>}
      {shown.length ? <div className="tcard"><div className="tscroll"><table className="dt ah kp-table">
        <thead><tr>
          <th style={{ width: 36 }}><input type="checkbox" aria-label={allOn ? "Clear selection" : "Select all shown"} checked={allOn} onChange={() => setSel(allOn ? new Set() : new Set(shown.map((r) => r.x.k)))} /></th>
          <Th k="text">Keyword</Th>
          <Th k="volume" num tip="Average searches a month in the country">Searches</Th>
          {hasTrend && <Th k="growth" tip="Searches over the last 12 months">Trend</Th>}
          <Th k="bid" num tip="Top-of-page bid: what advertisers paid to show at the top (low–high)">Bid</Th>
          <Th k="comp" tip="How many advertisers compete for it (Google's measure)">Competition</Th>
          <Th k="nb" tip="How many of your competitors pay for this keyword now">Competitors</Th>
          <Th k="fit" tip="Would your ICP search this when buying? Hover a tag for why">Fit</Th>
        </tr></thead>
        <tbody>{shown.slice(0, more).map(({ x }) => { const on = sel.has(x.k); return (
          <tr key={x.k} className={on ? "kp-on" : ""} onClick={(e) => { if (!(e.target as HTMLElement).closest("input,button,a")) toggle(x.k); }} style={{ cursor: "pointer" }}>
            <td><input type="checkbox" aria-label={`Select ${x.text}`} checked={on} onChange={() => toggle(x.k)} /></td>
            <td className="kp-kwc"><span className="kp-kw">{x.text}</span>{x.rung && <div className="tiny dim">{KIND[x.rung]}</div>}</td>
            <td className="num">{x.volume != null ? n0(x.volume) : "–"}</td>
            {hasTrend && <td>{x.trend?.length ? <Spark data={x.trend} w={56} h={18} /> : <span className="dim">–</span>}</td>}
            <td className="num">{bid(x)}</td>
            <td>{x.competition && COMP[x.competition] ? <span className={`tag ${COMP[x.competition]![1]}`}>{COMP[x.competition]![0]}</span> : <span className="dim">–</span>}</td>
            <td>{x.bidders.length ? <span className="row" style={{ gap: 4 }} title={`${x.bidders.join(", ")} bid on it`}>{x.bidders.slice(0, 4).map((b) => <Favicon key={b} domain={b} size={14} />)}<span className="small">{x.bidders.length}/{comps.length || x.bidders.length}</span></span> : <span className="dim">–</span>}</td>
            <td>{fitTag(x)}</td>
          </tr>); })}</tbody>
      </table></div></div>
        : <Empty icon="check2" title={tab === "review" ? "Nothing left to review" : tab === "plan" ? "Nothing in your plan yet" : "Nothing discarded"} text={tab === "plan" ? "Tick keywords in To review and add them." : undefined} />}
      {shown.length > more && <button className="btn ghost small" style={{ marginTop: 8 }} onClick={() => setMore(more + 300)}>Show {n0(Math.min(300, shown.length - more))} more</button>}
      {sel.size > 0
        ? <div className="bulkbar" role="toolbar" aria-label="Selected keywords"><span className="small"><b>{sel.size} selected</b> <button className="btn ghost small" style={{ color: "#fff", background: "transparent" }} onClick={() => setSel(new Set())}>Clear</button></span><span className="row" style={{ gap: 8 }}>{actions}</span></div>
        : <div className="tcard bulk" role="status">
          <span className="small"><b>{n0(inPlan.length)} in your plan</b>{inPlan.length ? <> · {n0(searches)} searches a month{avgBid !== null ? <> · about {money(Math.round(avgBid))} a click</> : null}</> : null}{notPlaced ? <> · {notPlaced} not in an ad group yet</> : null}</span>
          {plan.campaigns.length
            ? <button className="btn primary" onClick={next}>Next: organize keywords</button>
            : <button className="btn primary" disabled={!!busy || !inPlan.length} onClick={() => post({ regroup: true }, "group")}>{busy === "job:group" || busy === "group" ? "Organizing…" : inPlan.length ? `Organize ${n0(inPlan.length)} keywords into ad groups` : "Organize into ad groups"}</button>}
        </div>}
      {plan.groupError && plan.grouped !== "done" && <div className="nudge small" style={{ marginTop: 8 }}>{plan.groupError}{plan.grouped === "no_ai" && <> · <Link className="lnk" href="/settings">Connect your AI</Link></>}</div>}
    </div>
  );
}

/** Organize keywords: a copy of Google Keyword Planner's. One card per ad group ("Campaign: …" over "Ad group: …"),
 *  its keywords in a table (Keywords, Match type, searches, bid, Status); tick rows and a blue bar on the card moves
 *  or removes them. "Saved keywords" on the right lists the whole plan, keywords not in an ad group first. For big plans
 *  (Google's answer too): filter by campaign and name, campaigns as accordions with their numbers, 20 ad groups per
 *  campaign then "Show more", ad group cards start folded past 10, each card shows its top 20 keywords. Numbers for the
 *  whole plan on top. */
const PAGE_GROUPS = 20; const CARD_ROWS = 20; const PANEL_ROWS = 50;   // ad groups shown per campaign before "Show more"
function GroupStep({ row, plan, busy, post, next, back }: { row: Row; plan: Plan; busy: string; post: Post; next: () => void; back: () => void }) {
  const all = plan.campaigns.flatMap((c) => c.adGroups.map((g) => ({ c, g })));
  const by = useMemo(() => new Map(plan.keywords.map((x) => [x.text.toLowerCase(), x])), [plan]);
  const placed = new Map(all.flatMap(({ g }) => g.keywords.map((t) => [t.toLowerCase(), g.name] as [string, string])));
  const loose = plan.keywords.filter((x) => plan.decided[x.k] === "keep" && !placed.has(x.text.toLowerCase()));
  const [camp, setCamp] = useState(""); const [find, setFind] = useState(""); const [broadOnly, setBroadOnly] = useState(false);
  const [campOpen, setCampOpen] = useState<Set<string>>(() => new Set(plan.campaigns.map((c) => c.name))); const [more, setMore] = useState<Record<string, number>>({});
  const [open, setOpen] = useState<Set<string>>(() => new Set(all.length <= 10 ? all.map(({ g }) => g.name) : []));
  const [full, setFull] = useState<Set<string>>(new Set());
  const [ticked, setTicked] = useState<Set<string>>(new Set()); const [to, setTo] = useState(""); const [newName, setNewName] = useState("");
  const [renaming, setRenaming] = useState<{ group: string; name: string } | null>(null);
  // Drag a keyword (or every ticked one) onto an ad group's card to move it there, as in Keyword Planner.
  const [dropOn, setDropOn] = useState(""); const DRAG = "application/x-gtme-keywords";
  const drag = (e: React.DragEvent, keys: string[]) => { e.dataTransfer.setData(DRAG, JSON.stringify(keys)); e.dataTransfer.effectAllowed = "move"; };
  const [pFind, setPFind] = useState(""); const [pPage, setPPage] = useState(0); const [pTicked, setPTicked] = useState<Set<string>>(new Set()); const [pTo, setPTo] = useState("");
  if (!plan.campaigns.length) return <Empty icon="layers" title="No ad groups yet" text={plan.groupError ?? "Add keywords to your plan in Keyword ideas, then organize them into ad groups."} action={<button className="btn primary" onClick={back}>Go to keyword ideas</button>} />;
  const kws = (list: string[]) => list.map((t) => by.get(t.toLowerCase())).filter((x): x is Kw => !!x);
  const sum = (xs: Kw[]) => xs.reduce((s, x) => s + (x.volume ?? 0), 0);
  const q = find.trim().toLowerCase();
  const broad = all.filter(({ g }) => g.keywords.length > 20);
  const shown = all.filter(({ c, g }) => (!camp || c.name === camp) && (!broadOnly || g.keywords.length > 20) && (!q || g.name.toLowerCase().includes(q) || g.keywords.some((t) => t.toLowerCase().includes(q))));
  const view = shown;
  // Volume-weighted middle of the top-of-page bid range.
  const avgBid = (xs: Kw[]) => { const b = xs.filter((x) => x.low !== null || x.high !== null); if (!b.length) return "–"; const wsum = b.reduce((s2, x) => s2 + Math.max(1, x.volume ?? 1), 0); return money(b.reduce((s2, x) => s2 + (((x.low ?? x.high!) + (x.high ?? x.low!)) / 2) * Math.max(1, x.volume ?? 1), 0) / wsum); };
  const allKw = kws(all.flatMap(({ g }) => g.keywords));
  const toggle = (set: Set<string>, k: string) => { const n = new Set(set); if (n.has(k)) n.delete(k); else n.add(k); return n; };
  const dest = (exclude: string, value: string, onChange: (v: string) => void, label: string) => <select className="input kp-dest" value={value} onChange={(e) => onChange(e.target.value)} aria-label={label}>
    <option value="">{label}…</option>
    {plan.campaigns.map((c) => <optgroup key={c.name} label={campaignLabel(c)}>{c.adGroups.filter((g) => g.name !== exclude).map((g) => <option key={g.name} value={g.name}>{g.name}</option>)}<option value={`__new:${c.name}`}>+ New ad group here…</option></optgroup>)}
  </select>;
  const move = async (keys: string[], target: string, done: () => void) => {
    if (!keys.length || !target) return;
    const edit = target.startsWith("__new:") ? { op: "move", keys, to: newName, newGroup: { campaign: target.slice(6) } } : { op: "move", keys, to: target };
    const j = await post({ edit }, "move"); if (j) { done(); setNewName(""); }
  };
  const rename = async () => { if (!renaming) return; const j = await post({ edit: { op: "rename", group: renaming.group, name: renaming.name } }, "rename"); if (j) setRenaming(null); };
  const renderCard = ({ g }: { g: Group }) => {
          const xs = kws(g.keywords); const isOpen = open.has(g.name) || !!q; const mine = xs.filter((x) => ticked.has(x.k)).map((x) => x.k);
          const pageUrl = g.landing || plan.pages?.[g.name]?.url || ""; const hasAd = !!plan.ads?.some((a) => a.adGroup === g.name);
          const rows = full.has(g.name) ? xs : xs.slice(0, CARD_ROWS);
          return <section key={g.name} className={`kp-card${dropOn === g.name ? " kp-drop" : ""}`}
            onDragOver={(e) => { if (e.dataTransfer.types.includes(DRAG)) { e.preventDefault(); if (dropOn !== g.name) setDropOn(g.name); } }}
            onDragLeave={(e) => { if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) setDropOn(""); }}
            onDrop={(e) => { e.preventDefault(); setDropOn(""); const keys = JSON.parse(e.dataTransfer.getData(DRAG) || "[]") as string[]; const inHere = new Set(kws(g.keywords).map((x) => x.k)); const moving = keys.filter((k) => !inHere.has(k)); if (moving.length) void move(moving, g.name, () => { setTicked(new Set()); setPTicked(new Set()); }); }}>
            <header className="kp-card-h">
              <button className="kp-card-t" onClick={() => setOpen(toggle(open, g.name))} aria-expanded={isOpen}>
                {renaming?.group === g.name ? null : <span className="kp-card-n">Ad group: {g.name}</span>}
                <span className="tiny dim">{xs.length} keyword{xs.length === 1 ? "" : "s"} · {n0(sum(xs))} searches/mo{g.promise ? ` · “${g.promise}”` : ""} · {pageUrl ? pageUrl.replace(/^https?:\/\/(www\.)?/, "") : "needs a page"} · {hasAd ? "ad written" : "no ad yet"}</span>
              </button>
              {renaming?.group === g.name && <span className="row" style={{ gap: 6, flex: 1 }}><input className="input" autoFocus value={renaming.name} maxLength={60} onChange={(e) => setRenaming({ group: g.name, name: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter") void rename(); if (e.key === "Escape") setRenaming(null); }} /><button className="btn small" disabled={!!busy} onClick={rename}>Save</button><button className="btn ghost small" onClick={() => setRenaming(null)}>Cancel</button></span>}
              <span className="row" style={{ gap: 4, alignItems: "center", flex: "none" }}>
                {g.keywords.length > 20 && <span className="tag warn" title="One ad can't fit this many searches: move some into a new ad group">Too broad</span>}
                {renaming?.group !== g.name && <button className="btn ghost small" onClick={() => setRenaming({ group: g.name, name: g.name })}>Rename</button>}
                <button className="btn ghost small" aria-label={isOpen ? "Collapse" : "Expand"} onClick={() => setOpen(toggle(open, g.name))}>{isOpen ? "▴" : "▾"}</button>
              </span>
            </header>
            {isOpen && <>
              {mine.length > 0 && <div className="kp-selbar" role="toolbar" aria-label="Selected keywords">
                <span>{mine.length} selected</span>
                {dest(g.name, to, setTo, "Move to ad group")}
                {to.startsWith("__new:") && <input className="input" style={{ width: 170 }} placeholder="New ad group name" maxLength={60} value={newName} onChange={(e) => setNewName(e.target.value)} />}
                <button className="btn small" disabled={!!busy || !to || (to.startsWith("__new:") && !newName.trim())} onClick={() => move(mine, to, () => { setTicked(new Set([...ticked].filter((k) => !mine.includes(k)))); setTo(""); })}>{busy === "move" ? "Moving…" : "Move"}</button>
                <button className="kp-selbtn" disabled={!!busy} title="It leaves the plan and goes to Discarded (you can add it back in Keyword ideas)" onClick={async () => { const j = await post({ keys: mine, pile: "drop" }, "out"); if (j) setTicked(new Set([...ticked].filter((k) => !mine.includes(k)))); }}>Remove from plan</button>
                <span style={{ flex: 1 }} /><button className="kp-selbtn" aria-label="Clear selection" onClick={() => setTicked(new Set([...ticked].filter((k) => !mine.includes(k))))}>✕</button>
              </div>}
              <div className="tscroll"><table className="dt kp-table">
                <thead><tr><th style={{ width: 36 }}><input type="checkbox" aria-label={`Select every keyword in ${g.name}`} checked={xs.length > 0 && xs.every((x) => ticked.has(x.k))} onChange={(e) => { const n = new Set(ticked); xs.forEach((x) => (e.target.checked ? n.add(x.k) : n.delete(x.k))); setTicked(n); }} /></th>
                  <th>Keywords</th><th>Match type</th><th className="num">Avg. monthly searches</th><th className="num">Top of page bid</th><th>Competitors bidding</th></tr></thead>
                <tbody>{rows.map((x) => <tr key={x.k} className={ticked.has(x.k) ? "kp-on" : ""} draggable onDragStart={(e) => drag(e, ticked.has(x.k) ? [...ticked] : [x.k])} onClick={(e) => { if (!(e.target as HTMLElement).closest("input")) setTicked(toggle(ticked, x.k)); }} style={{ cursor: "pointer" }}>
                  <td><input type="checkbox" aria-label={`Select ${x.text}`} checked={ticked.has(x.k)} onChange={() => setTicked(toggle(ticked, x.k))} /></td>
                  <td className="kp-kwc">{x.text}</td><td className="dim">Phrase, Exact</td><td className="num">{x.volume != null ? n0(x.volume) : "–"}</td><td className="num">{bid(x)}</td>
                  <td>{x.bidders.length ? <span className="row" style={{ gap: 4 }} title={`${x.bidders.join(", ")} bid on it`}>{x.bidders.slice(0, 4).map((b) => <Favicon key={b} domain={b} size={14} />)}<span className="small">{x.bidders.length}/{row.inputs.competitors.length || x.bidders.length}</span></span> : <span className="dim">–</span>}</td>
                </tr>)}</tbody>
              </table></div>
              {xs.length > CARD_ROWS && <button className="btn ghost small" style={{ margin: "6px 10px 10px" }} onClick={() => setFull(toggle(full, g.name))}>{full.has(g.name) ? `Show top ${CARD_ROWS}` : `Show all ${xs.length}`}</button>}
            </>}
          </section>;
  };
  const pq = pFind.trim().toLowerCase();
  const panelIn = plan.keywords.filter((x) => placed.has(x.text.toLowerCase()) && (!pq || x.k.includes(pq))).sort((a, b) => (b.volume ?? 0) - (a.volume ?? 0));
  const panelLoose = loose.filter((x) => !pq || x.k.includes(pq));
  const pPages = Math.max(1, Math.ceil(panelIn.length / PANEL_ROWS)); const ppg = Math.min(pPage, pPages - 1);
  return (
    <div className="kp-org">
      <div style={{ minWidth: 0, display: "flex", flexDirection: "column", gap: 12 }}>
        <div className="kp-stats" role="group" aria-label="Your plan in numbers">
          <div><span>Campaigns</span><b>{plan.campaigns.length}</b></div>
          <div><span>Ad groups</span><b>{all.length}</b></div>
          <div><span>Keywords</span><b>{n0(placed.size)}</b>{loose.length ? <em>{loose.length} not in a group</em> : null}</div>
          <div><span>Searches / mo</span><b>{n0(sum(allKw))}</b></div>
          <div title="Top-of-page bid, middle of the range, weighted by searches"><span>Avg. top of page bid</span><b>{avgBid(allKw)}</b></div>
          <div><span>Too broad</span><b style={broad.length ? { color: "var(--wn)" } : undefined}>{broad.length}</b><em>over 20 keywords</em></div>
        </div>
        <div className="row" style={{ gap: 10, flexWrap: "wrap", alignItems: "center" }}>
          <select className="input" style={{ width: 260 }} value={camp} onChange={(e) => { setCamp(e.target.value); }} aria-label="Campaign">
            <option value="">All campaigns ({plan.campaigns.length})</option>
            {plan.campaigns.map((c) => <option key={c.name} value={c.name}>{campaignLabel(c)} ({c.adGroups.length})</option>)}
          </select>
          <input className="input" style={{ width: 260 }} placeholder="Filter by ad group or keyword" value={find} onChange={(e) => { setFind(e.target.value); }} />
          {broad.length > 0 && <label className="row small" style={{ gap: 6, cursor: "pointer" }}><input type="checkbox" checked={broadOnly} onChange={(e) => { setBroadOnly(e.target.checked); }} />Too broad only ({broad.length})</label>}
          <span style={{ flex: 1 }} />
          <button className="btn ghost small" onClick={() => { setCampOpen(new Set(plan.campaigns.map((c) => c.name))); setOpen(new Set(view.map(({ g }) => g.name))); }}>Expand all</button>
          <button className="btn ghost small" onClick={() => { setCampOpen(new Set()); setOpen(new Set()); }}>Collapse all</button>
        </div>
        <div className="kp-info">
          <span>Check each ad group, move what doesn't fit, then write the ads.{broad.length ? <> <b>{broad.length}</b> {broad.length === 1 ? "is" : "are"} too broad (over 20 keywords): split {broad.length === 1 ? "it" : "them"} with “Move to ad group”.</> : null}</span>
          <button className="btn ghost small" disabled={!!busy} title="Organizes every keyword in your plan again. Your moves and names are replaced." onClick={() => post({ regroup: true }, "group")}>{busy === "job:group" ? "Organizing…" : "Organize again"}</button>
        </div>
        {!view.length && <Empty icon="filter" title="No ad groups match" text="Clear the filters to see them all." />}
        {!shown.length ? null : plan.campaigns.filter((c) => shown.some((x) => x.c === c)).map((c) => {
          const mine = shown.filter((x) => x.c === c); const cx = kws(c.adGroups.flatMap((g) => g.keywords)); const isOpen = campOpen.has(c.name) || !!q;
          const limit = more[c.name] ?? PAGE_GROUPS;
          return <section key={c.name} className="kp-camp">
            <button className="kp-camp-h" aria-expanded={isOpen} onClick={() => setCampOpen(toggle(campOpen, c.name))} title={`In Google Ads: ${c.name} · paused until you turn it on`}>
              <span className="kp-caret" aria-hidden>{isOpen ? "▾" : "▸"}</span>
              <span style={{ minWidth: 0, flex: 1 }}><span className="tiny dim">Campaign</span><span className="kp-camp-n">{campaignLabel(c)}</span></span>
              <span className="kp-nums"><span><b>{c.adGroups.length}</b> ad groups</span><span><b>{n0(cx.length)}</b> keywords</span><span><b>{n0(sum(cx))}</b> searches/mo</span><span>avg bid <b>{avgBid(cx)}</b></span></span>
            </button>
            {isOpen && <div className="kp-camp-b">
              {mine.slice(0, limit).map(renderCard)}
              {mine.length > limit && <button className="btn ghost small" onClick={() => setMore({ ...more, [c.name]: limit + PAGE_GROUPS })}>Show {Math.min(PAGE_GROUPS, mine.length - limit)} more ad groups ({mine.length - limit} left)</button>}
            </div>}
          </section>;
        })}
        <div className="tcard bulk">
          <span className="small">{plan.campaigns.length} campaign{plan.campaigns.length === 1 ? "" : "s"} · {all.length} ad groups · {n0(placed.size)} keywords{loose.length ? <> · <b>{loose.length} not in an ad group</b></> : null} · all paused until you turn them on</span>
          <button className="btn primary" disabled={plan.busy?.what === "names"} title={plan.busy?.what === "names" ? "Your AI is still naming the ad groups; the ads use their names and promises" : undefined} onClick={next}>Next: ads and pages</button>
        </div>
      </div>

      <aside className="kp-saved" aria-label="Saved keywords">
        <div className="kp-saved-h"><b>Saved keywords</b><span className="tiny dim">{n0(placed.size + loose.length)} in plan</span></div>
        <div style={{ padding: "8px 12px", borderBottom: "1px solid var(--line)" }}><input className="input" style={{ width: "100%" }} placeholder="Search keywords" value={pFind} onChange={(e) => { setPFind(e.target.value); setPPage(0); }} /></div>
        <div className="kp-saved-list">
          {panelLoose.length > 0 && <><div className="kp-saved-s" style={{ color: "var(--wn)" }}>Not in an ad group · {panelLoose.length}</div>
            {panelLoose.map((x) => <label key={x.k} className="kp-saved-i" draggable onDragStart={(e) => drag(e, pTicked.has(x.k) ? [...pTicked] : [x.k])}><input type="checkbox" checked={pTicked.has(x.k)} onChange={() => setPTicked(toggle(pTicked, x.k))} /><span style={{ flex: 1, minWidth: 0 }}>{x.text}</span><span className="tiny dim">{x.volume != null ? n0(x.volume) : ""}</span></label>)}</>}
          <div className="kp-saved-s">In ad groups · {n0(panelIn.length)}</div>
          {panelIn.slice(ppg * PANEL_ROWS, ppg * PANEL_ROWS + PANEL_ROWS).map((x) => <label key={x.k} className="kp-saved-i" draggable onDragStart={(e) => drag(e, pTicked.has(x.k) ? [...pTicked] : [x.k])}><input type="checkbox" checked={pTicked.has(x.k)} onChange={() => setPTicked(toggle(pTicked, x.k))} /><span style={{ flex: 1, minWidth: 0 }}>{x.text}<span className="tiny dim" style={{ display: "block" }}>{placed.get(x.text.toLowerCase())}</span></span><span className="tiny dim">{x.volume != null ? n0(x.volume) : ""}</span></label>)}
        </div>
        {pPages > 1 && <div className="row tiny" style={{ gap: 8, justifyContent: "flex-end", alignItems: "center", padding: "6px 12px" }}>
          <span className="dim">{ppg * PANEL_ROWS + 1}–{Math.min(panelIn.length, (ppg + 1) * PANEL_ROWS)} of {n0(panelIn.length)}</span>
          <button className="btn ghost small" disabled={ppg === 0} onClick={() => setPPage(ppg - 1)} aria-label="Previous keywords">‹</button>
          <button className="btn ghost small" disabled={ppg >= pPages - 1} onClick={() => setPPage(ppg + 1)} aria-label="Next keywords">›</button>
        </div>}
        {pTicked.size > 0 ? <div className="kp-saved-f">
          <span className="small"><b>{pTicked.size} selected</b></span>
          {dest("", pTo, setPTo, "Add to ad group")}
          {pTo.startsWith("__new:") && <input className="input" placeholder="New ad group name" maxLength={60} value={newName} onChange={(e) => setNewName(e.target.value)} />}
          <button className="btn small" disabled={!!busy || !pTo || (pTo.startsWith("__new:") && !newName.trim())} onClick={() => move([...pTicked], pTo, () => { setPTicked(new Set()); setPTo(""); })}>{busy === "move" ? "Adding…" : "Add to ad group"}</button>
        </div> : <div className="kp-saved-f tiny dim">Tick keywords, then add them to an ad group.</div>}
      </aside>
    </div>
  );
}

/** Ads and pages: one responsive search ad per ad group (your AI) and a page for each group without one. Laid out like
 *  Organize keywords (campaign accordions, ad group cards); each ad shows as Google shows it, then every headline and
 *  description with its character count, as in Google Ads' ad editor. */
function AdsStep({ row, plan, busy, post }: { row: Row; plan: Plan; busy: string; post: Post }) {
  const groups = plan.campaigns.flatMap((c) => c.adGroups.map((g) => ({ c, g })));
  const adOf = (name: string) => plan.ads?.find((a) => a.adGroup === name);
  const needPage = groups.filter(({ g }) => !g.landing && !plan.pages?.[g.name]).length;
  const missingAds = groups.filter(({ g }) => !adOf(g.name)).length;
  const short = groups.filter(({ g }) => { const a = adOf(g.name); return a && (a.headlines.length < 15 || a.descriptions.length < 4); }).length;
  const live = groups.filter(({ g }) => g.landing || plan.pages?.[g.name]?.status === "live").length;
  const drafts = groups.filter(({ g }) => !g.landing && plan.pages?.[g.name] && plan.pages[g.name]!.status !== "live").length;
  const [campOpen, setCampOpen] = useState<Set<string>>(() => new Set(plan.campaigns.map((c) => c.name)));
  const [open, setOpen] = useState<Set<string>>(() => new Set(groups.length <= 10 ? groups.map(({ g }) => g.name) : []));
  const toggle = (set: Set<string>, k: string) => { const n = new Set(set); if (n.has(k)) n.delete(k); else n.add(k); return n; };
  const writing = busy === "job:ads" || busy === "ads"; const making = busy === "job:pages" || busy === "pages";
  const main = !plan.ads?.length || missingAds ? <button className="btn primary" disabled={!!busy} onClick={() => post({ action: "write_ads" }, "ads")}>{writing ? "Your AI is writing…" : plan.ads?.length ? `Write the ${missingAds} missing ad${missingAds === 1 ? "" : "s"}` : `Write ${groups.length} ads`}</button>
    : needPage ? <button className="btn primary" disabled={!!busy} onClick={() => post({ action: "make_pages" }, "pages")}>{making ? "Making the pages…" : `Make ${needPage} page${needPage > 1 ? "s" : ""}`}</button>
    : null;   // all done: "Create campaign" (top right) is the next step
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="kp-stats" role="group" aria-label="Ads and pages in numbers">
        <div><span>Ad groups</span><b>{groups.length}</b></div>
        <div><span>Ads written</span><b>{groups.length - missingAds}</b>{missingAds ? <em>{missingAds} to write</em> : null}</div>
        <div title="15 headlines and 4 descriptions, the most Google uses"><span>Complete ads</span><b style={short ? { color: "var(--wn)" } : undefined}>{groups.length - missingAds - short}</b>{short ? <em>{short} short</em> : null}</div>
        <div><span>Pages live</span><b>{live}</b></div>
        <div><span>Draft pages</span><b>{drafts}</b><em>publish in the page builder</em></div>
        <div><span>Need a page</span><b style={needPage ? { color: "var(--wn)" } : undefined}>{needPage}</b></div>
      </div>
      <div className="kp-info">
        <span>{!plan.ads?.length ? "Your AI writes one ad per ad group: 15 headlines and 4 descriptions, checked against Google's limits." : needPage ? `${needPage} ad group${needPage > 1 ? "s have" : " has"} no page on your site. We draft one each in the page builder, kept off Google search; until it's published the ad uses your home page.` : "Every ad group has an ad and a page. Next: Create campaign, top right."}</span>
        <span className="row" style={{ gap: 8 }}>{plan.ads?.length ? <button className="btn ghost small" disabled={!!busy} onClick={() => post({ action: "write_ads" }, "ads")}>{busy === "job:ads" ? "Writing…" : "Write all again"}</button> : null}{drafts ? <button className="btn ghost small" disabled={!!busy} onClick={() => post({ action: "refresh_pages" }, "refresh")}>Check pages</button> : null}{main}</span>
      </div>
      {plan.campaigns.map((c) => {
        const isOpen = campOpen.has(c.name); const done = c.adGroups.filter((g) => adOf(g.name)).length;
        return <section key={c.name} className="kp-camp">
          <button className="kp-camp-h" aria-expanded={isOpen} onClick={() => setCampOpen(toggle(campOpen, c.name))} title={`In Google Ads: ${c.name}`}>
            <span className="kp-caret" aria-hidden>{isOpen ? "▾" : "▸"}</span>
            <span style={{ minWidth: 0, flex: 1 }}><span className="tiny dim">Campaign</span><span className="kp-camp-n">{campaignLabel(c)}</span></span>
            <span className="kp-nums"><span><b>{c.adGroups.length}</b> ad groups</span><span><b>{done}</b> ads</span><span><b>{c.adGroups.filter((g) => g.landing || plan.pages?.[g.name]).length}</b> pages</span></span>
          </button>
          {isOpen && <div className="kp-camp-b">{c.adGroups.map((g) => {
            const ad = adOf(g.name); const pg = plan.pages?.[g.name]; const url = g.landing || pg?.url || `https://${row.inputs.site}`; const gOpen = open.has(g.name);
            const isShort = ad && (ad.headlines.length < 15 || ad.descriptions.length < 4);
            return <section key={g.name} className="kp-card">
              <header className="kp-card-h">
                <button className="kp-card-t" aria-expanded={gOpen} onClick={() => setOpen(toggle(open, g.name))}>
                  <span className="kp-card-n">Ad group: {g.name}</span>
                  <span className="tiny dim">{g.keywords.length} keyword{g.keywords.length === 1 ? "" : "s"} · {g.keywords.slice(0, 3).join(", ")}{g.keywords.length > 3 ? "…" : ""}</span>
                </button>
                <span className="row" style={{ gap: 6, alignItems: "center", flex: "none", flexWrap: "wrap", justifyContent: "flex-end" }}>
                  {!ad ? <span className="tag mute">No ad yet</span> : isShort ? <span className="tag warn" title="Google uses up to 15 headlines and 4 descriptions">{ad.headlines.length}/15 headlines · {ad.descriptions.length}/4 descriptions</span> : <span className="tag good">Ad ready</span>}
                  {g.landing ? <a className="tag good" href={g.landing} target="_blank" rel="noopener">Page: {g.landing.replace(/^https?:\/\/(www\.)?/, "")}</a>
                    : pg ? <Link className={`tag ${pg.status === "live" ? "good" : "warn"}`} href={`/pages/${pg.id}`}>{pg.status === "live" ? "Page live" : "Draft page · publish it"}</Link>
                    : <button className="btn ghost small" disabled={!!busy} onClick={() => post({ action: "make_pages", group: g.name }, `page:${g.name}`)}>{busy === `page:${g.name}` ? "Making…" : "Make its page"}</button>}
                  <button className="btn ghost small" aria-label={gOpen ? "Collapse" : "Expand"} onClick={() => setOpen(toggle(open, g.name))}>{gOpen ? "▴" : "▾"}</button>
                </span>
              </header>
              {gOpen && (ad ? <div className="kp-ad">
                <AdPreview ad={ad} url={url} />
                <div className="kp-ad-cols">
                  <div><div className="tiny dim kp-ad-h">Headlines {ad.headlines.length}/15</div>{ad.headlines.map((h) => <div key={h} className="kp-ad-line"><span>{h}</span><span className="tiny dim">{h.length}/30</span></div>)}</div>
                  <div><div className="tiny dim kp-ad-h">Descriptions {ad.descriptions.length}/4</div>{ad.descriptions.map((x) => <div key={x} className="kp-ad-line"><span>{x}</span><span className="tiny dim">{x.length}/90</span></div>)}
                    <div className="tiny dim kp-ad-h" style={{ marginTop: 10 }}>Display path</div><div className="kp-ad-line"><span>{url.replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, "")}/{ad.path1}{ad.path2 ? `/${ad.path2}` : ""}</span></div></div>
                </div>
              </div> : <div className="small dim" style={{ padding: "10px 14px", borderTop: "1px solid var(--line)" }}>No ad yet: “{writing ? "Your AI is writing…" : `Write ${missingAds === 1 ? "the missing ad" : "the ads"}`}” above.</div>)}
            </section>;
          })}</div>}
        </section>;
      })}
    </div>
  );
}

/** Forecast: Keyword Planner's Forecast tab, Google's own numbers for the plan (Maximize clicks, the next 30 days). */
function ForecastStep({ d, plan, busy, post }: { d: Data; plan: Plan; busy: string; post: Post }) {
  const f = plan.forecast; const [budget, setBudget] = useState(f?.dailyBudget ?? 30); const [acct, setAcct] = useState(d.accounts[0]?.id ?? "");
  if (!d.google) return <Empty icon="trending" title="Google's forecast needs your Google Ads" text="Connect Google Ads and Google shows the clicks and cost this plan can get at your budget." action={<Link className="btn primary" href="/ads">Connect Google Ads</Link>} />;
  const n = plan.campaigns.length; const cur = d.accounts.find((a) => a.id === acct)?.currency || "USD";
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="kp-fc-bar">
        <label className="col small" style={{ gap: 4 }}><span className="dim">Bid strategy</span><span className="kp-fc-fixed" title="What Keyword Planner forecasts with; the campaigns themselves start on Maximize conversions">Maximize clicks</span></label>
        <label className="col small" style={{ gap: 4 }}><span className="dim">Daily budget per campaign ({cur})</span><input className="input" type="number" min={1} value={budget} onChange={(e) => setBudget(Number(e.target.value))} style={{ width: 130 }} /></label>
        {d.accounts.length > 1 && <label className="col small" style={{ gap: 4 }}><span className="dim">Ad account</span><select className="input" value={acct} onChange={(e) => setAcct(e.target.value)}>{d.accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></label>}
        <span className="col small" style={{ gap: 4 }}><span className="dim">Dates</span><span className="kp-fc-fixed">Next 30 days</span></span>
        <span style={{ flex: 1 }} />
        <button className="btn primary" disabled={!!busy || !(budget >= 1)} onClick={() => post({ action: "forecast", dailyBudget: budget, account: acct }, "forecast")}>{busy === "forecast" ? "Asking Google…" : f ? "Update forecast" : "Get forecast"}</button>
      </div>
      {!f ? <Empty icon="trending" title="No forecast yet" text={`Google forecasts clicks and cost for your ${n} campaign${n === 1 ? "" : "s"} at the daily budget you set.`} />
        : <>
          <div className="kp-fc">
            <div className="kp-fc-line">Your plan can get <b>{n0(f.total.clicks)} clicks</b> for <b>{money(f.total.cost)}</b> with a <b>{money(f.dailyBudget * n)}</b> average daily budget</div>
            <div className="kp-fc-note small dim">Next {f.days} days · {money(f.dailyBudget)} a day for each of {n} campaign{n === 1 ? "" : "s"} · Maximize clicks · from Google, {new Date(f.at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}</div>
            <div className="kp-fc-nums">
              <div><span>Clicks</span><b>{n0(f.total.clicks)}</b></div>
              <div><span>Cost</span><b>{money(f.total.cost)}</b></div>
              <div><span>Avg. CPC</span><b>{f.total.cpc !== null ? money(f.total.cpc) : "–"}</b></div>
            </div>
          </div>
          <div className="tcard"><div className="tscroll"><table className="dt ah"><thead><tr><th>Campaign</th><th className="num">Clicks</th><th className="num">Cost</th><th className="num">Avg. CPC</th></tr></thead>
            <tbody>{f.campaigns.map((x) => { const c = plan.campaigns.find((y) => y.name === x.name); return <tr key={x.name}><td>{c ? campaignLabel(c) : x.name}{x.error && <div className="tiny" style={{ color: "var(--er)" }}>{x.error}</div>}</td><td className="num">{x.error ? "–" : n0(x.clicks)}</td><td className="num">{x.error ? "–" : money(x.cost)}</td><td className="num">{x.cpc !== null ? money(x.cpc) : "–"}</td></tr>; })}</tbody></table></div></div>
        </>}
    </div>
  );
}
/** Google's search ad, as it shows: three headlines, the address with paths, two descriptions. All 15/4 on open. */
function AdPreview({ ad, url }: { ad: Ad; url: string }) {
  const host = url.replace(/^https?:\/\//, "").replace(/\/.*$/, "");
  return (
    <details className="adprev" style={{ padding: "10px 14px", borderBottom: "1px solid var(--line)" }}>
      <summary className="small" style={{ cursor: "pointer", listStyle: "none" }}>
        <div className="tiny dim">Sponsored · {host}{ad.path1 ? `/${ad.path1}` : ""}{ad.path2 ? `/${ad.path2}` : ""}</div>
        <div style={{ color: "var(--acc)", fontSize: 16 }}>{ad.headlines.slice(0, 3).join(" | ")}</div>
        <div className="small">{ad.descriptions.slice(0, 2).join(" ")}</div>
        <div className="tiny dim" style={{ marginTop: 4 }}>{ad.headlines.length} headlines · {ad.descriptions.length} descriptions · Google mixes them · see all</div>
      </summary>
      <div className="row" style={{ gap: 24, alignItems: "flex-start", marginTop: 8, flexWrap: "wrap" }}>
        <ol className="small" style={{ margin: 0, paddingLeft: 18, minWidth: 0 }}>{ad.headlines.map((h) => <li key={h}>{h} <span className="tiny dim">{h.length}</span></li>)}</ol>
        <ol className="small" style={{ margin: 0, paddingLeft: 18, minWidth: 0, maxWidth: 520 }}>{ad.descriptions.map((x) => <li key={x}>{x} <span className="tiny dim">{x.length}</span></li>)}</ol>
      </div>
    </details>
  );
}

/** Create campaign: like Google Ads' review page before publishing: the settings every campaign gets, the campaigns
 *  with what's in them, then Google checks it all and it's created paused (or the Google Ads Editor file). */
function CreateStep({ row, d, plan, busy, post }: { row: Row; d: Data; plan: Plan; busy: string; post: Post }) {
  const [acct, setAcct] = useState(d.accounts[0]?.id ?? ""); const [budget, setBudget] = useState(plan.forecast?.dailyBudget ?? 20);
  const [checked, setChecked] = useState<Record<string, number> | null>(null);
  const adOf = (name: string) => plan.ads?.some((a) => a.adGroup === name);
  const draftPages = Object.values(plan.pages ?? {}).filter((x) => x.status !== "live").length;
  const last = plan.pushed?.[plan.pushed.length - 1];
  const cur = d.accounts.find((a) => a.id === acct)?.currency || "USD";
  const noAds = plan.campaigns.flatMap((c) => c.adGroups).filter((g) => !adOf(g.name)).length;
  // Propose, then confirm: Create sends the check's token, so only what was checked gets created.
  const [token, setToken] = useState("");
  const check = async () => { const j = await post({ action: "push", account: acct, dailyBudget: budget, dryRun: true }, "check"); if (j?.counts) { setChecked(j.counts); setToken(j.proposal?.token ?? ""); } };
  const create = async () => { const j = await post({ action: "push", account: acct, dailyBudget: budget, confirm: token }, "push"); if (j?.counts) { setChecked(null); setToken(""); } };
  const negFor = (c: { name: string }) => plan.negatives.filter((n) => n.level === "account" || n.level === c.name).length;
  return (
    <div className="col" style={{ gap: 12, maxWidth: 980 }}>
      {last && <div className="kp-info" style={{ boxShadow: "inset 0 0 0 1px var(--ok)" }}><span>Created in <b>{last.accountName}</b> as paused drafts: {last.counts.campaigns} campaigns, {last.counts.adGroups} ad groups, {last.counts.keywords} keywords, {last.counts.ads} ads, {last.counts.negatives} negatives. Nothing spends until you turn a campaign on.</span><a className="btn small" href="https://ads.google.com/aw/campaigns" target="_blank" rel="noopener">Open Google Ads</a></div>}
      <section className="kp-card"><header className="kp-card-h"><span className="kp-card-n">Campaign settings</span><span className="tiny dim">the same for every campaign</span></header>
        <dl className="kp-review">
          <dt>Campaign type</dt><dd>Search</dd>
          <dt>Status</dt><dd>Paused: nothing spends until you turn it on in Google Ads</dd>
          <dt>Networks</dt><dd>Google Search only (no search partners, no Display)</dd>
          <dt>Locations</dt><dd>People in {row.inputs.country}</dd>
          <dt>Bidding</dt><dd>Maximize conversions</dd>
          <dt>Keywords</dt><dd>Each as phrase match and exact match</dd>
          <dt>Budget</dt><dd>{d.google ? <span className="row" style={{ gap: 8, alignItems: "center" }}><input className="input" type="number" min={1} value={budget} onChange={(e) => { setBudget(Number(e.target.value)); setChecked(null); }} style={{ width: 110 }} aria-label="Daily budget per campaign" /> {cur} a day for each campaign · {money(budget * plan.campaigns.length)} a day in all</span> : "Set when you create them"}</dd>
          {d.google && <><dt>Ad account</dt><dd><select className="input" value={acct} onChange={(e) => { setAcct(e.target.value); setChecked(null); }}>{d.accounts.map((a) => <option key={a.id} value={a.id}>{a.name}{a.test ? " (test)" : ""}</option>)}</select></dd></>}
        </dl>
      </section>
      <section className="kp-card"><header className="kp-card-h"><span className="kp-card-n">Your campaigns</span><span className="tiny dim">{plan.campaigns.length} campaigns</span></header>
        <div className="tscroll"><table className="dt kp-table"><thead><tr><th>Campaign</th><th>Name in Google Ads</th><th className="num">Ad groups</th><th className="num">Keywords</th><th className="num">Ads</th><th className="num">Negatives</th></tr></thead>
          <tbody>{plan.campaigns.map((c) => <tr key={c.name}><td><b>{campaignLabel(c)}</b></td><td className="dim">{c.name}</td><td className="num">{c.adGroups.length}</td><td className="num">{c.adGroups.reduce((s2, g) => s2 + g.keywords.length, 0)}</td><td className="num">{c.adGroups.filter((g) => adOf(g.name)).length}/{c.adGroups.length}</td><td className="num">{negFor(c)}</td></tr>)}</tbody></table></div>
        {(noAds > 0 || draftPages > 0) && <div className="small" style={{ padding: "10px 14px", borderTop: "1px solid var(--line)", color: "var(--wn)" }}>{noAds ? `${noAds} ad group${noAds === 1 ? " has" : "s have"} no ad yet (Ads and pages). ` : ""}{draftPages ? `${draftPages} page${draftPages === 1 ? " is" : "s are"} still a draft: those ads use ${row.inputs.site} until published.` : ""}</div>}
      </section>
      {checked && <div className="kp-info" style={{ boxShadow: "inset 0 0 0 1px var(--ok)" }}><span>Google checked it: {checked.campaigns} campaigns, {checked.adGroups} ad groups, {checked.keywords} keywords, {checked.ads} ads, {checked.negatives} negatives. Ready to create.</span></div>}
      <div className="tcard bulk" style={{ position: "static" }}>
        <span className="small">{d.google ? "Google checks everything first; then all of it is created at once, or nothing." : "Connect Google Ads to create these in your account, or load the file into Google Ads Editor."}</span>
        <span className="row" style={{ gap: 8 }}>
          <a className="btn ghost small" href={`/api/ads/keyword-plan/export?id=${row.id}`}>Download for Google Ads Editor</a>
          {!d.google ? <Link className="btn primary" href="/ads">Connect Google Ads</Link>
            : !checked ? <button className="btn primary" disabled={!!busy || !acct || !plan.ads?.length} title={plan.ads?.length ? undefined : "Write the ads first (Ads and pages)"} onClick={check}>{busy === "check" ? "Checking with Google…" : "Check with Google"}</button>
            : <button className="btn primary" disabled={!!busy} onClick={create}>{busy === "push" ? "Creating…" : `Create ${checked.campaigns} paused campaigns`}</button>}
        </span>
      </div>
    </div>
  );
}
