"use client";
// What the app already knows, shown as a filled-in answer before any screen asks: the company profile (frame.company)
// with fallbacks for companies saved before the profile had buyers, topics and keywords, and the Suggested card
// (chips + Use these / Change).
import { useView } from "@/components/agent-ui/kit";
import { t, tx } from "@/lib/i18n";
import { liveCompany } from "./frame-api";
import { Primary } from "./ui";

export type Buyer = { name: string; titles: string; size?: string; industry?: string };
export type CompanyProfile = {
  name: string; site: string; pitch: string; market: string;
  buyers: Buyer[]; proof: string[]; tone: string; topics: string[]; keywords: string[];
  competitors: { name: string; domain: string; guess: boolean }[];
  /** Where a field came from: "/pricing" etc. */
  sources: Record<string, string>;
  /** Brand colors and heading font (Company › Brand). */
  colours: string[]; font: string;
  /** The profile has loaded, or failed to: screens stop waiting for it. */
  ready: boolean;
};

const str = (v: unknown) => (typeof v === "string" ? v.trim() : "");
const strs = (v: unknown) => (Array.isArray(v) ? v.map(str).filter(Boolean) : []);
const bare = (s: string) => s.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");

/** The company profile every agent reads, with fallbacks: older companies have only name, site, pitch and market. */
export function useCompanyProfile(): CompanyProfile {
  const q = useView("frame.company");
  const d = q.data?.summary as unknown as Record<string, unknown> | undefined;
  const comps = useView("frame.competitors").data?.rows as unknown as Record<string, unknown>[] | undefined;
  const c = (d?.company ?? {}) as Record<string, unknown>;
  const brand = (d?.brand ?? {}) as Record<string, unknown>;
  const lc = liveCompany();
  const name = str(c.name) || (lc?.name ?? "");
  const site = bare(str(c.site) || (lc?.site ?? ""));
  const pitch = str(c.pitch);
  const market = str(c.market);
  let buyers: Buyer[] = (Array.isArray(c.buyers) ? c.buyers : []).map((b: Record<string, unknown>) => ({ name: str(b?.name), titles: Array.isArray(b?.titles) ? strs(b.titles).join(", ") : str(b?.titles), size: str(b?.size) || undefined, industry: str(b?.industry) || undefined })).filter((b) => b.name || b.titles);
  if (!buyers.length) buyers = ((d?.icps ?? []) as Record<string, unknown>[]).map((i) => ({ name: str(i.name), titles: str(i.titles), size: str(i.size) || undefined, industry: str(i.industry) || undefined })).filter((b) => b.name || b.titles);
  // "Who you sell to" from Company brain (older companies saved it as market).
  const audience = str(c.audience);
  if (!buyers.length && (audience || market)) buyers = [{ name: audience || market, titles: "" }];
  const topics = strs(c.topics);
  const competitors = (comps ?? []).map((r) => ({ name: str(r.name), domain: str(r.domain), guess: r.guess === true || r.source === "guess" })).filter((r) => r.domain || r.name);
  return {
    name, site, pitch, market, buyers,
    proof: strs(c.proof), tone: str(c.tone) || str(brand.voice), topics,
    keywords: strs(c.keywords), competitors,
    sources: (c.sources && typeof c.sources === "object" ? c.sources : {}) as Record<string, string>,
    colours: strs(brand.colours), font: str(brand.heading),
    ready: !!d || !!q.error,
  };
}

/** "from your website", "from /pricing": where a known answer came from. */
export const fromSource = (p: CompanyProfile, field: string) => (p.sources[field] ? t("from {page}", { page: p.sources[field]! }) : p.site ? t("from your website") : t("from your company profile"));

/** A filled-in answer to confirm: the items as chips, Use these and Change. */
export function Suggested({ title, items, source, onUse, onEdit, busy, useLabel }: { title: string; items: string[]; source?: string; onUse: () => void; onEdit?: () => void; busy?: boolean; useLabel?: string }) {
  if (!items.length) return null;
  return (
    <div role="group" aria-label={title} className="flex w-full min-w-0 flex-col gap-3 rounded-2xl bg-background-primary-default p-4 ring-1 ring-border-button-default">
      <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5">
        <span className="text-body-medium text-text-primary">{title}</span>
        {source && <span className="text-body-2-regular text-text-tertiary">{source}</span>}
      </div>
      <ul className="flex flex-wrap gap-2">
        {items.map((x, i) => <li key={`${x}-${i}`} className="max-w-full truncate rounded-full bg-background-secondary-default px-3 py-1.5 text-body-2-regular text-text-primary" title={x}>{x}</li>)}
      </ul>
      <div className="flex flex-wrap gap-2">
        <Primary compact label={useLabel ?? t("Use these")} busy={busy} disabled={busy} onClick={onUse} />
        {onEdit && <Primary compact label={t("Change")} variant="ghost" disabled={busy} onClick={onEdit} />}
      </div>
    </div>
  );
}

/** "Acme (my guess)": a competitor the agents guessed, not one the company named. */
export const guessLabel = (c: { name: string; domain: string; guess: boolean }) => (c.guess ? t("{name} (my guess)", { name: c.domain || c.name }) : c.domain || c.name);

/** Topics the company could be known for: saved topics, else keywords, else what it sells. */
export const knownTopics = (p: CompanyProfile) => (p.topics.length ? p.topics : p.keywords.length ? p.keywords : p.pitch ? [p.pitch] : []).slice(0, 5);
