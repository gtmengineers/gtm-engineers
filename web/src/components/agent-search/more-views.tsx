"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// Setup, Competitors, Bring in an article, New content and Repurpose as artifacts. The same store actions as
// the current screens; where a current part is already complete (publishing setup, reading an article, the repurpose
// formats) it's reused as is inside the panel.
import { AddMoneyButton } from "./add-money";
import { DataTools } from "./data-tools";
import { useRunSources } from "./run-sources";
import { demoCompetitorSources } from "@/lib/search-sources";
import { stopReason } from "@/lib/store/stops";
import { useMemo, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Select, SelectItem } from "@/components/agent-ui/base/select/select";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { PanelSection, Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { RepurposePieces } from "./repurpose-view";
import { YourArticle, type Found } from "./import-article";
import { PublishSetup } from "./publish-setup";
import { flowPage } from "./flows";
import { useSearchSchedules } from "./schedules";
import { describeCadence } from "./support";
import { cents } from "@/lib/money";
import { PACE } from "./page-model";
import { shapeImport } from "@/lib/import-article";
import { isLive } from "@/lib/mode";
import { competitorMarket } from "@/lib/site-read";
import { COUNTRY_NAMES } from "@/lib/countries";
import { scoreOwnKeyword } from "@/lib/search-kit";
import { useStore } from "@/lib/store";
import { useSite } from "./site";
import { act } from "./workspace";
import { BRIEF_HOVER, BRIEF_PRICE, num, plural, titleOf } from "./model";
import { SiteLogo, BrandMark, aiNameOf } from "./logos";
import { useAI } from "@/lib/ai-connections";
import { RiMore2Fill } from "@remixicon/react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { Figure, PanelTitle, Primary, usePrice } from "./ui";

import { live } from "./live";
import { tidyPrice } from "@/lib/job-price";
const field = "h-11 w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10";
const LANGUAGES = [msg("English"), msg("German"), msg("French"), msg("Dutch"), msg("Spanish")];

/* ================================================================ setup */

export function SetupView() {
  const s = useStore(); const { openArtifact } = useFrame();
  const aiName = aiNameOf(useAI().view?.writer) || (!isLive() && s.connections.claude ? "Claude" : "");
  const country = s.context?.country ?? "United States";
  const site = useSite();
  const countries = [...new Set([country, ...COUNTRY_NAMES])];
  return (
    <>
      <PanelTitle title={t("Set up Search")} sub={t("Six things. Anything here can change later.")} />
      <PanelSection title={t("Your site and market")}>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-2">
          <Figure label={t("Your site")} value={<a className="inline-flex items-center gap-1.5 text-accent-600 hover:underline" href="/agent?open=company:brand" title={t("What we read from your site: Company › Brand")}>{site && <SiteLogo domain={site} size={16} />}{site || t("Not set")}</a>} />
          <div className="flex min-h-11 items-center gap-3">
            <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Country to rank in")}{s.context?.countryGuessed && <> · {t("our guess")} <button type="button" className="cursor-pointer text-accent-600 hover:underline" onClick={() => act.setMarket(country, s.context?.language)}>{t("That's right")}</button></>}</span>
            <Select aria-label={t("Country to rank in")} size="sm" selectedKey={country} onSelectionChange={(k) => act.setMarket(String(k), s.context?.language)} className="max-w-[190px]" popoverClassName="min-w-52">
              {countries.map((c) => <SelectItem key={c} id={c}>{c}</SelectItem>)}
            </Select>
          </div>
          <div className="flex min-h-11 items-center gap-3">
            <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Competitors are read in")}</span>
            <Select aria-label={t("Competitors are read in")} size="sm" placeholder={t("Pick a country")} selectedKey={competitorMarket(s.context) ?? null} onSelectionChange={(k) => act.setCompetitorMarket(String(k))} className="max-w-[190px]" popoverClassName="min-w-52">
              {COUNTRY_NAMES.map((c) => <SelectItem key={c} id={c}>{c}</SelectItem>)}
            </Select>
          </div>
          <div className="flex min-h-11 items-center gap-3">
            <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("Pace")}</span>
            <Select aria-label={t("Pace")} size="sm" selectedKey={String(s.cadence)} onSelectionChange={(k) => act.setCadence(Number(k))} className="max-w-[190px]" popoverClassName="min-w-48">
              {[...PACE, ...(PACE.some(([n]) => n === s.cadence) ? [] : [[s.cadence, t("{value1} a month", { value1: s.cadence })] as [number, string]])].map(([n, l]) => <SelectItem key={n} id={String(n)}>{tx(l)}</SelectItem>)}
            </Select>
          </div>
        </div>
      </PanelSection>
      <PanelSection title={t("Connections")}>
        <div className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default px-4 py-2">
          {([["Search Console", t("Clicks, impressions and positions"), s.connections.searchConsole, "/agent?open=connections"], [msg("Your AI (Claude or ChatGPT)"), t("Writes your pages on your own plan"), s.connections.claude, ""]] as const).map(([l, d, on, href]) => (
            <div key={l} className="flex min-h-12 flex-wrap items-center gap-x-3 gap-y-2 py-1">
              {l.startsWith("Search") ? <BrandMark name="Search Console" size={20} /> : aiName ? <BrandMark name={aiName} size={20} /> : <span className="size-5 shrink-0" aria-hidden />}
              <span className="flex min-w-[10rem] flex-1 flex-col"><span className="text-body-medium text-text-primary">{l.startsWith("Your AI") && aiName ? t("Your AI · {aiName}", { aiName }) : tx(l)}</span><span className="text-body-2-regular text-text-tertiary">{tx(d)}</span></span>
              {on ? <Status size="sm" tone="good">{t("Connected")}</Status> : <Primary label={t("Connect")} variant="secondary" onClick={() => (isLive() ? (l.startsWith("Search") ? window.location.assign(href) : openArtifact("ai-connect")) : act.connect(l.startsWith("Search") ? "searchConsole" : "claude", true))} />}
            </div>
          ))}
        </div>
      </PanelSection>
      <PanelSection title={t("Where approved pages go")}>
        <PublishSetup />
      </PanelSection>
    </>
  );
}

/* ================================================================ competitors */

export function CompetitorsView() {
  const s = useStore(); const { openArtifact } = useFrame();
  const [d, setD] = useState(""); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false); const [done, setDone] = useState(""); const [out, setOut] = useState(false);
  const on = s.competitors.filter((c) => c.on);
  const reading = isLive() && s.compRead?.state === "running";
  // Which data tools the last competitor read ran on, and what each cost (SPEC decision 1). Live reads the chain the
  // charge recorded; the demo makes the same shape from Fernway's watched sites. Nothing names where we buy the data.
  const readSources = useRunSources("search.competitor_research", () => demoCompetitorSources(s.competitors.map((c) => c.domain)));
  const markets = 1;
  const monthly = usePrice("search.competitor_research", Math.max(1, on.length) * markets);
  const per = usePrice("search.competitor_research");
  // What the subtitle promises comes from the real schedule (live): "read every month" only when it's on.
  const sched = useSearchSchedules();
  const refresh = sched.list?.find((c) => c.key === "search.competitor_refresh");
  const readLine = !isLive() ? msg("read every month") : !refresh ? msg("read when you ask") : refresh.enabled ? describeCadence(refresh.cadence).replace(/^./, (x) => x.toLowerCase()) : msg("not read on a schedule");
  // What each competitor ranks top 10 for that you don't: its gaps.
  const gapsOf = (domain: string) => s.candidates.filter((c) => (c.ranks?.you ?? null) === null && typeof c.ranks?.[domain] === "number" && c.ranks[domain]! <= 10).length;
  const add = () => {
    const e = act.addCompetitor(d); setErr(e);
    if (!e) { if (isLive()) void live("search.live.trackCompetitor", { identify: d }).catch(() => {}); setD(""); }
  };
  const readNow = async () => {
    setBusy(true); setDone("");
    if (!isLive()) {
      // Demo: the found competitors are read (switched on) and what they rank for that you don't comes back as gaps.
      for (const c of s.competitors.filter((x) => !x.on)) act.toggleCompetitor(c.domain);
      act.markCompetitorsRead(s.competitors.map((c) => c.domain));
      setBusy(false); setDone(t("Read. The gaps are in the chat.")); window.dispatchEvent(new Event("agent-search:gaps")); return;
    }
    // Live: marked read only when the run has finished; a refusal (no money) says so here and in the chat.
    const r = await act.readCompetitorsLive(on.map((c) => c.domain)); setBusy(false);
    setDone(r.ok ? t("Reading them now. The gaps show up in the chat when it's done.") : stopReason(r.error ?? t("Couldn't start that. Try again."))); setOut(!!r.money);
  };
  const line = (c: (typeof s.competitors)[number]) => {
    if (c.reading) return c.reading.failed ? t("Couldn't read it") : t("Reading…");
    if (reading && s.compRead!.domains.includes(c.domain)) return t("Reading…");
    if (!c.readAt) return c.on ? t("Watched · not read yet") : t("Not read yet");
    const g = gapsOf(c.domain);
    return t("Read {value1}{value2}", { value1: new Date(c.readAt).toLocaleDateString("en-US", { month: "short", day: "numeric" }), value2: g ? ` · ${tn(g, "{count} gap", "{count} gaps")}` : "" });
  };
  return (
    <>
      <PanelTitle title={t("Competitors")} sub={on.length ? t("{value1} of {value2} watched · {readLine}", { value1: on.length, value2: s.competitors.length, readLine }) : s.competitors.length ? t("Not watching any yet · switch one on to read it each month") : undefined}
        right={s.competitors.length > 0 ? <Primary busy={!!busy} label={busy ? t("Starting…") : reading ? t("Reading…") : t("Read them now")} price={isLive() ? monthly : undefined} title={t("Google for {value1}: what they rank for that you don't", { value1: isLive() ? tn(on.length, "{count} competitor", "{count} competitors") : t("your competitors") })} disabled={busy || reading || (isLive() && !on.length)} onClick={() => void readNow()} /> : undefined} />
      {/* One table for everyone's positions: your keywords × competitors, gaps as a saved view. */}
      {s.competitors.length > 0 && <button type="button" onClick={() => openArtifact("comp-rankings", { expand: true })} className="inline-flex min-h-11 items-center self-start px-1 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{t("Competitor rankings: your keywords × theirs")}</button>}
      {isLive() && refresh && !refresh.enabled && on.length > 0 && (
        <div className="mx-1 flex flex-wrap items-center gap-2 rounded-xl bg-background-secondary-default text-text-secondary px-3 py-2 text-body-2-regular">
          {/* The monthly run does more than Read them now: your own site too,
              their LinkedIn pages and site structure. The label says so, so the two prices don't look like one job. */}
          <span className="min-w-0 flex-1" title={refresh.covers}>{tn(on.length, "Watched sites aren't read on a schedule yet. Monthly: Google for your site and {count} competitor, plus their LinkedIn pages and site structure.", "Watched sites aren't read on a schedule yet. Monthly: Google for your site and {count} competitors, plus their LinkedIn pages and site structure.")}</span>
          <Primary label={t("Read them every month")} variant="secondary" price={tidyPrice(t("{value1} each run", { value1: cents(refresh.credits) }))} onClick={() => void sched.post(refresh.key, { enabled: true, cadence: { ...refresh.cadence, every: "month" } })} />
        </div>
      )}
      {s.competitors.length > 0 && <div className="mx-1"><DataTools src={readSources} label={t("The last read")} /></div>}
      {done && <div className="mx-1 flex flex-wrap items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary"><span className="min-w-0 flex-1">{tx(done)}</span>{out && <AddMoneyButton variant="secondary" />}</div>}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default p-1">
        {s.competitors.map((c) => (
          <div key={c.domain} className="flex min-h-14 items-center gap-3 rounded-xl px-3 py-1.5">
            <SiteLogo domain={c.domain} size={20} />
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-body-medium text-text-primary" title={tx(c.why)}>{c.domain}</span>
              <span className={cx("truncate text-body-2-regular tabular-nums", c.reading?.failed ? "text-text-secondary" : "text-text-tertiary")}>{line(c)}</span>
            </span>
            <Switch aria-label={t("Watch {value1}", { value1: c.domain })} isSelected={c.on} onChange={() => act.toggleCompetitor(c.domain)} />
            <Dropdown>
              <DropdownTrigger aria-label={t("More for {value1}", { value1: c.domain })} className="flex size-11 shrink-0 items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-secondary-hover lg:size-8"><RiMore2Fill className="size-4" aria-hidden /></DropdownTrigger>
              <DropdownPopover aria-label={t("More for {value1}", { value1: c.domain })} placement="bottom end" className="w-56">
                <DropdownItem onSelect={() => openArtifact(`report:${c.domain}`, { expand: true })}>{t("Open its page")}</DropdownItem>
                <DropdownItem onSelect={() => act.removeCompetitor(c.domain)}>{t("Remove")}</DropdownItem>
              </DropdownPopover>
            </Dropdown>
          </div>
        ))}
        {!s.competitors.length && <p className="px-3 py-4 text-body-regular text-text-tertiary">{t("No competitors yet. Add the sites you lose deals to below.")}</p>}
      </div>
      {s.removedCompetitor && <div className="mx-1 flex items-center gap-2 text-body-2-regular text-text-secondary">{t("Removed {value1}", { value1: s.removedCompetitor.c.domain })}<button type="button" className="font-medium text-accent-600 hover:underline" onClick={() => act.undoRemoveCompetitor()}>{t("Undo")}</button></div>}
      <form className="flex flex-col gap-2 px-1" onSubmit={(e) => { e.preventDefault(); add(); }}>
        <div className="flex items-center gap-2">
          <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Add a competitor")} placeholder="competitor.com" value={d} onChange={(e) => { setD(e.target.value); setErr(""); }} className={cx(field, "min-w-0 flex-1")} />
          <Button size="small" type="submit" variant="secondary" disabled={!d.includes(".")} className="h-10 max-lg:h-11">{t("Add competitor")}</Button>
        </div>
        <span className="text-body-2-regular text-text-tertiary">{t("Adding is free; each watched site is read once a month, {value1} a site.", { value1: per.toLowerCase() })}</span>
        {err && <span className="text-body-2-regular text-text-secondary">{tx(err)}</span>}
      </form>
    </>
  );
}

/* ================================================================ bring in an article */

export function ImportView() {
  const s = useStore(); const { openArtifact } = useFrame();
  const [kw, setKw] = useState(""); const [found, setFound] = useState<Found | null>(null);
  const [title, setTitle] = useState(""); const [meta, setMeta] = useState("");
  const k = kw.trim().toLowerCase();
  const shaped = found ? shapeImport(found.blocks, { title: found.title, description: found.description, keyword: k }) : null;
  const take = (f: Found) => { const sh = shapeImport(f.blocks, { title: f.title, description: f.description, keyword: k }); setFound(f); setTitle(sh.title); setMeta(sh.meta); };
  const bring = () => {
    if (!shaped || !found) return;
    const id = act.importContent({ keyword: k, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, title: title.trim() || shaped.title, meta, blocks: shaped.blocks, from: found.from, name: found.name, costUsd: found.costUsd });
    flowPage("import", id);
    openArtifact(`page:${id}`, { expand: true });
  };
  return (
    <>
      <PanelTitle title={t("Bring in an article")} sub={t("It opens in the editor for your review; its Content Score is one check of the top 10.")}
        right={<Primary label={t("Open it in the editor")} disabled={!shaped || !k} title={!k ? t("Add the keyword first") : !shaped ? t("Paste, upload or link your article first") : undefined} onClick={bring} />} />
      <label className="flex flex-col gap-1 px-1">
        <span className="text-body-2-medium text-text-secondary">{t("Main keyword")}</span>
        <input aria-label={t("Main keyword")} className={field} placeholder={t("The search this page should rank for")} value={kw} onChange={(e) => setKw(e.target.value)} />
      </label>
      <div className="px-1"><YourArticle keyword={k} found={found} onFound={take} onClear={() => setFound(null)} /></div>
      {shaped && (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3">
          <span className="text-body-2-regular text-text-tertiary tabular-nums">{tn(shaped.sections, "Found {value1} words · {count} section", "Found {value1} words · {count} sections", { value1: num(shaped.words) })}</span>
          <label className="flex flex-col gap-1"><span className="flex justify-between text-body-2-medium text-text-secondary">{t("Title")}<span className="text-text-tertiary tabular-nums">{title.length}/60</span></span><input aria-label={t("Title")} className={field} value={title} onChange={(e) => setTitle(e.target.value)} /></label>
          <label className="flex flex-col gap-1"><span className="flex justify-between text-body-2-medium text-text-secondary">{t("Description")}<span className="text-text-tertiary tabular-nums">{meta.length}/160</span></span><textarea aria-label={t("Description")} rows={2} className={cx(field, "h-auto py-2")} value={meta} onChange={(e) => setMeta(e.target.value)} /></label>
        </div>
      )}
      <div className="flex flex-col gap-1 px-1">
        <span className="text-body-2-regular text-text-tertiary">{!k ? t("Add the keyword it should rank for.") : !shaped ? t("Then paste, upload or link your article.") : t("Its Content Score needs one check of the top 10, asked in the editor with its price.")}</span>
      </div>
    </>
  );
}

/* ================================================================ new content (all options) */

const TEMPLATES: [string, string][] = [[msg("SERP based"), msg("Follows what the top pages do")], [msg("Blog post"), msg("A practical article")], [msg("How-to guide"), msg("Step by step")], [msg("Comparison"), msg("X vs Y, or alternatives")], [msg("Listicle"), msg("The best X for Y")], [msg("Product page"), msg("What you sell, for buyers")], [msg("Landing page"), msg("One offer, one action")]];

export function NewContentView({ keyword = "" }: { keyword?: string }) {
  const s = useStore(); const { openArtifact, closeArtifact } = useFrame();
  const [kw, setKw] = useState(keyword);
  const [country, setCountry] = useState(s.context?.country ?? "United States"); const [language, setLanguage] = useState(s.context?.language ?? "English");
  const [folder, setFolder] = useState(""); const [template, setTemplate] = useState(msg<string>("SERP based"));
  const [brand, setBrand] = useState(true); const [notes, setNotes] = useState(""); const [urls, setUrls] = useState("");
  const [self, setSelf] = useState(false);
  const k = kw.trim().toLowerCase();
  const sugg = useMemo(() => {
    if (k.length < 3) return [];
    const pool = [...s.candidates, scoreOwnKeyword(k)].filter((c) => c.keyword.includes(k.split(" ")[0]!) && !s.pages.some((p) => p.keyword === c.keyword && p.state !== "stopped"));
    return pool.filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i).slice(0, 5);
  }, [k, s.candidates, s.pages]);
  const create = () => {
    const id = act.newContent({ keyword: k, template, folder, instructions: brand ? notes : t("{notes} (Brand Kit off)", { notes }), sourceUrls: urls.split(/\s+/).slice(0, 5), selfWrite: self, market: { country, language }, from: msg("in the Search chat") });
    closeArtifact(`new:${keyword}`); openArtifact(`page:${id}`);
  };
  const countries = [...new Set([s.context?.country ?? "United States", ...COUNTRY_NAMES])];
  const chip = (on: boolean) => cx("min-h-11 rounded-xl px-3 py-2 text-start ring-1 ring-inset transition-colors lg:min-h-9", on ? "bg-accent-500/12 ring-accent-500/30" : "bg-background-primary-default ring-border-button-default hover:bg-background-primary-hover");
  return (
    <>
      <PanelTitle title={t("New content")} sub={t("I read the top 10 and build the brief; you approve it before anything is written.")}
        right={<Primary label={t("Create and build the brief")} price={BRIEF_PRICE} title={BRIEF_HOVER} disabled={!k} onClick={create} />} />
      <PanelSection title={t("Keyword")}>
        <div className="flex flex-col gap-2 px-1">
          <input aria-label={t("Main keyword")} autoFocus className={field} placeholder={t("Main keyword")} value={kw} onChange={(e) => setKw(e.target.value)} />
          {sugg.length > 0 && <div className="flex flex-col rounded-xl bg-background-secondary-default p-1">{sugg.map((c) => (
            <button key={c.keyword} type="button" onClick={() => setKw(c.keyword)} className="flex min-h-11 items-center gap-3 rounded-lg px-3 text-start hover:bg-background-tertiary-default lg:min-h-9">
              <span className="min-w-0 flex-1 truncate text-body-regular text-text-primary">{c.keyword}</span>
              <span className="w-16 text-end text-body-2-regular text-text-tertiary tabular-nums" title={t("Searches a month")}>{c.volume ? t("{value1} SV", { value1: num(c.volume) }) : "SV —"}</span>
              <span className="w-12 text-end text-body-2-regular text-text-tertiary tabular-nums" title={t("Keyword difficulty")}>{c.kd ? t("KD {value1}", { value1: c.kd }) : "KD —"}</span>
            </button>))}</div>}
          <div className="grid grid-cols-2 gap-2">
            <Select aria-label={t("Country to rank in")} size="sm" selectedKey={country} onSelectionChange={(x) => setCountry(String(x))} popoverClassName="min-w-52">{countries.map((c) => <SelectItem key={c} id={c}>{c}</SelectItem>)}</Select>
            <Select aria-label={t("Language")} size="sm" selectedKey={language} onSelectionChange={(x) => setLanguage(String(x))} popoverClassName="min-w-40">{[...new Set([s.context?.language ?? "English", ...LANGUAGES])].map((l) => <SelectItem key={l} id={l}>{tx(l)}</SelectItem>)}</Select>
          </div>
          <input aria-label={t("Folder")} className={field} placeholder={t("Folder (optional)")} value={folder} onChange={(e) => setFolder(e.target.value)} />
        </div>
      </PanelSection>
      <PanelSection title={t("Template and notes")}>
        <div className="flex flex-col gap-2 px-1">
          <div className="grid grid-cols-1 gap-1.5 @sm:grid-cols-2">{TEMPLATES.map(([textValue, d]) => <button key={textValue} type="button" aria-pressed={template === textValue} onClick={() => setTemplate(textValue)} className={chip(template === textValue)}><span className="block text-body-2-medium text-text-primary">{tx(textValue)}</span><span className="block text-caption-1-regular text-text-tertiary">{tx(d)}</span></button>)}</div>
          <label className="flex min-h-11 items-center justify-between gap-3"><span className="text-body-regular text-text-secondary">{t("Use your Brand Kit")}</span><Switch aria-label={t("Use your Brand Kit")} isSelected={brand} onChange={setBrand} /></label>
          <textarea aria-label={t("Notes for your AI")} rows={3} className={cx(field, "h-auto py-2")} placeholder={t("Notes for your AI (optional)")} value={notes} onChange={(e) => setNotes(e.target.value)} />
          <input aria-label={t("Sources to use")} className={field} placeholder={t("Sources to use: up to 5 links, one per space (optional)")} value={urls} onChange={(e) => setUrls(e.target.value)} />
        </div>
      </PanelSection>
      <PanelSection title={t("Who writes it")}>
        <div className="grid grid-cols-1 gap-1.5 px-1 @sm:grid-cols-2">
          <button type="button" aria-pressed={!self} onClick={() => setSelf(false)} className={chip(!self)}><span className="block text-body-2-medium text-text-primary">{t("Your AI writes it")}</span><span className="block text-caption-1-regular text-text-tertiary">{s.connections.claude ? t("Your connected AI drafts it; you review it") : t("Connect your AI first; the brief is built now")}</span></button>
          <button type="button" aria-pressed={self} onClick={() => setSelf(true)} className={chip(self)}><span className="block text-body-2-medium text-text-primary">{t("Write it yourself")}</span><span className="block text-caption-1-regular text-text-tertiary">{t("An empty draft from the outline, with the Content Score")}</span></button>
        </div>
      </PanelSection>
    </>
  );
}

/* ================================================================ repurpose */

export function RepurposeView({ id }: { id: string }) {
  const s = useStore();
  const p = s.pages.find((x) => x.id === id);
  if (!p) return <PanelTitle title={t("This page isn't in your plan")} />;
  return (
    <>
      <PanelTitle title={t("Repurpose · {value1}", { value1: titleOf(p) })} sub={t("Your AI turns the page into each format; edit, then send it to LinkedIn, Infographics or the next newsletter.")} />
      <RepurposePieces p={p} />
    </>
  );
}
