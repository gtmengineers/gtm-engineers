// The publish check: a page can't go live on the customer's own domain while it still carries the
// sample proof every design and new section starts with: made-up people and companies, quotes, logos, numbers, prices
// and dates, or a placeholder ("[Customer 1]", "Your company", example.com links). Server (setLive, approveAll) and
// editor (the Publish button) run the same check. Pure; server and browser.
import { FIELDS, KIND_LABEL, lines, type Kind, type Section } from "./lp";
import { DESIGNS } from "./lp-designs";
import { sampleFields } from "./lp-edit";
import { FIRMS, TOPICS, topicOf } from "./lp-samples";
import type { PageVersion } from "./lp-versions";

export type PublishProblem = { sid: string; section: string; what: string };

/** Fields that are never words a visitor reads as a claim: links, looks, form fields, buttons, the legal line. */
const SKIP = new Set(["link", "link2", "image", "illo", "video", "theme", "look", "colors", "mock", "bg", "fields", "button", "button2", "form_title",
  "legal", "legal_links", "rows", "shot_title", "edition", "length", "partner"]);
/** Fields that hold proof: any line left from a sample is flagged, number or not. */
const PROOF: Partial<Record<Kind, string[]>> = {
  hero: ["logos", "kpis", "stats"], logos: ["names", "quote", "who"], case: ["title", "body", "metric", "quote", "who", "stats", "before", "after", "cases"],
  quote: ["quote", "who", "items"], numbers: ["items"], speakers: ["items", "when"], pricing: ["plans"],
};
/** A line that states a fact: a share, a price, a count with +, a multiple, a certification, a year. "Week 1" or
 *  "a 30-minute call" are plans, not claims. */
const CLAIM = /%|\$|\d[\d,]*\+|\b\d+(\.\d+)?x\b|\btimes\b|\btwice\b|\bSOC 2\b|\bISO \d|\bHIPAA\b|\b20\d\d\b/i;
const norm = (t: string) => t.replace(/\{\{[^}]*\}\}/g, "{}").replace(/\s+/g, " ").trim().toLowerCase();
const Y = "\u0001", O = "\u0002", B = "\u0003";
const esc = (t: string) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

type Corpus = { exact: Map<string, Kind | "any">; loose: RegExp[]; names: RegExp; firms: RegExp };
let corpus: Corpus | null = null;
function build(): Corpus {
  const exact = new Map<string, Kind | "any">(); const loose: string[] = []; const names = new Set<string>(); const firms = new Set<string>(FIRMS);
  const add = (kind: Kind, key: string, value: string) => {
    if (SKIP.has(key) || !value) return;
    const proof = PROOF[kind]?.includes(key);
    for (const l of lines(value)) {
      // People and companies named in quotes, stories and speaker lists ("Name · Title, Company" / "Name | Title, Company").
      const who = l.split(" | ").find((c) => / · /.test(c)) ?? (kind === "speakers" ? l : "");
      const m = who.match(/^([A-Z][a-z]+ [A-Z][a-z]+)\s*(?:·|\|)/); if (m) names.add(m[1]!);
      const co = who.match(/, ([A-Z][\w&’' ]+)$/); if (co) firms.add(co[1]!.trim());
      if (!proof && !CLAIM.test(l)) continue;
      const n = norm(l); if (n.length < 3) continue;
      if (/[\u0001-\u0003]/.test(n)) loose.push(`^${esc(n).replace(/[\u0001-\u0003]/g, ".+?")}$`); else exact.set(n, kind);
    }
  };
  for (const d of DESIGNS) for (const s of d.build({ you: Y, offer: O, buyer: B }, topicOf(d.topic)).sections) for (const [k, v] of Object.entries(s.f)) add(s.kind, k, v);
  for (const kind of Object.keys(FIELDS) as Kind[]) for (const [k, v] of Object.entries(sampleFields(kind, Y))) add(kind, k, v);
  for (const t of Object.values(TOPICS)) { add("numbers", "items", t.stats); add("quote", "items", t.quotes); add("speakers", "items", t.people); add("case", "who", t.story.who); firms.add(t.story.co); }
  const alt = (xs: Iterable<string>) => new RegExp(`\\b(${[...xs].sort((a, b) => b.length - a.length).map(esc).join("|")})\\b`);
  return { exact, loose: [...new Set(loose)].map((r) => new RegExp(r)), names: alt(names), firms: alt(firms) };
}

/** What a field still has from the samples, in a few words (or null). */
function finds(c: Corpus, kind: Kind, key: string, value: string): string[] {
  const out: string[] = [];
  if (/\[[A-Z][^\]]{1,60}\]/.test(value)) out.push(`placeholder ${value.match(/\[[A-Z][^\]]{1,60}\]/)![0]}`);
  if (/\b(Your company|What you sell)\b/.test(value.replace(/\{\{[^}]*\}\}/g, ""))) out.push("placeholder “Your company”");
  if (key === "social" && /\/(@)?example\b/.test(value)) { out.push("sample social links"); return out; }
  if (SKIP.has(key)) return out;
  const nm = value.match(c.names); if (nm) out.push(`sample person ${nm[1]}`);
  const fm = value.match(c.firms); if (fm) out.push(`sample company ${fm[1]}`);
  if (nm || fm) return out;
  const proof = PROOF[kind]?.includes(key);
  for (const l of lines(value)) {
    const n = norm(l);
    if (!c.exact.has(n) && !c.loose.some((r) => r.test(n))) continue;
    out.push(proof ? (kind === "pricing" ? "sample prices" : kind === "speakers" && key === "when" ? "sample date" : "sample proof") : "made-up claim");
    out.push(`“${l.length > 48 ? `${l.slice(0, 46)}…` : l}”`);
    break;
  }
  return out;
}

/** Everything still left from the samples, one row per section (hidden sections and draft versions skipped). */
export function publishCheck(page: { sections: Section[]; versions?: PageVersion[]; sample?: boolean; site?: unknown }): PublishProblem[] {
  if (page.sample || page.site) return [];   // the Fernway demo page; a page on the customer's own site (their words)
  const c = (corpus ??= build());
  const out: PublishProblem[] = [];
  const push = (s: Section, f: Record<string, string>, where = "") => {
    const what = [...new Set(Object.entries(f).flatMap(([k, v]) => (typeof v === "string" ? finds(c, s.kind, k, v) : [])))];
    if (what.length) out.push({ sid: s.id, section: `${KIND_LABEL[s.kind]}${where}`, what: what.slice(0, 3).join(" · ") });
  };
  for (const s of page.sections) if (!s.hidden) push(s, s.f);
  for (const v of page.versions ?? []) {
    if (v.status === "draft") continue;
    for (const [sid, o] of Object.entries(v.overrides ?? {})) {
      const s = page.sections.find((x) => x.id === sid); if (!s || !o?.fields || (s.hidden && o.hidden !== false) || o.hidden) continue;
      push(s, Object.fromEntries(Object.entries(o.fields).filter(([, x]) => typeof x === "string")) as Record<string, string>, ` · ${v.name}`);
    }
  }
  return out;
}
/** A link that works once saved (a bare "acme.com" or an email address gets its https:// or mailto: on save). */
export function linkWorks(link: string): boolean {
  const v = link.trim();
  if (!v || /^\{\{(company\.logo|you\.customer_logo)(\|[^{}]*)?\}\}$/.test(v)) return true;
  const x = v.replace(/\{\{[^}]*\}\}/g, "x"); const y = /^tel:/i.test(x) ? x.replace(/\s+/g, "") : x;
  return /^(https?:\/\/[^\s"'<>]+|mailto:[^\s"'<>@]+@[^\s"'<>]+|tel:\+?[0-9().;=-]+|#[A-Za-z0-9_-]*|\/[^\s"'<>]*)$/i.test(y)
    || /^([a-z0-9-]+\.)+[a-z]{2,}([/?#][^\s"'<>]*)?$/i.test(v) || /^[^\s@:/"'<>]+@([a-z0-9-]+\.)+[a-z]{2,}$/i.test(v);
}
/** Links that don't work, one row per field (the server refuses to publish them; hidden sections and draft versions skipped). */
export function linkProblems(page: { sections: Section[]; versions?: PageVersion[]; sample?: boolean }): PublishProblem[] {
  if (page.sample) return [];
  const out: PublishProblem[] = [];
  const push = (s: Section, f: Record<string, unknown>, where = "") => {
    for (const x of FIELDS[s.kind] ?? []) { const v = f[x.key]; if (x.link && typeof v === "string" && !linkWorks(v)) out.push({ sid: s.id, section: `${KIND_LABEL[s.kind]}${where}`, what: `${x.label} “${v.length > 48 ? `${v.slice(0, 46)}…` : v}” won’t work` }); }
  };
  for (const s of page.sections) if (!s.hidden) push(s, s.f);
  for (const v of page.versions ?? []) if (v.status !== "draft") for (const [sid, o] of Object.entries(v.overrides ?? {})) {
    const s = page.sections.find((x) => x.id === sid); if (s && o && !o.hidden && (!s.hidden || o.hidden === false)) push(s, o.fields ?? {}, ` · ${v.name}`);
  }
  return out;
}
export const problemLine = (ps: PublishProblem[]) => `${ps.length} ${ps.length === 1 ? "section has" : "sections have"} sample words left: ${ps.slice(0, 3).map((p) => p.section).join(", ")}${ps.length > 3 ? "…" : ""}`;
