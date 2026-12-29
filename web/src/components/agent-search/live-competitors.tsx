"use client";
import { noAnswer } from "@/lib/no-answer";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { t, tx, msg, tn } from "@/lib/i18n";

// Company › Competitors on a real company's own data, in the new look (step 3). Same server routes as the
// old live screens: the list and the add/identify/tracking set-up = components/competitors-live.tsx +
// components/competitor-tracking.tsx (GET/POST /api/competitors/track, GET/POST /api/search/competitors); a competitor's
// page = components/competitor-page.tsx (GET /api/competitors/one) and Site structure (GET/POST
// /api/competitors/structure); research = app/competitors/research/page.tsx (GET/POST /api/competitors/research); the
// list itself lives in the Search workspace (company_state 'search'), changed with the engine's own steps (search.act).
// Only for a signed-in company: the demo keeps its own views. Nothing here starts a paid read without its button.

import { RiBuilding2Line, RiExternalLinkLine, RiImageLine, RiTimeLine, RiUserSearchLine } from "@remixicon/react";
import { keepRead, lastRead } from "@/lib/last-read";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { DataTable, EmptyState, runAction, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Group, LoadFailed, Row, Skeleton } from "@/components/agent-frame/ui";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { everyVisible } from "@/lib/poll";
import { money } from "@/lib/money";
import { ADS, KINDS, PRESET_KEYS, PRESETS, RUNS, SCHEDULE_OF, type Every, type PresetKey, type TrackKind } from "@/lib/competitor-presets";
import { AddMoneyButton } from "./add-money";
import { walletOn } from "@/lib/mode";
import { SiteLogo } from "./logos";
import { CalmTabs, PanelTitle, Primary, Quiet, usePrice } from "./ui";
import { tidyPrice } from "@/lib/job-price";
import { guessLabel, Suggested, useCompanyProfile } from "@/components/agent-frame/suggest";

/* ================================================================ shared bits */

const LIMIT = 50;
/** The most added in one click from what the agents already know. */
const AT_ONCE = 10;
const n = (v: number | null | undefined) => (v === null || v === undefined ? "–" : Math.round(v).toLocaleString("en-US"));
const short = (v: number | null | undefined) => (v === null || v === undefined ? "–" : v >= 1e6 ? `${Math.round(v / 1e5) / 10}M` : v >= 1e4 ? `${Math.round(v / 1e3)}K` : v >= 1e3 ? `${Math.round(v / 100) / 10}K` : String(Math.round(v)));
const day = (at?: string | null) => (at ? new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const month = (p: string | null | undefined) => (p ? new Date(`${p}-15`).toLocaleDateString("en-US", { month: "long", year: "numeric" }) : "");
const path = (u: string) => { try { const x = new URL(u); return x.pathname === "/" ? "/" : x.pathname; } catch { return u; } };
const host = (x: string) => x.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
const PLATFORM: Record<string, string> = { linkedin: "LinkedIn", google: "Google", meta: "Meta", tiktok: "TikTok" };
const OUT = /wallet|credit|funds|not enough|add money/i;
const input = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";

async function getJson<T>(url: string): Promise<{ ok: true; j: T } | { ok: false; error: string }> {
  const r = await fetch(url, { cache: "no-store" }).catch(() => null);
  const j = await r?.json().catch(() => null);
  return r?.ok ? { ok: true, j: j as T } : { ok: false, error: (j?.error as string) ?? (r ? t("Couldn't load · try again") : noAnswer()) };
}
async function postJson(url: string, body: Record<string, unknown>): Promise<{ ok: true; j: any } | { ok: false; error: string }> {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = await r?.json().catch(() => null);
  return r?.ok ? { ok: true, j } : { ok: false, error: (j?.error as string) ?? t("That didn't work. Try again.") };
}
/** One read of a route, with reload; `poll` reads it again every 2 s while true. */
function useGet<T>(url: string | null, poll = false) {
  const [d, setD] = useState<T | null>(() => lastRead<T>(url)); const [err, setErr] = useState("");
  const load = useCallback(async () => { if (!url) return; const r = await getJson<T>(url); if (r.ok) { keepRead(url, r.j); setD(r.j); setErr(""); } else setErr(r.error); }, [url]);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => (poll ? everyVisible(() => void load(), 2000) : undefined), [poll, load]);
  return { d, err, load };
}
/** A Search engine step on the company's saved list (the same steps the old screens ran). Returns its answer. */
async function step(name: string, args: unknown[]): Promise<unknown> { return (await runAction("search.act", { name, args })).result; }

/** The one loading look: grey bars; a long job adds its one status line above them. */
function Loading({ children, rows = 3 }: { children?: ReactNode; rows?: number }) {
  if (!children) return <Skeleton rows={rows} />;
  return <div className="flex flex-col gap-2"><p role="status" className="px-1 text-body-2-regular text-text-secondary">{children}</p><Skeleton rows={2} /></div>;
}
function Problem({ text, retry }: { text: string; retry?: () => void }) {
  if (!text) return null;
  return (
    <div role="alert" className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2.5">
      <Status size="sm" tone="amber">{t("Couldn't run")}</Status>
      <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{tx(text)}</span>
      {OUT.test(text) ? <AddMoneyButton variant="secondary" /> : retry ? <Primary label={t("Try again")} variant="ghost" onClick={retry} /> : null}
    </div>
  );
}
function Note({ children }: { children: ReactNode }) { return <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>; }
function Ext({ href, children }: { href: string; children: ReactNode }) {
  return <a href={href} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-accent-600 hover:underline">{children}<RiExternalLinkLine className="size-3.5" aria-hidden /></a>;
}
function Stat({ label, tip, children }: { label: string; tip?: string; children: ReactNode }) {
  return <div className="flex min-w-0 flex-col gap-1 rounded-2xl bg-background-secondary-default px-3 py-3" title={tip}><span className="text-body-2-regular text-text-tertiary">{tx(label)}</span><span className="flex flex-wrap items-baseline gap-1.5 text-title-3-semibold text-text-primary tabular-nums">{children}</span></div>;
}
function Delta({ v }: { v: number | null }) {
  if (v === null || !Number.isFinite(v) || v === 0) return null;
  return <span className={cx("text-body-2-medium tabular-nums", v > 0 ? "text-[color:var(--gtm-good-text)]" : "text-[color:var(--gtm-amber-text)]")}>{v > 0 ? "+" : "−"}{Math.abs(v)}%</span>;
}

/* ================================================================ data shapes (the routes' answers) */

type Metrics = { traffic: number; nonbrand: number; brandShare: number; keywords: number; top10: number; refDomains: number | null; authority: number | null; source?: string };
type Site = { domain: string; mine: boolean; at: string; metrics: Metrics; prev: Metrics | null; keywords?: { k: string; t: number; pos: number }[] };
type GData = { period: string | null; previous: string | null; running: boolean; markets: { market: string; sites: Site[] }[] };
type Who = { n: number | null; name: string | null; id: string | null; picture: string | null; set: boolean; link: string; page: string | null } | null;
type Person = { url: string; name: string; title: string | null; on: boolean; source: string };
type Comp = {
  domain: string; paused: boolean; track: Record<TrackKind, boolean>; lookedAt: string | null; adsRunning?: Record<string, number>; people: Person[]; name?: string | null; latest?: { text: string; at: string; kind: string } | null;
  show: { linkedin: { url: string | null; set: boolean; followers: number | null }; li_ads: Who; g_ads: Who; meta_ads: Who; tt_ads?: Who };
};
type Sched = { key: string; on: boolean; cadence: { every: string }; nextAt: string | null } | null;
type Track = { competitors: Comp[]; total?: number; perCheck: Record<TrackKind, number>; schedules: Record<string, Sched>; tz: string | null; site: string | null; /** What the paid checks cost a month now, and with one more competitor. */ addMonth?: { now: number; next: number } };

const nameOf = (domain: string, name?: string | null) => (name && name.length <= 40 ? name : domain.split(".")[0]!.replace(/^./, (c) => c.toUpperCase()));
const growth = (m?: Metrics | null, p?: Metrics | null) => (m && p ? Math.round(((m.nonbrand - p.nonbrand) / Math.max(1, p.nonbrand)) * 100) : null);

/* ---------------------------------------------------------------- tracking prices (same sums as the old screen) */

const hasAds = (c: Comp, k: TrackKind) => ((c.show[k as "li_ads"] as Who)?.n ?? 0) > 0;
const kindMonth = (d: Track, k: TrackKind, every: Every | null | undefined) => (every ? (d.perCheck[k] ?? 0) * RUNS[every] : 0);
function presetMonth(d: Track, key: PresetKey) {
  const P = PRESETS[key]; const e = (k: TrackKind) => P.every[SCHEDULE_OF[k]] as Every | null;
  let t = 0;
  for (const c of d.competitors.filter((x) => !x.paused)) {
    t += kindMonth(d, "changes", e("changes")) + kindMonth(d, "search", e("search")) + kindMonth(d, "linkedin", e("search"));
    if (P.ads) for (const k of ADS) if (hasAds(c, k)) t += kindMonth(d, k, e(k));
    t += (c.people ?? []).filter((p) => p.on).length * kindMonth(d, "people", e("people"));
  }
  return t + kindMonth(d, "search", e("search"));
}
function currentMonth(d: Track) {
  const ev = (k: TrackKind) => { const s = d.schedules[SCHEDULE_OF[k]]; return s?.on ? (s.cadence.every as Every) : null; };
  let t = ev("search") ? kindMonth(d, "search", ev("search")) : 0;
  for (const c of d.competitors) if (!c.paused) for (const k of KINDS) if (c.track[k]) t += kindMonth(d, k, ev(k)) * (k === "people" ? (c.people ?? []).filter((p) => p.on).length : 1);
  return t;
}
function presetNow(d: Track): PresetKey | "custom" | "off" {
  const optional: TrackKind[] = [...ADS, "people"];
  const keys = ["competitors.watch_daily", "search.competitor_refresh", ...optional.map((k) => SCHEDULE_OF[k])];
  if (!keys.some((k) => d.schedules[k]?.on)) return "off";
  for (const p of PRESET_KEYS) {
    const P = PRESETS[p];
    const ok = keys.every((k) => { const s = d.schedules[k]; const want = P.every[k]; return want ? s?.on && s.cadence.every === want : !s?.on || (optional.some((a) => SCHEDULE_OF[a] === k) && !d.competitors.some((c) => c.track[optional.find((a) => SCHEDULE_OF[a] === k)!])); });
    if (ok && !!d.schedules["search.triggered"]?.on === P.triggered) return p;
  }
  return "custom";
}
const nextCheck = (d: Track) => { const t = Object.values(d.schedules).filter((s) => s?.on && s.nextAt).map((s) => s!.nextAt!).sort()[0]; return t ? new Date(t).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) : null; };

/* ================================================================ Company › Competitors */

/** The Competitors section: the list (you and them side by side), research across them, and compare. */
export function LiveCompetitors({ variant }: { variant?: string }) {
  const [tab, setTab] = useState(variant === "research" || variant === "compare" ? variant : "list");
  return (
    <div className="flex flex-col gap-4">
      <CalmTabs label={t("Competitors")} items={[["list", t("Competitors")], ["research", t("Ad research")], ["compare", t("Compare")]]} value={tab} onChange={setTab} />
      {tab === "research" ? <LiveResearch /> : tab === "compare" ? <LiveCompare /> : <CompetitorList />}
    </div>
  );
}

function CompetitorList() {
  const { openArtifact } = useFrame();
  const tr = useGet<Track>("/api/competitors/track");
  const [asked, setAsked] = useState(false);
  const g = useGet<GData>("/api/search/competitors", asked);
  const [adding, setAdding] = useState(false); const [msg, setMsg] = useState(""); const [busy, setBusy] = useState<string | null>(null);
  const textValue = tr.d; const sites = g.d?.markets[0]?.sites ?? [];
  const active = (textValue?.competitors ?? []).filter((c) => !c.paused).length;
  const readPrice = usePrice("search.competitor_research", active + 1);
  const running = !!g.d?.running || asked;
  useEffect(() => { if (asked && g.d && !g.d.running && g.d.period) setAsked(false); }, [asked, g.d]);
  const site = host(textValue?.site || liveCompany()?.site || "");
  const readNow = async () => {
    setMsg(""); setAsked(true);
    const r = await postJson("/api/search/competitors", {});
    if (!r.ok) { setAsked(false); setMsg(r.error); }
    void g.load();
  };
  const pause = async (c: Comp) => { setBusy(c.domain); await step("toggleCompetitor", [c.domain]).catch((e) => setMsg(e instanceof Error && e.message ? tx(e.message) : noAnswer())); await tr.load(); setBusy(null); };
  if (tr.err && !textValue) return <LoadFailed what={t("your competitors")} onRetry={() => void tr.load()} />;
  if (!textValue) return <Loading />;
  type R = { id: string; domain: string; you: boolean; c?: Comp; s?: Site };
  const rows: R[] = [
    ...(site ? [{ id: site, domain: site, you: true, s: sites.find((x) => x.mine || x.domain === site) }] : []),
    ...[...textValue.competitors].sort((a, b) => Number(a.paused) - Number(b.paused) || (sites.find((x) => x.domain === b.domain)?.metrics.nonbrand ?? -1) - (sites.find((x) => x.domain === a.domain)?.metrics.nonbrand ?? -1))
      .map((c) => ({ id: c.domain, domain: c.domain, you: false, c, s: sites.find((x) => x.domain === c.domain) })),
  ];
  const open = (r: R) => openArtifact(`thing:${r.domain}`, { expand: true });
  const ads = (c?: Comp) => (c ? (["linkedin", "google", "meta"] as const).filter((p) => (c.adsRunning?.[p] ?? 0) > 0) : []);
  const cols: Column<R>[] = [
    { id: "who", label: t("Site"), sort: (r) => (r.you ? "" : r.domain), cell: (r) => (
      <button type="button" onClick={() => open(r)} className="flex cursor-pointer items-center gap-2.5 text-start">
        <SiteLogo domain={r.domain} size={22} />
        <span className="flex min-w-0 flex-col"><span className="flex items-center gap-1.5 text-text-primary hover:underline">{r.you ? liveCompany()?.name || r.domain : nameOf(r.domain, r.c?.name)}{r.you ? <Status size="sm" tone="blue">{t("You")}</Status> : r.c?.paused ? <Status size="sm">{t("Paused")}</Status> : null}</span><span className="text-text-tertiary">{r.domain}</span></span>
      </button>) },
    { id: "v", label: t("Visits / mo"), num: true, sort: (r) => r.s?.metrics.nonbrand ?? -1, cell: (r) => (r.s ? <span className="inline-flex items-baseline gap-1.5" title={t("Estimated visits from Google searches that don't name them")}>{short(r.s.metrics.nonbrand)}<Delta v={growth(r.s.metrics, r.s.prev)} /></span> : <span className="text-text-tertiary">{running ? t("Reading…") : "–"}</span>) },
    { id: "k", label: t("Keywords"), num: true, sort: (r) => r.s?.metrics.keywords ?? -1, cell: (r) => (r.s ? <span title={t("{value1} in the top 10", { value1: n(r.s.metrics.top10) })}>{short(r.s.metrics.keywords)}</span> : "–") },
    { id: "a", label: t("Ads running"), sort: (r) => ads(r.c).reduce((x, p) => x + (r.c!.adsRunning?.[p] ?? 0), 0), cell: (r) => (r.you ? "–" : ads(r.c).length ? <span className="tabular-nums">{ads(r.c).map((p) => `${PLATFORM[p]} ${short(r.c!.adsRunning![p])}`).join(" · ")}</span> : <span className="text-text-tertiary">{r.c?.lookedAt ? t("None") : "–"}</span>) },
    { id: "f", label: "LinkedIn", num: true, sort: (r) => r.c?.show.linkedin.followers ?? -1, cell: (r) => (r.c?.show.linkedin.followers ? <span title={t("Followers")}>{short(r.c.show.linkedin.followers)}</span> : "–") },
    { id: "l", label: t("Latest"), cell: (r) => (r.you ? <span className="text-text-tertiary">{t("For reference")}</span> : r.c?.latest ? <span className="line-clamp-2" title={r.c.latest.text}>{r.c.latest.text} <span className="text-text-tertiary">· {day(r.c.latest.at)}</span></span> : <span className="text-text-tertiary">{t("No changes seen yet")}</span>) },
    { id: "x", label: "", cell: (r) => (r.c ? <Quiet disabled={busy === r.domain} onClick={() => void pause(r.c!)}>{!r.c.paused ? t("Pause") : (textValue.addMonth?.next ?? 0) > (textValue.addMonth?.now ?? 0) ? t("Resume · {value1} a month more", { value1: money(textValue.addMonth!.next - textValue.addMonth!.now) }) : t("Resume")}</Quiet> : null) },
  ];
  return (
    <>
      <PanelTitle title={t("Competitors")} sub={t("{active} of {total} watched{value3}{value4} · every agent reads these", { active, total: textValue.total ?? textValue.competitors.length, value3: g.d?.markets[0] ? ` · ${g.d.markets[0].market}` : "", value4: g.d?.period ? t(" · Google data {value1}", { value1: month(g.d.period) }) : "" })}
        right={<Primary label={t("Add competitor")} disabled={active >= LIMIT} title={active >= LIMIT ? t("{LIMIT} is the most · pause one to add another", { LIMIT }) : undefined} onClick={() => setAdding(true)} />} />
      {adding && <AddCompetitor track={textValue} onDone={async (d) => { setAdding(false); await tr.load(); void g.load(); if (d) openArtifact(`thing:${d}`, { expand: true }); }} reload={tr.load} />}
      {textValue.competitors.length > 0 && <Tracking t={textValue} reload={tr.load} />}
      {!textValue.competitors.length && !adding ? <KnownCompetitors limit={AT_ONCE} onAdded={async () => { await tr.load(); }} onEdit={() => setAdding(true)} fallback={<EmptyState icon={RiUserSearchLine} title={t("Add your competitors")} hint={t("Up to {LIMIT}. We find their LinkedIn, ads and people.", { LIMIT })} />} />
        : <DataTable label={t("Competitors")} rows={rows} columns={cols} minWidth="min-w-[820px]"
            mobileCard={(r) => <button type="button" onClick={() => open(r)} className="flex w-full cursor-pointer items-center gap-3 text-start"><SiteLogo domain={r.domain} size={22} /><span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.you ? t("{value1} · You", { value1: r.domain }) : nameOf(r.domain, r.c?.name)}</span><span className="text-body-2-regular text-text-tertiary">{r.s ? t("{value1} visits / mo · {value2} keywords", { value1: short(r.s.metrics.nonbrand), value2: short(r.s.metrics.keywords) }) : r.domain}</span></span></button>} />}
      {textValue.competitors.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 px-1">
          <Primary busy={!!running} label={running ? t("Reading…") : g.d?.period ? t("Read Google data again") : t("Read their Google data")} variant="secondary" price={readPrice} disabled={running || !active} onClick={() => void readNow()} />
          <span className="text-body-2-regular text-text-tertiary" title={t("Estimates from each site's top 400 searches, like any SEO tool")}>{tn(active, "Google for you and {count} competitor", "Google for you and {count} competitors")}</span>
        </div>
      )}
      <Problem text={msg || g.err} />
    </>
  );
}

/** Competitors the agents already know (named on the company or guessed from its site): add them in one click. Adding
 *  and finding their accounts is free; their Google data stays a separate, priced read. */
function KnownCompetitors({ limit, onAdded, onEdit, fallback }: { limit: number; onAdded: () => Promise<void> | void; onEdit: () => void; fallback: ReactNode }) {
  const known = useCompanyProfile().competitors.filter((c) => c.domain).slice(0, limit);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  if (!known.length) return <>{fallback}</>;
  const add = async () => {
    setBusy(true); setErr("");
    for (const c of known) {
      const why = await step("addCompetitor", [c.domain]).catch((e) => (e instanceof Error ? e.message : t("Couldn't add it · try again")));
      if (typeof why === "string" && why) { setErr(why); break; }
      void Promise.all((["home", "linkedin", "google", "meta", "people"] as StepKey[]).map((k) => postJson("/api/competitors/track", { identify: c.domain, step: k })));
    }
    await onAdded();
    setBusy(false);
  };
  return <>
    <Suggested title={t("Competitors I found")} items={known.map(guessLabel)} source={known.some((c) => c.guess) ? t("my guess, from your website") : t("from your company profile")} busy={busy} useLabel={t("Add these")} onUse={() => void add()} onEdit={onEdit} />
    {err && <Problem text={tx(err)} />}
  </>;
}

/* ---------------------------------------------------------------- Add competitor: website → ask with its price → find their accounts */

type StepKey = "home" | "linkedin" | "google" | "meta" | "people";
const STEPS: [StepKey, string][] = [["home", msg("Their site")], ["linkedin", "LinkedIn"], ["google", msg("Google ads")], ["meta", msg("Meta ads")], ["people", msg("Their leaders")]];
function AddCompetitor({ track, onDone, reload }: { track: Track; onDone: (domain?: string) => void; reload: () => Promise<void> }) {
  const [v, setV] = useState(""); const [err, setErr] = useState(""); const [ask, setAsk] = useState(false);
  const [added, setAdded] = useState<string | null>(null); const [busy, setBusy] = useState<Partial<Record<StepKey, boolean>>>({}); const [found, setFound] = useState<Comp | null>(null);
  const now = presetNow(track); const preset = now === "off" || now === "custom" ? null : now;
  const d = host(v);
  const check = () => { if (!/^([a-z0-9-]+\.)+[a-z]{2,}$/.test(d)) { setErr(t("That doesn't look like a website")); return; } setErr(""); setAsk(true); };
  const start = async () => {
    setErr("");
    const why = await step("addCompetitor", [d, track.addMonth?.next ?? 0]).catch((e) => (e instanceof Error ? e.message : t("Couldn't add it · try again")));
    if (typeof why === "string" && why) { setErr(why); setAsk(false); return; }
    setAdded(d); setBusy({ home: true, linkedin: true, google: true, meta: true, people: true });
    // On the list now; its Google rankings are read in the background (the one paid read, asked above).
    void postJson("/api/search/competitors", { domains: [d] }).then((r) => { if (!r.ok) setErr(r.error); });
    const run = async (s: StepKey) => { const r = await postJson("/api/competitors/track", { identify: d, step: s }); if (r.ok) setFound(r.j as Comp); setBusy((b) => ({ ...b, [s]: false })); };
    await run("home");
    await Promise.all((["linkedin", "google", "meta", "people"] as StepKey[]).map(run));
    if (preset) await postJson("/api/competitors/track", { preset, domains: [d] });
    await reload();
  };
  const finding = Object.values(busy).some(Boolean);
  return (
    <Group title={added ? t("Adding {added}", { added }) : t("Add a competitor")} action={<Quiet onClick={() => onDone(added ?? undefined)}>{added ? (finding ? t("Close · we keep looking") : t("Done")) : t("Cancel")}</Quiet>}>
      <div className="flex flex-col gap-3 px-1 py-2">
        {!added ? <>
          <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); if (ask) void start(); else check(); }}>
            <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" autoFocus aria-label={t("Competitor's website")} placeholder="competitor.com" value={v} onChange={(e) => { setV(e.target.value); setErr(""); setAsk(false); }} className={cx(input, "flex-1")} />
            {!ask && <Primary label={t("Add")} variant="secondary" disabled={!v.trim()} onClick={check} />}
          </form>
          {ask && <div className="flex flex-wrap items-center gap-2">
            <Primary label={t("Add and read its rankings")} price={tidyPrice(money(track.perCheck.search ?? 0))} onClick={() => void start()} />
            <span className="text-body-2-regular text-text-tertiary" title={t("Their LinkedIn page, ads and leaders")}>{t("Finding their accounts is free · {value1}", { value1: now === "off" ? "tracking off" : t("tracking {value1}", { value1: now === "custom" ? t("Custom") : PRESETS[now].label }) })}</span>
            {(track.addMonth?.next ?? 0) > (track.addMonth?.now ?? 0) && <span className="w-full text-body-2-regular text-text-secondary">{t("Your checks go from about {now} to about {next} a month", { now: money(track.addMonth!.now), next: money(track.addMonth!.next) })}</span>}
          </div>}
        </> : <>
          {STEPS.map(([k, label]) => <Row key={k} label={tx(label)} sub={busy[k] ? t("Looking…") : foundLine(found, k)} />)}
        </>}
        {err && <Problem text={tx(err)} />}
      </div>
    </Group>
  );
}
function foundLine(c: Comp | null, k: StepKey): string {
  if (!c) return "–";
  if (k === "home") return c.name ? `Found: ${c.name}` : t("Read");
  if (k === "linkedin") return c.show.linkedin.url ? c.show.linkedin.url.replace(/^https?:\/\/(www\.)?/, "") : t("No page found · add it on their page");
  if (k === "people") return (c.people ?? []).length ? (c.people ?? []).map((p) => p.name).slice(0, 3).join(", ") : t("No one found yet");
  const w = (k === "google" ? c.show.g_ads : c.show.meta_ads) as Who;
  return w ? `${w.name ?? t("Advertiser found")}${w.n ? tn(w.n, " · {count} ad", " · {count} ads") : ""}` : t("No ads found");
}

/* ---------------------------------------------------------------- Tracking: one line, then Light / Standard / Full with the cost before yes */

function Tracking({ t: textValue, reload }: { t: Track; reload: () => Promise<void> }) {
  const now = presetNow(textValue);
  const [open, setOpen] = useState(false); const [pick, setPick] = useState<PresetKey>(now === "off" || now === "custom" ? "standard" : now);
  const [sure, setSure] = useState(false); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const from = Math.min(...PRESET_KEYS.map((k) => presetMonth(textValue, k)));
  const apply = async (key: PresetKey | "off") => {
    setBusy(true); setErr("");
    const tz = textValue.tz ? undefined : Intl.DateTimeFormat().resolvedOptions().timeZone;
    const r = await postJson("/api/competitors/track", { preset: key, tz });
    await reload(); setBusy(false);
    if (!r.ok) setErr(r.error); else { setOpen(false); setSure(false); }
  };
  const next = nextCheck(textValue);
  return (
    <Group title={t("Tracking")} action={<Quiet onClick={() => { setOpen(!open); setSure(false); }}>{open ? t("Close") : now === "off" ? t("Set up tracking") : t("Change")}</Quiet>}>
      <Row label={now === "off" ? t("Off") : t("{value1} · on", { value1: now === "custom" ? t("Custom") : PRESETS[now].label })}
        sub={now === "off" ? t("Their websites, Google, LinkedIn and ads · from {value1} a month", { value1: money(from) }) : t("{value1} a month{value2}", { value1: money(currentMonth(textValue)), value2: next ? t(" · next check {next}", { next }) : "" })} />
      {open && <div className="flex flex-col gap-2 py-2" role="radiogroup" aria-label={t("How closely to track")}>
        {PRESET_KEYS.map((k) => (
          <button key={k} type="button" role="radio" aria-checked={pick === k} onClick={() => { setPick(k); setSure(false); }}
            className={cx("flex cursor-pointer flex-col gap-0.5 rounded-xl px-3 py-2.5 text-start ring-1 ring-inset", pick === k ? "bg-accent-500/8 ring-accent-500" : "bg-background-secondary-default ring-transparent hover:bg-background-secondary-hover")}>
            <span className="flex items-center gap-2 text-body-medium text-text-primary">{tx(PRESETS[k].label)}{now === k && <Status size="sm">{t("Current")}</Status>}<span className="ms-auto text-body-2-regular tabular-nums text-text-secondary">{t("{value1} a month", { value1: money(presetMonth(textValue, k)) })}</span></span>
            <span className="text-body-2-regular text-text-tertiary">{PRESETS[k].line}</span>
          </button>
        ))}
        {sure ? <div role="alertdialog" aria-label={t("This runs on its own")} className="flex flex-col gap-2 rounded-xl bg-background-secondary-default px-3 py-3">
          <span className="text-body-medium text-text-primary">{t("Runs on its own · about {value1} a month{value2}", { value1: money(presetMonth(textValue, pick)), value2: walletOn() ? " from your wallet" : " on your own account" })}</span>
          <span className="text-body-2-regular text-text-tertiary">{t("{value1}. Turn it off here any time.", { value1: PRESETS[pick].line })}</span>
          <div className="flex flex-wrap gap-2"><Primary busy={!!busy} label={busy ? t("Starting…") : now === "off" ? t("Start tracking") : t("Switch to {value1}", { value1: PRESETS[pick].label })} disabled={busy} onClick={() => void apply(pick)} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setSure(false)} /></div>
        </div> : <div className="flex flex-wrap items-center gap-2">
          <Primary label={now === pick ? t("{value1} is on", { value1: PRESETS[pick].label }) : now === "off" ? t("Start {value1} tracking", { value1: PRESETS[pick].label }) : t("Switch to {value1}", { value1: PRESETS[pick].label })} price={tidyPrice(now === pick ? undefined : `${money(presetMonth(textValue, pick))}/mo`)} disabled={now === pick} onClick={() => setSure(true)} />
          {now !== "off" && <Primary label={t("Turn tracking off")} variant="ghost" disabled={busy} onClick={() => void apply("off")} />}
        </div>}
        {err && <Problem text={tx(err)} />}
      </div>}
    </Group>
  );
}

/* ================================================================ One competitor's page */

type Ad = { platform: string; headline: string | null; body: string | null; picture: string | null; url: string | null; format: string | null; running: boolean; first_seen: string; last_seen: string };
type Change = { kind: string; text: string; before: string | null; after: string | null; url: string | null; at: string };
type One = {
  domain: string; mine: boolean; onList: boolean; paused: boolean; comp: Comp | null;
  google: { period: string; market: string; at: string; metrics: Metrics; prev: Metrics | null; pages: { url: string; t: number; keywords: number; top: string }[]; keywords: { k: string; sv: number; kd: number | null; pos: number; t: number; url: string }[] } | null;
  linkedin: { url: string | null; followers: number | null; perWeek: number | null; posts: { text: string; url: string; at: string; likes: number; comments: number }[] } | null;
  ads: Ad[]; adCounts?: Record<string, number>; changes: Change[];
};
const TABS: [string, string][] = [["overview", msg("Overview")], ["google", "Google"], ["ads", msg("Ads")], ["linkedin", "LinkedIn"], ["changes", msg("Changes")], ["structure", msg("Site structure")]]; // calm-ok: shown through CalmTabs, which puts the rest under More

export function LiveCompetitor({ domain, tab: start }: { domain: string; tab?: string }) {
  const { d, err, load } = useGet<One>(`/api/competitors/one?domain=${encodeURIComponent(domain)}`);
  const [tab, setTab] = useState(start && TABS.some(([k]) => k === start) ? start : "overview");
  const [busy, setBusy] = useState(false);
  if (err && !d) return <LoadFailed what="this competitor" onRetry={() => void load()} />;
  if (!d) return <Loading />;
  const c = d.comp; const g = d.google; const m = g?.metrics;
  const running = (p: string) => d.adCounts?.[p] ?? d.ads.filter((a) => a.platform === p && a.running).length;
  const adsN = running("linkedin") + running("google") + running("meta");
  const tabs = d.mine ? TABS.filter(([k]) => k === "google") : TABS;
  const cur = d.mine ? "google" : tab;
  const pause = async () => { setBusy(true); await step("toggleCompetitor", [domain]).catch((e) => toast(t("Couldn't change it"), { description: e instanceof Error && e.message ? tx(e.message) : noAnswer(), status: "error" })); await load(); setBusy(false); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={<span className="flex items-center gap-2"><SiteLogo domain={domain} size={24} className="rounded-lg" />{d.mine ? t("Your site") : nameOf(domain, c?.name)}{d.paused && <Status size="sm">{t("Paused")}</Status>}</span>}
        sub={<><Ext href={`https://${domain}`}>{domain}</Ext>{g ? t(" · Google data {value1}, {value2}", { value1: g.market, value2: month(g.period) }) : ""}</>}
        right={c && d.onList ? <Primary busy={!!busy} label={busy ? t("Saving…") : d.paused ? t("Resume") : t("Pause")} variant="secondary" disabled={busy} onClick={() => void pause()} /> : undefined} />
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-5">
        <Stat label={t("Visits / mo")} tip={t("Estimated visits from Google searches that don't name them")}>{m ? <>{n(m.nonbrand)}<Delta v={growth(m, g?.prev)} /></> : <span className="text-text-tertiary">{t("Not read yet")}</span>}</Stat>
        <Stat label={t("Keywords")} tip={m ? t("{value1} in the top 10", { value1: n(m.top10) }) : undefined}>{m ? n(m.keywords) : "–"}</Stat>
        <Stat label={t("Linking sites")}>{m?.refDomains != null ? n(m.refDomains) : "–"}</Stat>
        {!d.mine && <Stat label={t("Ads running")} tip={t("Ads we've read that still run, on LinkedIn, Google and Meta")}>{adsN ? n(adsN) : <span className="text-text-tertiary">{c?.lookedAt ? t("None") : "–"}</span>}</Stat>}
        {!d.mine && <Stat label={t("LinkedIn followers")}>{d.linkedin?.followers ?? c?.show.linkedin.followers ? n(d.linkedin?.followers ?? c?.show.linkedin.followers) : "–"}</Stat>}
      </div>
      {tabs.length > 1 && <CalmTabs label={t("Competitor")} items={tabs.map(([k, l]) => [k, k === "ads" && adsN ? t("Ads · {adsN}", { adsN }) : k === "changes" && d.changes.length ? t("Changes · {value1}", { value1: d.changes.length }) : l] as [string, string])} value={cur} onChange={setTab} max={6} />}
      {cur === "overview" && c && <div className="grid grid-cols-1 gap-4">
        <Group title={t("Ads")} action={<Quiet onClick={() => setTab("ads")}>{t("See all")}</Quiet>}>{d.ads.some((a) => a.running) ? <AdCards list={d.ads.filter((a) => a.running).slice(0, 4)} /> : <Note>{c.lookedAt ? t("No ads running on LinkedIn, Google or Meta right now.") : t("Their ads show once tracking checks their ad libraries.")}</Note>}</Group>
        <Group title={t("Latest moves")} action={<Quiet onClick={() => setTab("changes")}>{t("All changes")}</Quiet>}>{d.changes.length ? <Changes list={d.changes.slice(0, 5)} /> : <Note>{t("Nothing yet. Pricing, page and ad changes show once tracking runs.")}</Note>}</Group>
        <Group title="Google" action={<Quiet onClick={() => setTab("google")}>{t("Open")}</Quiet>}>{g?.keywords.length ? g.keywords.slice(0, 5).map((k) => <Row key={k.k} label={k.k} sub={t("#{value1} · {value2} visits", { value1: k.pos, value2: n(k.t) })} />) : <Note>{t("Shows once their Google data is read.")}</Note>}</Group>
        <Accounts c={c} reload={load} />
      </div>}
      {cur === "google" && (!g ? <EmptyState icon={RiUserSearchLine} title={t("Not read yet")} hint={t("Read from Company › Competitors, or when tracking runs")} /> : <div className="grid grid-cols-1 gap-4">
        <DataTable label={t("Top pages")} rows={g.pages.slice(0, 30).map((p) => ({ ...p, id: p.url }))} minWidth="min-w-[480px]" empty={t("No pages read")}
          columns={[{ id: "u", label: t("Page"), sort: (p) => p.url, cell: (p) => <a href={p.url} target="_blank" rel="noreferrer" title={p.url} className="hover:underline">{path(p.url)}</a> }, { id: "t", label: t("Visits / mo"), num: true, sort: (p) => p.t, cell: (p) => n(p.t) }, { id: "s", label: t("Top search"), cell: (p) => <span className="text-text-tertiary">{p.top}</span> }]} />
        <DataTable label={t("Keywords")} rows={g.keywords.map((k) => ({ ...k, id: k.k }))} minWidth="min-w-[440px]" empty={t("No keywords read")}
          columns={[{ id: "k", label: t("Keyword"), sort: (k) => k.k, cell: (k) => <span title={k.url}>{k.k}</span> }, { id: "p", label: t("Position"), num: true, sort: (k) => k.pos, cell: (k) => `#${k.pos}` }, { id: "sv", label: "SV", num: true, sort: (k) => k.sv, cell: (k) => n(k.sv) }, { id: "kd", label: "KD", num: true, sort: (k) => k.kd ?? -1, cell: (k) => k.kd ?? "–" }, { id: "t", label: t("Visits"), num: true, sort: (k) => k.t, cell: (k) => n(k.t) }]} />
      </div>)}
      {cur === "ads" && c && <AdsTab list={d.ads} c={c} />}
      {cur === "linkedin" && c && <LinkedInTab d={d} c={c} reload={load} />}
      {cur === "changes" && (d.changes.length ? <Changes list={d.changes} /> : <EmptyState icon={RiTimeLine} title={t("No changes yet")} hint={t("Pricing, home and new pages, ads and their leaders' posts, as tracking finds them")} />)}
      {cur === "structure" && <StructureTab domain={domain} />}
    </div>
  );
}

function AdCards({ list }: { list: Ad[] }) {
  return (
    <div className="grid grid-cols-2 gap-2 sm:grid-cols-[repeat(auto-fill,minmax(180px,1fr))]">
      {list.map((a, i) => (
        <a key={i} href={a.url ?? undefined} target="_blank" rel="noreferrer" className={cx("flex min-w-0 flex-col gap-1.5 overflow-hidden rounded-2xl bg-background-secondary-default p-2 hover:bg-background-secondary-hover", !a.running && "opacity-70")}>
          {a.picture ? <img src={a.picture} alt="" loading="lazy" className="aspect-square w-full rounded-xl bg-background-tertiary-default object-contain" />
            : <span className="flex aspect-square w-full items-center justify-center rounded-xl bg-background-tertiary-default text-body-2-regular text-text-tertiary"><RiImageLine className="me-1 size-4" aria-hidden />{t("Text ad")}</span>}
          {(a.headline || a.body) && <span className="line-clamp-3 text-body-2-regular text-text-primary">{a.headline ?? a.body}</span>}
          <span className="text-body-2-regular text-text-tertiary">{PLATFORM[a.platform] ?? a.platform} · {a.running ? t("since {value1}", { value1: day(a.first_seen) }) : t("stopped {value1}", { value1: day(a.last_seen) })}</span>
        </a>
      ))}
    </div>
  );
}
function Changes({ list }: { list: Change[] }) {
  return (
    <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
      {list.map((x, i) => (
        <div key={i} className="flex items-start gap-3 rounded-xl px-3 py-2">
          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="text-body-regular text-text-primary">{x.url ? <a href={x.url} target="_blank" rel="noreferrer" className="hover:underline">{x.text}</a> : x.text}</span>
            {(x.before || x.after) && <span className="line-clamp-2 text-body-2-regular text-text-tertiary">{x.before ? t("“{value1}” → ", { value1: x.before }) : ""}{x.after ? t("“{value1}”", { value1: x.after }) : ""}</span>}
          </span>
          <span className="shrink-0 text-body-2-regular text-text-tertiary">{day(x.at)}</span>
        </div>
      ))}
    </div>
  );
}
function AdsTab({ list, c }: { list: Ad[]; c: Comp }) {
  const [p, setP] = useState("all");
  const lib: Record<string, string | undefined> = { linkedin: c.show.li_ads?.link, google: c.show.g_ads?.link, meta: c.show.meta_ads?.link };
  const shown = list.filter((a) => p === "all" || a.platform === p);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <CalmTabs label={t("Platform")} items={[["all", t("All")], ["linkedin", "LinkedIn"], ["google", "Google"], ["meta", "Meta"]]} value={p} onChange={setP} max={5} />
        {p !== "all" && lib[p] && <span className="ms-auto text-body-2-regular"><Ext href={lib[p]!}>{t("Every ad in their library")}</Ext></span>}
      </div>
      {shown.length ? <AdCards list={shown} /> : <EmptyState icon={RiImageLine} title={t("No ads seen yet")} hint={t("Ads show once their ad libraries are checked (Standard or Full tracking)")} />}
    </div>
  );
}
function LinkedInTab({ d, c, reload }: { d: One; c: Comp; reload: () => Promise<void> }) {
  const [busy, setBusy] = useState<string | null>(null);
  const toggle = async (p: Person) => { setBusy(p.url); await postJson("/api/competitors/track", { domain: c.domain, person: p.url, on: !p.on }); await reload(); setBusy(null); };
  const url = d.linkedin?.url ?? c.show.linkedin.url;
  return (
    <div className="grid grid-cols-1 gap-4">
      <Group title={t("Their posts")} action={url ? <Ext href={url}>{t("Page")}</Ext> : undefined}>
        {d.linkedin?.posts.length ? d.linkedin.posts.map((p, i) => <a key={i} href={p.url || url || undefined} target="_blank" rel="noreferrer" className="flex flex-col gap-1 rounded-xl px-3 py-2 hover:bg-background-secondary-hover"><span className="line-clamp-3 text-body-regular text-text-primary">{p.text}</span><span className="text-body-2-regular text-text-tertiary">{day(p.at)}{p.likes ? t(" · {value1} reactions", { value1: n(p.likes) }) : ""}{p.comments ? t(" · {value1} comments", { value1: n(p.comments) }) : ""}</span></a>)
          : <Note>{url ? t("Their posts are read when tracking runs.") : t("We haven't found their LinkedIn page. Paste it under Accounts on Overview.")}</Note>}
      </Group>
      <Group title={t("People we follow")}>
        {(c.people ?? []).length ? c.people.map((p) => <Row key={p.url} label={<a href={p.url} target="_blank" rel="noreferrer" className="hover:underline">{p.name}</a>} sub={p.title ?? undefined}><Quiet disabled={busy === p.url} onClick={() => void toggle(p)}>{p.on ? t("Stop following") : t("Follow")}</Quiet></Row>)
          : <Note>{t("No one yet.")}</Note>}
      </Group>
    </div>
  );
}

/** The LinkedIn page and ad advertisers we matched to them, each with "Not this one? Paste the right link". */
function Accounts({ c, reload }: { c: Comp; reload: () => Promise<void> }) {
  const [edit, setEdit] = useState<"linkedin" | "google" | "meta" | null>(null); const [link, setLink] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async () => {
    if (!edit) return; setBusy(true); setErr("");
    const r = await postJson("/api/competitors/track", { domain: c.domain, source: edit, link: link.trim() });
    setBusy(false); if (!r.ok) { setErr(r.error); return; }
    setEdit(null); setLink(""); await reload();
  };
  const line: [("linkedin" | "google" | "meta"), string, string | null, string | null][] = [
    ["linkedin", t("LinkedIn page"), c.show.linkedin.url?.replace(/^https?:\/\/(www\.)?/, "") ?? null, c.show.linkedin.url],
    ["google", t("Google advertiser"), c.show.g_ads ? `${c.show.g_ads.name ?? t("Found")}${c.show.g_ads.n ? tn(c.show.g_ads.n, " · {count} ad", " · {count} ads") : ""}` : null, c.show.g_ads?.link ?? null],
    ["meta", t("Meta page"), c.show.meta_ads ? `${c.show.meta_ads.name ?? t("Found")}${c.show.meta_ads.n ? tn(c.show.meta_ads.n, " · {count} ad", " · {count} ads") : ""}` : null, c.show.meta_ads?.page ?? c.show.meta_ads?.link ?? null],
  ];
  return (
    <Group title={t("Accounts we matched")}>
      {line.map(([k, label, what, href]) => (
        <Row key={k} label={tx(label)} sub={what ? (href ? <Ext href={href}>{tx(what)}</Ext> : what) : t("Not found")}>
          <Quiet onClick={() => { setEdit(edit === k ? null : k); setLink(""); setErr(""); }}>{edit === k ? t("Cancel") : what ? t("Change") : t("Add")}</Quiet>
        </Row>
      ))}
      {edit && <form className="flex flex-col gap-2 px-1 py-2" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" autoFocus aria-label={t("The right link")} value={link} onChange={(e) => setLink(e.target.value)} className={input}
          placeholder={edit === "linkedin" ? "linkedin.com/company/…" : edit === "google" ? "adstransparency.google.com/advertiser/…" : "facebook.com/…"} />
        <div className="flex items-center gap-2"><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save link")} price={tidyPrice(edit === "linkedin" ? undefined : money(0.002))} disabled={busy || !link.trim()} onClick={() => void save()} /></div>
        {err && <Problem text={tx(err)} />}
      </form>}
    </Group>
  );
}

/* ---------------------------------------------------------------- Site structure (one competitor) */

type Folder = { path: string; kind: string; pages: number | null; traffic: number | null; kw: number | null; you?: number };
type Pattern = { shape: string; section: string; pages: number; traffic: number | null; you?: number };
type Structure = { domain: string; mine: boolean; period: string; pages: number | null; traffic: number | null; folders: Folder[]; patterns: Pattern[]; takeaways: { text: string; skip?: boolean }[] | null; takeawayStatus: string; you?: { pages: number | null; sections: number; patterns: number; traffic: number | null } };
type SData = { period: string | null; running: boolean; mine: Structure | null; sites: Structure[] };
const STRUCTURE_PRICE = 0.05;   // "up to $0.05 a competitor" (components/site-structure.tsx)

function useStructure() {
  const [asked, setAsked] = useState(false);
  const s = useGet<SData>("/api/competitors/structure", asked);
  useEffect(() => { if (asked && s.d && !s.d.running) setAsked(false); }, [asked, s.d]);
  return { ...s, running: asked || !!s.d?.running, setAsked };
}
function StructureTab({ domain }: { domain: string }) {
  const s = useStructure(); const [err, setErr] = useState("");
  if (s.err && !s.d) return <LoadFailed what="the site structure" onRetry={() => void s.load()} />;
  if (!s.d) return <Loading />;
  const x = s.d.sites.find((y) => y.domain === domain) ?? (s.d.mine?.domain === domain ? s.d.mine : null);
  const read = async () => { setErr(""); s.setAsked(true); const r = await postJson("/api/competitors/structure", { domain }); if (!r.ok) { s.setAsked(false); setErr(r.error); } void s.load(); };
  const btn = <Primary label={s.running ? t("Reading…") : x ? t("Read structure again") : t("Read site structure")} variant="secondary" price={tidyPrice(t("up to {value1}", { value1: money(STRUCTURE_PRICE) }))} disabled={s.running} onClick={() => void read()} />;
  if (!x) return <><EmptyState icon={RiBuilding2Line} title={t("Not read yet")} hint={t("Sections, page patterns and what to learn")} action={btn} /><Problem text={tx(err)} /></>;
  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
        <Stat label={t("Pages")}>{n(x.pages)}{x.you?.pages != null && <span className="text-body-2-regular text-text-tertiary">{t("you {value1}", { value1: n(x.you.pages) })}</span>}</Stat>
        <Stat label={t("Sections")}>{n(x.folders.length)}{x.you && <span className="text-body-2-regular text-text-tertiary">{t("you {value1}", { value1: n(x.you.sections) })}</span>}</Stat>
        <Stat label={t("Page patterns")}>{n(x.patterns.length)}{x.you && <span className="text-body-2-regular text-text-tertiary">{t("you {value1}", { value1: n(x.you.patterns) })}</span>}</Stat>
        <Stat label={t("Search visits / mo")}>{n(x.traffic)}</Stat>
      </div>
      {x.takeaways?.length ? <Group title={t("What to learn")}>{x.takeaways.filter((t) => !t.skip).map((t, i) => <Row key={i} label={t.text} />)}</Group>
        : <Note>{x.takeawayStatus === "writing" ? t("Your AI is writing what to learn…") : x.takeawayStatus === "waiting_ai" ? t("What to learn is written by your AI once it's connected.") : ""}</Note>}
      <DataTable label={t("Sections")} rows={x.folders.map((f) => ({ ...f, id: f.path }))} minWidth="min-w-[440px]" empty={t("No sections")}
        columns={[{ id: "p", label: t("Section"), sort: (f) => f.path, cell: (f) => f.path }, { id: "k", label: t("Kind"), cell: (f) => <span className="text-text-tertiary">{f.kind}</span> }, { id: "n", label: t("Pages"), num: true, sort: (f) => f.pages ?? -1, cell: (f) => n(f.pages) }, { id: "you", label: t("You"), num: true, sort: (f) => f.you ?? -1, cell: (f) => n(f.you) }, { id: "t", label: t("Visits / mo"), num: true, sort: (f) => f.traffic ?? -1, cell: (f) => n(f.traffic) }]} />
      {x.patterns.length > 0 && <DataTable label={t("Page patterns")} rows={x.patterns.map((p) => ({ ...p, id: p.shape }))} minWidth="min-w-[440px]"
        columns={[{ id: "s", label: t("Pattern"), sort: (p) => p.shape, cell: (p) => p.shape }, { id: "n", label: t("Pages"), num: true, sort: (p) => p.pages, cell: (p) => n(p.pages) }, { id: "you", label: t("You"), num: true, sort: (p) => p.you ?? -1, cell: (p) => n(p.you) }, { id: "t", label: t("Visits / mo"), num: true, sort: (p) => p.traffic ?? -1, cell: (p) => n(p.traffic) }]} />}
      <div className="flex flex-wrap items-center gap-2 px-1">{btn}<span className="text-body-2-regular text-text-tertiary">{t("Read {value1}", { value1: month(x.period) })}</span></div>
      <Problem text={tx(err)} />
    </div>
  );
}

/* ================================================================ Compare: you and up to 4 */

export function LiveCompare() {
  const g = useGet<GData>("/api/search/competitors"); const st = useStructure();
  const sites = useMemo(() => g.d?.markets[0]?.sites ?? [], [g.d]);
  const others = sites.filter((s) => !s.mine);
  const [pick, setPick] = useState<string[] | null>(null);
  const on = pick ?? others.slice(0, 4).map((s) => s.domain);
  if (g.err && !g.d) return <LoadFailed what="the comparison" onRetry={() => void g.load()} />;
  if (!g.d) return <Loading />;
  if (!sites.length) return <EmptyState icon={RiUserSearchLine} title={t("Nothing to compare yet")} hint={t("Compare opens once their Google data is read (Competitors › Read their Google data)")} />;
  const me = sites.find((s) => s.mine);
  const cols = [...(me ? [me] : []), ...others.filter((s) => on.includes(s.domain))];
  const sOf = (d: string) => st.d?.sites.find((x) => x.domain === d) ?? (st.d?.mine?.domain === d ? st.d.mine : null);
  type L = { id: string; label: string; tip?: string; v: (s: Site) => ReactNode };
  const lines: L[] = [
    { id: "nb", label: t("Visits / mo"), tip: msg("From Google searches that don't name them"), v: (s) => <>{n(s.metrics.nonbrand)} <Delta v={growth(s.metrics, s.prev)} /></> },
    { id: "all", label: t("All search visits / mo"), v: (s) => n(s.metrics.traffic) },
    { id: "bs", label: t("Brand share"), tip: msg("Visits from searches that name them"), v: (s) => `${n(s.metrics.brandShare ?? 0)}%` },
    { id: "kw", label: t("Keywords"), v: (s) => n(s.metrics.keywords) },
    { id: "t10", label: t("In the top 10"), v: (s) => n(s.metrics.top10) },
    { id: "rd", label: t("Linking sites"), v: (s) => n(s.metrics.refDomains) },
    { id: "au", label: t("Authority"), v: (s) => n(s.metrics.authority) },
    { id: "pg", label: t("Pages"), v: (s) => n(sOf(s.domain)?.pages) },
    { id: "sec", label: t("Sections"), v: (s) => { const x = sOf(s.domain); return x ? n(x.folders.length) : "–"; } },
    { id: "pat", label: t("Page patterns"), v: (s) => { const x = sOf(s.domain); return x ? n(x.patterns.length) : "–"; } },
  ];
  const toggle = (d: string) => setPick(on.includes(d) ? on.filter((x) => x !== d) : on.length >= 4 ? on : [...on, d]);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap gap-2" role="group" aria-label={t("Pick up to 4")}>
        {others.map((s) => <button key={s.domain} type="button" aria-pressed={on.includes(s.domain)} disabled={!on.includes(s.domain) && on.length >= 4} onClick={() => toggle(s.domain)}
          className={cx("flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-2-medium ring-1 ring-inset disabled:cursor-not-allowed disabled:opacity-40", on.includes(s.domain) ? "bg-accent-500/8 text-text-primary ring-accent-500" : "bg-background-secondary-default text-text-secondary ring-transparent")}><SiteLogo domain={s.domain} size={16} />{s.domain}</button>)}
      </div>
      <div className="overflow-x-auto rounded-2xl bg-background-secondary-default">
        <table className="w-full min-w-[560px] text-body-2-regular">
          <thead><tr className="text-text-tertiary"><th className="px-3 py-2.5 text-start font-normal" />{cols.map((s) => <th key={s.domain} className="px-3 py-2.5 text-end font-medium text-text-primary"><span className="inline-flex items-center gap-1.5"><SiteLogo domain={s.domain} size={16} />{s.mine ? t("You") : s.domain}</span></th>)}</tr></thead>
          <tbody>{lines.map((l) => <tr key={l.id} className="border-t border-separator-border"><td className="px-3 py-2 text-text-secondary" title={l.tip}>{tx(l.label)}</td>{cols.map((s) => <td key={s.domain} className="px-3 py-2 text-end tabular-nums text-text-primary">{l.v(s)}</td>)}</tr>)}</tbody>
        </table>
      </div>
      <Note>{t("Google data {value1}{value2}", { value1: month(g.d.period), value2: st.d?.period ? t(" · site structure {value1}", { value1: month(st.d.period) }) : t(" · site structure shows once it's read") })}</Note>
    </div>
  );
}

/* ================================================================ Ad research: every competitor at a glance */

const RTABS: [string, string][] = [["glance", msg("At a glance")], ["ads", msg("Ads")], ["messages", msg("Messages")], ["search", msg("Search ads")], ["pages", msg("Landing pages")]]; // calm-ok: shown through CalmTabs (max 5)
const research = (view: string, qs = "") => `/api/competitors/research?view=${view}${qs}`;
function NoComps() {
  const { openArtifact } = useFrame();
  return <KnownCompetitors limit={AT_ONCE} onAdded={() => openArtifact("company:competitors")} onEdit={() => openArtifact("company:competitors")} fallback={<EmptyState icon={RiUserSearchLine} title={t("Add your competitors first")} hint={t("Their ads on Meta, Google, LinkedIn and TikTok show here")} />} />;
}

export function LiveResearch() {
  const [tab, setTab] = useState("glance");
  return (
    <div className="flex flex-col gap-4">
      <CalmTabs label={t("Research")} items={RTABS} value={tab} onChange={setTab} max={5} />
      {tab === "glance" && <Glance go={setTab} />}
      {tab === "ads" && <ResearchAds />}
      {tab === "messages" && <Messages />}
      {tab === "search" && <SearchAds />}
      {tab === "pages" && <LandingPages />}
    </div>
  );
}

type G = { rows: { domain: string; per: Record<string, number>; running: number; fresh: number; stopped: number; longest: { days: number; headline: string | null; platform: string } | null; angle: string | null; offer: string | null }[]; share: { domain: string; n: number; pct: number }[]; moves: { text: string; domain: string }[]; read: number; total: number };
function Glance({ go }: { go: (t: string) => void }) {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<G>(research("glance"));
  if (!d) return err ? <LoadFailed what="their ads" onRetry={() => void load()} /> : <Loading />;
  if (!d.rows.length) return <NoComps />;
  type R = G["rows"][number] & { id: string };
  const cols: Column<R>[] = [
    { id: "d", label: t("Competitor"), sort: (r) => r.domain, cell: (r) => <button type="button" onClick={() => openArtifact(`thing:${r.domain}:ads`, { expand: true })} className="flex cursor-pointer items-center gap-2 hover:underline"><SiteLogo domain={r.domain} size={16} />{r.domain}</button> },
    ...Object.keys(PLATFORM).map((p) => ({ id: p, label: PLATFORM[p]!, num: true, sort: (r: R) => r.per[p] ?? 0, cell: (r: R) => (r.per[p] ? n(r.per[p]) : <span className="text-text-tertiary">{p === "tiktok" ? "–" : "0"}</span>) })),
    { id: "ns", label: t("New / stopped (7d)"), num: true, sort: (r) => r.fresh - r.stopped, cell: (r) => `+${r.fresh} / −${r.stopped}` },
    { id: "l", label: t("Longest running"), sort: (r) => r.longest?.days ?? -1, cell: (r) => (r.longest ? <span title={r.longest.headline ?? undefined}>{tn(r.longest.days, "{count} day · {value2}", "{count} days · {value2}", { value2: PLATFORM[r.longest.platform] })}</span> : "–") },
    { id: "a", label: t("Main message"), cell: (r) => r.angle ?? "–" },
    { id: "o", label: t("Main offer"), cell: (r) => r.offer ?? "–" },
  ];
  return (
    <div className="flex flex-col gap-4">
      <Group title={t("This week")}>
        {d.moves.length ? d.moves.map((m) => <Row key={m.text} label={m.text}><Quiet onClick={() => go("ads")}>{t("See the ads")}</Quiet></Row>)
          : <Row label={t("Nothing big moved this week")} sub={d.total ? tn(d.total, "{count} ad on file · {value2} read", "{count} ads on file · {value2} read", { value2: n(d.read) }) : t("Their ads show after the first ad check (Standard or Full tracking)")} />}
      </Group>
      <DataTable label={t("Ads by competitor")} rows={d.rows.map((r) => ({ ...r, id: r.domain }))} columns={cols} minWidth="min-w-[860px]" />
      {d.share.some((s) => s.n) && <Group title={t("Share of ads running")}>
        <div className="flex h-3 overflow-hidden rounded-full bg-background-tertiary-default" aria-hidden>{d.share.filter((s) => s.n).map((s, i) => <span key={s.domain} title={tn(s.n, "{value1}: {count} ad ({value3}%)", "{value1}: {count} ads ({value3}%)", { value1: s.domain, value3: s.pct })} style={{ width: `${s.pct}%`, opacity: 1 - i * 0.14 }} className="h-full bg-accent-500" />)}</div>
        <Note>{t("{value1} · counted ads, not spend", { value1: d.share.filter((s) => s.n).map((s) => `${s.domain} ${s.pct}%`).join(" · ") })}</Note>
      </Group>}
    </div>
  );
}

type A = { ads: { key: string; platform: string; domain: string; format: string | null; headline: string | null; body: string | null; landing: string | null; library: string | null; picture: string | null; days: number; running: boolean; tags: { angle?: string; offer?: string; audience?: string; words?: string } | null }[]; domains: string[]; angles: Record<string, string>; offers: Record<string, string> };
function ResearchAds() {
  const [f, setF] = useState({ platform: "", domain: "", running: "1", angle: "", sort: "longest" });
  const qs = Object.entries(f).filter(([, v]) => v).map(([k, v]) => `&${k}=${encodeURIComponent(v)}`).join("");
  const { d, err, load } = useGet<A>(research("ads", qs));
  const sel = (k: keyof typeof f, opts: [string, string][], label: string) => <select aria-label={tx(label)} value={f[k]} onChange={(e) => setF({ ...f, [k]: e.target.value })} className={cx(input, "w-auto")}>{opts.map(([v, l]) => <option key={v} value={v}>{tx(l)}</option>)}</select>;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-2">
        {sel("domain", [["", t("Every competitor")], ...(d?.domains ?? []).map((x) => [x, x] as [string, string])], t("Competitor"))}
        {sel("platform", [["", t("Every platform")], ...Object.entries(PLATFORM)], t("Platform"))}
        {sel("running", [["1", t("Running now")], ["0", t("Stopped")], ["", t("Running and stopped")]], t("Running"))}
        {sel("angle", [["", t("Any message")], ...Object.entries(d?.angles ?? {})], t("Message"))}
        {sel("sort", [["longest", t("Longest running first")], ["newest", t("Newest first")]], t("Sort"))}
      </div>
      {!d ? (err ? <LoadFailed what="their ads" onRetry={() => void load()} /> : <Loading />) : !d.domains.length ? <NoComps /> : !d.ads.length ? <EmptyState icon={RiImageLine} title={t("No ads match")} hint={t("Change the filters")} /> :
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-[repeat(auto-fill,minmax(220px,1fr))]">
          {d.ads.map((a) => (
            <div key={a.key} className="flex min-w-0 flex-col gap-1.5 overflow-hidden rounded-2xl bg-background-secondary-default p-2">
              {a.picture ? <img src={a.picture} alt={a.headline ?? t("{value1} ad", { value1: a.domain })} loading="lazy" className="aspect-square w-full rounded-xl bg-background-tertiary-default object-cover" />
                : <div className="flex aspect-video w-full items-start rounded-xl bg-background-tertiary-default p-3 text-body-2-medium text-text-primary">{a.headline ?? a.body?.slice(0, 120) ?? t("Text ad")}</div>}
              <span className="flex items-center gap-1.5 text-body-2-medium text-text-primary"><SiteLogo domain={a.domain} size={14} />{a.domain} · {PLATFORM[a.platform] ?? a.platform}</span>
              {a.headline && a.picture && <span className="line-clamp-2 text-body-2-regular text-text-primary">{a.headline}</span>}
              <span className="text-body-2-regular text-text-tertiary">{tn(a.days, "{value1} · {count} day{value4}", "{value1} · {count} days{value4}", { value1: a.running ? t("Running") : t("Stopped"), value4: a.format ? ` · ${a.format}` : "" })}</span>
              {a.tags && <span className="flex flex-wrap gap-1">{[a.tags.angle && d.angles[a.tags.angle], a.tags.offer && d.offers[a.tags.offer], a.tags.audience].filter(Boolean).map((t) => <Status key={String(t)} size="sm">{String(t)}</Status>)}</span>}
              <span className="flex flex-wrap gap-3 text-body-2-regular">{a.library && <Ext href={a.library}>{t("In their library")}</Ext>}{a.landing && <Ext href={a.landing}>{t("Landing page")}</Ext>}</span>
            </div>
          ))}
        </div>}
    </div>
  );
}

type Msgs = { angles: { domain: string; n: number; by: Record<string, number> }[]; offers: { domain: string; n: number; by: Record<string, number> }[]; labels: { angles: Record<string, string>; offers: Record<string, string> }; gaps: string[]; audiences: { domain: string; list: string[] }[]; hooks: { domain: string; list: { hook: string; days: number }[] }[]; read: number };
function Messages() {
  const { d, err, load } = useGet<Msgs>(research("messages"));
  if (!d) return err ? <LoadFailed what="their messages" onRetry={() => void load()} /> : <Loading />;
  if (!d.angles.length) return <NoComps />;
  if (!d.read) return <EmptyState icon={RiImageLine} title={t("Their ads haven't been read yet")} hint={t("Each new ad is read once after its ad check: the words, what it does, the offer")} />;
  const grid = (rows: Msgs["angles"], labels: Record<string, string>, title: string) => (
    <div className="overflow-x-auto rounded-2xl bg-background-secondary-default">
      <table className="w-full min-w-[520px] text-body-2-regular">
        <thead><tr><th className="px-3 py-2.5 text-start font-medium text-text-primary">{title}</th>{rows.map((r) => <th key={r.domain} className="px-3 py-2.5 text-end font-normal text-text-tertiary">{r.domain}</th>)}</tr></thead>
        <tbody>{Object.entries(labels).map(([k, l]) => <tr key={k} className="border-t border-separator-border"><td className="px-3 py-2 text-text-secondary">{tx(l)}</td>{rows.map((r) => <td key={r.domain} className="px-3 py-2 text-end tabular-nums">{r.by[k] ? t("{value1}%", { value1: Math.round((r.by[k]! / Math.max(1, r.n)) * 100) }) : <span className="text-text-tertiary">–</span>}</td>)}</tr>)}</tbody>
      </table>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      {d.gaps.length > 0 && <Group title={t("Angles nobody is using")}><Row label={d.gaps.map((g) => d.labels.angles[g]).join(" · ")} /></Group>}
      {grid(d.angles, d.labels.angles, t("What their running ads do"))}
      {grid(d.offers, d.labels.offers, t("What they ask people to do"))}
      <Group title={t("Who they speak to")}>
        {d.audiences.map((a) => <Row key={a.domain} label={a.domain} sub={[a.list.join(" · "), ...(d.hooks.find((h) => h.domain === a.domain)?.list ?? []).slice(0, 2).map((h) => tn(h.days, "“{value1}” · {count} day", "“{value1}” · {count} days", { value1: h.hook }))].filter(Boolean).join(" · ") || "–"} />)}
      </Group>
    </div>
  );
}

type S = { domains: string[]; read: string[]; rows: { domain: string; keyword: string; cpc: number | null; cost: number | null; volume: number | null }[]; onBrand: { domain: string; keyword: string }[]; contested: { keyword: string; domains: string[] }[] };
const PAID_READ = 0.3;   // a competitor's paid keywords, at cost (app/competitors/research/page.tsx)
function SearchAds() {
  const { d, err, load } = useGet<S>(research("search")); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState(""); const [dom, setDom] = useState("");
  if (!d) return err ? <LoadFailed what={t("their Google keywords")} onRetry={() => void load()} /> : <Loading />;
  if (!d.domains.length) return <NoComps />;
  const read = async () => { setBusy(true); setMsg(""); const r = await postJson("/api/competitors/research", { action: "read_paid" }); setBusy(false); if (!r.ok) setMsg(r.error); else void load(); };
  const rows = d.rows.filter((r) => !dom || r.domain === dom).slice(0, 300).map((r) => ({ ...r, id: `${r.domain}:${r.keyword}` }));
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Primary busy={!!busy} label={busy ? t("Reading…") : d.read.length ? t("Read their Google keywords again") : t("Read their Google keywords")} price={tidyPrice(money(d.domains.length * PAID_READ))} disabled={busy} onClick={() => void read()} />
        <span className="text-body-2-regular text-text-tertiary">{d.read.length ? t("Read for {value1} of {value2}", { value1: d.read.length, value2: d.domains.length }) : t("What each pays for on Google, with CPC")}</span>
        {d.read.length > 1 && <select aria-label={t("Competitor")} value={dom} onChange={(e) => setDom(e.target.value)} className={cx(input, "ms-auto w-auto")}><option value="">{t("Every competitor")}</option>{d.read.map((x) => <option key={x}>{x}</option>)}</select>}
      </div>
      <Problem text={msg} />
      {d.onBrand.length > 0 && <Group title={t("Bidding on your name")}><Row label={d.onBrand.map((x) => `${x.domain}: “${x.keyword}”`).join(" · ")} /></Group>}
      {d.contested.length > 0 && <Note>{t("Two or more of them pay for: {value1}", { value1: d.contested.slice(0, 12).map((c) => c.keyword).join(", ") })}</Note>}
      {d.rows.length ? <DataTable label={t("Paid keywords")} rows={rows} minWidth="min-w-[620px]"
        columns={[{ id: "k", label: t("Keyword"), sort: (r) => r.keyword, cell: (r) => r.keyword }, { id: "d", label: t("Competitor"), sort: (r) => r.domain, cell: (r) => <span className="text-text-tertiary">{r.domain}</span> }, { id: "sv", label: "SV", num: true, sort: (r) => r.volume ?? -1, cell: (r) => n(r.volume) }, { id: "cpc", label: "CPC", num: true, sort: (r) => r.cpc ?? -1, cell: (r) => (r.cpc != null ? money(r.cpc) : "–") }, { id: "c", label: t("Est. cost / mo"), num: true, sort: (r) => r.cost ?? -1, cell: (r) => (r.cost != null ? `$${n(r.cost)}` : "–") }]} />
        : <EmptyState icon={RiUserSearchLine} title={t("Not read yet")} hint={t("One read per competitor, at cost")} />}
    </div>
  );
}

type Look = { at: string; key: string };
type P = { domains: string[]; due: number; pages: { url: string; domain: string; ads: number; running: number; platforms: string[]; offers: string[]; shots: { now: Look; before: Look | null; changedAt: string | null; looks: number } | null }[] };
const SHOT = 0.002;   // one screenshot, at cost (app/competitors/research/page.tsx)
const shotSrc = (k: string) => `/api/competitors/research/shot?k=${encodeURIComponent(k)}`;
function LandingPages() {
  const { d, err, load } = useGet<P>(research("pages")); const [busy, setBusy] = useState(""); const [msg, setMsg] = useState(""); const [open, setOpen] = useState<string | null>(null);
  if (!d) return err ? <LoadFailed what="their landing pages" onRetry={() => void load()} /> : <Loading />;
  if (!d.domains.length) return <NoComps />;
  if (!d.pages.length) return <EmptyState icon={RiImageLine} title={t("No landing pages yet")} hint={t("Meta and LinkedIn ads give the page they send people to")} />;
  const shoot = async (urls?: string[]) => {
    setBusy(urls ? urls[0]! : "all"); setMsg("");
    const r = await postJson("/api/competitors/research", { action: "shoot_pages", urls }); setBusy("");
    if (!r.ok) { setMsg(r.error); return; }
    setMsg(r.j?.looked ? tn(r.j.looked, "{count} screenshot taken{value3}", "{count} screenshots taken{value3}", { value3: r.j.changed ? t(" · {value1} changed", { value1: r.j.changed }) : "" }) : t("Every page was looked at in the last 6 days"));
    void load();
  };
  const changed = d.pages.filter((p) => p.shots?.before).length;
  type R = P["pages"][number] & { id: string };
  const cols: Column<R>[] = [
    { id: "u", label: t("Page their ads send people to"), sort: (p) => p.url, cell: (p) => <span className="flex flex-col"><Ext href={p.url}>{p.url.replace(/^https?:\/\/(www\.)?/, "").slice(0, 60)}</Ext>{p.shots && <span className="text-text-tertiary">{p.shots.before ? t("Changed {value1}", { value1: day(p.shots.changedAt) }) : t("Same since {value1}", { value1: day(p.shots.now.at) })}</span>}</span> },
    { id: "d", label: t("Competitor"), sort: (p) => p.domain, cell: (p) => p.domain },
    { id: "r", label: t("Ads running"), num: true, sort: (p) => p.running, cell: (p) => n(p.running) },
    { id: "pl", label: t("Platforms"), cell: (p) => p.platforms.map((x) => PLATFORM[x] ?? x).join(", ") },
    { id: "o", label: t("Offer"), cell: (p) => p.offers.join(", ") || "–" },
    { id: "s", label: "", cell: (p) => (p.shots ? <Quiet onClick={() => setOpen(open === p.url ? null : p.url)}>{open === p.url ? t("Hide") : p.shots.before ? t("Before and after") : t("See it")}</Quiet> : <Primary busy={busy === p.url} label={busy === p.url ? t("Taking…") : t("Take a screenshot")} variant="ghost" price={tidyPrice(money(SHOT))} disabled={!!busy} onClick={() => void shoot([p.url])} />) },
  ];
  const o = d.pages.find((p) => p.url === open);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Primary busy={busy === "all"} label={busy === "all" ? t("Taking screenshots…") : tn(d.due, "Take {value1} screenshot", "Take {value1} screenshots", { value1: d.due || "" }).replace(t("Take  "), t("Take "))} variant="secondary" price={tidyPrice(d.due ? money(d.due * SHOT) : undefined)} disabled={!!busy || !d.due} title={d.due ? t("Pages not looked at in 6 days") : t("Every page was looked at in the last 6 days")} onClick={() => void shoot()} />
        <span className="text-body-2-regular text-text-tertiary">{changed ? tn(changed, "{count} page changed since the first look", "{count} pages changed since the first look") : msg}</span>
      </div>
      {changed > 0 && msg && <Note>{tx(msg)}</Note>}
      {o?.shots && <div className="grid grid-cols-1 gap-3 rounded-2xl bg-background-secondary-default p-3 md:grid-cols-2">
        {o.shots.before && <figure className="flex flex-col gap-1.5"><figcaption className="text-body-2-regular text-text-tertiary">{t("Before · {value1}", { value1: day(o.shots.before.at) })}</figcaption><img src={shotSrc(o.shots.before.key)} alt={t("{value1} before", { value1: o.url })} className="w-full rounded-xl" /></figure>}
        <figure className="flex flex-col gap-1.5"><figcaption className="text-body-2-regular text-text-tertiary">{o.shots.before ? t("Now") : t("Latest look")} · {day(o.shots.now.at)}</figcaption><img src={shotSrc(o.shots.now.key)} alt={t("{value1} now", { value1: o.url })} className="w-full rounded-xl" /></figure>
      </div>}
      <DataTable label={t("Landing pages")} rows={d.pages.map((p) => ({ ...p, id: p.url }))} columns={cols} minWidth="min-w-[760px]" />
    </div>
  );
}
