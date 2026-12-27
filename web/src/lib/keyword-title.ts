// A keyword as a title: sentence case, with acronyms kept as they're written:
// "dpdp act 2023" → "DPDP act 2023", "cert-in empanelled auditors" → "CERT-In empanelled auditors".
const ACRONYMS: Record<string, string> = Object.fromEntries([
  "ai", "llm", "llms", "dpdp", "dpdpa", "iso", "soc", "mdr", "edr", "xdr", "siem", "soar", "vapt", "owasp", "uae", "us", "usa", "uk", "eu",
  "seo", "aeo", "geo", "crm", "erp", "api", "apis", "b2b", "b2c", "pci", "dss", "gdpr", "hipaa", "nist", "ceh", "oscp", "oswe", "cspm",
  "cnapp", "grc", "dfir", "noc", "mssp", "msp", "ciso", "cto", "cfo", "ceo", "cmo", "iot", "ot", "kyc", "aml", "rbi", "sebi", "sla", "roi", "kpi",
  "cpc", "ppc", "ctr", "abm", "gtm", "sso", "mfa", "iam", "pam", "dlp", "ddos", "vpn", "ztna", "sase", "nbfc", "hr", "it", "ui", "ux", "faq", "pdf", "clm",
].map((w) => [w, w.toUpperCase()]));
// Brand names as their owners write them (the demo's competitors included): "ironclad alternative" → "Ironclad alternative".
const SPECIAL: Record<string, string> = { ironclad: "Ironclad", juro: "Juro", pandadoc: "PandaDoc", contractworks: "ContractWorks", spotdraft: "SpotDraft", docusign: "DocuSign", salesforce: "Salesforce", notion: "Notion", slack: "Slack", vs: "vs", saas: "SaaS", clickup: "ClickUp", hubspot: "HubSpot", "cert-in": "CERT-In", vciso: "vCISO", ptaas: "PTaaS", iaas: "IaaS", paas: "PaaS", ios: "iOS", "e-commerce": "e-commerce" };

/** The keyword inside a sentence: acronyms and brand casing fixed, the first letter left as is ("what is SaaS contract management?"). */
export function keywordCase(k: string): string {
  return keywordTitle(`x ${k.trim()}`).slice(2);
}

export function keywordTitle(k: string): string {
  const words = k.trim().split(/(\s+)/).map((w) => {
    const low = w.toLowerCase();
    if (SPECIAL[low]) return SPECIAL[low];
    if (ACRONYMS[low]) return ACRONYMS[low];
    // Short words with no vowels are acronyms too ("dpdp", "ctr").
    if (/^[bcdfghjklmnpqrstvwxz]{2,5}$/.test(low)) return low.toUpperCase();
    return w;
  });
  const t = words.join("");
  return t.charAt(0).toUpperCase() + t.slice(1);
}

// Brand names and acronyms a sentence must never show lower case ("saas" → "SaaS"). Only unambiguous words: never "it",
// "us" or "ot", which are also English.
const FIX_WORDS: Record<string, string> = { ironclad: "Ironclad", pandadoc: "PandaDoc", contractworks: "ContractWorks", spotdraft: "SpotDraft", saas: "SaaS", clm: "CLM", crm: "CRM", hubspot: "HubSpot", clickup: "ClickUp", seo: "SEO", b2b: "B2B", gdpr: "GDPR", sla: "SLA", slas: "SLAs", roi: "ROI", api: "API", apis: "APIs", faq: "FAQ", faqs: "FAQs", pdf: "PDF", llm: "LLM", llms: "LLMs" };
const FIX_RE = new RegExp(`(?<![\\w/.-])(${Object.keys(FIX_WORDS).join("|")})(?![\\w/-]|\\.\\w)`, "gi");
/** Text with brand names and acronyms cased; everything else untouched. URLs and paths are skipped. */
export function fixCasing(t: string): string {
  return t.replace(FIX_RE, (m) => FIX_WORDS[m.toLowerCase()] ?? m);
}
/** Demo drafts saved before the casing fix: headings, questions, titles and paragraphs cased in place. */
export function fixCasingDeep<T>(x: T, key = ""): T {
  if (typeof x === "string") return (/^(text|h|question|title|meta|angle|line|body)$/.test(key) ? fixCasing(x) : x) as T;
  if (Array.isArray(x)) return x.map((v) => fixCasingDeep(v, key === "body" || key === "titles" ? "text" : "")) as T;
  if (x && typeof x === "object") return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, fixCasingDeep(v, k)])) as T;
  return x;
}

/** One key per search, so "contract renewal reminder" and "contract renewal reminders" count as the same page (*  the plan offered both and bulk add made two pages that compete with each other). */
export function keywordKey(k: string): string {
  return k.toLowerCase().replace(/[^a-z0-9 ]+/g, " ").split(/\s+/).filter(Boolean)
    .map((w) => (w.length > 4 && /(ches|shes|xes|sses)$/.test(w) ? w.slice(0, -2) : w.length > 3 && /[^s]s$/.test(w) ? w.slice(0, -1) : w)).join(" ");
}
