// Company Brain: what the agents know about the company, learned from what they see and what you change.
// Six kinds: profile blocks (Company · Voice · Audiences, always loaded), facts (dated, expire), preferences (from
// your edits and rejections), insights (numbers worked out in code; "Early signal" until they pass the evidence bar),
// procedures (how-tos) and the History of replaced facts. Customers see source names like "LinkedIn analytics" or
// "Your edits", never suppliers.
import type { Context } from "./types";
import { isLive } from "./mode";

export type BrainAgent = "search" | "social" | "newsletter" | "outbound" | "creatives" | "watch";
export const BRAIN_AGENTS: BrainAgent[] = ["search", "social", "newsletter", "outbound", "creatives", "watch"];
export type MemType = "profile" | "fact" | "preference" | "insight" | "procedure";
export type MemStatus = "active" | "early" | "outdated";
export type ProfileBlock = "company" | "voice" | "audiences";
export type Evidence = { source: string; count: number; detail: string };
/** A learned result's numbers. `need` is the evidence bar in words; `passed` is computed from the counts, not guessed. */
export type MemStats = { metric: string; a: { label: string; n: number; value: string }; b: { label: string; n: number; value: string }; window: string; need: string; have: string; passed: boolean };
export type Memory = {
  id: string;
  type: MemType;
  block?: ProfileBlock;
  scope: BrainAgent[] | "all";
  text: string;
  status: MemStatus;
  /** 0–1; shown as Low / Medium / High. */
  confidence: number;
  valid_from: string;
  valid_to?: string;
  pinned: boolean;
  user_edited: boolean;
  origin: "website" | "setup" | "agents" | "you";
  evidence: Evidence[];
  stats?: MemStats;
  /** The memory this one replaced (History). */
  supersedes?: string;
  /** New data disagrees with a memory you own: shown as a badge, never applied on its own. */
  conflict?: string;
  /** Added by a Knowledge source under Brand; removed with it. */
  sourceId?: string;
  /** Which section of the Knowledge sheet it sits in, when the type alone doesn't say. */
  section?: SheetSection;
  /** A suggestion the agents learned: shown under "Needs a look" with Keep · Edit · Dismiss, and no agent reads
   * it until you Keep it (or edit it, which keeps it). Dismiss deletes it with Undo. */
  pending?: boolean;
  /** Learned before suggestions needed your OK: already in use, so it stays in use (no surprise removals) and
   * still waits under "Needs a look" for Keep / Dismiss. New learned facts use `pending`. */
  review?: boolean;
  /** A replaced fact you've looked at: it stays in History but leaves "Needs a look". */
  seen?: boolean;
};
export type BrainState = { mems: Memory[]; removed?: { m: Memory; at: number } };

/** The evidence bars, in one place. */
export const BAR = {
  linkedin: { perGroup: 12, weeks: 4, words: "12 posts in each group over 4+ weeks" },
  outbound: { early: 300, proof: 2500, words: "about 300 sends in each group" },
  search: { days: 14, words: "14+ days after the change; moves under 3 positions are noise" },
  newsletter: { perGroup: 6, words: "6 issues in each group" },
};

export const sourceLine = (m: Memory) => m.evidence.map((e) => `${e.count} ${e.detail}`).join(" · ");
export const confidenceWord = (c: number) => (c >= 0.75 ? "High" : c >= 0.5 ? "Medium" : "Low");
export const usedBy = (m: Memory): BrainAgent[] => (m.scope === "all" ? BRAIN_AGENTS : m.scope);
// ---- the Knowledge sheet -------------------------------------------------------------------------------------------
/** Sections named after a marketer's questions, in this order. History sits at the end as a quiet row. */
export type SheetSection = "sell" | "who" | "proof" | "competitors" | "showup" | "voice" | "rules" | "works";
export const SHEET: { key: SheetSection; title: string; note: string; add?: string; pic: string }[] = [
  { key: "sell", title: "What we sell", note: "From your website and files", add: "Add a fact", pic: "abm-handoffs" },
  { key: "who", title: "Who we sell to", note: "Full profile in ICP", add: "Add a buyer", pic: "abm-committee" },
  { key: "proof", title: "Proof", note: "Agents quote these as written", add: "Add proof", pic: "pr-listings" },
  { key: "competitors", title: "Competitors", note: "Watched daily", add: "Add a fact", pic: "abm-accounts" },
  { key: "showup", title: "Where we show up", note: "Search and AI answers", add: "Add a fact", pic: "se-keywords" },
  { key: "voice", title: "Voice", note: "Colors and fonts are in Brand", add: "Add a voice note", pic: "se-ai" },
  { key: "rules", title: "Rules", note: "Learned from your edits", add: "Add a rule", pic: "li-write" },
  { key: "works", title: "What works", note: "From your own results · early ones aren't used yet", pic: "li-infographic" },
];
const SHOWUP_SOURCES = new Set(["Search data", "AI answers", "Search Console"]);
/** The section a memory sits in. Replaced facts go to History. */
export function sectionOf(m: Memory): SheetSection | "history" {
  if (m.status === "outdated") return "history";
  if (m.section) return m.section;
  if (m.type === "insight") return "works";
  if (m.type === "preference") return "rules";
  if (m.type === "procedure" || m.block === "voice") return "voice";
  if (m.block === "audiences") return "who";
  if (/^Competitors:/.test(m.text) || m.evidence.some((e) => e.source === "Competitor monitoring")) return "competitors";
  if (m.evidence.some((e) => SHOWUP_SOURCES.has(e.source))) return "showup";
  return "sell";
}
/** A replaced fact still worth a look: replaced in the last 7 days and not yet seen. */
export const freshlyReplaced = (m: Memory) => m.status === "outdated" && !m.seen && !!m.valid_to && Date.now() - Date.parse(m.valid_to) < 7 * 864e5;
/** Everything waiting for you: new data that disagrees with your fact, facts the agents learned, facts just replaced. */
export const needsLook = (mems: Memory[]) => mems.filter((m) => (m.status !== "outdated" && (!!m.conflict || !!m.review || !!m.pending)) || freshlyReplaced(m));
/** What an agent may read: active, and not a suggestion still waiting for your OK. */
export const readable = (m: Memory) => m.status === "active" && !m.pending;
/** "7 of 12 carousels" -> 0.58, for an early signal's progress bar. */
export function progressOf(m: Memory): number | null {
  const x = m.stats?.have.match(/([\d,]+) of ([\d,]+)/); if (!x) return null;
  const a = Number(x[1]!.replace(/,/g, "")), b = Number(x[2]!.replace(/,/g, ""));
  return b > 0 ? Math.min(1, a / b) : null;
}
/** US dates: "Oct 18". */
export const usDate = (d: string) => new Date(d.length === 10 ? `${d}T12:00:00` : d).toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "America/New_York" });
/** The quiet source on the right of a row: the file name for files, else the first source in words. */
export function shortSource(m: Memory): string {
  const e = m.evidence[0]; if (!e) return m.origin === "you" ? "You" : "";
  if (e.source === "You") return "You typed it";
  if (/^files? · /.test(e.detail)) return e.detail.replace(/^files? · /, "");
  if (e.source === "Competitor monitoring") return `Pricing page · ${usDate(m.valid_from)}`;
  if (e.source === "Your website") return `Your website · ${e.count} page${e.count === 1 ? "" : "s"}`;
  return m.evidence.map((x) => `${x.count} ${x.detail}`).join(" · ");
}

/** Which tab a memory lived on in the older tabbed layout (kept for old links like ?tab=rules). */
export const tabOf = (m: Memory): "company" | "voice" | "audiences" | "learned" | "rules" | "history" =>
  m.status === "outdated" ? "history"
  : m.type === "profile" ? m.block!
  : m.type === "insight" ? "learned"
  : m.type === "preference" ? "rules"
  : m.type === "procedure" ? "voice"
  : m.block ?? "company";

// ---- demo seed ------------------------------------------------------------------------------------------------------------
const d = (daysAgo: number) => { const x = new Date(); x.setDate(x.getDate() - daysAgo); return x.toISOString().slice(0, 10); };
let n = 0; const id = () => `m${++n}`;
const mem = (m: Omit<Memory, "id" | "pinned" | "user_edited" | "status" | "confidence" | "valid_from"> & Partial<Pick<Memory, "pinned" | "user_edited" | "status" | "confidence" | "valid_from">> & { id?: string }): Memory =>
  ({ id: m.id ?? id(), pinned: false, user_edited: false, status: "active", confidence: 0.8, valid_from: d(30), ...m });
const stat = (s: Omit<MemStats, "passed">, passed: boolean): MemStats => ({ ...s, passed });

export function seedBrain(ctx: Context | null, tone?: string, competitors?: string[]): BrainState {
  if (isLive()) return liveBrain(ctx, tone, competitors);
  // Built from the list you confirmed, never a fixed demo string.
  const rivals = competitors?.length ? (competitors.length > 1 ? `${competitors.slice(0, -1).join(", ")} and ${competitors.at(-1)}` : competitors[0]!) : "Ironclad, PandaDoc, Juro, ContractWorks and SpotDraft";
  n = 0;
  const company = ctx?.company ?? "Fernway";
  const offers = ctx?.offerings?.filter(Boolean).join(", ") || "contract repository, renewal reminders, clause library, e-signature, approval workflows";
  const ironcladOld = mem({ id: "m-ironclad-49", type: "fact", block: "company", scope: ["watch", "search", "outbound"], text: "Ironclad has a Starter plan at $49 a month.", status: "outdated", origin: "agents", valid_from: d(70), valid_to: d(27), confidence: 0.9, evidence: [{ source: "Competitor monitoring", count: 1, detail: "pricing page read" }] });
  const mems: Memory[] = [
    // Profile blocks: always loaded, seeded from the website scan and setup.
    mem({ type: "profile", block: "company", scope: "all", text: `${company} sells contract management software for teams without a full legal department: ${offers}.`, origin: "website", confidence: 0.95, valid_from: d(40), evidence: [{ source: "Your website", count: 6, detail: "pages read" }, { source: "Setup", count: 1, detail: "answer" }] }),
    mem({ type: "profile", block: "company", scope: ["search", "outbound", "watch", "social"], text: `Competitors: ${rivals}. Never name them in published copy without your yes.`, origin: "setup", confidence: 0.95, valid_from: d(40), pinned: true, evidence: [{ source: "Setup", count: 1, detail: "list you confirmed" }] }),
    mem({ type: "profile", block: "voice", scope: ["search", "social", "newsletter", "outbound", "creatives"], text: tone || "Plain, practical, a little dry. Short sentences. No legal jargon unless it's explained.", origin: "website", confidence: 0.85, valid_from: d(40), evidence: [{ source: "Your website", count: 6, detail: "pages read" }, { source: "Your edits", count: 14, detail: "edits" }] }),
    mem({ type: "profile", block: "audiences", scope: "all", text: ctx?.buyers || "Operations and legal leads at 10–200 person companies who handle contracts without a full legal team.", origin: "setup", confidence: 0.9, valid_from: d(40), evidence: [{ source: "Setup", count: 1, detail: "answer" }, { source: "Your CRM", count: 38, detail: "won deals" }] }),
    mem({ type: "profile", block: "audiences", scope: ["outbound", "social", "newsletter"], text: "Head of Operations: owns renewals and approvals; the pain is finding out a contract renewed from the invoice.", origin: "agents", confidence: 0.75, valid_from: d(21), evidence: [{ source: "Replies", count: 11, detail: "positive replies" }, { source: "Your CRM", count: 9, detail: "won deals with this title" }] }),
    mem({ type: "profile", block: "audiences", scope: ["outbound", "social"], pending: true, text: "Legal Counsel at 50–200 person companies: cares about clause control more than speed.", origin: "agents", confidence: 0.6, valid_from: d(14), evidence: [{ source: "Replies", count: 4, detail: "positive replies" }] }),
    // Facts: dated, expire.
    ironcladOld,
    mem({ type: "fact", block: "company", scope: ["watch", "search", "outbound"], text: "Ironclad removed its Starter plan; the cheapest plan is now 'Contact sales'.", origin: "agents", valid_from: d(27), confidence: 0.9, supersedes: ironcladOld.id, evidence: [{ source: "Competitor monitoring", count: 2, detail: "pricing page reads" }] }),
    mem({ type: "fact", block: "company", scope: ["watch", "search", "outbound"], text: "SpotDraft raised Business from $49 to $59 a seat.", origin: "agents", pending: true, valid_from: d(1), confidence: 0.9, evidence: [{ source: "Competitor monitoring", count: 1, detail: "pricing page read" }] }),
    mem({ type: "fact", block: "company", scope: ["search"], text: "'contract templates' is the biggest search gap: 2,400 a month, three competitors in the top 3, you don't rank.", origin: "agents", valid_from: d(6), confidence: 0.85, evidence: [{ source: "Search data", count: 20, detail: "keywords compared" }] }),
    mem({ type: "fact", block: "company", scope: ["search"], text: "ChatGPT names Juro, not you, for 'contract management for startups'.", origin: "agents", valid_from: d(3), confidence: 0.7, evidence: [{ source: "AI answers", count: 3, detail: "checks this week" }] }),
    // Insights: worked out in code against the evidence bar.
    mem({ type: "insight", scope: ["social"], text: "Posts with a number in the first line get 1.8× the impressions of posts without one.", origin: "agents", valid_from: d(9), confidence: 0.8, evidence: [{ source: "LinkedIn analytics", count: 36, detail: "posts" }],
      stats: stat({ metric: "Impressions per post", a: { label: "Number in the first line", n: 14, value: "3,900" }, b: { label: "No number", n: 22, value: "2,150" }, window: "9 weeks · held in both halves", need: BAR.linkedin.words, have: "14 and 22 posts over 9 weeks" }, true) }),
    mem({ type: "insight", scope: ["social", "creatives"], status: "early", text: "PDF carousels may get about 2× the engagement of text posts.", origin: "agents", valid_from: d(5), confidence: 0.4, evidence: [{ source: "LinkedIn analytics", count: 26, detail: "posts" }],
      stats: stat({ metric: "Engagement rate", a: { label: "Carousel", n: 7, value: "4.1%" }, b: { label: "Text", n: 19, value: "2.0%" }, window: "6 weeks", need: BAR.linkedin.words, have: "7 of 12 carousels" }, false) }),
    mem({ type: "insight", scope: ["outbound"], status: "early", text: "First lines that mention the open role may get more replies than ones that don't.", origin: "agents", valid_from: d(4), confidence: 0.35, evidence: [{ source: "Replies", count: 322, detail: "sends" }],
      stats: stat({ metric: "Reply rate", a: { label: "Mentions the role", n: 142, value: "6.1%" }, b: { label: "Doesn't", n: 180, value: "3.4%" }, window: "3 weeks", need: BAR.outbound.words, have: "142 of 300 sends" }, false) }),
    mem({ type: "insight", scope: ["search"], text: "Pages refreshed with this year's numbers regained 3.2 positions on average.", origin: "agents", valid_from: d(12), confidence: 0.75, evidence: [{ source: "Search Console", count: 5, detail: "pages refreshed" }],
      stats: stat({ metric: "Average position change", a: { label: "Refreshed", n: 5, value: "+3.2" }, b: { label: "Not refreshed", n: 6, value: "−0.4" }, window: "21–40 days after each refresh", need: BAR.search.words, have: "21+ days on every page" }, true) }),
    mem({ type: "insight", scope: ["newsletter"], status: "early", text: "Checklist issues may get twice the clicks of news roundups.", origin: "agents", valid_from: d(8), confidence: 0.4, evidence: [{ source: "Newsletter stats", count: 7, detail: "issues" }],
      stats: stat({ metric: "Click rate", a: { label: "Checklist", n: 3, value: "10.2%" }, b: { label: "Roundup", n: 4, value: "5.1%" }, window: "7 issues", need: BAR.newsletter.words, have: "3 of 6 issues" }, false) }),
    // Preferences: learned from your edits and rejections (the strongest signal).
    mem({ type: "preference", scope: ["social", "newsletter", "search"], text: "Never name competitors in posts.", origin: "you", valid_from: d(25), confidence: 0.95, pinned: true, evidence: [{ source: "Your edits", count: 3, detail: "drafts sent back for naming one" }] }),
    mem({ type: "preference", scope: "all", text: "US spelling (organize, color).", origin: "you", valid_from: d(32), confidence: 0.9, evidence: [{ source: "Your edits", count: 11, detail: "spelling fixes" }] }),
    mem({ type: "preference", scope: ["social"], text: "Shorter hooks: you cut the first line in 6 of 8 drafts.", origin: "you", valid_from: d(10), confidence: 0.75, evidence: [{ source: "Your edits", count: 6, detail: "of 8 drafts" }] }),
    mem({ type: "preference", scope: ["search", "social", "newsletter", "outbound"], text: "Don't use 'seamless' or 'robust'.", origin: "you", valid_from: d(15), confidence: 0.85, evidence: [{ source: "Your edits", count: 5, detail: "removals" }] }),
    mem({ type: "preference", scope: ["social"], text: "Post Tuesday and Thursday at 8:30 AM.", origin: "you", valid_from: d(35), confidence: 0.9, user_edited: true, conflict: "Wednesday posts got 1.4× the reach over the last 4 weeks (early signal, 5 posts).", evidence: [{ source: "Your settings", count: 1, detail: "schedule you set" }] }),
    mem({ type: "preference", scope: ["outbound"], text: "Skip companies under 15 people, even when they fit.", origin: "you", valid_from: d(7), confidence: 0.7, evidence: [{ source: "Your choices", count: 9, detail: "skips in Find" }] }),
    // Procedures: how-tos built from stable patterns.
    mem({ type: "procedure", scope: ["social"], text: "How we write a LinkedIn hook: one number and one surprise, under 12 words, no question marks.", origin: "agents", valid_from: d(9), confidence: 0.7, evidence: [{ source: "Your approvals", count: 9, detail: "approved posts" }] }),
    mem({ type: "procedure", scope: ["outbound"], text: "First line: name the open role, then one sentence on renewals. Never more than 25 words.", origin: "agents", valid_from: d(4), confidence: 0.6, evidence: [{ source: "Your approvals", count: 12, detail: "approved messages" }] }),
  ];
  return { mems };
}

// ---- what an agent reads (≤ ~4k tokens) -----------------------------------------------------------------------------------
const tokens = (s: string) => Math.ceil(s.length / 4);
const rank = (m: Memory) => (m.pinned ? 2 : 0) + (m.user_edited ? 1 : 0) + m.confidence + (Date.parse(m.valid_from) / 8.64e7) / 1e5;
/** Profile blocks for this agent plus its most relevant active memories, within the token budget. Early signals,
 * outdated facts and suggestions still waiting for your OK are never included. */
export function brainFor(agent: BrainAgent, b: BrainState, budget = 4000) {
  const mine = b.mems.filter((m) => readable(m) && usedBy(m).includes(agent));
  const profile = mine.filter((m) => m.type === "profile");
  const procedures = mine.filter((m) => m.type === "procedure");
  const rest = mine.filter((m) => m.type !== "profile" && m.type !== "procedure").sort((x, y) => rank(y) - rank(x));
  let used = profile.reduce((t, m) => t + tokens(m.text), 0) + procedures.reduce((t) => t + 12, 0);
  const picked: Memory[] = [];
  for (const m of rest) { if (picked.length >= 12) break; const t = tokens(m.text) + 8; if (used + t > budget) break; picked.push(m); used += t; }
  return { profile, memories: picked, procedures, tokens: used };
}

const AGENT_NAME: Record<BrainAgent, string> = { search: "Search & AI", social: "LinkedIn", newsletter: "Newsletter", outbound: "Outbound", creatives: "Creatives", watch: "Competitors" };
export const agentName = (a: BrainAgent) => AGENT_NAME[a];

/** The BRAIN.md the customer's Claude reads on its Sprite. Ids let a draft say which memories it used. */
export function toBrainMd(agent: BrainAgent, b: BrainState, company = "Fernway") {
  const r = brainFor(agent, b);
  const block = (k: ProfileBlock) => r.profile.filter((m) => m.block === k).map((m) => `- ${m.text} [${m.id}]`).join("\n");
  const lines = [
    `# ${company}: what ${AGENT_NAME[agent]} knows`,
    "",
    ...BRAIN_RULES, "",
    "## Company", block("company") || "- (nothing yet)",
    "", "## Voice", block("voice") || "- (nothing yet)",
    "", "## Audiences", block("audiences") || "- (nothing yet)",
    "", "## What we've learned",
    ...(r.memories.length ? r.memories.map((m) => `- ${m.text} [${m.id}${m.pinned ? ", pinned" : ""}]`) : ["- (nothing yet)"]),
    "", "## How-tos (load when needed)",
    ...(r.procedures.length ? r.procedures.map((m) => `- ${m.text.split(":")[0]} [${m.id}]`) : ["- (none)"]),
    "", `<!-- about ${r.tokens} tokens · early signals and replaced facts are left out -->`,
  ];
  return lines.join("\n");
}

/** The standing lines every BRAIN.md starts with (users forgive "unknown", not "confidently invented"). */
export const BRAIN_RULES = [
  "These are the only things known about the company. If a fact you need isn't here, write \"unknown\" (or leave it out); never guess.",
  "After the draft, list the ids of the facts you relied on, like this: Used: [m3, m12]",
];
/** Every fact id in the prompt an agent gets. */
export function promptIds(agent: BrainAgent, b: BrainState): string[] {
  const r = brainFor(agent, b);
  return [...r.profile, ...r.memories, ...r.procedures].map((m) => m.id);
}
/** The "Used: [m3, m12]" line from the writer's reply, kept to ids that were really in its prompt. No line: null. */
export function usedFromReply(reply: string, inPrompt: string[]): string[] | null {
  const x = /Used:\s*\[([^\]]*)\]/i.exec(reply); if (!x) return null;
  const ok = new Set(inPrompt);
  return [...new Set(x[1]!.split(/[\s,]+/).filter((id) => ok.has(id)))];
}
/** Demo stand-in for the writer's "Used:" line: the facts this kind of draft leans on, all from its prompt (3–6). */
export function demoUsed(agent: BrainAgent, b: BrainState): string[] {
  const r = brainFor(agent, b);
  const voice = r.profile.find((m) => m.block === "voice");
  const sell = r.profile.find((m) => m.block === "company" && !/^Competitors:/.test(m.text));
  const proven = r.memories.find((m) => m.type === "insight" && m.stats?.passed);
  const rule = r.memories.find((m) => m.type === "preference" && m.pinned) ?? r.memories.find((m) => m.type === "preference");
  const buyer = r.profile.find((m) => m.block === "audiences");
  const pick = agent === "social" ? [voice, r.procedures[0], proven, rule]
    : agent === "creatives" ? [sell, voice, buyer]
    : agent === "watch" ? [sell, r.profile.find((m) => /^Competitors:/.test(m.text))]
    : [sell, buyer, voice, r.procedures[0], proven, rule];
  return [...new Set(pick.filter((m): m is Memory => !!m).map((m) => m.id))].slice(0, 6);
}
/** The section a fact sits in, in words ("Voice", "What works"). */
export const sectionName = (m: Memory) => { const k = sectionOf(m); return k === "history" ? "History" : SHEET.find((x) => x.key === k)!.title; };

// ---- Knowledge: files and drive links the customer adds under Brand. Stored as metadata plus at most a short
// text excerpt; files are never executed or rendered as HTML. Drive links connect through the customer's own Google
// or Microsoft account. Each read source adds its facts to the Brain as profile evidence, sourced "Case study PDF",
// "Google Drive" and so on.
export type KnowKind = "case" | "deck" | "product" | "pricing" | "testimonials" | "other";
export const KNOW_KINDS: [KnowKind, string][] = [["case", "Case study"], ["deck", "Pitch deck"], ["product", "Product doc"], ["pricing", "Pricing"], ["testimonials", "Testimonials"], ["other", "Other"]];
export type KnowSource = {
  id: string;
  via: "upload" | "gdrive" | "onedrive";
  name: string;
  /** Upload: file extension; drive: "folder" or "file". */
  ext: string;
  size?: number;
  files?: number;
  /** Drive links only: the https link, kept as data. */
  url?: string;
  kind: KnowKind;
  addedBy: string;
  at: string;
  /** Reading finishes at this time (demo stand-in for the server reading it). */
  readyAt: number;
  /** Up to 400 characters of plain text, from TXT/MD only. */
  excerpt?: string;
  /** What the agents can quote, once read. */
  facts: string[];
};

export const KNOW_ACCEPT = ".pdf,.docx,.pptx,.txt,.md";
export const KNOW_MAX_BYTES = 25 * 1024 * 1024;
const KNOW_TYPES: Record<string, string[]> = {
  pdf: ["application/pdf"],
  docx: ["application/vnd.openxmlformats-officedocument.wordprocessingml.document"],
  pptx: ["application/vnd.openxmlformats-officedocument.presentationml.presentation"],
  txt: ["text/plain"],
  md: ["text/markdown", "text/x-markdown", "text/plain"],
};
const extOf = (name: string) => (name.split(".").pop() ?? "").toLowerCase();

/** Checks a picked file before anything is kept: extension and type must agree, and it must be under 25 MB. */
export function checkFile(f: { name: string; size: number; type: string }): string | null {
  const ext = extOf(f.name);
  if (!KNOW_TYPES[ext]) return `${f.name}: only PDF, Word, PowerPoint, text or Markdown files`;
  if (f.type && !KNOW_TYPES[ext].includes(f.type)) return `${f.name} doesn't look like a .${ext} file`;
  if (f.size > KNOW_MAX_BYTES) return `${f.name} is over 25 MB`;
  if (f.size === 0) return `${f.name} is empty`;
  return null;
}

/** Accepts only https Google Drive / Docs and Microsoft OneDrive / SharePoint links. */
export function checkDriveLink(raw: string): { ok: true; via: "gdrive" | "onedrive"; ext: "folder" | "file"; name: string; url: string } | { ok: false; error: string } {
  let u: URL;
  try { u = new URL(raw.trim()); } catch { return { ok: false, error: "That isn't a link" }; }
  if (u.protocol !== "https:") return { ok: false, error: "Use the https link from Drive or OneDrive" };
  if (u.username || u.password) return { ok: false, error: "That link has a password in it" };
  const h = u.hostname.toLowerCase();
  const google = h === "drive.google.com" || h === "docs.google.com";
  const microsoft = h === "onedrive.live.com" || h === "1drv.ms" || h.endsWith(".sharepoint.com");
  if (!google && !microsoft) return { ok: false, error: "Only Google Drive or Microsoft OneDrive / SharePoint links" };
  const folder = /\/folders?\//i.test(u.pathname) || /[?&]id=.*%21/i.test(u.search) || /:f:/i.test(u.pathname);
  const doc = /\/(document|presentation|spreadsheets)\//.exec(u.pathname)?.[1];
  const name = google
    ? folder ? "Google Drive folder" : doc === "presentation" ? "Google Slides" : doc === "spreadsheets" ? "Google Sheet" : doc ? "Google Doc" : "Google Drive file"
    : folder ? (h.endsWith(".sharepoint.com") ? "SharePoint folder" : "OneDrive folder") : (h.endsWith(".sharepoint.com") ? "SharePoint file" : "OneDrive file");
  // Keep the link without its query string or fragment: share tokens stay out of storage.
  return { ok: true, via: google ? "gdrive" : "onedrive", ext: folder ? "folder" : "file", name, url: `${u.origin}${u.pathname}` };
}

/** A first guess at what a file is, from its name; the user can change it. */
export function guessKind(name: string): KnowKind {
  const n = name.toLowerCase();
  if (/case|customer|story|success/.test(n)) return "case";
  if (/deck|pitch|investor|sales/.test(n)) return "deck";
  if (/pric|plan|quote/.test(n)) return "pricing";
  if (/testimonial|review|quote/.test(n)) return "testimonials";
  if (/product|feature|spec|guide|doc|onepager|one-pager|datasheet/.test(n)) return "product";
  return "other";
}

export const sourceLabel = (k: KnowSource) =>
  k.via === "gdrive" ? "Google Drive" : k.via === "onedrive" ? (k.name.startsWith("SharePoint") ? "SharePoint" : "OneDrive")
  : `${KNOW_KINDS.find(([x]) => x === k.kind)?.[1] ?? "File"} ${k.ext.toUpperCase()}`;

/** What a source adds once read. Demo stand-in: case studies and decks get their known proof lines; text files their first
 *  sentence; anything else a "can be quoted" line. The server reads the real file later. */
export function factsFor(k: Pick<KnowSource, "name" | "kind" | "excerpt" | "via" | "files">): string[] {
  const n = k.name.toLowerCase();
  if (/brightline/.test(n)) return ["Brightline (80 people) went from 11 missed renewals a year to 0 in the first 12 months."];
  if (/pitch|deck/.test(n)) return ["Customers save about 6 hours a week on contract admin (from the pitch deck)."];
  if (k.via !== "upload") return [`${k.files ?? 1} file${(k.files ?? 1) === 1 ? "" : "s"} from ${k.name} can be quoted, always with a link.`];
  const first = k.excerpt?.split(/(?<=[.!?])\s/)[0]?.trim();
  if (first && first.length > 20) return [first.slice(0, 200)];
  return [`"${k.name}" can be quoted as a ${KNOW_KINDS.find(([x]) => x === k.kind)?.[1].toLowerCase() ?? "source"}, with a link.`];
}

/** The Brain memories a read source adds: Company profile facts, used by every agent, sourced by the file. */
export function knowledgeMemories(k: KnowSource): Memory[] {
  return k.facts.map((text, i) => ({
    id: `k-${k.id}-${i}`, type: "fact", block: "company", scope: "all", text, status: "active", confidence: 0.85,
    valid_from: k.at, pinned: false, user_edited: false, origin: "you", sourceId: k.id,
    section: k.kind === "case" || k.kind === "deck" || k.kind === "testimonials" ? "proof" : "sell",
    evidence: [{ source: sourceLabel(k), count: k.files ?? 1, detail: k.via === "upload" ? `file · ${k.name}` : `files · ${k.name}` }],
  }));
}

/** Live: only what we actually know: the profile from the site read and setup. Nothing learned yet. */
function liveBrain(ctx: Context | null, tone?: string, competitors?: string[]): BrainState {
  n = 0;
  const src = [{ source: "Your website", count: 1, detail: "site read" }];
  const mems: Memory[] = [];
  const offers = ctx?.offerings?.filter((o) => o.trim()) ?? [];
  if (ctx?.company && offers.length) mems.push(mem({ type: "profile", block: "company", scope: "all", text: `${ctx.company} sells ${offers.join(", ")}.`, origin: "website", valid_from: d(0), evidence: src }));
  if (competitors?.length) mems.push(mem({ type: "profile", block: "company", scope: ["search", "outbound", "watch", "social"], text: `Competitors: ${competitors.join(", ")}. Never name them in published copy without your yes.`, origin: "you", valid_from: d(0), evidence: [{ source: "Your setup", count: competitors.length, detail: "competitors confirmed" }] }));
  if (tone?.trim()) mems.push(mem({ type: "profile", block: "voice", scope: ["search", "social", "newsletter", "outbound", "creatives"], text: tone.trim(), origin: "website", valid_from: d(0), evidence: src }));
  if (ctx?.buyers?.trim()) mems.push(mem({ type: "profile", block: "audiences", scope: "all", text: ctx.buyers.trim(), origin: "website", valid_from: d(0), evidence: src }));
  for (const f of ctx?.productFacts?.filter((x) => x.trim()) ?? []) mems.push(mem({ type: "fact", block: "company", scope: "all", text: f.trim(), origin: "website", valid_from: d(0), evidence: src }));
  return { mems };
}

/** Demo: what Fernway has added. Live starts with nothing added. */
export function seedKnowledge(by: string): KnowSource[] {
  if (isLive()) return [];
  const at = new Date().toISOString().slice(0, 10); const past = Date.now() - 1000;
  const mk = (k: Omit<KnowSource, "facts" | "addedBy" | "at" | "readyAt">): KnowSource => ({ ...k, addedBy: by, at, readyAt: past, facts: factsFor(k) });
  return [
    mk({ id: "kn1", via: "upload", name: "Brightline case study.pdf", ext: "pdf", size: 2_400_000, kind: "case" }),
    mk({ id: "kn2", via: "upload", name: "Fernway pitch deck.pptx", ext: "pptx", size: 8_100_000, kind: "deck" }),
    mk({ id: "kn3", via: "gdrive", name: "Google Drive folder", ext: "folder", files: 12, url: "https://drive.google.com/drive/folders/sales-collateral", kind: "other" }),
  ];
}

// ---- from the website read -----------------------------------------------------------------------------------------
/** Profile memories from the site read at signup: what you sell, who buys, how you sound, and each proof point with the page
 *  it came from. Origin "website", source "Your website". Text from pages is data: it's shown as text, never as markup. */
export function siteMemories(r: import("./site-read").SiteResult): Memory[] {
  const today = new Date().toISOString().slice(0, 10);
  const pages = r.pages?.length ?? 0;
  const ev = (url?: string): Evidence[] => [{ source: "Your website", count: url ? 1 : Math.max(1, pages), detail: url ? url.replace(/^https?:\/\//, "") : "pages read" }];
  const m = (x: Pick<Memory, "type" | "block" | "scope" | "text" | "section"> & { url?: string; confidence?: number }, i: number): Memory =>
    ({ id: `site-${i}`, type: x.type, block: x.block, section: x.section, scope: x.scope, text: x.text, status: "active", confidence: x.confidence ?? 0.8, valid_from: today, pinned: false, user_edited: false, origin: "website", evidence: ev(x.url) });
  const out: Parameters<typeof m>[0][] = [];
  const company = r.company ?? r.domain;
  const offers = (r.offerings ?? []).map((o) => o.name).filter(Boolean);
  if (r.pitch || offers.length) out.push({ type: "profile", block: "company", scope: "all", text: r.pitch ? `${company}: ${r.pitch}` : `${company} sells ${offers.join(", ")}.`, confidence: 0.9 });
  for (const o of (r.offerings ?? []).slice(0, 6)) if (o.name) out.push({ type: "fact", block: "company", scope: "all", text: o.line ? `${o.name}: ${o.line}` : o.name, url: o.url });
  if (r.buyers) out.push({ type: "profile", block: "audiences", scope: "all", text: r.buyers, confidence: 0.7 });
  if (r.tone) out.push({ type: "profile", block: "voice", scope: ["search", "social", "newsletter", "outbound", "creatives"], text: r.tone, confidence: 0.6 });
  for (const p of (r.proof ?? []).slice(0, 6)) out.push({ type: "fact", block: "company", section: "proof", scope: ["search", "social", "newsletter", "outbound"], text: p.text, url: p.url });
  if (r.competitors?.length) out.push({ type: "profile", block: "company", scope: ["search", "outbound", "watch", "social"], text: `Competitors: ${r.competitors.map((c) => c.domain).join(", ")}. Never name them in published copy without your yes.`, confidence: 0.7 });
  return out.map(m);
}
