"use client";
import { useCompanyProfile } from "@/components/agent-frame/suggest";
import { t, tx, msg, tn } from "@/lib/i18n";

// Ads › Keyword plan on a real company, in LinkedIn's panel pattern. Every
// job the old app/ads/keywords page did (230; 232), on the same routes: GET/POST /api/ads/keyword-plan and
// /api/ads/keyword-plan/export. Set it up and build (cost shown), watch it build, then Google Keyword Planner's tabs:
// Keyword ideas (To review / In your plan / Discarded; tick, then Add to plan or Discard), Organize keywords (campaigns,
// ad groups, move / rename / take out), Forecast, Ads and pages, Negative keywords, and Create campaign (Google checks
// it, then everything is created paused). Moving keywords is by "Move to ad group" (the old drag and drop is not here).
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { everyVisible } from "@/lib/poll";
import { money, n0 } from "@/lib/ads-format";
import { keywordPlanUsd, priceText, setKeywordPlanEstimate } from "@/lib/job-price";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Stat, StepLine, Tabs, Toggle } from "../../linkedin/_shared/panels";
import { LoadFailed } from "@/components/agent-frame/ui";
import { Warn } from "../../linkedin/_shared/cards";

type Pile = "keep" | "check" | "drop";
type Kw = { k: string; text: string; volume: number | null; low: number | null; high: number | null; competition?: string | null; trend?: number[]; from: string[]; bidders: string[]; icp?: number; rung?: string; pile: Pile; why?: string };
type AdGroup = { name: string; promise: string; keywords: string[]; landing: string; needsPage: string };
type Ad = { adGroup: string; headlines: string[]; descriptions: string[]; path1: string; path2: string };
type Pushed = { account: string; accountName: string; at: string; campaigns: { name: string; resource: string }[]; counts: Record<string, number> };
type Camp = { name: string; rung: string; adGroups: AdGroup[] };
type Plan = { keywords: Kw[]; campaigns: Camp[]; negatives: { text: string; match: string; level: string; why: string }[]; unplaced: string[];
  spent: { what: string; usd: number; n: number }[]; grouped: "not_yet" | "done" | "no_ai" | "failed"; groupError?: string; decided: Record<string, Pile>;
  ads?: Ad[]; pages?: Record<string, { id: string; url: string; status: string }>; pushed?: Pushed[];
  busy?: { what: "group" | "names" | "ads" | "pages"; at: string } | null; jobError?: string; name?: string;
  forecast?: { at: string; dailyBudget: number; days: number; total: { clicks: number; cost: number; cpc: number | null }; campaigns: { name: string; clicks: number; cost: number; cpc: number | null; error?: string }[] } };
type PlanRow = { id: string; state: "running" | "ready" | "failed"; step: string | null; inputs: { site: string; competitors: string[]; country: string }; result: Plan | null; error: string | null; cost: number; created_at: string };
type Data = { plan: PlanRow | null; inputs: { site: string; brand: string; competitors: string[]; country: string; seeds: string[] }; google: boolean; accounts: { id: string; name: string; currency: string; test: boolean }[]; estimate: number; countries: string[] };
type Post = (b: object, what: string) => Promise<any>; // eslint-disable-line @typescript-eslint/no-explicit-any

const input = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2.5 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const quiet = "text-body-2-regular text-text-tertiary";
const bar = "flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2";
const bid = (k: Kw) => (k.low !== null || k.high !== null ? `${k.low !== null ? money(k.low) : "?"}–${k.high !== null ? money(k.high) : "?"}` : "–");
const host = (u: string) => u.replace(/^https?:\/\/(www\.)?/, "");
const plural = (n: number, one: string, many = `${one}s`) => `${n0(n)} ${n === 1 ? one : many}`;
const toggled = (set: Set<string>, k: string) => { const n = new Set(set); if (n.has(k)) n.delete(k); else n.add(k); return n; };
/** Google's consent page can't open inside a panel: the whole tab goes. */
const connectGoogle = () => { window.top!.location.href = "/api/connections/google-ads/start"; };
const ConnectRow = ({ sub }: { sub: string }) => <Group><Row label="Google Ads" sub={sub} value={<Primary label={t("Connect Google Ads")} variant="secondary" onClick={connectGoogle} />} /></Group>;

/** Plain names for the kind of search; the campaign's Google name shows on hover. */
const KIND: Record<string, string> = { brand: msg("Your brand"), high_intent: msg("Ready to buy"), competitor: msg("Competitors' names"), problem: msg("Has the problem"), research: msg("Researching"), junk: msg("Unrelated") };
const CAMPAIGN: Record<string, string> = { brand: msg("People searching your name"), high_intent: msg("People looking for a tool like yours"), competitor: msg("People searching your competitors"), problem: msg("People with the problem you solve"), research: msg("People researching the topic") };
const campaignLabel = (c: { name: string; rung: string }) => (CAMPAIGN[c.rung] ? tx(CAMPAIGN[c.rung]) : c.name);
const COMP: Record<string, string> = { low: msg("Low"), medium: msg("Medium"), high: msg("High") };

/** A row with a tick box on its left (keywords to select). */
function TickRow({ on, onTick, label, sub, value, aria }: { on: boolean; onTick: () => void; label: ReactNode; sub?: ReactNode; value?: ReactNode; aria: string }) {
  return (
    <div className={cx("flex items-center gap-3 border-b border-separator-border last:border-b-0", on && "bg-accent-500/5")}>
      <input type="checkbox" aria-label={aria} checked={on} onChange={onTick} className="size-4 shrink-0 cursor-pointer" />
      <div className="min-w-0 flex-1"><Row label={label} sub={sub} value={value} className="border-b-0" /></div>
    </div>
  );
}
/** Pills to pick one, as the set-up panels draw them. */
function Seg<T extends string>({ label, items, value, pick }: { label: string; items: [T, string][]; value: T; pick: (v: T) => void }) {
  return (
    <span role="group" aria-label={label} className="flex flex-wrap gap-1.5">
      {items.map(([v, l]) => <button key={v} type="button" aria-pressed={value === v} onClick={() => pick(v)}
        className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium ring-1 ring-inset", value === v ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-secondary-hover")}>{tx(l)}</button>)}
    </span>
  );
}

export function LivePlanner() {
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState(""); const [fresh, setFresh] = useState(false);
  const load = useCallback(() => fetch("/api/ads/keyword-plan", { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(tx(j.error ?? t("Couldn't load the keyword plan"))); else { setErr(""); setD(j); if (typeof j.estimate === "number") setKeywordPlanEstimate(j.estimate); } }).catch(() => setErr(t("Couldn't load the keyword plan"))), []);
  useEffect(() => { void load(); }, [load]);
  const working = d?.plan?.state === "running" || !!d?.plan?.result?.busy;
  useEffect(() => (working ? everyVisible(() => void load(), 3000) : undefined), [working, load]);
  if (!d) return err ? <LoadFailed what={t("the keyword plan")} onRetry={() => void load()} /> : <Skeleton rows={5} />;
  const p = d.plan;
  if (!p || fresh || p.state === "failed") return <Setup d={d} failed={!fresh && p?.state === "failed" ? p.error : null} onStarted={() => { setFresh(false); void load(); }} onCancel={p?.state === "ready" && fresh ? () => setFresh(false) : undefined} />;
  if (p.state === "running") return <Building step={p.step} />;
  return p.result ? <Review row={p} d={d} onChange={(r) => setD({ ...d, plan: { ...p, result: r } })} onNew={() => setFresh(true)} /> : null;
}

/* ================================================================ set up and build */

function Setup({ d, failed, onStarted, onCancel }: { d: Data; failed: string | null; onStarted: () => void; onCancel?: () => void }) {
  const { openArtifact } = useFrame();
  const known = useCompanyProfile();
  const [comps, setComps] = useState<string[]>(d.inputs.competitors); const [add, setAdd] = useState(""); const [country, setCountry] = useState(d.inputs.country);
  const [touched, setTouched] = useState(false);
  const knownComps = known.competitors.map((c) => c.domain).filter(Boolean).slice(0, 5);
  useEffect(() => { if (!touched && !comps.length && knownComps.length) setComps(knownComps); }, [touched, comps.length, knownComps.join(",")]); // eslint-disable-line react-hooks/exhaustive-deps
  const site = d.inputs.site || known.site;
  const seeds = d.inputs.seeds.length ? d.inputs.seeds : known.keywords.length ? known.keywords : known.topics;
  const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(failed ?? "");
  useEffect(() => { if (failed) setMsg(failed); }, [failed]);
  const est = keywordPlanUsd(comps.length, d.google);
  const addOne = () => { const v = add.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, ""); if (v && v.includes(".") && !comps.includes(v) && comps.length < 8) setComps([...comps, v]); setAdd(""); };
  const start = async () => {
    setBusy(true); setMsg("");
    const r = await fetch("/api/ads/keyword-plan", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ competitors: comps, country, ...(d.inputs.site ? {} : { site }), ...(d.inputs.seeds.length ? {} : { seeds }) }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setBusy(false);
    if (!r?.ok) { setMsg(j.error ?? t("Couldn't start · try again")); return; }
    onStarted();
  };
  const can = !busy && (comps.length > 0 || seeds.length > 0) && !!site;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword plan")} sub={t("From what your competitors bid on to paused campaigns in Google Ads")}
        right={<span className="flex flex-wrap items-center gap-1">{onCancel && <Primary label={t("Back to my plan")} variant="ghost" onClick={onCancel} />}
          <Primary busy={!!busy} label={busy ? t("Starting…") : t("Build my keyword list")} price={priceText(est)} disabled={!can} title={!site ? t("Add your website first") : can ? t("At cost; settled at what the data calls really cost") : t("Add a competitor first")} onClick={() => void start()} /></span>} />
      {msg && <Warn>{msg}</Warn>}
      <Group title={t("Your site")}>
        <Row label={site || t("Not set")} value={<Primary label={t("Change")} variant="ghost" onClick={() => openArtifact("company:brain")} />} />
      </Group>
      <Group title={t("Competitors{value1}", { value1: comps.length ? ` · ${comps.length}` : "" })}>
        <div className="flex flex-wrap gap-1.5 py-3 pe-3">
          {comps.map((c) => <button key={c} type="button" title={t("Remove")} aria-label={t("Remove {c}", { c })} onClick={() => { setTouched(true); setComps(comps.filter((x) => x !== c)); }} className="flex min-h-9 cursor-pointer items-center gap-1 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary ring-1 ring-border-button-default hover:bg-background-secondary-hover">{c}<span className="text-text-tertiary">✕</span></button>)}
          {comps.length < 8 && <input inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Add a competitor's site")} placeholder={t("competitor.com")} value={add} onChange={(e) => setAdd(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") addOne(); }} onBlur={addOne}
            className="h-9 w-48 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />}
        </div>
        {!comps.length && <Row label={<span className={quiet}>{t("Add 3 to 5. Without them we start from what you sell{value1}", { value1: seeds.length ? ` (${seeds.slice(0, 3).join(", ")})` : "" })}</span>} />}
      </Group>
      <Group title={t("Where you advertise")}>
        <Row label={t("Country")} value={<select aria-label={t("Country")} className={input} value={country} onChange={(e) => setCountry(e.target.value)}>{d.countries.map((c) => <option key={c}>{c}</option>)}</select>} />
      </Group>
      {d.google ? <Group><Row label={t("Keyword Planner")} sub={t("Read from your Google Ads account, free")} /></Group>
        : <ConnectRow sub={t("Keyword Planner is free with it; without it the data is bought for this plan")} />}
    </div>
  );
}

const BUILD = [msg("Reading what your competitors bid on"), msg("Reading Keyword Planner for each site"), msg("Expanding with Google's suggestions"), msg("Getting searches and cost per click"), msg("Sorting")];
function Building({ step }: { step: string | null }) {
  const at = Math.max(0, BUILD.findIndex((s) => (step ?? "").startsWith(s)));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword plan")} sub={t("Usually 2 to 4 minutes · you can close this")} />
      <StepLine steps={["Bids", "Planner", "Suggestions", "Searches", "Sorting"]} at={at} />
      <Group>{BUILD.map((s, i) => <Row key={s} label={<span className={i > at ? "text-text-tertiary" : undefined}>{i === at ? `${(step || s).replace(/…$/, "")}…` : s}</span>} value={i < at ? <span className="text-text-secondary">{t("Done")}</span> : i === at ? <span className={quiet}>{t("Working…")}</span> : undefined} />)}</Group>
    </div>
  );
}

/* ================================================================ the plan */

type Step = "ideas" | "organize" | "forecast" | "ads" | "negatives" | "create";
const TABS: [Step, string][] = [["ideas", msg("Keyword ideas")], ["organize", msg("Organize keywords")], ["forecast", msg("Forecast")], ["ads", msg("Ads and pages")], ["negatives", msg("Negative keywords")]];

/** What your AI is doing right now, how long it usually takes, and that you can leave. */
function Working({ job, since, n }: { job: "group" | "names" | "ads" | "pages"; since: string; n: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => everyVisible(() => setNow(Date.now()), 1000), []);
  const s = Math.max(0, Math.round((now - new Date(since).getTime()) / 1000));
  const what = job === "group" ? t("Organizing {value1} into ad groups", { value1: tn(n, "{count} keyword", "{count} keywords") }) : job === "names" ? t("Your AI is naming the ad groups and picking their pages") : job === "ads" ? t("Your AI is writing an ad for each of your {n} ad groups", { n }) : t("Your AI is drafting the pages");
  const usual = job === "group" ? t("a few seconds") : job === "names" ? t("{value1} · you can already move keywords", { value1: n > 30 ? "a few minutes" : "usually under a minute" }) : t("usually 1 to 4 minutes");
  return <Group><Row label={what} sub={t("{usual} · you can close this", { usual })} value={<span className={quiet}>{Math.floor(s / 60)}:{String(s % 60).padStart(2, "0")}</span>} /></Group>;
}

function Review({ row, d, onChange, onNew }: { row: PlanRow; d: Data; onChange: (p: Plan) => void; onNew: () => void }) {
  const plan = row.result!;
  const [sending, setBusy] = useState(""); const [msg, setMsg] = useState("");
  const job = plan.busy?.what; const busy = sending || (job && job !== "names" ? `job:${job}` : "");
  const firstStep = (): Step => (plan.pushed?.length ? "create" : plan.ads?.length ? "ads" : plan.campaigns.length ? "organize" : "ideas");
  const [step, setStep] = useState<Step>(firstStep);
  const was = useRef(job);
  useEffect(() => { if (was.current === "group" && job !== "group" && plan.campaigns.length) setStep("organize"); was.current = job; }, [job, plan.campaigns.length]);
  const post: Post = async (body, what) => {
    setBusy(what); setMsg("");
    const r = await fetch("/api/ads/keyword-plan", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id: row.id, ...body }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) { setMsg(j.error ?? t("Couldn't save · try again")); return null; } if (j.result) onChange(j.result); return j;
  };
  const picked = plan.keywords.filter((x) => plan.decided[x.k] === "keep");
  const spent = plan.spent.reduce((s, x) => s + x.usd, 0);
  const groups = plan.campaigns.flatMap((c) => c.adGroups);
  const ready = groups.length > 0 && (plan.ads?.length ?? 0) > 0;
  const adsDone = groups.length > 0 && groups.every((g) => plan.ads?.some((a) => a.adGroup === g.name) && (g.landing || plan.pages?.[g.name]));
  const headPrimary = ready && (step === "negatives" || (step === "ads" && adsDone));
  const when = new Date(row.created_at).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" });
  const title = plan.name || t("{value1} · plan from {when}", { value1: d.inputs.brand || row.inputs.site, when });
  const [naming, setNaming] = useState<string | null>(null);
  const saveName = async () => { if (naming === null) return; if (await post({ action: "rename_plan", name: naming }, "rename_plan")) setNaming(null); };
  return (
    <div className="flex flex-col gap-4">
      {naming !== null ? (
        <div className="flex flex-wrap items-center gap-2 px-1">
          <input aria-label={t("Plan name")} autoFocus onFocus={(e) => e.currentTarget.select()} maxLength={80} className={cx(input, "flex-1")} value={naming} onChange={(e) => setNaming(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void saveName(); if (e.key === "Escape") setNaming(null); }} />
          <Primary label={t("Save name")} variant="secondary" disabled={!!busy || !naming.trim()} onClick={() => void saveName()} />
          <Primary label={t("Cancel")} variant="ghost" onClick={() => setNaming(null)} />
        </div>
      ) : (
        <PanelTitle title={title}
          sub={<span title={plan.spent.map((s) => t("{value1}: {value2} ({value3} calls)", { value1: s.what, value2: money(s.usd, "USD", 4), value3: s.n })).join("\n")}>{t("{value1} · data cost {value2}", { value1: row.inputs.country, value2: money(spent) })}</span>}
          right={<span className="flex flex-wrap items-center gap-1">
            <Primary label={t("Rename")} variant="ghost" onClick={() => setNaming(title)} />
            {groups.length > 0 && <Primary label={t("Download")} variant="ghost" href={`/api/ads/keyword-plan/export?id=${row.id}`} title={t("For Google Ads Editor")} />}
            <Primary label={t("New plan")} variant="ghost" title={t("Start a new plan from your competitors")} onClick={onNew} />
            <Primary label={t("Create campaign")} variant={headPrimary ? "primary" : "secondary"} disabled={!groups.length} title={groups.length ? t("Paused in Google Ads; Google checks it first") : t("Organize your keywords into ad groups first")} onClick={() => setStep("create")} />
          </span>} />
      )}
      <Tabs items={step === "create" ? [...TABS, ["create", t("Create campaign")]] : TABS} value={step} onChange={(v) => setStep(v as Step)} />
      {msg && <Warn>{msg}</Warn>}
      {job && <Working job={job} since={plan.busy!.at} n={job === "group" ? picked.length : groups.length} />}
      {!job && plan.jobError && <Warn>{plan.jobError}</Warn>}
      {step === "ideas" && <Ideas row={row} plan={plan} busy={busy} post={post} next={() => setStep("organize")} />}
      {step === "organize" && <Organize plan={plan} busy={busy} post={post} next={() => setStep("ads")} back={() => setStep("ideas")} />}
      {step === "ads" && <AdsStep row={row} plan={plan} busy={busy} post={post} />}
      {step === "negatives" && <Negatives plan={plan} />}
      {step === "forecast" && <Forecast d={d} plan={plan} busy={busy} post={post} />}
      {step === "create" && <Create row={row} d={d} plan={plan} busy={busy} post={post} />}
    </div>
  );
}

/* ================================================================ Keyword ideas */

type Pick = "review" | "plan" | "discarded";
function Ideas({ row, plan, busy, post, next }: { row: PlanRow; plan: Plan; busy: string; post: Post; next: () => void }) {
  const { openArtifact, openSettings } = useFrame();
  const placed = useMemo(() => new Set(plan.campaigns.flatMap((c) => c.adGroups.flatMap((g) => g.keywords.map((t) => t.toLowerCase())))), [plan]);
  const where = (x: Kw): Pick => { const dd = plan.decided[x.k]; return dd === "keep" || placed.has(x.text.toLowerCase()) ? "plan" : dd === "drop" || (!dd && x.pile === "drop") ? "discarded" : "review"; };
  const n = { review: 0, plan: 0, discarded: 0 }; plan.keywords.forEach((x) => n[where(x)]++);
  const [tab, setTab] = useState<Pick>(n.review ? "review" : "plan"); const [onlyBid, setOnlyBid] = useState(false); const [find, setFind] = useState(""); const [more, setMore] = useState(100);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const comps = row.inputs.competitors;
  const sorted = useMemo(() => [...plan.keywords].sort((a, b) => (b.volume ?? -1) - (a.volume ?? -1)), [plan.keywords]);
  const shown = sorted.filter((x) => where(x) === tab && (!onlyBid || x.bidders.length > 0) && (!find || x.k.includes(find.toLowerCase().trim())));
  const inPlan = plan.keywords.filter((x) => where(x) === "plan");
  const searches = inPlan.reduce((s, x) => s + (x.volume ?? 0), 0);
  const withBid = inPlan.filter((x) => x.high !== null || x.low !== null);
  const avgBid = withBid.length ? withBid.reduce((s, x) => s + ((x.low ?? x.high!) + (x.high ?? x.low!)) / 2 * Math.max(1, x.volume ?? 1), 0) / withBid.reduce((s, x) => s + Math.max(1, x.volume ?? 1), 0) : null;
  const notPlaced = plan.campaigns.length ? inPlan.filter((x) => !placed.has(x.text.toLowerCase())).length : 0;
  const goodToReview = plan.keywords.filter((x) => where(x) === "review" && x.pile === "keep");
  const act = async (keys: string[], pile: Pile) => { if (await post({ keys, pile }, `act:${pile}`)) setSel(new Set()); };
  const allOn = shown.length > 0 && shown.slice(0, more).every((x) => sel.has(x.k));
  const switchTab = (t: Pick) => { setTab(t); setSel(new Set()); setMore(100); };
  const fit = (x: Kw) => {
    const p = x.icp !== undefined ? t(" · {value1}% fit", { value1: Math.round(x.icp * 100) }) : "";
    return x.pile === "keep" ? <span title={t("Fits your ICP{p}", { p })}>{t("Good fit")}</span>
      : x.pile === "check" ? <span className="text-text-secondary" title={`${x.why ?? "Unsure"}${p}`}>{t("Maybe")}</span>
      : <span className="text-text-tertiary" title={`${x.why ?? "Not for us"}${p}`}>{x.why && /Junk|nobody|long/.test(x.why) ? x.why.replace(/ \(.*\)$/, "") : t("Not for us")}</span>;
  };
  const subOf = (x: Kw) => [x.volume != null ? t("{value1} searches", { value1: n0(x.volume) }) : "", bid(x) !== "–" ? t("{value1} a click", { value1: bid(x) }) : "", x.competition && COMP[x.competition] ? t("{value1} competition", { value1: COMP[x.competition] }) : "", x.bidders.length ? `${x.bidders.length}/${comps.length || x.bidders.length} competitors bid` : "", x.rung ? KIND[x.rung] : ""].filter(Boolean).join(" · ");
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2 px-1">
        <Seg label={t("Keywords")} items={[["review", t("To review {value1}", { value1: n0(n.review) })], ["plan", t("In your plan {value1}", { value1: n0(n.plan) })], ["discarded", t("Discarded {value1}", { value1: n0(n.discarded) })]]} value={tab} pick={switchTab} />
        <span className="flex-1" />
        {comps.length > 0 && <label className="flex items-center gap-2 text-body-2-regular text-text-secondary" title={t("Only keywords {value1} pay for", { value1: comps.join(", ") })}><Toggle label={t("Competitors bid on it")} on={onlyBid} onChange={setOnlyBid} />{t("Competitors bid on it")}</label>}
        <input aria-label={t("Find a keyword")} placeholder={t("Find a keyword")} className={cx(input, "w-52")} value={find} onChange={(e) => setFind(e.target.value)} />
      </div>
      {tab === "review" && goodToReview.length > 0 && <Group><Row label={t("{value1} fit your ICP well", { value1: tn(goodToReview.length, "{count} keyword", "{count} keywords") })} sub={t("Add them in one go, then go through the rest")}
        value={<Primary label={t("Add {value1} good fits", { value1: n0(goodToReview.length) })} variant="secondary" disabled={!!busy} onClick={() => void act(goodToReview.map((x) => x.k), "keep")} />} /></Group>}
      {tab === "discarded" && <p className={cx(quiet, "px-1")}>{t("Junk words, keywords almost nobody searches and searches that don't fit your ICP start here · hover for why")}</p>}
      {sel.size > 0 && <div className={bar} role="toolbar" aria-label={t("Selected keywords")}>
        <span className="text-body-2-medium text-text-primary">{t("{value1} selected", { value1: n0(sel.size) })}</span>
        <span className="flex-1" />
        {tab === "review" && <><Primary label={t("Discard")} variant="ghost" disabled={!!busy} onClick={() => void act([...sel], "drop")} /><Primary busy={busy === "act:keep"} label={busy === "act:keep" ? t("Adding…") : t("Add {value1} to plan", { value1: n0(sel.size) })} variant="secondary" disabled={!!busy} onClick={() => void act([...sel], "keep")} /></>}
        {tab === "plan" && <><Primary label={t("Back to review")} variant="ghost" disabled={!!busy} onClick={() => void act([...sel], "check")} /><Primary label={t("Remove from plan")} variant="secondary" disabled={!!busy} onClick={() => void act([...sel], "drop")} /></>}
        {tab === "discarded" && <><Primary label={t("Back to review")} variant="ghost" disabled={!!busy} onClick={() => void act([...sel], "check")} /><Primary label={t("Add {value1} to plan", { value1: n0(sel.size) })} variant="secondary" disabled={!!busy} onClick={() => void act([...sel], "keep")} /></>}
        <Primary label={t("Clear")} variant="ghost" onClick={() => setSel(new Set())} />
      </div>}
      {shown.length ? <Group title={<label className="flex items-center gap-2"><input type="checkbox" className="size-4 cursor-pointer" aria-label={allOn ? t("Clear selection") : t("Select all shown")} checked={allOn} onChange={() => setSel(allOn ? new Set() : new Set(shown.slice(0, more).map((x) => x.k)))} />{tn(shown.length, "{count} keyword", "{count} keywords")} {t("· most searched first")}</label>}>
        {shown.slice(0, more).map((x) => <TickRow key={x.k} aria={t("Select {value1}", { value1: x.text })} on={sel.has(x.k)} onTick={() => setSel(toggled(sel, x.k))} label={x.text} sub={subOf(x) || undefined} value={fit(x)} />)}
      </Group>
        : <Empty agent="ads" title={tab === "review" ? t("Nothing left to review") : tab === "plan" ? t("Nothing in your plan yet") : t("Nothing discarded")} line={tab === "plan" ? t("Tick keywords in To review and add them.") : undefined} />}
      {shown.length > more && <div><Primary label={t("Show {value1} more", { value1: n0(Math.min(100, shown.length - more)) })} variant="ghost" onClick={() => setMore(more + 100)} /></div>}
      <Group>
        <Row label={t("{value1} in your plan", { value1: n0(inPlan.length) })} sub={[inPlan.length ? t("{value1} searches a month", { value1: n0(searches) }) : "", avgBid !== null ? t("about {value1} a click", { value1: money(Math.round(avgBid)) }) : "", notPlaced ? t("{notPlaced} not in an ad group yet", { notPlaced }) : ""].filter(Boolean).join(" · ") || undefined}
          value={plan.campaigns.length ? <Primary label={t("Next: organize keywords")} variant="secondary" onClick={next} />
            : <Primary busy={busy === "job:group" || busy === "group"} label={busy === "job:group" || busy === "group" ? t("Organizing…") : inPlan.length ? t("Organize {value1} keywords into ad groups", { value1: n0(inPlan.length) }) : t("Organize into ad groups")} variant="secondary" disabled={!!busy || !inPlan.length} onClick={() => void post({ regroup: true }, "group")} />} />
      </Group>
      {plan.groupError && plan.grouped !== "done" && <Warn>{plan.groupError}{plan.grouped === "no_ai" && <> · <button type="button" className="cursor-pointer underline" onClick={() => openSettings("ai")}>{t("Connect your AI")}</button></>}</Warn>}
    </div>
  );
}

/* ================================================================ Organize keywords */

const PAGE_GROUPS = 20; const CARD_ROWS = 20;
function Organize({ plan, busy, post, next, back }: { plan: Plan; busy: string; post: Post; next: () => void; back: () => void }) {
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
  if (!plan.campaigns.length) return <Empty agent="ads" title={t("No ad groups yet")} line={plan.groupError ?? t("Add keywords to your plan in Keyword ideas, then organize them.")} action={<Primary label={t("Open keyword ideas")} variant="secondary" onClick={back} />} />;
  const kws = (list: string[]) => list.map((t) => by.get(t.toLowerCase())).filter((x): x is Kw => !!x);
  const sum = (xs: Kw[]) => xs.reduce((s, x) => s + (x.volume ?? 0), 0);
  const avgBid = (xs: Kw[]) => { const b = xs.filter((x) => x.low !== null || x.high !== null); if (!b.length) return "–"; const w = b.reduce((s, x) => s + Math.max(1, x.volume ?? 1), 0); return money(b.reduce((s, x) => s + (((x.low ?? x.high!) + (x.high ?? x.low!)) / 2) * Math.max(1, x.volume ?? 1), 0) / w); };
  const q = find.trim().toLowerCase();
  const broad = all.filter(({ g }) => g.keywords.length > 20);
  const shown = all.filter(({ c, g }) => (!camp || c.name === camp) && (!broadOnly || g.keywords.length > 20) && (!q || g.name.toLowerCase().includes(q) || g.keywords.some((t) => t.toLowerCase().includes(q))));
  const allKw = kws(all.flatMap(({ g }) => g.keywords));
  const tickedKeys = [...ticked];
  const move = async (keys: string[], target: string) => {
    if (!keys.length || !target) return;
    const edit = target.startsWith("__new:") ? { op: "move", keys, to: newName, newGroup: { campaign: target.slice(6) } } : { op: "move", keys, to: target };
    if (await post({ edit }, "move")) { setTicked(new Set()); setTo(""); setNewName(""); }
  };
  const rename = async () => { if (renaming && await post({ edit: { op: "rename", group: renaming.group, name: renaming.name } }, "rename")) setRenaming(null); };
  return (
    <div className="flex flex-col gap-4">
      <Group title={t("Your plan")}>
        <Stat label={t("Campaigns")} value={plan.campaigns.length} />
        <Stat label={t("Ad groups")} value={all.length} sub={broad.length ? <span title={t("One ad can't fit this many searches: move some into a new ad group")}>{t("{value1} too broad (over 20 keywords)", { value1: broad.length })}</span> : undefined} />
        <Stat label={t("Keywords")} value={n0(placed.size)} sub={loose.length ? t("{length} not in an ad group", { length: loose.length }) : undefined} />
        <Stat label={t("Searches a month")} value={n0(sum(allKw))} />
        <Stat label={<span title={t("Top-of-page bid, middle of the range, weighted by searches")}>{t("Avg. top of page bid")}</span>} value={avgBid(allKw)} />
      </Group>
      <div className="flex flex-wrap items-center gap-2 px-1">
        <select aria-label={t("Campaign")} className={input} value={camp} onChange={(e) => setCamp(e.target.value)}>
          <option value="">{t("All campaigns ({value1})", { value1: plan.campaigns.length })}</option>
          {plan.campaigns.map((c) => <option key={c.name} value={c.name}>{campaignLabel(c)} ({c.adGroups.length})</option>)}
        </select>
        <input aria-label={t("Filter by ad group or keyword")} placeholder={t("Ad group or keyword")} className={cx(input, "w-52")} value={find} onChange={(e) => setFind(e.target.value)} />
        {broad.length > 0 && <label className="flex items-center gap-2 text-body-2-regular text-text-secondary"><Toggle label={t("Too broad only")} on={broadOnly} onChange={setBroadOnly} />{t("Too broad only (")}{broad.length})</label>}
        <span className="flex-1" />
        <Primary label={t("Organize again")} variant="ghost" disabled={!!busy} title={t("Organizes every keyword in your plan again. Your moves and names are replaced.")} onClick={() => void post({ regroup: true }, "group")} />
      </div>
      {ticked.size > 0 && <div className={bar} role="toolbar" aria-label={t("Selected keywords")}>
        <span className="text-body-2-medium text-text-primary">{t("{value1} selected", { value1: n0(ticked.size) })}</span>
        <select aria-label={t("Move to ad group")} className={input} value={to} onChange={(e) => setTo(e.target.value)}>
          <option value="">{t("Move to ad group…")}</option>
          {plan.campaigns.map((c) => <optgroup key={c.name} label={campaignLabel(c)}>{c.adGroups.map((g) => <option key={g.name} value={g.name}>{g.name}</option>)}<option value={t("__new:{value1}", { value1: c.name })}>{t("+ New ad group here…")}</option></optgroup>)}
        </select>
        {to.startsWith("__new:") && <input aria-label={t("New ad group name")} placeholder={t("Ad group name")} maxLength={60} className={cx(input, "w-44")} value={newName} onChange={(e) => setNewName(e.target.value)} />}
        <Primary busy={busy === "move"} label={busy === "move" ? t("Moving…") : t("Move keywords")} variant="secondary" disabled={!!busy || !to || (to.startsWith("__new:") && !newName.trim())} onClick={() => void move(tickedKeys, to)} />
        <Primary label={t("Remove from plan")} variant="ghost" disabled={!!busy} title={t("It goes to Discarded; you can add it back in Keyword ideas")} onClick={async () => { if (await post({ keys: tickedKeys, pile: "drop" }, "out")) setTicked(new Set()); }} />
        <span className="flex-1" />
        <Primary label={t("Clear")} variant="ghost" onClick={() => setTicked(new Set())} />
      </div>}
      {loose.length > 0 && <Group title={t("Not in an ad group · {length}", { length: loose.length })}>
        {loose.map((x) => <TickRow key={x.k} aria={t("Select {value1}", { value1: x.text })} on={ticked.has(x.k)} onTick={() => setTicked(toggled(ticked, x.k))} label={x.text} sub={x.volume != null ? t("{value1} searches", { value1: n0(x.volume) }) : undefined} />)}
      </Group>}
      {!shown.length && <Empty agent="ads" title={t("No ad groups match")} line={t("Clear the filters to see them all.")} />}
      {plan.campaigns.filter((c) => shown.some((x) => x.c === c)).map((c) => {
        const mine = shown.filter((x) => x.c === c); const ck = kws(c.adGroups.flatMap((g) => g.keywords)); const isOpen = campOpen.has(c.name) || !!q; const limit = more[c.name] ?? PAGE_GROUPS;
        return (
          <section key={c.name} className="flex flex-col gap-2">
            <button type="button" aria-expanded={isOpen} onClick={() => setCampOpen(toggled(campOpen, c.name))} title={t("In Google Ads: {name} · paused until you turn it on", { name: c.name })} className="flex cursor-pointer flex-wrap items-baseline gap-x-2 px-1 text-start">
              <span className="text-body-medium text-text-primary">{isOpen ? "▾" : "▸"} {campaignLabel(c)}</span>
              <span className={quiet}>{t("{value1} · {value2} · {value3} searches · avg bid {value4}", { value1: plural(c.adGroups.length, t("ad group")), value2: tn(ck.length, "{count} keyword", "{count} keywords"), value3: n0(sum(ck)), value4: avgBid(ck) })}</span>
            </button>
            {isOpen && mine.slice(0, limit).map(({ g }) => {
              const xs = kws(g.keywords); const gOpen = open.has(g.name) || !!q; const rows = full.has(g.name) ? xs : xs.slice(0, CARD_ROWS);
              const pageUrl = g.landing || plan.pages?.[g.name]?.url || ""; const hasAd = !!plan.ads?.some((a) => a.adGroup === g.name);
              const allOn = xs.length > 0 && xs.every((x) => ticked.has(x.k));
              return (
                <Group key={g.name}
                  title={renaming?.group === g.name
                    ? <span className="flex flex-wrap items-center gap-2"><input aria-label={t("Ad group name")} autoFocus maxLength={60} className={input} value={renaming.name} onChange={(e) => setRenaming({ group: g.name, name: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter") void rename(); if (e.key === "Escape") setRenaming(null); }} /><Primary label={t("Save name")} variant="secondary" disabled={!!busy || !renaming.name.trim()} onClick={() => void rename()} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setRenaming(null)} /></span>
                    : <button type="button" aria-expanded={gOpen} onClick={() => setOpen(toggled(open, g.name))} className="cursor-pointer text-start">{g.name} <span className="text-body-2-regular text-text-tertiary">{t("· {value1} · {value2} searches{value3} · {value4} · {value5}{value6}", { value1: tn(xs.length, "{count} keyword", "{count} keywords"), value2: n0(sum(xs)), value3: g.promise ? ` · “${g.promise}”` : "", value4: pageUrl ? host(pageUrl) : t("needs a page"), value5: hasAd ? t("ad written") : t("no ad yet"), value6: g.keywords.length > 20 ? t(" · too broad") : "" })}</span></button>}
                  action={renaming?.group === g.name ? undefined : <span className="flex items-center gap-1"><Primary label={t("Rename")} variant="ghost" onClick={() => setRenaming({ group: g.name, name: g.name })} /><Primary label={gOpen ? t("Hide") : t("Show")} variant="ghost" onClick={() => setOpen(toggled(open, g.name))} /></span>}>
                  {gOpen ? <>
                    <TickRow aria={t("Select every keyword in {value1}", { value1: g.name })} on={allOn} onTick={() => { const nx = new Set(ticked); xs.forEach((x) => (allOn ? nx.delete(x.k) : nx.add(x.k))); setTicked(nx); }} label={<span className={quiet}>{t("Select all · phrase and exact match")}</span>} />
                    {rows.map((x) => <TickRow key={x.k} aria={t("Select {value1}", { value1: x.text })} on={ticked.has(x.k)} onTick={() => setTicked(toggled(ticked, x.k))} label={x.text}
                      sub={[x.volume != null ? t("{value1} searches", { value1: n0(x.volume) }) : "", bid(x) !== "–" ? t("{value1} top of page", { value1: bid(x) }) : "", x.bidders.length ? t("{value1} competitors bid", { value1: x.bidders.length }) : ""].filter(Boolean).join(" · ") || undefined} />)}
                    {xs.length > CARD_ROWS && <Row label={<button type="button" className="cursor-pointer text-text-secondary hover:underline" onClick={() => setFull(toggled(full, g.name))}>{full.has(g.name) ? t("Show top {CARD_ROWS}", { CARD_ROWS }) : t("Show all {length}", { length: xs.length })}</button>} />}
                  </> : <Row label={<span className={quiet}>{g.keywords.slice(0, 4).join(", ")}{g.keywords.length > 4 ? "…" : ""}</span>} />}
                </Group>
              );
            })}
            {isOpen && mine.length > limit && <div><Primary label={t("Show {value1} more ad groups", { value1: Math.min(PAGE_GROUPS, mine.length - limit) })} variant="ghost" onClick={() => setMore({ ...more, [c.name]: limit + PAGE_GROUPS })} /></div>}
          </section>
        );
      })}
      <Group>
        <Row label={`${tn(plan.campaigns.length, "{count} campaign", "{count} campaigns")} · ${tn(all.length, "{count} ad group", "{count} ad groups")} · ${tn(placed.size, "{count} keyword", "{count} keywords")}`} sub={t("{value1}all paused until you turn them on", { value1: loose.length ? `${loose.length} not in an ad group · ` : "" })}
          value={<Primary label={t("Next: ads and pages")} variant="secondary" disabled={plan.busy?.what === "names"} title={plan.busy?.what === "names" ? t("Your AI is still naming the ad groups; the ads use their names") : undefined} onClick={next} />} />
      </Group>
    </div>
  );
}

/* ================================================================ Ads and pages */

/** Google's search ad as it shows: three headlines, the address with paths, two descriptions; every line on open. */
function AdPreview({ ad, url }: { ad: Ad; url: string }) {
  const [all, setAll] = useState(false);
  const h = host(url).replace(/\/.*$/, "");
  return (
    <div className="flex flex-col gap-1 py-3 pe-3">
      <span className={quiet}>{t("Sponsored · {h}{value1}{value2}", { h, value1: ad.path1 ? `/${ad.path1}` : "", value2: ad.path2 ? `/${ad.path2}` : "" })}</span>
      <span className="text-body-medium text-accent-600">{ad.headlines.slice(0, 3).join(" | ")}</span>
      <span className="text-body-2-regular text-text-secondary">{ad.descriptions.slice(0, 2).join(" ")}</span>
      <button type="button" className="cursor-pointer self-start text-body-2-regular text-text-tertiary hover:underline" onClick={() => setAll(!all)}>{all ? t("Hide") : t("{value1}/15 headlines · {value2}/4 descriptions · see all", { value1: ad.headlines.length, value2: ad.descriptions.length })}</button>
      {all && <div className="mt-1 flex flex-col gap-3">
        <div className="flex flex-col">{ad.headlines.map((x) => <span key={x} className="flex justify-between gap-3 text-body-2-regular text-text-primary">{x}<span className="text-text-tertiary tabular-nums">{x.length}/30</span></span>)}</div>
        <div className="flex flex-col gap-1">{ad.descriptions.map((x) => <span key={x} className="flex justify-between gap-3 text-body-2-regular text-text-primary">{x}<span className="shrink-0 text-text-tertiary tabular-nums">{x.length}/90</span></span>)}</div>
      </div>}
    </div>
  );
}

function AdsStep({ row, plan, busy, post }: { row: PlanRow; plan: Plan; busy: string; post: Post }) {
  const groups = plan.campaigns.flatMap((c) => c.adGroups.map((g) => ({ c, g })));
  const adOf = (name: string) => plan.ads?.find((a) => a.adGroup === name);
  const needPage = groups.filter(({ g }) => !g.landing && !plan.pages?.[g.name]).length;
  const missingAds = groups.filter(({ g }) => !adOf(g.name)).length;
  const short = groups.filter(({ g }) => { const a = adOf(g.name); return a && (a.headlines.length < 15 || a.descriptions.length < 4); }).length;
  const live = groups.filter(({ g }) => g.landing || plan.pages?.[g.name]?.status === "live").length;
  const drafts = groups.filter(({ g }) => !g.landing && plan.pages?.[g.name] && plan.pages[g.name]!.status !== "live").length;
  const [open, setOpen] = useState<Set<string>>(() => new Set(groups.length <= 10 ? groups.map(({ g }) => g.name) : []));
  const writing = busy === "job:ads" || busy === "ads"; const making = busy === "job:pages" || busy === "pages";
  const main = !plan.ads?.length || missingAds ? <Primary busy={!!writing} label={writing ? t("Your AI is writing…") : plan.ads?.length ? tn(missingAds, "Write the {count} missing ad", "Write the {count} missing ads") : t("Write {length} ads", { length: groups.length })} disabled={!!busy} title={t("15 headlines and 4 descriptions per ad group, checked against Google's limits")} onClick={() => void post({ action: "write_ads" }, "ads")} />
    : needPage ? <Primary busy={!!making} label={making ? t("Making the pages…") : tn(needPage, "Make {count} page", "Make {count} pages")} disabled={!!busy} title={t("One draft page each in the page builder, kept off Google search; until it's published the ad uses your home page")} onClick={() => void post({ action: "make_pages" }, "pages")} />
    : null;
  return (
    <div className="flex flex-col gap-4">
      <Group title={t("Ads and pages")} action={<span className="flex flex-wrap items-center gap-1">
        {plan.ads?.length ? <Primary busy={busy === "job:ads"} label={busy === "job:ads" ? t("Writing…") : t("Write all again")} variant="ghost" disabled={!!busy} onClick={() => void post({ action: "write_ads" }, "ads")} /> : null}
        {drafts ? <Primary label={t("Check pages")} variant="ghost" disabled={!!busy} title={t("Reads which draft pages are published now")} onClick={() => void post({ action: "refresh_pages" }, "refresh")} /> : null}
        {main}</span>}>
        <Stat label={t("Ads written")} value={`${groups.length - missingAds} of ${groups.length}`} />
        <Stat label={<span title={t("15 headlines and 4 descriptions, the most Google uses")}>{t("Complete ads")}</span>} value={groups.length - missingAds - short} sub={short ? t("{short} short", { short }) : undefined} />
        <Stat label={t("Pages live")} value={live} sub={drafts ? tn(drafts, "{count} draft · publish in the page builder", "{count} drafts · publish in the page builder") : undefined} />
        <Stat label={t("Need a page")} value={needPage} />
      </Group>
      {!main && !drafts && <Done>{t("Every ad group has an ad and a page · next: Create campaign")}</Done>}
      {plan.campaigns.map((c) => (
        <section key={c.name} className="flex flex-col gap-2">
          <p className="px-1 text-body-medium text-text-primary" title={t("In Google Ads: {name}", { name: c.name })}>{campaignLabel(c)} <span className={quiet}>· {c.adGroups.filter((g) => adOf(g.name)).length}/{c.adGroups.length} {t("ads ·")} {c.adGroups.filter((g) => g.landing || plan.pages?.[g.name]).length} {t("pages")}</span></p>
          {c.adGroups.map((g) => {
            const ad = adOf(g.name); const pg = plan.pages?.[g.name]; const url = g.landing || pg?.url || `https://${row.inputs.site}`; const gOpen = open.has(g.name);
            const state = !ad ? t("No ad yet") : ad.headlines.length < 15 || ad.descriptions.length < 4 ? t("{value1}/15 headlines · {value2}/4 descriptions", { value1: ad.headlines.length, value2: ad.descriptions.length }) : t("Ad ready");
            const page = g.landing ? <Primary label={t("Page: {value1}", { value1: host(g.landing) })} variant="ghost" href={g.landing} />
              : pg ? <Primary label={pg.status === "live" ? t("Open its page") : t("Publish its page")} variant="ghost" title={pg.status === "live" ? t("Live") : t("A draft in the page builder")} onClick={() => window.open(`/pages/${pg.id}`, "_blank", "noopener")} />
              : <Primary busy={busy === `page:${g.name}`} label={busy === `page:${g.name}` ? t("Making…") : t("Make its page")} variant="ghost" disabled={!!busy} onClick={() => void post({ action: "make_pages", group: g.name }, `page:${g.name}`)} />;
            return (
              <Group key={g.name} title={<button type="button" aria-expanded={gOpen} onClick={() => setOpen(toggled(open, g.name))} className="cursor-pointer text-start">{g.name} <span className="text-body-2-regular text-text-tertiary">· {state}</span></button>}
                action={<span className="flex items-center gap-1">{page}<Primary label={gOpen ? t("Hide") : t("Show")} variant="ghost" onClick={() => setOpen(toggled(open, g.name))} /></span>}>
                {gOpen && ad ? <AdPreview ad={ad} url={url} />
                  : <Row label={<span className={quiet}>{gOpen ? (writing ? t("Your AI is writing…") : t("No ad yet · {value1} above", { value1: missingAds === 1 ? "Write the missing ad" : "Write the ads" })) : `${tn(g.keywords.length, "{count} keyword", "{count} keywords")} · ${g.keywords.slice(0, 3).join(", ")}${g.keywords.length > 3 ? "…" : ""}`}</span>} />}
              </Group>
            );
          })}
        </section>
      ))}
    </div>
  );
}

/* ================================================================ Forecast, negatives, create */

function Forecast({ d, plan, busy, post }: { d: Data; plan: Plan; busy: string; post: Post }) {
  const f = plan.forecast; const [budget, setBudget] = useState(f?.dailyBudget ?? 30); const [acct, setAcct] = useState(d.accounts[0]?.id ?? "");
  if (!d.google) return <ConnectRow sub={t("Google forecasts the clicks and cost this plan can get at your budget")} />;
  const n = plan.campaigns.length; const cur = d.accounts.find((a) => a.id === acct)?.currency || "USD";
  return (
    <div className="flex flex-col gap-4">
      <Group title={t("Forecast")} action={<Primary busy={busy === "forecast"} label={busy === "forecast" ? t("Asking Google…") : f ? t("Update forecast") : t("Get forecast")} disabled={!!busy || !(budget >= 1)} onClick={() => void post({ action: "forecast", dailyBudget: budget, account: acct }, "forecast")} />}>
        <Row label={t("Bid strategy")} value={<span title={t("What Keyword Planner forecasts with; the campaigns themselves start on Maximize conversions")}>{t("Maximize clicks")}</span>} />
        <Row label={t("Daily budget per campaign")} value={<span className="flex items-center gap-2"><input aria-label={t("Daily budget per campaign")} type="number" min={1} className={cx(input, "w-28")} value={budget} onChange={(e) => setBudget(Number(e.target.value))} /><span className={quiet}>{cur}</span></span>} />
        {d.accounts.length > 1 && <Row label={t("Ad account")} value={<select aria-label={t("Ad account")} className={input} value={acct} onChange={(e) => setAcct(e.target.value)}>{d.accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select>} />}
        <Row label={t("Dates")} value={t("Next 30 days")} />
      </Group>
      {!f ? <Empty agent="ads" title={t("No forecast yet")} line={t("Google forecasts clicks and cost for your {value1} at the daily budget you set.", { value1: tn(n, "{count} campaign", "{count} campaigns") })} />
        : <>
          <Group title={<span title={t("From Google, {value1}", { value1: new Date(f.at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) })}>{t("Next {value1} days · {value2} a day in all", { value1: f.days, value2: money(f.dailyBudget * n) })}</span>}>
            <Stat label={t("Clicks")} value={n0(f.total.clicks)} />
            <Stat label={t("Cost")} value={money(f.total.cost)} />
            <Stat label={t("Avg. CPC")} value={f.total.cpc !== null ? money(f.total.cpc) : "–"} />
          </Group>
          <Group title={t("By campaign")}>{f.campaigns.map((x) => { const c = plan.campaigns.find((y) => y.name === x.name); return (
            <Row key={x.name} label={c ? campaignLabel(c) : x.name} sub={(x.error ? (x.error ? (x.error ? (x.error ? tx(x.error) : x.error) : x.error) : x.error) : x.error) ?? (x.cpc !== null ? t("{value1} a click", { value1: money(x.cpc) }) : undefined)} value={x.error ? "–" : t("{value1} clicks · {value2}", { value1: n0(x.clicks), value2: money(x.cost) })} />); })}</Group>
        </>}
    </div>
  );
}

function Negatives({ plan }: { plan: Plan }) {
  if (!plan.negatives.length) return <Empty agent="ads" title={t("No negative keywords yet")} line={t("They come when your keywords are organized into ad groups.")} />;
  return <Group title={t("Searches no ad shows for · {value1}", { value1: plan.negatives.length })}>{plan.negatives.map((x) => (
    <Row key={`${x.level}:${x.text}`} label={x.text} sub={[x.match === "exact" ? t("Exact") : t("Phrase"), x.level === "account" ? t("Every campaign") : campaignLabel(plan.campaigns.find((c) => c.name === x.level) ?? { name: x.level, rung: "" }), x.why].filter(Boolean).join(" · ")} />
  ))}</Group>;
}

function Create({ row, d, plan, busy, post }: { row: PlanRow; d: Data; plan: Plan; busy: string; post: Post }) {
  const [acct, setAcct] = useState(d.accounts[0]?.id ?? ""); const [budget, setBudget] = useState(plan.forecast?.dailyBudget ?? 20);
  const [checked, setChecked] = useState<Record<string, number> | null>(null); const [token, setToken] = useState(""); const [warning, setWarning] = useState("");
  const adOf = (name: string) => plan.ads?.some((a) => a.adGroup === name);
  const draftPages = Object.values(plan.pages ?? {}).filter((x) => x.status !== "live").length;
  const last = plan.pushed?.[plan.pushed.length - 1];
  const cur = d.accounts.find((a) => a.id === acct)?.currency || "USD";
  const noAds = plan.campaigns.flatMap((c) => c.adGroups).filter((g) => !adOf(g.name)).length;
  // Propose, then confirm: Create sends the check's token, so only what was checked gets created.
  const check = async () => { const j = await post({ action: "push", account: acct, dailyBudget: budget, dryRun: true }, "check"); if (j?.counts) { setChecked(j.counts); setToken(j.proposal?.token ?? ""); setWarning(j.proposal?.warning ?? ""); } };
  const create = async () => { const j = await post({ action: "push", account: acct, dailyBudget: budget, confirm: token }, "push"); if (j?.counts) { setChecked(null); setToken(""); } };
  const negFor = (c: { name: string }) => plan.negatives.filter((x) => x.level === "account" || x.level === c.name).length;
  const counts = (x: Record<string, number>) => t("{value1} campaigns, {value2} ad groups, {value3} keywords, {value4} ads, {value5} negatives", { value1: x.campaigns, value2: x.adGroups, value3: x.keywords, value4: x.ads, value5: x.negatives });
  const go = !d.google ? <Primary label={t("Connect Google Ads")} onClick={connectGoogle} />
    : !checked ? <Primary busy={busy === "check"} label={busy === "check" ? t("Checking with Google…") : t("Check with Google")} disabled={!!busy || !acct || !plan.ads?.length} title={plan.ads?.length ? t("Google checks everything first; then all of it is created at once, or nothing") : t("Write the ads first (Ads and pages)")} onClick={() => void check()} />
    : <Primary busy={busy === "push"} label={busy === "push" ? t("Creating…") : t("Create {campaigns} paused campaigns", { campaigns: checked.campaigns })} disabled={!!busy} onClick={() => void create()} />;
  return (
    <div className="flex flex-col gap-4">
      {last && <Group><Row label={t("Created in {accountName} as paused drafts", { accountName: last.accountName })} sub={t("{value1} · nothing spends until you turn a campaign on", { value1: counts(last.counts) })} value={<Primary label={t("Open Google Ads")} variant="secondary" href="https://ads.google.com/aw/campaigns" />} /></Group>}
      {checked && <Done>{t("Google checked it: {value1} · ready to create", { value1: counts(checked) })} · {t("{value1} a day for each campaign, {value2} a day in all once you turn them on", { value1: `${cur} ${n0(budget)}`, value2: `${cur} ${n0(budget * checked.campaigns)}` })}</Done>}
      {checked && warning && <Warn>{warning}</Warn>}
      <Group title={t("Campaign settings")} action={<span className="flex flex-wrap items-center gap-1"><Primary label={t("Download for Ads Editor")} variant="ghost" href={`/api/ads/keyword-plan/export?id=${row.id}`} title={t("Load the file into Google Ads Editor instead")} />{go}</span>}>
        <Row label={t("Campaign type")} value={t("Search")} />
        <Row label={t("Status")} value={<span title={t("Nothing spends until you turn it on in Google Ads")}>{t("Paused")}</span>} />
        <Row label={t("Networks")} value={<span title={t("No search partners, no Display")}>{t("Google Search only")}</span>} />
        <Row label={t("Locations")} value={t("People in {value1}", { value1: row.inputs.country })} />
        <Row label={t("Bidding")} value={t("Maximize conversions")} />
        <Row label={t("Keywords")} value={t("Phrase and exact match")} />
        <Row label={t("Daily budget per campaign")} sub={d.google ? t("{value1} a day in all", { value1: money(budget * plan.campaigns.length) }) : undefined}
          value={d.google ? <span className="flex items-center gap-2"><input aria-label={t("Daily budget per campaign")} type="number" min={1} className={cx(input, "w-28")} value={budget} onChange={(e) => { setBudget(Number(e.target.value)); setChecked(null); }} /><span className={quiet}>{cur}</span></span> : t("Set when you create them")} />
        {d.google && <Row label={t("Ad account")} value={<select aria-label={t("Ad account")} className={input} value={acct} onChange={(e) => { setAcct(e.target.value); setChecked(null); }}>{d.accounts.map((a) => <option key={a.id} value={a.id}>{a.name}{a.test ? t(" (test)") : ""}</option>)}</select>} />}
      </Group>
      {(noAds > 0 || draftPages > 0) && <Warn>{noAds ? tn(noAds, "{count} ad group has no ad yet (Ads and pages). ", "{count} ad groups have no ad yet (Ads and pages). ") : ""}{draftPages ? tn(draftPages, "{count} page is still a draft: those ads use {site} until published.", "{count} pages are still a draft: those ads use {site} until published.", { site: row.inputs.site }) : ""}</Warn>}
      <Group title={t("Your campaigns · {value1}", { value1: plan.campaigns.length })}>{plan.campaigns.map((c) => (
        <Row key={c.name} label={campaignLabel(c)} sub={<span title={t("Name in Google Ads")}>{c.name}</span>}
          value={<span className="text-body-2-regular text-text-secondary">{t("{groups} ad groups · {keywords} keywords · {ads}/{groups} ads · {negatives} negatives", { groups: c.adGroups.length, keywords: n0(c.adGroups.reduce((s, g) => s + g.keywords.length, 0)), ads: c.adGroups.filter((g) => adOf(g.name)).length, negatives: negFor(c) })}</span>} />
      ))}</Group>
    </div>
  );
}
