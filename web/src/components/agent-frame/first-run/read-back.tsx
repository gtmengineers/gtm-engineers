"use client";
// The first run's site read, live (a line per thing found), and the card it ends in: what the Chief of staff learned,
// each fact with the page it came from, every row editable in place, and the one-tap CRM question under it.
import { RiCheckLine, RiCloseLine, RiLoader4Line } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useView } from "@/components/agent-ui/kit";
import { Logo } from "@/components/agent-ui/kit/logo";
import { cx } from "@/components/agent-ui/utils/cx";
import type { SiteFacts, SiteRead, SiteReadProgress } from "@/contracts/frame";
import { everyVisible } from "@/lib/poll";
import { msg, t, tx } from "@/lib/i18n";
import { COUNTRY_NAMES, GUESS_COUNTRY } from "@/lib/countries";
import { Primary } from "../ui";

export const field = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default placeholder:text-text-tertiary focus:ring-2 focus:ring-border-brand";
export const chip = (on = false) => cx("min-h-10 cursor-pointer rounded-full px-4 text-body-medium ring-1 ring-border-button-default hover:bg-background-secondary-hover", on ? "bg-background-tertiary-default text-text-primary ring-2" : "bg-background-primary-default text-text-secondary");

export const EMPTY_FACTS: SiteFacts = { sell: "", buyers: [], proof: [], competitors: [], tone: "", topics: [], keywords: [], market: GUESS_COUNTRY, marketGuessed: true, sources: {} };

/** The lines found so far: a check by each, a spinner on the newest while it reads. */
export function ReadLines({ domain, lines, reading, engine }: { domain: string; lines: string[]; reading: boolean; /** The AI doing the thinking, named while it works. */ engine?: string }) {
  return (
    <div className="flex w-full max-w-[520px] flex-col gap-1.5 ps-1" aria-live="polite">
      <p className="text-body-2-medium text-text-secondary">{reading ? t("Reading {site}…", { site: domain }) : t("Read {site}", { site: domain })}</p>
      {lines.map((l, i) => {
        const now = reading && i === lines.length - 1;
        return (
          <p key={i} className="flex items-start gap-2 text-body-2-regular text-text-secondary">
            {now ? <RiLoader4Line className="mt-0.5 size-4 shrink-0 animate-spin text-text-tertiary motion-reduce:animate-none" aria-hidden /> : <RiCheckLine className="mt-0.5 size-4 shrink-0 text-accent-500" aria-hidden />}
            <span className="min-w-0 break-words">{l}</span>
          </p>
        );
      })}
      {reading && !lines.length && <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Opening your homepage…")}</p>}
      {reading && engine && <p className="ps-6 text-[12px] leading-4 text-text-tertiary">{t("Thinking on your {ai}", { ai: engine })}</p>}
    </div>
  );
}

/** Page kinds as the progress card groups them (posts go with the blog), in this order. */
const KINDS: [string, string][] = [["home", msg("Home")], ["product", msg("Product")], ["solutions", msg("Solutions")], ["pricing", msg("Pricing")],
  ["customers", msg("Customers")], ["compare", msg("Comparisons")], ["integrations", msg("Integrations")], ["about", msg("About")], ["blog", msg("Blog")], ["other", msg("Other pages")]];
/** What it's reading now, by the kind of the page it just opened. */
const READING: Record<string, string> = { product: msg("Reading your product pages"), solutions: msg("Reading who you make it for"), pricing: msg("Reading your pricing"), customers: msg("Reading your customer stories"), compare: msg("Reading how you compare"), integrations: msg("Reading your integrations"), about: msg("Reading about your company"), blog: msg("Reading your blog") };
const groupOf = (kind: string) => (kind === "post" ? "blog" : KINDS.some(([k]) => k === kind) ? kind : "other");

/** Why a site that lists 3,000 pages shows fewer: its other languages and job ads aren't read. */
function skippedLine(p: SiteReadProgress): string {
  const tr = p.skipped?.translations ?? 0, jobs = p.skipped?.jobs ?? 0;
  const n = (x: number) => x.toLocaleString();
  return tr && jobs ? t("Skipped {translations} translated pages and {jobs} job pages.", { translations: n(tr), jobs: n(jobs) })
    : tr ? t("Skipped {count} translated pages.", { count: n(tr) }) : jobs ? t("Skipped {count} job pages.", { count: n(jobs) }) : "";
}

/** Seconds since a time, ticking once a second while shown (and the tab is visible). */
function useSince(at?: string) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => (at ? everyVisible(() => setNow(Date.now()), 1000 /* ui-timer: the elapsed seconds */) : undefined), [at]);
  return at ? Math.max(0, Math.round((now - Date.parse(at)) / 1000)) : 0;
}

/** A whole-site read: one progress line ("Reading your site · 23 of 41 pages") with a bar, the pages as chips by kind
 *  (tap one to see its pages), what was found as a short list of facts, then the AI step with its time. */
export function ReadProgressCard({ domain, p, live }: { domain: string; p: SiteReadProgress; /** Still running (not a finished read in the history). */ live: boolean }) {
  const [open, setOpen] = useState<string | null>(null);
  const reading = live && (p.phase === "listing" || p.phase === "reading");
  const thinking = live && p.phase === "thinking";
  const secs = useSince(thinking ? p.thinkingSince : undefined);
  const groups = KINDS.map(([k, label]) => ({ k, label, pages: p.pages.filter((x) => groupOf(x.kind) === k) })).filter((g) => g.pages.length);
  const planned = Math.max(p.planned, p.read);
  const pct = planned ? Math.min(100, Math.round((p.read / planned) * 100)) : 0;
  const head = p.phase === "listing" && live ? t("Finding the pages on {site}…", { site: domain })
    : reading ? t("{doing} · {read} of {planned}", { doing: tx(READING[groupOf(p.pages.at(-1)?.kind ?? "")] ?? msg("Reading your site")), read: p.read, planned })
    : p.rest && p.rest > 0 && p.restState !== "done" ? t("Read {read} of {found} pages · reading the rest in the background", { read: p.read, found: p.found })
    : t("Read {read} pages of {site}", { read: p.read, site: domain });
  const shown = open ? groups.find((g) => g.k === open) : undefined;
  return (
    <div className="flex w-full max-w-[560px] flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-xs ring-1 ring-border-button-default" aria-live="polite">
      <div className="flex items-center gap-2">
        {reading ? <RiLoader4Line className="size-4 shrink-0 animate-spin text-text-tertiary motion-reduce:animate-none" aria-hidden /> : <RiCheckLine className="size-4 shrink-0 text-accent-500" aria-hidden />}
        <span className="min-w-0 flex-1 text-body-2-medium text-text-primary">{head}</span>
        {p.found > planned && <span className="shrink-0 text-[12px] leading-4 text-text-tertiary" title={t("Pages your site lists; all are read in full")}>{t("{count} listed", { count: p.found })}</span>}
      </div>
      {reading && planned > 0 && <div className="h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default" role="progressbar" aria-valuemin={0} aria-valuemax={planned} aria-valuenow={p.read} aria-label={head}>
        <div className="h-full rounded-full bg-accent-500 transition-[width] duration-300 motion-reduce:transition-none" style={{ width: `${pct}%` }} />
      </div>}
      {groups.length > 0 && <div className="flex flex-wrap items-center gap-1.5">
        {groups.map((g) => (
          <button key={g.k} type="button" aria-expanded={open === g.k} onClick={() => setOpen(open === g.k ? null : g.k)}
            className={cx("inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-[12px] leading-4 ring-1 ring-border-button-default hover:bg-background-secondary-hover", open === g.k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>
            {tx(g.label)}<span className="text-text-tertiary">{g.pages.length}</span>
          </button>
        ))}
        {/* Read after the card's own pages, in the background: counted, so the groups add up to the total. */}
        {!reading && p.read > p.pages.length && <span className="inline-flex h-7 items-center gap-1.5 px-1 text-[12px] leading-4 text-text-secondary">{t("Read in the background")}<span className="text-text-tertiary">{p.read - p.pages.length}</span></span>}
      </div>}
      {shown && <ul className="flex max-h-48 flex-col gap-0.5 overflow-y-auto ps-1">
        {shown.pages.map((x) => <li key={x.path} className="truncate text-[12px] leading-5 text-text-secondary" title={x.path}>{x.title || x.path}<span className="text-text-tertiary"> · {x.path}</span></li>)}
      </ul>}
      {skippedLine(p) && <p className="text-[12px] leading-4 text-text-tertiary">{skippedLine(p)}</p>}
      {p.failed.length > 0 && <p className="text-[12px] leading-4 text-text-tertiary">{t("Wouldn't open: {pages}", { pages: p.failed.slice(0, 4).join(", ") + (p.failed.length > 4 ? ` +${p.failed.length - 4}` : "") })}</p>}
      {p.facts.length > 0 && <ul className="flex flex-col gap-1 border-t border-separator-border pt-3">
        {p.facts.map((f) => <li key={f} className="flex items-start gap-2 text-body-2-regular text-text-secondary"><RiCheckLine className="mt-0.5 size-4 shrink-0 text-accent-500" aria-hidden /><span className="min-w-0 break-words">{f}</span></li>)}
      </ul>}
      {thinking && <p className="flex items-center gap-2 text-body-2-regular text-text-secondary">
        <RiLoader4Line className="size-4 shrink-0 animate-spin text-text-tertiary motion-reduce:animate-none" aria-hidden />
        <span className="min-w-0 flex-1">{t("Working out what you sell, who buys it and who you compete with")}</span>
        <span className="shrink-0 tabular-nums text-[12px] text-text-tertiary">{t("{count} s", { count: secs })}</span>
      </p>}
    </div>
  );
}

/** A read in progress: asks the server every 0.7 s while the tab is visible, until it's done or failed. */
export function ReadingLive({ id, domain, engine, onEnd, onTick }: { id: string; domain: string; engine?: string; onEnd: (r: SiteRead) => void; onTick?: () => void }) {
  const v = useView("frame.siteRead", { id });
  const d = v.data as unknown as (SiteRead & { summary?: SiteRead }) | undefined;
  const r: SiteRead | undefined = d?.summary ?? (d?.state ? d : undefined);
  const refetch = useRef(v.refetch); refetch.current = v.refetch;
  const ended = useRef(false);
  const end = useRef(onEnd); end.current = onEnd;
  useEffect(() => everyVisible(() => { if (!ended.current) refetch.current(); }, 700), [id]);
  useEffect(() => {
    if (ended.current) return;
    if (r && r.state !== "reading") { ended.current = true; end.current(r); }
    else if (v.error) { ended.current = true; end.current({ state: "failed", lines: r?.lines ?? [], error: v.error.message }); }
  }, [r, v.error]);
  const n = r?.lines?.length ?? 0;
  useEffect(() => { onTick?.(); }, [n]);   // eslint-disable-line react-hooks/exhaustive-deps
  return r?.progress ? <ReadProgressCard domain={domain} p={r.progress} live /> : <ReadLines domain={domain} lines={r?.lines ?? []} reading engine={engine} />;
}

export type Field = "sell" | "buyers" | "proof" | "competitors" | "tone" | "topics";
export const CRMS = [["hubspot", "HubSpot"], ["salesforce", "Salesforce"], ["zoho", "Zoho"], ["pipedrive", "Pipedrive"], ["other", msg("Other")], ["none", msg("None yet")]] as const;

/** The card: what was learned, each row with its source; click a row to fix it. */
export function ReadBack({ company, domain, facts, onChange, onMarket, crm, onCrm, onConfirm, busy }: {
  company: string; domain: string; facts: SiteFacts; onChange: (f: SiteFacts, field: Field) => void;
  /** The country they sell in, picked here. */
  onMarket: (country: string) => void;
  crm: string; onCrm: (id: string) => void; onConfirm: () => void; busy: boolean;
}) {
  const [open, setOpen] = useState<Field | "market" | null>(null);
  const src = (f: Field | "market") => facts.sources?.[f];
  const colour = facts.colour && /^#[0-9a-f]{3,8}$/i.test(facts.colour) ? facts.colour : undefined;
  const list = (f: "proof" | "topics") => facts[f] ?? [];
  const rows: { f: Field | "market"; label: string; view: ReactNode; edit: ReactNode }[] = [
    { f: "sell", label: t("You sell"), view: facts.sell, edit: <TextEdit value={facts.sell} onDone={(v) => { onChange({ ...facts, sell: v }, "sell"); setOpen(null); }} /> },
    { f: "buyers", label: t("You sell to"), view: facts.buyers.map((b) => [b.name, b.titles, b.size, b.industry].filter(Boolean).join(" · ")).join("; "),
      edit: <ChipsEdit value={facts.buyers.map((b) => b.name)} onDone={(names) => { onChange({ ...facts, buyers: names.map((n) => facts.buyers.find((b) => b.name === n) ?? { name: n }) }, "buyers"); setOpen(null); }} /> },
    { f: "market", label: t("Country"), view: facts.market && <>{facts.market}{facts.marketGuessed && <span className="text-text-tertiary"> · {t("our guess")}</span>}</>,
      edit: <select autoFocus aria-label={t("Country")} className={field} value={facts.market} onChange={(e) => { onMarket(e.target.value); setOpen(null); }}>{[...new Set([facts.market, ...COUNTRY_NAMES])].map((c) => <option key={c} value={c}>{c}</option>)}</select> },
    { f: "proof", label: t("Proof"), view: list("proof").join(", "), edit: <ChipsEdit value={list("proof")} onDone={(v) => { onChange({ ...facts, proof: v }, "proof"); setOpen(null); }} /> },
    { f: "competitors", label: t("Competitors"),
      view: facts.competitors.length ? <span className="flex flex-wrap gap-x-2 gap-y-1">{facts.competitors.slice(0, 12).map((c) => <span key={c.name} className="inline-flex items-center gap-1">{c.site && <Logo name={c.name} domain={c.site} size={14} />}{c.name}{c.guess && <span className="text-text-tertiary">({t("my guess")})</span>}</span>)}{facts.competitors.length > 12 && <span className="text-text-tertiary">{t("+{count} more", { count: facts.competitors.length - 12 })}</span>}</span> : "",
      edit: <ChipsEdit value={facts.competitors.map((c) => c.name)} onDone={(names) => { onChange({ ...facts, competitors: names.map((n) => facts.competitors.find((c) => c.name === n) ?? { name: n }) }, "competitors"); setOpen(null); }} /> },
    { f: "tone", label: t("Your tone"), view: facts.tone, edit: <TextEdit value={facts.tone} onDone={(v) => { onChange({ ...facts, tone: v }, "tone"); setOpen(null); }} /> },
    { f: "topics", label: t("Subjects you cover"), view: list("topics").join(", "), edit: <ChipsEdit value={list("topics")} onDone={(v) => { onChange({ ...facts, topics: v }, "topics"); setOpen(null); }} /> },
  ];
  return (
    <div className="flex w-full max-w-[640px] flex-col gap-4">
      <div className="overflow-hidden rounded-3xl bg-background-primary-default shadow-xs ring-1 ring-border-button-default">
        <div className="flex items-center gap-3 px-4 pt-4 pb-2" style={colour ? { borderTop: `3px solid ${colour}` } : undefined}>
          {facts.logo ? <img src={facts.logo} alt="" className="size-8 rounded-lg object-contain" /> : <Logo name={company} domain={domain} size={32} />}
          <span className="flex min-w-0 flex-col"><span className="truncate text-body-medium text-text-primary">{company}</span><span className="truncate text-body-2-regular text-text-tertiary">{domain}</span></span>
        </div>
        <div className="flex flex-col">
          {rows.map((r) => (
            <div key={r.f} className="border-t border-separator-border px-4 py-2.5">
              {open === r.f ? (
                <div className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{r.label}</span>{r.edit}</div>
              ) : (
                <button type="button" onClick={() => setOpen(r.f)} aria-label={t("Change {what}", { what: r.label })} className="group flex w-full cursor-pointer items-start gap-3 text-start">
                  <span className="w-28 shrink-0 text-body-2-medium text-text-secondary">{r.label}</span>
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className={cx("text-body-2-regular break-words", r.view ? "text-text-primary" : "text-text-tertiary")}>{r.view || t("Add")}</span>
                    {src(r.f) && <span className="text-[12px] leading-4 text-text-tertiary">{t("from {page}", { page: src(r.f)! })}</span>}
                  </span>
                  <span className="shrink-0 text-body-2-regular text-text-tertiary opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100 [@media(hover:none)]:opacity-100">{t("Change")}</span>
                </button>
              )}
            </div>
          ))}
        </div>
      </div>
      <div className="flex flex-col gap-2">
        <p className="text-body-medium text-text-primary">{t("Which CRM do you use?")}</p>
        <div className="flex flex-wrap gap-2" role="radiogroup" aria-label={t("Which CRM do you use?")}>
          {CRMS.map(([id, label]) => (
            <button key={id} type="button" role="radio" aria-checked={crm === id} onClick={() => onCrm(id)} className={cx(chip(crm === id), "inline-flex items-center gap-2")}>
              {!["other", "none"].includes(id) && <Logo name={label} domain={`${id}.com`} size={16} />}{tx(label)}
            </button>
          ))}
        </div>
      </div>
      <div className="flex flex-wrap gap-2"><Primary label={t("Looks right")} busy={busy} disabled={busy} onClick={onConfirm} /></div>
    </div>
  );
}

function TextEdit({ value, onDone }: { value: string; onDone: (v: string) => void }) {
  const [v, setV] = useState(value);
  return (
    <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); onDone(v.trim()); }}>
      <input autoFocus className={field} value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") onDone(value); }} />
      <Primary label={t("Save")} onClick={() => onDone(v.trim())} />
    </form>
  );
}

function ChipsEdit({ value, onDone }: { value: string[]; onDone: (v: string[]) => void }) {
  const [items, setItems] = useState(value);
  const [draft, setDraft] = useState("");
  const add = () => { const x = draft.trim(); if (x && !items.includes(x)) setItems([...items, x]); setDraft(""); };
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-1.5">
        {items.map((x) => (
          <span key={x} className="inline-flex items-center gap-1 rounded-full bg-background-tertiary-default py-1 ps-3 pe-1 text-body-2-regular text-text-primary">
            {x}<button type="button" aria-label={t("Remove {item}", { item: x })} onClick={() => setItems(items.filter((y) => y !== x))} className="flex size-6 cursor-pointer items-center justify-center rounded-full text-text-tertiary hover:text-text-primary"><RiCloseLine className="size-3.5" aria-hidden /></button>
          </span>
        ))}
      </div>
      <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (draft.trim()) add(); else onDone(items); }}>
        <input autoFocus className={field} value={draft} placeholder={t("Add one, then Enter")} onChange={(e) => { const v = e.target.value; if (!v.endsWith(",")) return setDraft(v); const x = v.slice(0, -1).trim(); if (x && !items.includes(x)) setItems([...items, x]); setDraft(""); }} />
        <Primary label={t("Save")} onClick={() => { const x = draft.trim(); onDone(x && !items.includes(x) ? [...items, x] : items); }} />
      </form>
    </div>
  );
}
