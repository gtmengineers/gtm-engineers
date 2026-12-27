// The app in the customer's language (12 languages, the same list and variants as the website's lib/i18n.ts).
//   t("Hidden for today")                 English text is the key (gettext style); missing → English
//   t("Saved {name}", { name })            {name} placeholders, filled after translating
//   tn(n, "{count} card", "{count} cards") plural forms by Intl.PluralRules ({count} is filled for you)
//   msg("Support") … tx(label)            mark text kept as data/ids in English; translate it where it's shown
// Catalogs are web/src/i18n/<code>.json ({ "English": "translation" }; a plural is { one, other, few?, many? }),
// each loaded on its own when that language is picked (English loads nothing). The Rust server reads the same files
// (crates/core/src/i18n.rs) for the text it sends; the web data layer tells it the language (x-gtm-lang).
// Language: the saved setting (Settings › Account, kept per person on the server and in this browser), else the Mac's
// or browser's language, else English. `xx` is a dev-only pseudo-language: [brackets] + 30% longer, to spot text
// that isn't wrapped yet and labels that overflow.
import { useSyncExternalStore } from "react";

export const LANGS = {
  en: { name: "English", tag: "en-US" },
  de: { name: "Deutsch", tag: "de-DE" },
  fr: { name: "Français", tag: "fr-FR" },
  es: { name: "Español", tag: "es-ES" },
  it: { name: "Italiano", tag: "it-IT" },
  nl: { name: "Nederlands", tag: "nl-NL" },
  pt: { name: "Português", tag: "pt-PT" },
  sv: { name: "Svenska", tag: "sv-SE" },
  da: { name: "Dansk", tag: "da-DK" },
  no: { name: "Norsk", tag: "nb-NO" },
  fi: { name: "Suomi", tag: "fi-FI" },
  ja: { name: "日本語", tag: "ja-JP" },
} as const;
export type Lang = keyof typeof LANGS;
/** A picked language, or the dev-only pseudo one. */
export type AnyLang = Lang | "xx";
export const LANG_CODES = Object.keys(LANGS) as Lang[];
export const isLang = (s: unknown): s is AnyLang => typeof s === "string" && (s in LANGS || s === "xx");

type Plural = Partial<Record<Intl.LDMLPluralRule, string>>;
type Catalog = Record<string, string | Plural>;
type Vars = Record<string, string | number | null | undefined>;

const KEY = "gtm-lang";
let lang: AnyLang = "en";
let catalog: Catalog = {};
let version = 0;
const fns = new Set<() => void>();

// Each language's file is its own chunk, fetched only when picked. en.json is the source list (not a catalog).
const FILES = import.meta.glob<Catalog>(["../../i18n/*.json", "!../../i18n/en.json"], { import: "default" });
const fileFor = (l: Lang) => FILES[`../../i18n/${l}.json`];

/** The current language ("en", "de", … or "xx"). */
export const getLang = (): AnyLang => lang;
/** The BCP 47 tag numbers, money and dates are formatted with ("en-US", "de-DE" …). */
export const localeTag = (l: AnyLang = lang): string => (l === "xx" ? "en-US" : LANGS[l].tag);

/** Follow the Mac's / browser's language when nothing is picked. Off until every screen is translated: a German Mac
 *  would otherwise open a half-German app. Picking a language in Settings › Account works either way. */
export const AUTO_DETECT = false;

/** The language from the Mac's / browser's preferred list, if we have it ("de-AT" → de, "nb" → no). */
export function systemLang(list: readonly string[] = typeof navigator !== "undefined" ? navigator.languages ?? [navigator.language] : []): Lang {
  if (!AUTO_DETECT) return "en";
  for (const x of list) {
    const base = String(x).toLowerCase().split(/[-_]/)[0]!;
    const code = base === "nb" || base === "nn" ? "no" : base;
    if (code in LANGS) return code as Lang;
  }
  return "en";
}
/** The language saved in this browser, if any. */
export function savedLang(): AnyLang | null {
  try { const s = localStorage.getItem(KEY); return isLang(s) ? s : null; } catch { return null; }
}

/** Load a language and make it current (re-renders every screen that uses useLang / the I18nRoot). */
export async function setLang(next: AnyLang, o: { save?: boolean } = {}): Promise<void> {
  // The pseudo-language knows the English list (dev only), so text that isn't marked for translation stays plain.
  const cat = next === "en" ? {} : next === "xx" ? await import("../../i18n/en.json").then((m) => m.default as unknown as Catalog).catch(() => ({})) : ((await fileFor(next)?.().catch(() => null)) ?? {});
  if (o.save) { try { localStorage.setItem(KEY, next); } catch { /* private mode */ } }
  if (next === lang && version > 0) return;
  lang = next; catalog = cat; version++;
  if (typeof document !== "undefined") document.documentElement.lang = next === "xx" ? "en" : localeTag(next);
  for (const f of fns) f();
}
/** Before the first render: the saved language, else the system's. */
export const initI18n = () => setLang(savedLang() ?? systemLang());

export function onLangChange(fn: () => void): () => void { fns.add(fn); return () => { fns.delete(fn); }; }
/** Re-render on a language change; returns the current language. */
export const useLang = (): AnyLang => useSyncExternalStore(onLangChange, getLang, () => "en" as AnyLang);

// ---------------------------------------------------------------------------------------------------------- text

const fill = (s: string, v?: Vars) => (v ? s.replace(/\{(\w+)\}/g, (m, k: string) => (v[k] === undefined || v[k] === null ? m : String(v[k]))) : s);

/** Pseudo-language: [bracketed], accented and ~30% longer, placeholders kept. */
const ACC: Record<string, string> = { a: "á", e: "é", i: "í", o: "ö", u: "ü", A: "Å", E: "É", I: "Î", O: "Ö", U: "Ü", c: "ç", n: "ñ" };
export function pseudo(s: string): string {
  const parts = s.split(/(\{\w+\})/g).map((p) => (/^\{\w+\}$/.test(p) ? p : p.replace(/[aeiouAEIOUcn]/g, (c) => ACC[c] ?? c)));
  const letters = s.replace(/\{\w+\}/g, "").length;
  return `[${parts.join("")}${"·".repeat(Math.ceil(letters * 0.3))}]`;
}

/** Translate English text (the key). `{name}` placeholders are filled from vars. Missing → English. */
export function t(english: string, vars?: Vars): string {
  if (lang === "en") return fill(english, vars);
  if (lang === "xx") return fill(/^\[.*\]$/s.test(english) ? english : pseudo(english), vars);
  const x = catalog[english];
  return fill(typeof x === "string" && x ? x : english, vars);
}

/** Marks English text for translation without translating it yet: data that's also used as an id (a sidebar link's
 *  label the code compares) keeps its English, and the screen shows it with tx(). */
export const msg = <S extends string>(english: S): S => english;
/** Translates text known only at run time (a label marked with msg(), a line from the server). Missing → as is. */
export const tx = (s: string, vars?: Vars): string => (lang === "xx" && !/^\[.*\]$/s.test(s) && !(s in catalog) ? fill(s, vars) : t(s, vars));

const rules = new Map<string, Intl.PluralRules>();
const plural = (n: number) => { const tag = localeTag(); let r = rules.get(tag); if (!r) rules.set(tag, (r = new Intl.PluralRules(tag))); return r.select(n); };

/** A count with its plural form: tn(3, "{count} card", "{count} cards"). The key is the "one" text; a catalog keeps
 *  each plural category the language needs ({ one, other } for most, Japanese only { other }). */
export function tn(count: number, one: string, other: string, vars?: Vars): string {
  const v = { count: fmtNumber(count), ...vars };
  if (lang === "en") return fill(count === 1 ? one : other, v);
  if (lang === "xx") return fill(pseudo(count === 1 ? one : other), v);
  const x = catalog[one];
  const forms: Plural = typeof x === "object" && x ? x : {};
  const s = forms[plural(count)] || forms.other || (count === 1 ? one : other);
  return fill(s, v);
}

// ------------------------------------------------------------------------------------------- numbers and lists

/** 1,234 (en) · 1.234 (de) · 1 234 (fr). */
export const fmtNumber = (n: number, o?: Intl.NumberFormatOptions) => (Number.isFinite(n) ? n.toLocaleString(localeTag(), o) : String(n));
/** 0.42 → "42%" (en) / "42 %" (de). */
export const fmtPercent = (x: number, digits = 0) => fmtNumber(x, { style: "percent", maximumFractionDigits: digits });
/** ["a", "b", "c"] → "a, b, and c" / "a, b und c". */
export const fmtList = (xs: string[], type: "conjunction" | "disjunction" = "conjunction") => new Intl.ListFormat(localeTag(), { style: "long", type }).format(xs);
/** "3 days ago", "in 2 hours". */
export const fmtRelative = (n: number, unit: Intl.RelativeTimeFormatUnit) => new Intl.RelativeTimeFormat(localeTag(), { numeric: "auto" }).format(n, unit);

/** The headers that tell the server which language to answer in. */
export const langHeaders = (): Record<string, string> => (lang === "en" ? {} : { "x-gtm-lang": lang });
