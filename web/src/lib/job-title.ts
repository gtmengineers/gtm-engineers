// Job titles in title case the way people write them: "Head of Operations", "VP of Sales", "CEO and Founder".
// Small words stay lowercase (except first), known short forms are upper case, and words that already carry their own
// mixed case ("SaaS", "iOS", "McKinsey") are left alone. Safe to run on a title that's already right.
const SMALL = new Set(["of", "and", "the", "for", "to", "in", "at", "on", "a", "an", "by", "with", "or", "&"]);
const UPPER = new Set(["ceo", "cto", "coo", "cfo", "cmo", "cro", "cio", "ciso", "cpo", "cso", "vp", "svp", "evp", "avp", "gm", "hr", "it", "pr", "ux", "ui", "qa", "seo", "gtm", "b2b", "saas", "smb", "emea", "apac", "us", "uk", "ai", "ml", "bd", "sdr", "bdr", "ae", "csm", "revops", "pmm"]);
const SPECIAL: Record<string, string> = { saas: "SaaS", revops: "RevOps" };

export function jobTitle(t: string): string {
  let first = true;
  return String(t ?? "").trim().replace(/\s+/g, " ").replace(/[A-Za-z&][A-Za-z0-9&'’.-]*/g, (w) => {
    const low = w.toLowerCase(), isFirst = first; first = false;
    if (SPECIAL[low]) return SPECIAL[low]!;
    if (UPPER.has(low)) return low.toUpperCase();
    if (!isFirst && SMALL.has(low)) return low;
    // Mixed case already ("SaaS", "McKinsey", "iOS"): theirs.
    if (/[a-z]/.test(w) && /[A-Z]/.test(w.slice(1))) return w;
    return low.charAt(0).toUpperCase() + low.slice(1);
  });
}
