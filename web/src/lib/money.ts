// Every amount on screen, in dollars (the OpenRouter model). Server amounts arrive in cents ("credits",
// 1 = $0.01, fractions allowed); show them with `cents()`. Small costs keep their real digits ($0.00014), so a person
// sees exactly what a run costs; $1 and up shows cents ($12.50).
// In another language (lib/i18n) the same digits follow its conventions ("1.234,50 $" in German); English is unchanged.
import { getLang, localeTag, t } from "./i18n";
export const CENT = 0.01;

/** $1,234.50 · $0.42 · $0.017 · $0.00014 · $0. `per` adds a unit ("/row"). */
export function money(usd: number, per?: string): string {
  const n = Number(usd);
  if (!Number.isFinite(n) || n === 0) return `$0${per ? `/${per}` : ""}`;
  const a = Math.abs(n), sign = n < 0 ? "−" : "";
  let s: string;
  if (a >= 1) s = a.toLocaleString("en-US", { minimumFractionDigits: a % 1 ? 2 : 0, maximumFractionDigits: 2 });
  else if (a >= 0.1) s = a.toFixed(2);
  else {
    // Two significant digits, at most six decimals: 0.017, 0.0035, 0.00014.
    const d = Math.min(6, Math.max(2, 1 - Math.floor(Math.log10(a))));
    s = a.toFixed(d).replace(/(\.\d*?[1-9])0+$/, "$1");
    if (Number(s) === 0) s = "0.000001";
  }
  if (getLang() !== "en" && getLang() !== "xx") {
    const dec = s.includes(".") ? s.split(".")[1]!.length : 0;
    return `${sign}${a.toLocaleString(localeTag(), { style: "currency", currency: "USD", currencyDisplay: "narrowSymbol", minimumFractionDigits: dec, maximumFractionDigits: dec })}${per ? `/${per}` : ""}`;
  }
  return `${sign}$${s}${per ? `/${per}` : ""}`;
}

/** Cents from the server (the old "credits") in dollars. */
export const cents = (c: number, per?: string) => money(Number(c) * CENT, per);

/** "about $0.003" before a run; "free" when it costs nothing. */
export const about = (c: number, per?: string) => (Number(c) > 0 ? t("about {price}", { price: cents(c, per) }) : t("free"));
