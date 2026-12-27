"use client";
import { tx, t, msg, tn } from "@/lib/i18n";

// Creatives panels that used to show an old screen whole (rebuilt 22 Dec): Ad from your website
// (components/ad-engine.tsx's AdStart + ResearchView: /api/ads/engine research → distill → decide → make → status),
// Every size (app/creatives/sets: POST /api/ads/set, the set's jobs collected by useLiveSets), Swipe files
// (app/swipe: lib/swipe's store, /api/swipe/*). Same routes and
// store as the old screens; only for a signed-in company (live-resolve.tsx).
import { centsPrice, priceText } from "@/lib/job-price";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { RiBookmarkLine, RiCloseLine, RiLoader4Line, RiSearchLine } from "@remixicon/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { useAI } from "@/lib/ai-connections";
import { useCredits } from "@/lib/credits-store";
import { cents, money } from "@/lib/money";
import { adaptivePoll } from "@/lib/poll";
import { walletOn } from "@/lib/mode";
import { gtm, useGtm } from "@/lib/gtm";
import { useLiveSets } from "@/lib/gtm/sets-live";
import { MADE_RATIO, madeChannel, madeSizeName } from "@/lib/made-ad";
import { fileSrc } from "@/lib/ad-library";
import { PROVIDER_NAME, useGenKeys, type GenProvider, type Pay } from "@/lib/ad-pay";
import { domainOf, groupOf, GROUPS, guessType, platformOf, savedAgo, swipe, TYPES, typeLabel, useSwipe, whyItWorks, type SwipeItem, type SwipeType } from "@/lib/swipe";
import { Group, PanelTitle, Primary, Row } from "../../linkedin/_shared/panels";
import { Done, Line, Warn } from "../../linkedin/_shared/cards";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const select = "h-9 rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-primary ring-1 ring-border-button-default outline-none";
const tile = "flex min-w-0 flex-col gap-2 rounded-2xl bg-background-primary-default p-2 text-start shadow-xs ring-1 ring-separator-border";
const Grey = ({ children }: { children: React.ReactNode }) => <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>;
const Img = ({ src, className, alt = "" }: { src: string; className?: string; alt?: string }) => (
  // eslint-disable-next-line @next/next/no-img-element
  <img src={src} alt={alt} loading="lazy" referrerPolicy="no-referrer" className={className} />
);
const pill = (on: boolean, label: string, click: () => void, off?: boolean) => (
  <button key={label} type="button" aria-pressed={on} disabled={off} onClick={click} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border disabled:cursor-default disabled:opacity-50", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{tx(label)}</button>
);
const Spin = () => <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />;

/** The usual cost of an action (the price list), or the measured cost while prices load. */
function usePrice() { const me = useCredits(); return (k: string, n: number, usd: number) => { const c = me?.prices?.[k]; return (c !== undefined ? centsPrice(c * n) : priceText(usd * n)) ?? "$0"; }; }
async function engine(body: object) {
  const r = await fetch("/api/ads/engine", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok) throw new Error(j.error ?? t("Couldn't do that · try again"));
  return j;
}
const ago = (iso: string) => { const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? t("just now") : m < 60 ? t("{m} min ago", { m }) : m < 1440 ? t("{value1} h ago", { value1: Math.round(m / 60) }) : new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }); };
const host = (u: string) => u.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");

/* ================================================================ Ad from your website */

type Research = { id: string; url: string; brand_name: string | null; competitors: string[]; status: string; created_at: string; ideas: number; approved: number; picture?: string | null };
type Idea = { id: string; headline: string; sub: string | null; cta: string | null; picture_idea: string; hook: string | null; answers: string | null; gap: string | null; status: string };
type Finding = { kind: "pain" | "outcome" | "objection"; text: string; quote: string | null; source_url: string | null; source: string | null };
type Creative = { id: string; size: string; status: string; error: string | null; checks?: { spelling?: { ok?: boolean; misspelled?: { found?: string }[] } }; view: string | null; change: string | null };
const ENGINE_SIZES: [string, string][] = [["meta-4x5", msg("Meta feed, tall")], ["meta-9x16", msg("Meta story")], ["meta-1x1", msg("Meta square")], ["li-1x1", msg("LinkedIn square")], ["li-4x5", msg("LinkedIn tall")], ["li-1.91", msg("LinkedIn wide")]];
const sizeLabel = (s: string) => ENGINE_SIZES.find(([k]) => k === s)?.[1] ?? s;
const KIND: Record<string, string> = { pain: msg("Pain"), outcome: msg("Outcome"), objection: msg("Objection") };

/** Start: a website and up to 3 competitors → research (about 20 s), then the past research. */
export function LiveFromSite({ id }: { id?: string }) {
  if (id) return <LiveResearch key={id} id={id} />;
  return <SiteStart />;
}

function SiteStart() {
  const { openArtifact } = useFrame(); const price = usePrice();
  const site = useView("search.workspace").data?.summary.context?.site;
  const [url, setUrl] = useState(""); const [rivals, setRivals] = useState<string[]>([]); const [adding, setAdding] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [past, setPast] = useState<Research[] | null>(null);
  const [pastFailed, setPastFailed] = useState(false);
  const loadPast = () => { setPastFailed(false); void fetch("/api/ads/engine?view=list", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setPast(j.research ?? [])).catch(() => setPastFailed(true)); };
  useEffect(loadPast, []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (site) setUrl((u) => u || site); }, [site]);
  const go = async () => {
    if (!url.trim()) { setErr(t("Enter a website")); return; }
    setBusy(true); setErr("");
    try { const j = await engine({ action: "research", url, competitors: rivals }); openArtifact(`make:site:${j.id}`, { expand: true }); }
    catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  const add = () => { const v = adding.trim(); if (v && !rivals.includes(v) && rivals.length < 3) setRivals([...rivals, v]); setAdding(""); };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Ad from your website")} sub={t("What buyers say and competitors run, then ideas to pick")}
        right={<Primary busy={!!busy} label={busy ? t("Researching · about 20 s") : t("Research this site")} price={price("creatives.ad_research", 1, 0.02)} disabled={busy || !url.trim()} onClick={() => void go()} />} />
      <Group>
        <Row label={t("Website")} sub={t("Any site: its own name and colors are used")} value={<input inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Website")} value={url} onChange={(e) => { setUrl(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && void go()} placeholder={t("yourcompany.com")} className={cx(select, "w-56 px-3")} />} />
        <Row label={t("Compare with")} sub={t("Their live Meta and LinkedIn ads, so ideas go where they don't")}
          value={<span className="flex flex-wrap items-center justify-end gap-1.5">
            {rivals.map((r) => <button key={r} type="button" title={t("Remove")} onClick={() => setRivals(rivals.filter((x) => x !== r))} className="flex min-h-8 cursor-pointer items-center gap-1 rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{r}<RiCloseLine className="size-3.5 text-text-tertiary" aria-hidden /></button>)}
            {rivals.length < 3 && <input inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Add a competitor")} value={adding} onChange={(e) => setAdding(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} onBlur={add} placeholder={t("Add a competitor")} className={cx(select, "w-40 px-3")} />}
          </span>} />
      </Group>
      {err && <Warn>{tx(err)}</Warn>}
      {past === null ? (pastFailed ? <LoadFailed what={t("your research")} onRetry={loadPast} /> : <Skeleton rows={2} />) : past.length > 0 && (
        <Group title={t("Your research · {length}", { length: past.length })}>
          {past.map((r) => {
            const state = r.status === "failed" ? t("Failed") : r.status === "gathering" ? t("Gathering") : r.ideas ? t("{value1} of {value2} ideas approved", { value1: r.approved, value2: r.ideas }) : t("Findings to write");
            return <Row key={r.id} label={r.brand_name || host(r.url)} sub={`${r.competitors.length ? `vs ${r.competitors.join(", ")}` : "No competitors"} · ${ago(r.created_at)}`} value={<span className="text-body-2-regular text-text-secondary">{state}</span>} onClick={() => openArtifact(`make:site:${r.id}`, { expand: true })} />;
          })}
        </Group>
      )}
      <Grey>{t("Have the words already?")} <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("make:words")}>{t("Make one from your own words")}</button></Grey>
    </div>
  );
}

/** One research pass: what was found, ideas to approve, pictures in the sizes picked, approve the good ones. */
function LiveResearch({ id }: { id: string }) {
  const { openArtifact } = useFrame(); const ai = useAI(); const writerOn = !!ai.view?.writer; const price = usePrice();
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const [r, setR] = useState<any>(null); const [pics, setPics] = useState<Creative[]>([]);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const [sizes, setSizes] = useState<string[]>(["meta-4x5"]); const [versions, setVersions] = useState(1);
  const load = useCallback(async () => {
    const [a, b] = await Promise.all([
      fetch(`/api/ads/engine?view=research&id=${id}`, { cache: "no-store" }).then((x) => x.json()).catch(() => ({ error: t("Couldn't load it · try again") })),
      fetch(`/api/ads/engine?view=creatives&research=${id}`, { cache: "no-store" }).then((x) => x.json()).catch(() => ({})),
    ]);
    if (a.error) setErr((a.error ? (a.error ? (a.error ? (a.error ? tx(a.error) : a.error) : a.error) : a.error) : a.error)); else setR(a);
    const list = (b.creatives ?? []) as Creative[]; setPics(list);
    return list.map((c) => c.status).join(",") + (a.ideas?.length ?? 0) + (a.status ?? "");
  }, [id]);
  const busyRef = useRef(false); busyRef.current = pics.some((c) => c.status === "making") || r?.status === "gathering";
  const poll = useRef<ReturnType<typeof adaptivePoll> | null>(null);
  useEffect(() => { void load(); poll.current = adaptivePoll(load, { fast: 3000, slow: 30_000, busy: () => busyRef.current }); return () => poll.current?.stop(); }, [load]);
  const run = async (key: string, body: object) => { setBusy(key); setErr(""); try { await engine(body); await load(); poll.current?.kick(); } catch (e) { setErr((e as Error).message); } setBusy(""); };

  if (!r) return <div className="flex flex-col gap-3"><PanelTitle title={t("Research")} />{err ? <LoadFailed what={t("this research")} onRetry={() => { setErr(""); void load(); }} /> : <Skeleton rows={3} />}</div>;
  const ev = r.evidence ?? {}; const ideas = (r.ideas ?? []) as Idea[]; const findings = (r.findings ?? []) as Finding[];
  const approved = ideas.filter((i) => i.status === "approved");
  const quotes = findings.filter((f) => f.quote).slice(0, 4);
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const rivalAds = ((ev.ads?.competitors ?? []) as any[]).flatMap((c) => (c.ads ?? []).slice(0, 2)).slice(0, 4);
  const posts = (ev.reddit ?? []).length; const ads = (ev.ads?.brand ?? []).length + rivalAds.length;
  const cost = price("creatives.ad_image", approved.length * Math.max(1, sizes.length) * versions, 0.01);
  const picsReady = pics.filter((c) => c.status === "made").length;
  const head = !findings.length && writerOn
    ? <Primary busy={busy === "distill"} label={busy === "distill" ? t("Your AI is writing · about a minute") : t("Write 5 ideas with my AI")} disabled={!!busy} onClick={() => void run("distill", { action: "distill", id, ideas: 5 })} />
    : approved.length ? <Primary busy={busy === "make"} label={busy === "make" ? t("Starting…") : tn(approved.length * Math.max(1, sizes.length) * versions, "Make {count} picture", "Make {count} pictures")} price={cost} disabled={!!busy || !sizes.length} title={sizes.length ? undefined : t("Pick a size")} onClick={() => void run("make", { action: "make", ids: approved.map((i) => i.id), sizes, versions })} />
    : undefined;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={r.brand_name || ev.brand?.name || host(r.url ?? "") || t("Research")}
        sub={r.status === "gathering" ? t("Gathering · about 20 seconds") : tn(posts, "{count} buyer post · {ads} live ad{value2} · {value3}{value4}", "{count} buyer posts · {ads} live ad{value2} · {value3}{value4}", { ads, value2: ads === 1 ? "" : "s", value3: ago(r.created_at), value4: r.cost_usd === 0 ? t(" · samples") : "" })}
        right={head} />
      {err && <Warn>{tx(err)}</Warn>}
      {r.status === "gathering" && <p className="flex items-center gap-2 px-1 text-body-2-regular text-text-secondary"><Spin />{t("Reading the site, buyers and live ads…")}</p>}

      {(quotes.length > 0 || posts > 0) && <Group title={t("Buyers' own words")}>
        {(quotes.length ? quotes.map((f) => ({ q: f.quote!, url: f.source_url, src: f.source })) : (ev.reddit ?? []).slice(0, 3).map((p: { title: string; url: string; subreddit: string }) => ({ q: p.title, url: p.url, src: `r/${p.subreddit}` })))
          .map((x: { q: string; url: string | null; src: string | null }, i: number) => <Row key={i} label={`“${x.q}”`} value={x.url ? <a className="text-body-2-regular text-accent-600 hover:underline" href={x.url} target="_blank" rel="noopener noreferrer">{x.src ?? t("Source")}</a> : undefined} />)}
      </Group>}

      {rivalAds.length > 0 && <Group title={t("Competitors' live ads")}>
        <div className="grid grid-cols-2 gap-3 p-1 lg:grid-cols-4">
          {/* eslint-disable-next-line @typescript-eslint/no-explicit-any */}
          {rivalAds.map((a: any, i: number) => (
            <a key={i} href={a.url ?? undefined} target="_blank" rel="noopener noreferrer" className={cx(tile, "hover:shadow-md")}>
              <span className="block aspect-square w-full overflow-hidden rounded-xl bg-background-secondary-default">{a.picture && <Img src={a.picture} className="size-full object-cover" />}</span>
              <span className="truncate px-1 text-body-2-medium text-text-primary">{a.advertiser}</span>
              <span className="line-clamp-2 px-1 text-caption-1-regular text-text-tertiary">{a.headline || a.body?.slice(0, 90)}</span>
            </a>))}
        </div>
      </Group>}

      <Group title={t("What your AI found")}>
        {findings.length ? findings.slice(0, 9).map((f, i) => <Row key={i} label={f.text} sub={tx(KIND[f.kind])} />)
          : !writerOn ? <Row label={t("Your AI isn't connected")} sub={t("It writes the findings and ideas; nothing is written until it is")} value={<Primary label={t("Connect your AI")} variant="secondary" onClick={() => openArtifact("ai")} />} />
          : <Row label={t("Nothing written yet")} sub={t("Your AI reads all of this and writes pains, outcomes, objections and ideas")} />}
      </Group>

      {r.styleGuide && <Group title={t("Style guide · v{value1}", { value1: r.styleGuide.version })}>
        <Row label={<span className="flex items-center gap-1.5">{(r.styleGuide.colors ?? []).map((c: string) => <span key={c} title={c} className="size-6 rounded-md ring-1 ring-separator-border" style={{ background: c }} />)}</span>} sub={[r.styleGuide.fonts?.head, r.styleGuide.fonts?.body].filter(Boolean).join(" / ") || undefined} />
        {(r.styleGuide.imagery || r.styleGuide.voice) && <Row label={[r.styleGuide.imagery && t("Imagery: {value1}", { value1: r.styleGuide.imagery }), r.styleGuide.voice && t("Voice: {value1}", { value1: r.styleGuide.voice })].filter(Boolean).join(" · ")} />}
      </Group>}

      {ideas.length > 0 && <Group title={t("Ideas · {length}", { length: ideas.length })}>
        {ideas.map((i) => (
          <Row key={i.id} label={<span className={i.status === "skipped" ? "text-text-tertiary" : undefined}>{i.headline}</span>}
            sub={[i.hook, i.sub, t("Picture: {value1}", { value1: i.picture_idea }), i.answers && t("Answers “{value1}”", { value1: i.answers }), i.gap && t("Gap: {value1}", { value1: i.gap })].filter(Boolean).join(" · ")}
            value={i.status === "made" ? <span className="text-body-2-regular text-text-secondary">{t("Made")}</span> : <span className="flex gap-1">
              {i.status === "approved" ? <Primary label={t("Approved ✓")} variant="ghost" title={t("Skip it instead")} onClick={() => void run(`s${i.id}`, { action: "decide", ids: [i.id], approve: false })} />
                : <Primary busy={busy === `a${i.id}`} label={t("Approve")} variant="secondary" disabled={!!busy} onClick={() => void run(`a${i.id}`, { action: "decide", ids: [i.id], approve: true })} />}
              {i.status === "proposed" && <Primary busy={busy === `s${i.id}`} label={t("Skip")} variant="ghost" disabled={!!busy} onClick={() => void run(`s${i.id}`, { action: "decide", ids: [i.id], approve: false })} />}
            </span>} />))}
      </Group>}

      {approved.length > 0 && <Group title={t("Sizes")}>
        <div className="flex flex-wrap items-center gap-1 p-1">
          {ENGINE_SIZES.map(([k, l]) => pill(sizes.includes(k), l, () => setSizes(sizes.includes(k) ? sizes.filter((x) => x !== k) : [...sizes, k])))}
          <label className="ms-2 flex items-center gap-2 text-body-2-regular text-text-secondary">{t("Versions")}<select aria-label={t("Versions")} value={versions} onChange={(e) => setVersions(Number(e.target.value))} className={select}>{[1, 2, 3, 4].map((k) => <option key={k} value={k}>{k}</option>)}</select></label>
        </div>
      </Group>}

      {pics.length > 0 && <Group title={t("Pictures · {length}", { length: pics.length })} action={picsReady > 1 ? <Primary busy={busy === "all"} label={t("Approve all {picsReady}", { picsReady })} variant="secondary" disabled={!!busy} onClick={() => void (async () => { setBusy("all"); for (const c of pics.filter((x) => x.status === "made")) await engine({ action: "status", id: c.id, status: "approved" }).catch(() => {}); await load(); setBusy(""); })()} /> : undefined}>
        <div className="grid grid-cols-2 gap-3 p-1 lg:grid-cols-4">
          {pics.map((c) => {
            const spell = c.checks?.spelling;
            return (
              <div key={c.id} className="flex min-w-0 flex-col gap-1.5">
                <span className="flex w-full items-center justify-center overflow-hidden rounded-xl bg-background-secondary-default" style={{ aspectRatio: String(MADE_RATIO[c.size] ?? 1) }}>
                  {c.view ? <Img src={c.view} alt={c.change ?? t("Ad picture")} className="size-full object-cover" /> : c.status === "making" ? <Spin /> : <span className="text-caption-1-regular text-text-tertiary">{t("Didn't make it")}</span>}
                </span>
                <span className="truncate px-0.5 text-caption-1-regular text-text-tertiary" title={(c.error ? (c.error ? (c.error ? (c.error ? tx(c.error) : c.error) : c.error) : c.error) : c.error) ?? undefined}>{c.status === "making" ? t("Making · about a minute") : c.status === "failed" ? (/credit|wallet/i.test(c.error ?? "") ? t("Not enough in your wallet · refunded") : t("Failed · refunded")) : spell?.ok === false ? t("Check “{value1}”", { value1: spell.misspelled?.[0]?.found ?? "a word" }) : sizeLabel(c.size)}</span>
                {c.status === "made" && <Primary busy={busy === `ap${c.id}`} label={t("Approve")} variant="secondary" disabled={!!busy} onClick={() => void run(`ap${c.id}`, { action: "status", id: c.id, status: "approved" })} />}
                {c.status === "approved" && <Primary label={t("Approved ✓")} variant="ghost" title={t("Open Approved")} onClick={() => openArtifact("approved")} />}
              </div>);
          })}
        </div>
      </Group>}
    </div>
  );
}

/* ================================================================ Every size (creative sets) */

const WHERE = ["LinkedIn", msg("Meta ads"), msg("Google ads")];
const CH: Record<string, string[]> = { "LinkedIn": ["li-1x1", "li-1.91"], "Meta ads": ["meta-1x1", "meta-4x5", "meta-9x16"], "Google ads": ["google-1.91", "google-4x5"] };
const ANGLES = [msg("The problem"), msg("The outcome"), msg("Proof"), msg("The offer"), msg("How it works"), msg("Before / after")];

export function LiveSets({ idea }: { idea?: string }) {
  const g = useGtm(); const { openArtifact } = useFrame(); const me = useCredits(); useLiveSets(g);
  const cr = g.creatives; const brand = cr.brand; const made = cr.made ?? [];
  const [title, setTitle] = useState(idea?.slice(0, 60) ?? ""); const [brief, setBrief] = useState(idea ?? ""); const [product, setProduct] = useState("");
  const [where, setWhere] = useState<string[]>(["LinkedIn", "Meta ads"]); const [n, setN] = useState(4); const [angles, setAngles] = useState<string[]>(ANGLES);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const { status: keys } = useGenKeys(); const [payPick, setPayPick] = useState<Pay | null>(null);
  const own = Object.keys(keys?.keys ?? {}) as GenProvider[]; const pick: Pay = payPick && (payPick === "credits" || own.includes(payPick)) ? payPick : keys?.pay ?? "credits";
  const pay: Pay = !walletOn() && pick === "credits" && own.length ? own[0]! : pick;
  const sizes = where.flatMap((w) => CH[w] ?? []); const total = n * sizes.length;
  const each = me?.numbers ? me.prices?.["creatives.ad_image"] : undefined;
  const make = async () => {
    setBusy(true); setErr("");
    const prod = cr.products.find((x) => x.id === product);
    const r = await fetch("/api/ads/set", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      headline: title.trim(), brief: [brief, prod ? t("Product: {value1}{value2}", { value1: prod.name, value2: prod.line ? ` (${prod.line})` : "" }) : ""].filter(Boolean).join(". "), angles: angles.slice(0, n), sizes, pay,
      brand: brand ? { name: brand.logoText, colors: brand.colors, fonts: brand.fonts, tone: brand.tone } : null,
    }) }).then(async (x) => ({ ok: x.ok, j: await x.json().catch(() => ({})) })).catch(() => ({ ok: false, j: {} as Record<string, string> }));
    setBusy(false);
    if (!r.ok) { setErr((r.j.error ? (r.j.error ? (r.j.error ? (r.j.error ? tx(r.j.error) : r.j.error) : r.j.error) : r.j.error) : r.j.error) || t("Couldn't start. Try again.")); return; }
    gtm.makeCampaign(title.trim(), brief, product || undefined, where, { variants: n, angles: angles.slice(0, n), jobs: r.j.jobs });
    setTitle(""); setBrief("");
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Every size")} sub={t("One message in LinkedIn, Meta and Google sizes")}
        right={<span className="flex flex-col items-end gap-1"><Primary busy={!!busy} label={busy ? t("Starting…") : t("Make {total} creatives", { total })} disabled={busy || !title.trim() || !sizes.length} title={!title.trim() ? t("Add a message first") : !sizes.length ? t("Pick where it runs") : undefined} onClick={() => void make()} />
          <span className="text-caption-1-regular text-text-tertiary">{pay === "credits" ? (each !== undefined && total ? t("About {value1}", { value1: cents(each * total) }) : walletOn() ? t("From your wallet") : t("Billed to your own account")) : t("Billed by {value1}", { value1: PROVIDER_NAME[pay] })}{walletOn() && own.length > 0 && <> · <button type="button" className="cursor-pointer underline" onClick={() => setPayPick(pay === "credits" ? own[0]! : "credits")}>{pay === "credits" ? t("Use my {value1}", { value1: PROVIDER_NAME[own[0]!] }) : t("Use the wallet")}</button></>}</span></span>} />
      <div className="flex flex-col gap-2 px-1">
        <input aria-label={t("Message")} value={title} onChange={(e) => setTitle(e.target.value)} placeholder={t("Message")} className={input} />
        <AutoTextarea aria-label={t("Goal, offer, audience")} value={brief} onChange={(e) => setBrief(e.target.value)} placeholder={t("Goal, offer, audience")} className={cx(input, "min-h-16 resize-none")} />
      </div>
      <Group>
        {cr.products.length > 0 && <Row label={t("Product")} value={<select aria-label={t("Product")} value={product} onChange={(e) => setProduct(e.target.value)} className={select}><option value="">{t("Any product")}</option>{cr.products.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>} />}
        <Row label={t("Where it runs")} sub={sizes.map(madeSizeName).join(", ") || t("Pick one or more")} value={<span className="flex flex-wrap justify-end gap-1">{WHERE.map((w) => pill(where.includes(w), w, () => setWhere(where.includes(w) ? where.filter((x) => x !== w) : [...where, w])))}</span>} />
        <Row label={t("Variants")} sub={t("Each leads with its own angle")} value={<select aria-label={t("Variants")} value={n} onChange={(e) => setN(Number(e.target.value))} className={select}>{[2, 3, 4, 5, 6].map((k) => <option key={k} value={k}>{k}</option>)}</select>} />
        {Array.from({ length: n }, (_, i) => (
          <Row key={i} label={t("Angle {value1}", { value1: String.fromCharCode(65 + i) })} value={<input aria-label={t("Angle {value1}", { value1: String.fromCharCode(65 + i) })} value={angles[i] ?? ""} onChange={(e) => setAngles(angles.map((a, j) => (j === i ? e.target.value : a)))} className={cx(select, "w-48 px-3")} />} />
        ))}
      </Group>
      {!brand ? <Grey>{t("No brand saved yet, so these won't have your colors or logo ·")} <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("company:brand")}>{t("Add your brand")}</button></Grey> : !brand.confirmed && <Grey>{t("Uses your brand ·")} <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("company:brand")}>{t("Check it first")}</button></Grey>}
      {err && <Warn>{tx(err)}</Warn>}
      {cr.campaigns.map((c) => {
        const mine = made.filter((m) => m.campaignId === c.id).sort((a, b) => (a.variant ?? 0) - (b.variant ?? 0));
        return (
          <Group key={c.id} title={tx(c.title)} action={c.making ? <span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary"><Spin />{c.jobs ? t("Making · {value1} left", { value1: c.jobs.length }) : t("Making")}</span> : <span className="text-body-2-regular text-text-tertiary">{c.where.join(" · ")}</span>}>
            {(c.failed ?? 0) > 0 && <Grey>{t("{value1} failed{value2}", { value1: c.failed, value2: c.error ? ` · ${c.error}` : "" })}</Grey>}
            {!c.making && !mine.length && <Row label={t("Nothing was made")} value={<Primary label={t("Make it again")} variant="ghost" onClick={() => { setTitle(c.title); setBrief(c.brief); setWhere(c.where); }} />} />}
            {mine.length > 0 && <div className="grid grid-cols-2 gap-3 p-1 lg:grid-cols-4">
              {mine.map((m) => (
                <button key={m.id} type="button" onClick={() => openArtifact(`variants:${m.id}`)} className={cx(tile, "cursor-pointer hover:shadow-md")} title={m.brief}>
                  <span className="flex w-full items-center justify-center overflow-hidden rounded-xl bg-background-secondary-default" style={{ aspectRatio: String(MADE_RATIO[m.size] ?? 1) }}><Img src={fileSrc(m.key)} alt={m.headline} className="size-full object-contain" /></span>
                  <span className="truncate px-1 text-caption-1-regular text-text-tertiary">{String.fromCharCode(65 + (m.variant ?? 0))} · {madeChannel(m.size)} · {madeSizeName(m.size)}{m.state === "approved" ? t(" · Approved") : ""}</span>
                </button>))}
            </div>}
          </Group>);
      })}
    </div>
  );
}

/* ================================================================ Swipe files */

const PLATFORMS = ["LinkedIn", "Meta", msg("Google"), "X", "YouTube", "TikTok", msg("Reddit"), msg("Email"), msg("Web")];
const shotSrc = (i: SwipeItem) => (i.shot ? `/api/swipe/file?k=${encodeURIComponent(i.shot)}` : i.image && /^https?:\/\//.test(i.image) ? i.image : "");
const pasted = (i: SwipeItem) => typeof window !== "undefined" && i.source === "app" && i.url.startsWith(`${window.location.origin}/swipe`);
const whereFrom = (i: SwipeItem) => (pasted(i) ? t("Pasted") : domainOf(i.url));
const shownTags = (i: SwipeItem) => i.tags.filter((t) => !PLATFORMS.includes(t));

export function LiveSwipe() {
  const s = useSwipe();
  const [text, setText] = useState(""); const [type, setType] = useState<SwipeType | "all">("all"); const [platform, setPlatform] = useState("all");
  const [group, setGroup] = useState("all"); const [board, setBoard] = useState("all");
  const [open, setOpen] = useState<string | null>(null); const [removed, setRemoved] = useState<SwipeItem | null>(null);
  const [adding, setAdding] = useState(false);
  const shown = useMemo(() => s.items.filter((i) => (group === "all" || groupOf(i, s.folders) === group) && (board === "all" || i.folder === board || !!i.also?.includes(board))
    && (type === "all" || i.type === type) && (platform === "all" || platformOf(i.url) === platform || (pasted(i) && platform === "Web"))
    && (!text || `${i.title} ${i.text ?? ""} ${i.note ?? ""} ${i.tags.join(" ")} ${i.url}`.toLowerCase().includes(text.toLowerCase()))), [s.items, s.folders, group, board, type, platform, text]);
  const item = s.items.find((i) => i.id === open);
  if (item) return <SwipeOne key={item.id} i={item} onBack={() => setOpen(null)} onRemove={() => { setRemoved(item); swipe.remove(item.id); setOpen(null); }} />;
  const filtered = text || type !== "all" || platform !== "all" || group !== "all" || board !== "all";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Swipe files")} sub={s.loaded ? t("{value1} saved", { value1: s.items.length }) : undefined} right={<Primary label={t("Save a link")} onClick={() => setAdding(true)} />} />
      {adding && <SaveLink onClose={() => setAdding(false)} />}
      <div className="flex flex-wrap items-center gap-2 px-1">
        <label className="flex h-9 min-w-48 flex-1 items-center gap-2 rounded-full bg-background-primary-default px-3 ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-accent-500">
          <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          <input aria-label={t("Search saved items")} placeholder={t("Search")} value={text} onChange={(e) => setText(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-2-regular text-text-primary outline-none" />
        </label>
        <select aria-label={t("What it's for")} value={group} onChange={(e) => setGroup(e.target.value)} className={select}><option value="all">{t("Any use")}</option>{GROUPS.map((x) => <option key={x.id} value={x.id}>{tx(x.label)}</option>)}</select>
        {s.folders.length > 0 && <select aria-label={t("Board")} value={board} onChange={(e) => setBoard(e.target.value)} className={select}><option value="all">{t("Any board")}</option>{s.folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>}
        <select aria-label={t("Type")} value={type} onChange={(e) => setType(e.target.value as SwipeType | "all")} className={select}><option value="all">{t("Any type")}</option>{TYPES.map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select>
        <select aria-label={t("Platform")} value={platform} onChange={(e) => setPlatform(e.target.value)} className={select}><option value="all">{t("Any platform")}</option>{PLATFORMS.map((p) => <option key={p} value={p}>{p}</option>)}</select>
        {filtered && <Primary label={t("Clear")} variant="ghost" onClick={() => { setText(""); setType("all"); setPlatform("all"); setGroup("all"); setBoard("all"); }} />}
      </div>
      {removed && <Done onUndo={() => { swipe.restore(removed); setRemoved(null); }}>{t("Removed “{value1}”", { value1: removed.title })}</Done>}
      {!s.loaded ? <Skeleton rows={3} />
        : s.items.length === 0 ? (
          <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
            <RiBookmarkLine className="size-6 text-foreground-icon-tertiary" aria-hidden />
            <p className="text-body-medium text-text-primary">{t("Nothing saved yet")}</p>
            <Line>{t("Save ads, posts and pages with the Chrome extension, or save a link here.")}</Line>
          </div>)
        : shown.length === 0 ? <Grey>{t("Nothing matches. Try another word or filter.")}</Grey>
        : <div className="columns-2 gap-3 lg:columns-3 [&>*]:mb-3">
          {shown.map((i) => { const src = shotSrc(i); const ratio = i.shotW && i.shotH ? Math.max(0.5, Math.min(2.2, i.shotW / i.shotH)) : undefined; return (
            <button key={i.id} type="button" onClick={() => setOpen(i.id)} className={cx(tile, "w-full cursor-pointer break-inside-avoid hover:shadow-md")} title={i.note || i.title}>
              {src ? <span className="block w-full overflow-hidden rounded-xl bg-background-secondary-default" style={ratio ? { aspectRatio: String(ratio) } : undefined}><Img src={src} className="size-full object-cover" /></span>
                : <span className="line-clamp-6 rounded-xl bg-background-secondary-default p-3 text-body-2-regular whitespace-pre-line text-text-secondary">{i.text || i.title}</span>}
              <span className="line-clamp-2 px-1 text-body-2-medium text-text-primary">{i.title}</span>
              <span className="truncate px-1 text-caption-1-regular text-text-tertiary">{typeLabel(i.type)} · {whereFrom(i)} · {savedAgo(i.at)}</span>
            </button>); })}
        </div>}
      {s.loaded && s.items.length > 0 && <Grey>{t("Save more with the Chrome extension: one click on any ad, post or page.")}</Grey>}
    </div>
  );
}

/** One saved item: the picture, why it works, the next step for what it's for, board, tags, note, remove. */
function SwipeOne({ i, onBack, onRemove }: { i: SwipeItem; onBack: () => void; onRemove: () => void }) {
  const s = useSwipe(); const { openArtifact } = useFrame();
  const [note, setNote] = useState(i.note ?? ""); const [tag, setTag] = useState("");
  const src = shotSrc(i); const g = groupOf(i, s.folders); const why = i.why || whyItWorks(i);
  const setTags = (tags: string[]) => swipe.edit(i.id, { tags: [...new Set(tags.map((t) => t.trim()).filter(Boolean))].slice(0, 10) });
  const post = () => openArtifact(`post:${gtm.startFrom({ title: i.title, from: t("Swipe file: {value1}", { value1: whereFrom(i) }), angle: "remix", pillar: shownTags(i)[0] ?? "idea" }, "text", "profile")}`);
  const ads = () => openArtifact(`make:set:${encodeURIComponent(i.title.slice(0, 300))}`);
  const next = g === "social" || i.type === "post" || i.type === "thread"
    ? { label: t("Write a LinkedIn post like this"), run: post, alt: { label: t("Make ads like this"), run: ads } }
    : { label: t("Make ads like this"), run: ads, alt: { label: t("Write a LinkedIn post like this"), run: post } };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={i.title} sub={t("{value1} · {value2} · saved {value3}", { value1: typeLabel(i.type), value2: whereFrom(i), value3: savedAgo(i.at) })}
        right={<span className="flex flex-wrap gap-2"><Primary label={tx(next.label)} onClick={next.run} /><Primary label={t("Back")} variant="ghost" onClick={onBack} /></span>} />
      {i.video && !src ? <video src={`/api/swipe/file?k=${encodeURIComponent(i.video)}`} controls playsInline preload="metadata" className="w-full rounded-2xl bg-black" />
        : src ? <div className="mx-auto w-full max-w-[560px]"><Img src={src} alt={i.title} className="w-full rounded-2xl" /></div>
        : i.text ? <p className="rounded-2xl bg-background-secondary-default p-4 text-body-regular whitespace-pre-line text-text-primary">{i.text}</p> : null}
      {why && <Grey>{t("Why it works:")} {(why ? (why ? (why ? (why ? tx(why) : why) : why) : why) : why)}</Grey>}
      <Group>
        {!pasted(i) && <Row label={t("Original")} sub={domainOf(i.url)} value={<Primary label={t("Open the original")} variant="ghost" href={i.url} />} />}
        <Row label={t("Also")} value={<Primary label={tx(next.alt.label)} variant="ghost" onClick={next.alt.run} />} />
        <Row label={t("Board")} value={<select aria-label={t("Board")} value={i.folder} onChange={(e) => swipe.move(i.id, e.target.value)} className={select}><option value="">{t("No board")}</option>{s.folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>} />
        <Row label={t("Tags")} value={<span className="flex flex-wrap items-center justify-end gap-1.5">
          {shownTags(i).map((localText) => <button key={localText} type="button" title={t("Remove")} onClick={() => setTags(i.tags.filter((x) => x !== localText))} className="flex min-h-8 cursor-pointer items-center gap-1 rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{localText}<RiCloseLine className="size-3.5 text-text-tertiary" aria-hidden /></button>)}
          <input aria-label={t("Add a tag")} placeholder={t("Add a tag")} value={tag} onChange={(e) => setTag(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && tag.trim()) { setTags([...i.tags, tag.slice(0, 40)]); setTag(""); } }} className={cx(select, "w-32 px-3")} />
        </span>} />
      </Group>
      <label className="flex flex-col gap-1.5 px-1">
        <span className="text-body-2-medium text-text-secondary">{t("Note")}</span>
        <AutoTextarea aria-label={t("Note")} value={note} placeholder={t("Why you saved it")} onChange={(e) => setNote(e.target.value)} onBlur={() => swipe.edit(i.id, { note: note.trim() })} className={cx(input, "min-h-16 resize-none")} />
      </label>
      <div className="px-1"><Primary label={t("Remove from swipe files")} variant="ghost" onClick={onRemove} /></div>
    </div>
  );
}

/** Save a link: the same save as the extension, so it's tagged for you. */
function SaveLink({ onClose }: { onClose: () => void }) {
  const s = useSwipe();
  const [url, setUrl] = useState(""); const [folder, setFolder] = useState(""); const [note, setNote] = useState("");
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const save = async () => {
    let u = url.trim(); if (!u || busy) return; if (!/^https?:\/\//.test(u)) u = `https://${u}`;
    try { new URL(u); } catch { setErr(t("That doesn't look like a link")); return; }
    setBusy(true);
    const body = new FormData();
    body.set("meta", JSON.stringify({ url: u, title: domainOf(u), type: guessType(u), folder, note: note.trim(), source: "app" }));
    const r = await fetch("/api/swipe/save", { method: "POST", body }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    if (!r?.ok) { setErr(tx(j.error ?? t("Couldn't save that link"))); setBusy(false); return; }
    await swipe.pull(); onClose();
  };
  return (
    <Group title={t("Save a link")} action={<span className="flex gap-1"><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save link")} disabled={!url.trim() || busy} onClick={() => void save()} /><Primary label={t("Cancel")} variant="ghost" onClick={onClose} /></span>}>
      <div className="flex flex-col gap-2 p-1">
        <input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Link")} autoFocus placeholder="https://…" value={url} onChange={(e) => { setUrl(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && void save()} className={input} />
        <div className="flex flex-wrap gap-2">
          <select aria-label={t("Board")} value={folder} onChange={(e) => setFolder(e.target.value)} className={select}><option value="">{t("No board")}</option>{s.folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>
          <input aria-label={t("Note")} placeholder={t("Why you saved it")} value={note} onChange={(e) => setNote(e.target.value)} className={cx(select, "min-w-48 flex-1 px-3")} />
        </div>
        {err && <Warn>{tx(err)}</Warn>}
      </div>
    </Group>
  );
}

