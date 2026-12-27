// The research report: one report per company with the business, how they sell, signals, gaps and an angle.
// Facts come from web research with their sources; the angle is written by the customer's own Claude.
// Shared by Outbound (a play step and column) and ABM (the account's Research tab).
export type Fact = { text: string; source?: string };
export type ReportCheck = { q: string; answer: "yes" | "no" | "can't tell"; source?: string };
export type Report = {
  length: "short" | "full";
  summary: string;
  business: Fact; motion: Fact; signals: (Fact & { hiring?: boolean; /** when it happened, YYYY-MM-DD */ date?: string })[]; gaps: Fact;
  /** The customer's own yes/no questions, answered with a source. */
  checks: ReportCheck[];
  citations: { title: string; url: string }[];
};
/** The angle, from the customer's Claude: written, waiting for Claude to be connected, or not asked for. */
export type Angle = { text?: string; waiting?: boolean; at: string };

export const REPORT_SOURCES: [string, string][] = [["site", "Their website"], ["linkedin", "LinkedIn page"], ["jobs", "Job posts"], ["news", "News"], ["reviews", "Reviews"], ["ads", "Ads they run"]];
export const DEFAULT_SOURCES = ["site", "linkedin", "jobs", "news"];

const norm = (t?: string) => String(t ?? "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
/** What a new report adds to the last one: new signals by their text, and the sections that changed. */
export function reportChanges(prev: Report | undefined, next: Report): string[] {
  if (!prev) return [];
  const had = new Set((prev.signals ?? []).map((s) => norm(s.text)));
  const out = next.signals.filter((s) => !had.has(norm(s.text))).map((s) => s.text);
  for (const [k, l] of [["business", "The business"], ["motion", "The motion"], ["gaps", "The gaps"]] as const) if (norm(prev[k]?.text) !== norm(next[k]?.text)) out.push(`${l} changed`);
  return out;
}
/** A short label for where a fact came from: the site's own name, never a data supplier. */
export function sourceLabel(url?: string): string {
  if (!url) return "";
  try {
    const u = new URL(url.startsWith("http") ? url : `https://${url}`); const host = u.hostname.replace(/^www\./, "");
    if (host.endsWith("linkedin.com")) return u.pathname.includes("/jobs") ? "job post" : "LinkedIn";
    if (/greenhouse|lever|workable|ashby|careers|jobs/.test(host + u.pathname)) return "job post";
    return host.split(".").slice(-2).join(".");
  } catch { return "source"; }
}
export const reportWords = (r: Report) => [r.summary, r.business.text, r.motion.text, ...r.signals.map((s) => s.text), r.gaps.text].join(" ").split(/\s+/).filter(Boolean).length;
export const sectionCount = (r: Report) => 4 + (r.checks.length ? 1 : 0);
