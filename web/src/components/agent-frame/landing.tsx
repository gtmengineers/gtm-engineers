"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Landing pages, from any agent. The frame's own panels:
//   landing                 every page as a picture (rendered from the page model, lib/lp-gallery baseInput)
//   landing:new             describe it, or pick one of the real B2B pages (lib/lp-examples), Preview / Use this
//   landing:<lp_id>[:tab]   one page: Edit · Companies · Preview as · Compare · Ads · Results, each its own link
// The page's tabs show the finished screens from the previous version whole (OldScreen); the list and the gallery are
// drawn here in the new look. Same API as before: /api/abm/lp/pages.
import { priceText } from "@/lib/job-price";
import { RiAddLine, RiArrowLeftSLine, RiCloseLine, RiLayoutLine, RiLoader4Line, RiSendPlane2Line } from "@remixicon/react";
import { useEffect, useMemo, useState } from "react";
import { addLibraryItems, EmptyState, Status, useFrame } from "@/components/agent-ui/kit";
import { registerLanding } from "@/components/agent-ui/kit/frame";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dialog } from "@/components/agent-ui/kit/a11y";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { LpCanvas } from "@/components/lp-pages/paint";
import { PagePicture } from "@/components/page-picture";
import { EXAMPLES, TYPES, type Example } from "@/lib/lp-examples";
import { baseInput, baseOfType, templateForBrief } from "@/lib/lp-gallery";
import type { LpPage } from "@/lib/lp";
import type { Brand } from "@/lib/lp-render";
import { OldScreen } from "./old-screen";
import { useList, useView } from "@/lib/data/hooks";
import { Logo } from "@/components/agent-ui/kit/logo";
import { cellText } from "@/components/agent-ui/kit/table/types";
import type { TablePage } from "@/contracts/shape";
import { Primary } from "./ui";
import { Needs247, useDesktop } from "./always-on";

type Item = Omit<LpPage, "versions"> & { versions?: Record<string, number>; audiences?: { id: string; name: string }[]; sample?: boolean };
type ListView = { pages: Item[]; brand: Brand; views: Record<string, number> };

async function api<T>(path: string, body?: object): Promise<T> {
  const r = await fetch(path, body ? { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) } : { cache: "no-store" });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw Object.assign(new Error(j.error ?? t("Didn't work ({value1})", { value1: r.status })), { status: r.status });
  return j as T;
}
function useLoad<T>(path: string) {
  const [v, setV] = useState<T | null>(null); const [err, setErr] = useState("");
  const load = () => { setErr(""); api<T>(path).then(setV).catch((e: Error) => setErr(e.message)); };
  useEffect(load, [path]); // eslint-disable-line react-hooks/exhaustive-deps
  return { v, err, load };
}
const ago = (iso?: string) => { if (!iso) return ""; const d = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000); return d <= 0 ? t("today") : d === 1 ? t("yesterday") : d < 30 ? tn(d, "{count} day ago", "{count} days ago") : new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }); };
const chip = "inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium whitespace-nowrap max-lg:h-11";
const chipOn = (on: boolean) => (on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");

/* ------------------------------------------------------------------ every page */

export function LandingPages() {
  const { openArtifact } = useFrame();
  const { v, err, load } = useLoad<ListView>("/api/abm/lp/pages");
  const [f, setF] = useState<"" | "live" | "draft">("");
  const { desktop } = useDesktop();
  const all = useMemo(() => (v?.pages ?? []).filter((p) => !p.sample), [v]);
  const n = (k: typeof f) => all.filter((p) => !k || (k === "live" ? p.status === "live" : p.status !== "live")).length;
  const pages = all.filter((p) => !f || (f === "live" ? p.status === "live" : p.status !== "live"));
  if (!v) return err ? <EmptyState icon={RiLayoutLine} title={t("Couldn't load your pages")} hint={err} action={<Primary label={t("Try again")} variant="secondary" onClick={load} />} /> : <Loading />;
  // No pages yet: the way to make one is the screen itself (describe it, or a real page), not an empty box.
  // The desktop app: pages on your own domain need the app reachable all day, so we set that up on a call.
  const domain = desktop ? <Needs247 title={t("On your own domain")} /> : null;
  if (!all.length) return <div className="flex flex-col gap-3"><div><h2 className="text-title-3-medium text-text-primary">{t("Make your first landing page")}</h2><p className="text-body-2-regular text-text-tertiary">{t("For ads, ABM and campaigns · a version per audience, a page per company")}</p></div><LandingNew embedded />{domain}</div>;
  return (
    <div className="@container flex flex-col gap-4" data-landing-list>
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-0 flex-1"><h2 className="text-title-3-medium text-text-primary">{t("Landing pages")}</h2><p className="text-body-2-regular text-text-tertiary">{t("For ads, ABM and campaigns · a version per audience, a page per company")}</p></div>
        <Primary label={t("New page")} onClick={() => openArtifact("landing:new", { expand: true })} />
      </div>
      {all.length > 0 && <div role="group" aria-label={t("Filter")} className="flex gap-1">{([["", msg("All")], ["live", msg("Live")], ["draft", msg("Draft")]] as const).map(([k, l]) => <button key={k} type="button" aria-pressed={f === k} onClick={() => setF(k)} className={cx(chip, chipOn(f === k))}>{tx(l)}<span className="text-text-tertiary tabular-nums">{n(k)}</span></button>)}</div>}
      <div className="grid grid-cols-1 gap-4 @md:grid-cols-2 @3xl:grid-cols-3">
        <button type="button" onClick={() => openArtifact("landing:new", { expand: true })} className="flex aspect-[4/3] cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl border-2 border-dashed border-border-button-default text-text-secondary hover:bg-background-secondary-default hover:text-text-primary">
          <RiAddLine className="size-6" aria-hidden /><span className="text-body-medium">{t("New page")}</span><span className="text-body-2-regular text-text-tertiary">{t("Describe it, or start from {value1} real pages", { value1: EXAMPLES.length })}</span>
        </button>
        {pages.map((p) => <PageCard key={p.id} p={p} brand={v.brand} views={v.views[p.id] ?? 0} onOpen={() => openArtifact(`landing:${p.id}`, { expand: true })} />)}
      </div>
      {domain}
    </div>
  );
}

function PageCard({ p, brand, views, onOpen }: { p: Item; brand: Brand; views: number; onOpen: () => void }) {
  const input = useMemo(() => (p.site || !p.sections?.length ? null : baseInput({ ...p, versions: [] } as unknown as LpPage, brand)), [p, brand]);
  const companies = Object.values(p.versions ?? {}).reduce((a, b) => a + b, 0);
  return (
    <button type="button" onClick={onOpen} className="group flex cursor-pointer flex-col gap-2 rounded-2xl p-1.5 text-start hover:bg-background-secondary-default">
      <span className="relative block aspect-[4/3] overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5">
        {input ? <LpCanvas input={input} lazy className="absolute inset-0" label={p.name} /> : <span className="flex size-full items-center justify-center text-body-2-regular text-text-tertiary">{p.site ? t("A page on your site") : t("No sections yet")}</span>}
      </span>
      <span className="flex items-center gap-2 px-1"><span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{p.name || p.slug}</span><Status size="sm" tone={p.status === "live" ? "good" : "neutral"}>{p.status === "live" ? t("Live") : t("Draft")}</Status></span>
      <span className="px-1 text-body-2-regular text-text-tertiary">{[p.audiences?.length ? tn(p.audiences.length + 1, "{count} version", "{count} versions") : "", companies ? tn(companies, "{count} company page", "{count} company pages") : "", views ? tn(views, "{count} view", "{count} views") : "", p.updatedAt ? t("edited {when}", { when: ago(p.updatedAt) }) : ""].filter(Boolean).join(" · ")}</span>
    </button>
  );
}

/* ------------------------------------------------------------------ a new page */

const WAYS = [
  { k: "brief", label: msg("Describe it"), hint: msg("A page for… (who it's for, the offer, the button)") },
  { k: "link", label: msg("From a page you like"), hint: msg("https://… (we copy its structure, never its words)") },
  { k: "ad", label: msg("From an ad"), hint: msg("Paste the ad's headline and offer"), prefix: msg("A page for this ad: ") },
  { k: "campaign", label: msg("From a campaign"), hint: msg("The campaign, its audience and the offer"), prefix: msg("A campaign page: ") },
] as const;

export function LandingNew({ embedded }: { embedded?: boolean } = {}) {
  const { openArtifact } = useFrame();
  const [way, setWay] = useState<(typeof WAYS)[number]["k"]>("brief");
  const [text, setText] = useState("");
  const [type, setType] = useState("");
  const [busy, setBusy] = useState("");
  const [look, setLook] = useState<Example | null>(null);
  const shown = useMemo(() => EXAMPLES.filter((x) => !type || x.type === type), [type]);
  useEffect(() => { try { const u = sessionStorage.getItem(LIKE_KEY); if (u) { sessionStorage.removeItem(LIKE_KEY); setWay("link"); setText(u); } } catch { /* private window */ } }, []);
  const count = (t: string) => EXAMPLES.filter((x) => x.type === t).length;
  const w = WAYS.find((x) => x.k === way)!;
  const ready = way === "link" ? /^https?:\/\/\S+\.\S+/.test(text.trim()) : text.trim().length >= 10;

  const made = (p: { id: string }) => { setBusy(""); openArtifact(`landing:${p.id}`, { expand: true }); };
  const fail = (e: Error) => { setBusy(""); toast(t("Couldn't make the page"), { description: e.message, status: "error" }); };
  /** A real page: that type's layout in your brand (the look, never its words), then the editor. No paid call. */
  const use = (x: Example) => {
    setBusy(x.id); const translationValue = TYPES.find((y) => y.key === x.type);
    void api<{ page: { id: string } }>("/api/abm/lp/pages", { from: "template", template: translationValue?.base ?? "demo", name: `${translationValue?.label ?? t("Page")} · like ${x.company}` }).then((r) => made(r.page)).catch(fail);
  };
  /** Describe it or a link: the layout the brief needs; your own AI writes the words in the editor. */
  const start = () => {
    const translationValue = text.trim(); setBusy("send");
    const body = way === "link" ? { from: "link", url: translationValue, template: type ? baseOfType(type) : undefined }
      : { from: "brief", brief: `${"prefix" in w ? w.prefix : ""}${translationValue}`, template: type ? baseOfType(type) : templateForBrief(translationValue), name: translationValue.slice(0, 60), write: false };
    void api<{ page: { id: string } }>("/api/abm/lp/pages", body).then(async (r) => {
      if (way !== "link") await api(`/api/abm/lp/pages/${r.page.id}/brief`, {}).catch(() => toast(t("Your AI writes the words once it's connected"), { description: t("The page is made; open it to edit.") }));
      made(r.page);
    }).catch(fail);
  };

  return (
    <div className="@container flex flex-col gap-4" data-landing-new>
      {!embedded && <button type="button" onClick={() => openArtifact("landing")} className="flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-body-medium text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Landing pages")}</button>}
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
        <div role="group" aria-label={t("How to start")} className="flex flex-wrap gap-1">{WAYS.map((x) => <button key={x.k} type="button" aria-pressed={way === x.k} onClick={() => setWay(x.k)} className={cx(chip, chipOn(way === x.k))}>{tx(x.label)}</button>)}</div>
        <div className="flex items-end gap-2 rounded-xl bg-background-primary-default p-2 ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring">
          <textarea aria-label={tx(w.label)} rows={way === "link" ? 1 : 2} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && ready) start(); }} placeholder={tx(w.hint ?? "")}
            className="min-h-10 flex-1 resize-none bg-transparent px-1 py-2 text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
          <button type="button" aria-label={t("Make the page")} data-hint={msg("Make the page (⌘ Enter)")} disabled={!ready || !!busy} onClick={start} className="flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full bg-accent-500 text-white disabled:cursor-default disabled:bg-background-secondary-hover disabled:text-text-tertiary">
            {busy === "send" ? <RiLoader4Line className="size-5 animate-spin motion-reduce:animate-none" aria-hidden /> : <RiSendPlane2Line className="size-5" aria-hidden />}
          </button>
        </div>
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Free to make · your AI writes the words · nothing goes live until you publish")}</p>
      </div>

      <div className="flex flex-col gap-1">
        <h3 className="text-body-medium text-text-primary">{t("Or start from a real page")}</h3>
        <p className="text-body-2-regular text-text-tertiary">{t("{value1} B2B landing pages · you get the look, the words are yours", { value1: EXAMPLES.length })}</p>
      </div>
      <div role="group" aria-label={t("Page type")} className="flex flex-wrap gap-1">
        <button type="button" aria-pressed={!type} onClick={() => setType("")} className={cx(chip, chipOn(!type))}>{t("All")}<span className="text-text-tertiary tabular-nums">{EXAMPLES.length}</span></button>
        {TYPES.filter((t) => count(t.key)).map((t) => <button key={t.key} type="button" aria-pressed={type === t.key} title={tx(t.hint ?? "")} onClick={() => setType(t.key)} className={cx(chip, chipOn(type === t.key))}>{tx(t.label)}<span className="text-text-tertiary tabular-nums">{count(t.key)}</span></button>)}
      </div>
      <div className="grid grid-cols-2 gap-3 @3xl:grid-cols-3 @5xl:grid-cols-4">
        {shown.map((x) => (
          <figure key={x.id} className="group relative flex flex-col gap-1.5">
            <button type="button" onClick={() => setLook(x)} className="block aspect-[3/4] cursor-zoom-in overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5">
              <PagePicture src={x.img} alt={`${x.company}: ${x.title}`} loading="lazy" className="w-full object-cover object-top transition-transform duration-300 group-hover:scale-[1.02] motion-reduce:transition-none" />
            </button>
            <figcaption className="flex items-center gap-2 px-0.5"><span className="min-w-0 flex-1 truncate text-body-2-medium text-text-primary">{x.company}</span><span className="shrink-0 text-caption-1-regular text-text-tertiary">{TYPES.find((t) => t.key === x.type)?.label}</span></figcaption>
            <span className="absolute inset-x-2 top-2 flex gap-1.5 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100 [@media(hover:none)]:opacity-100">
              <button type="button" onClick={() => setLook(x)} className="h-8 cursor-pointer rounded-full bg-background-primary-default/95 px-3 text-body-2-medium text-text-primary shadow-sm ring-1 ring-border-button-default">{t("Preview")}</button>
              <button type="button" disabled={!!busy} onClick={() => use(x)} className="h-8 cursor-pointer rounded-full bg-accent-500 px-3 text-body-2-medium text-white shadow-sm disabled:opacity-60">{busy === x.id ? t("Making…") : t("Use this")}</button>
            </span>
          </figure>
        ))}
      </div>
      {look && <LookPreview x={look} busy={busy === look.id} onClose={() => setLook(null)} onUse={() => use(look)} onMore={() => { setType(look.type); setLook(null); }} />}
    </div>
  );
}

/** One reference page large: scroll it, see it live, more of its kind, or use it. */
function LookPreview({ x, busy, onClose, onUse, onMore }: { x: Example; busy: boolean; onClose: () => void; onUse: () => void; onMore: () => void }) {
  return (
    <Dialog label={t("{value1} page", { value1: x.company })} onClose={onClose} overlayClassName="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" className="flex max-h-full w-full max-w-[900px] flex-col overflow-hidden rounded-2xl bg-background-primary-default shadow-xl">
        <div className="flex flex-wrap items-center gap-2 border-b border-separator-border px-4 py-3">
          <span className="min-w-0 flex-1"><span className="block truncate text-body-medium text-text-primary">{x.company} · {TYPES.find((t) => t.key === x.type)?.label}</span><span className="block truncate text-body-2-regular text-text-tertiary">{x.title}</span></span>
          {x.url && <Primary label={t("See it live")} variant="ghost" href={x.url} />}
          <Primary label={t("More like this")} variant="secondary" onClick={onMore} />
          <Primary label={t("Use this")} busy={busy} disabled={busy} onClick={onUse} />
          <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-text-secondary hover:bg-background-secondary-hover"><RiCloseLine className="size-5" aria-hidden /></button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto bg-background-secondary-default"><PagePicture src={x.img} alt={`${x.company}: ${x.title}`} className="w-full" /></div>
    </Dialog>
  );
}


/* ------------------------------------------------------------------ pages you like (Library › Pages) */

type Look = { at: string; key: string };
type CompPages = { domains: string[]; due: number; pages: { url: string; domain: string; running: number; offers: string[]; shots: { now: Look; before: Look | null; changedAt: string | null } | null }[] };
const shotSrc = (k: string) => `/api/competitors/research/shot?k=${encodeURIComponent(k)}`;
const LIKE_KEY = "landing-from";

/** The pages competitors' ads send people to, as pictures: see each one, open it, or make a page like it. */
export function CompetitorPages() {
  const { openArtifact } = useFrame();
  const { v, err, load } = useLoad<CompPages>("/api/competitors/research?view=pages");
  const [busy, setBusy] = useState(""); const [big, setBig] = useState<string | null>(null);
  if (!v) return err ? <EmptyState icon={RiLayoutLine} title={t("Couldn't load the pages")} hint={err} action={<Primary label={t("Try again")} variant="secondary" onClick={load} />} /> : <Loading />;
  if (!v.domains.length) return <EmptyState icon={RiLayoutLine} title={t("No competitors yet")} hint={t("Add competitors in Company › Competitors; the pages their ads send people to show here.")} action={<Primary label={t("Add competitors")} variant="secondary" onClick={() => openArtifact("company:competitors")} />} />;
  if (!v.pages.length) return <EmptyState icon={RiLayoutLine} title={t("No landing pages found yet")} hint={t("Their Meta and LinkedIn ads give the page they send people to; they show here once their ads are read.")} />;
  const shoot = (urls?: string[]) => { setBusy(urls?.[0] ?? "all"); void api<{ looked?: number }>("/api/competitors/research", { action: "shoot_pages", urls }).then((r) => { toast(r.looked ? tn(r.looked, "{count} screenshot taken", "{count} screenshots taken") : t("Every page was looked at in the last 6 days")); load(); }).catch((e: Error) => toast(t("Couldn't take screenshots"), { description: e.message, status: "error" })).finally(() => setBusy("")); };
  const like = (url: string) => { try { sessionStorage.setItem(LIKE_KEY, url); } catch { /* private window */ } openArtifact("landing:new", { expand: true }); };
  const due = v.pages.filter((p) => !p.shots).length;
  return (
    <div className="@container flex flex-col gap-3" data-competitor-pages>
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-body-2-regular text-text-tertiary">{t("{value1} pages their ads send people to · {value2} competitors", { value1: v.pages.length, value2: v.domains.length })}</p>
        {due > 0 && <Primary label={tn(due, "Take {count} screenshot", "Take {count} screenshots")} busy={busy === "all"} price={priceText(due * 0.002)} variant="secondary" disabled={!!busy} onClick={() => shoot()} />}
      </div>
      <div className="grid grid-cols-1 gap-4 @md:grid-cols-2 @3xl:grid-cols-3">
        {v.pages.map((p) => (
          <figure key={p.url} className="flex flex-col gap-2 rounded-2xl p-1.5 hover:bg-background-secondary-default">
            <button type="button" disabled={!p.shots} onClick={() => setBig(p.shots ? shotSrc(p.shots.now.key) : null)} className="block aspect-[4/3] overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5 enabled:cursor-zoom-in">
              {/* eslint-disable-next-line @next/next/no-img-element */}
              {p.shots ? <img src={shotSrc(p.shots.now.key)} alt={`${p.domain}: ${p.url}`} loading="lazy" className="w-full object-cover object-top" />
                : <span className="flex size-full flex-col items-center justify-center gap-2 p-4 text-center text-body-2-regular text-text-tertiary">{t("No picture yet")}<Primary label={t("Take a screenshot")} busy={busy === p.url} price="under 1¢" variant="secondary" disabled={!!busy} onClick={() => shoot([p.url])} /></span>}
            </button>
            <figcaption className="flex flex-col gap-0.5 px-1">
              <span className="truncate text-body-medium text-text-primary">{p.url.replace(/^https?:\/\/(www\.)?/, "")}</span>
              <span className="text-body-2-regular text-text-tertiary">{[p.domain, p.running ? tn(p.running, "{count} ad running", "{count} ads running") : "", p.offers.join(", "), p.shots?.changedAt ? t("changed {when}", { when: ago(p.shots.changedAt) }) : ""].filter(Boolean).join(" · ")}</span>
            </figcaption>
            <span className="flex flex-wrap gap-1 px-1"><Primary label={t("Make a page like this")} variant="secondary" onClick={() => like(p.url)} /><Primary label={t("Open page")} variant="ghost" href={p.url} /></span>
          </figure>
        ))}
      </div>
      {big && <Dialog label={t("Page picture")} onClose={() => setBig(null)} overlayClassName="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" className="max-h-full w-full max-w-[900px] overflow-y-auto overscroll-contain rounded-2xl bg-background-primary-default">{/* eslint-disable-next-line @next/next/no-img-element */}<img src={big} alt="" className="w-full" /></Dialog>}
    </div>
  );
}


/* ------------------------------------------------------------------ Library › Pages, as pictures */

/** Your site's pages (from the Content Score audit): one card each, a look inside, Open live and Make a page like this.
 *  No fake thumbnails: most sites refuse to be drawn inside another page, so the card is the site's logo and the path. */
function SitePages() {
  const { openArtifact } = useFrame();
  const q = useList("search.audit");
  const host = (useView("frame.session").data?.summary.company.site ?? "").replace(/^https?:\/\//, "").replace(/\/.*$/, "");
  const [look, setLook] = useState<string | null>(null);
  const page = q.data as unknown as TablePage | undefined;
  if (!page?.rows?.length) return null;
  const cols = page.summary.columns;
  const urlCol = cols.find((c) => c.kind === "url") ?? cols[0]!;
  const rest = cols.filter((c) => c.id !== urlCol.id).slice(0, 2);
  const site = (u: string) => (/^https?:/.test(u) ? u : `https://${host || "example.com"}${u.startsWith("/") ? "" : "/"}${u}`);
  const rows = page.rows.filter((r) => !r.archived).map((r) => ({ r, url: cellText(r.cells[urlCol.id]) })).filter((x) => x.url);
  const like = (u: string) => { try { sessionStorage.setItem(LIKE_KEY, site(u)); } catch { /* private window */ } openArtifact("landing:new", { expand: true }); };
  return (
    <section className="flex flex-col gap-2" data-site-pages>
      <h3 className="text-body-medium text-text-primary">{t("Your site's pages")} <span className="text-text-tertiary tabular-nums">{rows.length}</span></h3>
      <div className="grid grid-cols-1 gap-3 @md:grid-cols-2 @3xl:grid-cols-3">
        {rows.slice(0, 60).map(({ r, url }) => (
          <figure key={r.id} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            <button type="button" onClick={() => setLook(site(url))} className="flex min-w-0 cursor-pointer items-center gap-2 text-start">
              {host && <Logo name={host} domain={host} size={28} className="shrink-0 rounded-md" />}
              <span className="flex min-w-0 flex-col"><span className="truncate text-body-medium text-text-primary">{site(url).replace(/^https?:\/\/[^/]+/, "") || "/"}</span><span className="truncate text-body-2-regular text-text-tertiary">{rest.map((c) => (cellText(r.cells[c.id]) ? `${c.label} ${cellText(r.cells[c.id])}` : "")).filter(Boolean).join(" · ")}</span></span>
            </button>
            <span className="flex flex-wrap gap-1"><Primary label={t("Preview")} variant="secondary" compact onClick={() => setLook(site(url))} /><Primary label={t("Make a page like this")} variant="ghost" compact onClick={() => like(url)} /><Primary label={t("Open live")} variant="ghost" compact href={site(url)} /></span>
          </figure>
        ))}
      </div>
      {look && <LiveLook url={look} onClose={() => setLook(null)} onLike={() => { like(look); setLook(null); }} />}
    </section>
  );
}

/** A page large, live. Sites that refuse to show inside another page still have Open live. */
function LiveLook({ url, onClose, onLike }: { url: string; onClose: () => void; onLike: () => void }) {
  return (
    <Dialog label={url} onClose={onClose} overlayClassName="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" className="flex h-full max-h-[900px] w-full max-w-[1100px] flex-col overflow-hidden rounded-2xl bg-background-primary-default shadow-xl">
        <div className="flex flex-wrap items-center gap-2 border-b border-separator-border px-4 py-3">
          <span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{url.replace(/^https?:\/\/(www\.)?/, "")}</span>
          <Primary label={t("Open live")} variant="ghost" href={url} />
          <Primary label={t("Make a page like this")} onClick={onLike} />
          <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-text-secondary hover:bg-background-secondary-hover"><RiCloseLine className="size-5" aria-hidden /></button>
        </div>
        <div className="relative min-h-0 flex-1 bg-background-secondary-default">
          <p className="absolute inset-x-0 top-1/2 -translate-y-1/2 px-6 text-center text-body-2-regular text-text-tertiary">{t("Some sites won't show inside another page. Open live shows it in a new tab.")}</p>
          <iframe src={url} title={url} sandbox="allow-scripts allow-same-origin" className="relative size-full bg-transparent" />
        </div>
    </Dialog>
  );
}

/** Library › Pages: every page as a picture, yours and your competitors', each one a click from a page like it. */
export function PagesTab() {
  const { openArtifact } = useFrame();
  return (
    <div className="@container flex flex-col gap-6" data-pages-tab>
      <section className="flex flex-col gap-2">
        <div className="flex items-center gap-2"><h3 className="min-w-0 flex-1 text-body-medium text-text-primary">{t("Your landing pages")}</h3><Primary label={t("New page")} variant="secondary" compact onClick={() => openArtifact("landing:new", { expand: true })} /></div>
        <MiniLanding />
      </section>
      <section className="flex flex-col gap-2"><h3 className="text-body-medium text-text-primary">{t("Competitors' landing pages")}</h3><CompetitorPages /></section>
      <SitePages />
    </div>
  );
}

/** Your landing pages as pictures, no header (Library › Pages). */
function MiniLanding() {
  const { openArtifact } = useFrame();
  const { v } = useLoad<ListView>("/api/abm/lp/pages");
  if (!v) return <Loading />;
  const pages = v.pages.filter((p) => !p.sample);
  if (!pages.length) return <button type="button" onClick={() => openArtifact("landing:new", { expand: true })} className="flex h-28 cursor-pointer flex-col items-center justify-center gap-1 rounded-2xl border-2 border-dashed border-border-button-default text-body-medium text-text-secondary hover:bg-background-secondary-default"><RiAddLine className="size-5" aria-hidden />{t("Make your first landing page")}<span className="text-body-2-regular text-text-tertiary">{t("Describe it, or start from {value1} real pages", { value1: EXAMPLES.length })}</span></button>;
  return <div className="grid grid-cols-1 gap-4 @md:grid-cols-2 @3xl:grid-cols-3">{pages.map((p) => <PageCard key={p.id} p={p} brand={v.brand} views={v.views[p.id] ?? 0} onOpen={() => openArtifact(`landing:${p.id}`, { expand: true })} />)}</div>;
}

/* ------------------------------------------------------------------ one page */

const TABS = [["edit", msg("Edit"), ""], ["companies", msg("Companies"), "/companies"], ["preview", msg("Preview as"), "/preview"], ["compare", msg("Compare"), "/compare"], ["ads", msg("Ads"), "/ads"], ["results", msg("Results"), "/results"]] as const; // calm-ok: the six tabs the owner approved for a page, each with its own link

/** One page: the editor and its screens whole, at full width. Their own header carries the page's links (Company
 *  pages, Ads → pages, Results, Preview, Compare), so there's one row of them, not two. landing:<id>:<tab> opens a screen directly. */
export function LandingPage({ id, tab }: { id: string; tab?: string }) {
  const { openArtifact } = useFrame();
  // The embedded screen's own "‹ Landing pages" / "New page" links open the frame's panels (components/shell.tsx).
  useEffect(() => { const on = (e: MessageEvent) => { if (e.origin === window.location.origin && e.data?.gtm === "open" && /^landing(:new)?$/.test(e.data.id)) openArtifact(e.data.id); }; window.addEventListener("message", on); return () => window.removeEventListener("message", on); }, [openArtifact]);
  const sub = TABS.find((t) => t[0] === tab)?.[2] ?? "";
  return <div className="h-full min-h-0" data-landing-page><OldScreen path={`/pages/${id}${sub}`} title={t("Landing page")} fill /></div>;
}

function Loading() {
  return <div className="grid grid-cols-1 gap-4 @md:grid-cols-2 @3xl:grid-cols-3">{[0, 1, 2].map((i) => <span key={i} className="aspect-[4/3] animate-pulse rounded-2xl bg-background-secondary-default motion-reduce:animate-none" />)}</div>;
}

registerLanding({ LandingPages, LandingNew, LandingPage, PagesTab });
addLibraryItems([{ id: "comp-pages", kind: msg("Pages"), name: msg("Competitors' landing pages"), by: msg("Search & AI answers"), updated: "", view: () => <CompetitorPages /> }]);
