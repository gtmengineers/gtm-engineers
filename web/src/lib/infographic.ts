// LinkedIn › Infographics: formats, which format fits an idea, the checks, the demo stand-in for the customer's
// Claude, and the PNG export. The picture itself is drawn in code (components/infographic-art.tsx): no image model,
// so the words are always sharp. The look: concept diagrams in soft colors, keywords in small boxes, one highlighted
// word in the headline, handwritten notes.

export type FormatId = "steps" | "checklist" | "mistakes" | "comparison" | "beforeafter" | "framework" | "layers" | "iceberg" | "rings" | "funnel" | "heatmap"
  | "cards" | "timeline" | "stairs" | "versus" | "proscons" | "pyramid" | "stats" | "bars" | "cycle" | "venn" | "spectrum";
export type Group = "Lists" | "Steps" | "Compare" | "Frameworks" | "Layers" | "Numbers" | "Cycles";
export const GROUPS: Group[] = ["Lists", "Steps", "Compare", "Frameworks", "Layers", "Numbers", "Cycles"];
/** One point: `text` its label; `b` keywords (comma separated, drawn as small boxes) or a number; `c` a second set
 *  (the right column of a table); `vals` a heatmap row (0–3 each). Words in *stars* in the headline get the highlight. */
export type IgPoint = { text: string; b?: string; c?: string; vals?: number[] };
import type { IgMaking, IgVersion, Plan, Source } from "./ig-looks";
export type Infographic = {
  id: string; title: string; idea: string; format: FormatId; points: IgPoint[]; cols?: string[]; theme: "light" | "dark"; /** One of the 10 styles (components/infographic-art STYLES); older saves fall back to theme. */ style?: string;
  state: "writing" | "waiting_claude" | "ready"; postId?: string; from?: string; account?: string; t?: number;
  log: { at: string; text: string }[];
  /** The illustrated version and which one is used. Approved ones become the brand's style references. */
  art?: Art; approved?: boolean;
  /** One image, or a carousel: a cover, one slide per point, a closing slide. */ kind?: "single" | "carousel";
  /** Region colors: the brand's (default) or the style's own. */ colors?: "brand" | "style";
  /** All AI-made: what it's about, the look, the words their AI wrote, every version, the job in progress. */
  v2?: true; lookId?: string; source?: Source; plan?: Plan; versions?: IgVersion[]; cur?: number; making?: IgMaking;
  /** A new look being tried (lookId "new"): what was asked for, and what the AI made of an example picture. */ newLook?: { name: string; layout: string; finish: string };
};
export type SlideSpec = { role: "cover" | "point" | "closing"; n: number; of: number; title?: string; num?: string; text?: string; chips?: string[]; lines?: string[] };
/** The carousel's slides from the same content: what each one says (the drawing and the words check both use this). */
export function slidesOf(ig: Pick<Infographic, "title" | "points">, name: string): SlideSpec[] {
  const pts = ig.points.filter((p) => p.text.trim()).slice(0, 8); const of = pts.length + 2;
  return [
    { role: "cover", n: 1, of, title: ig.title, lines: ["Swipe →"] },
    ...pts.map((p, i) => ({ role: "point" as const, n: i + 2, of, num: String(i + 1), text: p.text.trim(), chips: [...chipsOf(p.b), ...chipsOf(p.c)].slice(0, 6) })),
    { role: "closing", n: of, of, lines: ["Save this for later", `Follow ${name} for more`] },
  ];
}
/** Every word a slide shows: what the AI-made slide must keep. */
export function slideWords(sl: SlideSpec, name: string, site?: string): string[] {
  const s = site ? [site.replace(/^https?:\/\//, "").replace(/\/$/, "")] : [];
  return [name, `${sl.n}/${sl.of}`, ...s, ...(sl.role === "cover" ? [(sl.title ?? "").replace(/\*/g, ""), "Swipe"] : sl.role === "point" ? [sl.num ?? "", sl.text ?? "", ...(sl.chips ?? []), ...(sl.n < sl.of ? ["Swipe"] : [])] : [...(sl.lines ?? []), "Repost to help someone"])].filter((w) => w.trim());
}
export type Art = { look: "clean" | "illustrated"; /** what it was made from (format, style, words) */ sig?: string; job?: string; keys?: string[]; pdfKey?: string; slides?: { state: string; attempts: number; text?: { ok: boolean; note: string }; colour?: { ok: boolean; note: string }; look?: { ok: boolean; note: string }; error?: string; /** who looked: your-ai, this-computer or backup */ by?: string }[]; look2?: { ok: boolean; note: string }; state?: "making" | "checking" | "ready" | "failed"; step?: string; key?: string; text?: { ok: boolean; note: string }; colour?: { ok: boolean; note: string }; error?: string };
export const illustrated = (x: Pick<Infographic, "art">) => (x.art?.look === "illustrated" && x.art.key ? `/api/infographics/file?k=${encodeURIComponent(x.art.key)}` : null);

/** What the illustrated version was made from: if this changes, the illustrated one is out of date and the clean one shows. */
export const sigOf = (x: Pick<Infographic, "format" | "style" | "theme" | "title" | "points" | "cols" | "kind" | "colors">, name: string, site?: string) => JSON.stringify([x.kind ?? "single", x.colors ?? "brand", x.format, x.style ?? x.theme, wordsOf(x, name, site)]);
/** Every piece of text the drawing shows, exactly: what the illustrated version must keep word for word. */
export function wordsOf(ig: Pick<Infographic, "title" | "points" | "cols">, name: string, site?: string): string[] {
  const out = [ig.title.replace(/\*/g, ""), `By ${name}`, "Repost to help someone", ...(site ? [site.replace(/^https?:\/\//, "").replace(/\/$/, "")] : []), ...(ig.cols ?? [])];
  for (const p of ig.points) { if (p.text.trim()) out.push(p.text.trim()); out.push(...chipsOf(p.b), ...chipsOf(p.c)); }
  return out.filter((w) => w.trim());
}

/** `text`/`b`/`c` name the fields the editor shows for each point; `labels` names the extra words (column titles, notes). */
export type Format = { id: FormatId; name: string; group: Group; hint: string; min: number; max: number; text: string; b?: string; c?: string; labels?: string[]; cols?: string[]; sample: { title: string; points: IgPoint[]; cols?: string[] } };

export const FORMATS: Format[] = [
  { id: "steps", group: "Steps", name: "Step-by-step", hint: "A path, step by step", min: 3, max: 6, text: "Step", b: "Keywords, comma separated", labels: ["Note on step 1"], cols: ["Start here"],
    sample: { title: "How to run a *renewal* in 30 days", cols: ["Start here"], points: [{ text: "Flag it at 90 days", b: "Owner, Date, Value" }, { text: "Check usage", b: "Seats, Logins, Tickets" }, { text: "Get the quote early", b: "Before day 60" }, { text: "Negotiate", b: "Price cap, Terms, Exit" }, { text: "Sign or cancel", b: "By day 30" }] } },
  { id: "checklist", group: "Lists", name: "Checklist", hint: "Things to tick off", min: 3, max: 6, text: "Item", b: "Keywords, comma separated",
    sample: { title: "Check these before you *sign*", points: [{ text: "Renewal date", b: "Auto-renew?, Notice period" }, { text: "Price at renewal", b: "Cap, Index" }, { text: "Data ownership", b: "Export, Deletion" }, { text: "SLA credits", b: "Uptime, Support hours" }, { text: "Exit terms", b: "Fees, Notice" }] } },
  { id: "mistakes", group: "Compare", name: "Don't / Do", hint: "What to stop, what to do", min: 3, max: 6, text: "Don't", b: "Do instead", labels: ["Left title", "Right title"], cols: ["Stop", "Start"],
    sample: { title: "How small teams lose *contracts*", cols: ["Stop", "Start"], points: [{ text: "No owner per contract", b: "One named owner" }, { text: "Dates in inboxes", b: "One shared calendar" }, { text: "Old templates", b: "One clause library" }, { text: "Surprise renewals", b: "Alerts at 90 days" }] } },
  { id: "comparison", group: "Compare", name: "Comparison table", hint: "A vs B, row by row", min: 3, max: 6, text: "Row", b: "Left keywords", c: "Right keywords", labels: ["Left column", "Right column"], cols: ["Spreadsheet", "Contract tool"],
    sample: { title: "*Spreadsheet* vs contract tool", cols: ["Spreadsheet", "Contract tool"], points: [{ text: "Reminders", b: "Manual, Easy to miss", c: "Automatic, 90/60/30 days" }, { text: "Finding a clause", b: "Ctrl+F, 20 files", c: "Search, Seconds" }, { text: "Signing", b: "Print, Scan, Email", c: "Built-in e-signature" }, { text: "Who sees it", b: "One person", c: "Whole team, Roles" }] } },
  { id: "beforeafter", group: "Compare", name: "Goal vs steps", hint: "One big goal, or small steps", min: 3, max: 6, text: "Goal, then steps", labels: ["Left title", "Right title", "Left caption", "Right caption"], cols: ["You don't need to", "You need to", "Overwhelming and stressful", "Step by step and calm"],
    sample: { title: "Get every *contract* under control", cols: ["You don't need to", "You need to", "Overwhelming and stressful", "Step by step and calm"], points: [{ text: "Fix every contract at once" }, { text: "List what renews this quarter" }, { text: "Give each one an owner" }, { text: "Set 90-day alerts" }, { text: "Move the rest monthly" }] } },
  { id: "framework", group: "Frameworks", name: "2×2 matrix", hint: "Four boxes that sort things", min: 4, max: 4, text: "Box", b: "Keywords, comma separated", labels: ["Across →", "Up ↑"], cols: ["Renews sooner", "More value"],
    sample: { title: "Which *contracts* need you first", cols: ["Renews sooner", "More value"], points: [{ text: "Plan ahead", b: "High value, Renews later" }, { text: "Act now", b: "High value, Renews soon" }, { text: "Ignore", b: "Low value, Renews later" }, { text: "Auto-renew", b: "Low value, Renews soon" }] } },
  { id: "layers", group: "Layers", name: "Nested layers", hint: "Problems inside problems", min: 3, max: 5, text: "Layer (outside first)", b: "Keywords, comma separated",
    sample: { title: "The 4 layers of *contract* problems", points: [{ text: "Visibility", b: "Where is it?, Who owns it?, When?" }, { text: "Process", b: "Approvals, Templates" }, { text: "Terms", b: "Price caps, Exit" }, { text: "Strategy", b: "Which vendors matter" }] } },
  { id: "iceberg", group: "Layers", name: "Iceberg", hint: "What people see vs the work", min: 3, max: 4, text: "Level (top first)", b: "Keywords, comma separated", labels: ["Note above water", "Note below water"], cols: ["What everyone sees", "What does the work"],
    sample: { title: "The *iceberg* of contract management", cols: ["What everyone sees", "What does the work"], points: [{ text: "Surface", b: "Signed deals, Logos, Revenue" }, { text: "Process", b: "Approvals, Templates, Reminders, Renewal calls" }, { text: "Foundations", b: "Clause library, Owners, Clean data, One repository" }] } },
  { id: "rings", group: "Layers", name: "Rings", hint: "Parts, from the core out", min: 3, max: 5, text: "Ring (core first)", b: "Question or keywords",
    sample: { title: "The 4 parts of a *renewal* strategy", points: [{ text: "Targeting", b: "Which contracts matter?" }, { text: "Timing", b: "When do we start?" }, { text: "Leverage", b: "What can we ask for?" }, { text: "Decision", b: "Renew, renegotiate or leave?" }] } },
  { id: "funnel", group: "Numbers", name: "Funnel", hint: "Where things drop off", min: 3, max: 5, text: "Stage", b: "Number", labels: ["Note under the funnel"], cols: ["Value lost at every step"],
    sample: { title: "Where *renewal* money leaks", cols: ["Value lost at every step"], points: [{ text: "Contracts signed", b: "400" }, { text: "With an owner", b: "260" }, { text: "Reviewed in time", b: "110" }, { text: "Renegotiated", b: "38" }] } },
  { id: "heatmap", group: "Numbers", name: "Heatmap", hint: "A grid of when or where", min: 3, max: 6, text: "Row", labels: ["Col 1", "Col 2", "Col 3", "Col 4", "Col 5"], cols: ["Mon", "Tue", "Wed", "Thu", "Fri"],
    sample: { title: "Best time to call about *renewals*", cols: ["Mon", "Tue", "Wed", "Thu", "Fri"], points: [{ text: "8–10am", vals: [1, 3, 3, 2, 0] }, { text: "10–12pm", vals: [2, 3, 2, 2, 1] }, { text: "1–3pm", vals: [1, 2, 1, 1, 0] }, { text: "3–5pm", vals: [0, 1, 2, 1, 0] }] } },
  { id: "cards", group: "Lists", name: "Tips grid", hint: "Numbered cards, two by two", min: 4, max: 8, text: "Tip", b: "Keywords, comma separated",
    sample: { title: "6 *contract* habits that save hours", points: [{ text: "Name an owner", b: "One per contract" }, { text: "Use templates", b: "NDA, MSA, SOW" }, { text: "Track renewals", b: "90/60/30 days" }, { text: "Sign online", b: "No printing" }, { text: "Keep one place", b: "Searchable" }, { text: "Review yearly", b: "Price, Terms" }] } },
  { id: "timeline", group: "Steps", name: "Timeline", hint: "Milestones left to right", min: 3, max: 6, text: "Milestone", b: "When", c: "Keywords, comma separated",
    sample: { title: "Your first *90 days* with a contract tool", points: [{ text: "Import contracts", b: "Day 1", c: "Drive, Email" }, { text: "Add owners", b: "Week 1", c: "One each" }, { text: "Set alerts", b: "Week 2", c: "90/60/30 days" }, { text: "First renewal saved", b: "Month 1" }, { text: "Clean repository", b: "Day 90", c: "Searchable" }] } },
  { id: "stairs", group: "Steps", name: "Staircase", hint: "Levels that climb to a goal", min: 3, max: 6, text: "Level (bottom first)", b: "Keywords, comma separated", labels: ["Note at the top"], cols: ["Where you want to be"],
    sample: { title: "The contract *maturity* ladder", cols: ["Where you want to be"], points: [{ text: "Chaos", b: "Inboxes, Drive" }, { text: "Filed", b: "One folder" }, { text: "Tracked", b: "Owners, Dates" }, { text: "Automated", b: "Alerts, E-sign" }, { text: "Strategic", b: "Spend, Leverage" }] } },
  { id: "versus", group: "Compare", name: "A vs B", hint: "Two sides, head to head", min: 3, max: 6, text: "Left side", b: "Right side", labels: ["Left name", "Right name"], cols: ["Founders", "Lawyers"],
    sample: { title: "*Founders* vs lawyers on contracts", cols: ["Founders", "Lawyers"], points: [{ text: "Sign fast", b: "Read every clause" }, { text: "Hate templates", b: "Love templates" }, { text: "Remember the deal", b: "Remember the terms" }, { text: "Worry about price", b: "Worry about liability" }] } },
  { id: "proscons", group: "Compare", name: "Pros / Cons", hint: "The good and the bad", min: 3, max: 6, text: "Pro", b: "Con", labels: ["Pros title", "Cons title"], cols: ["Pros", "Cons"],
    sample: { title: "Auto-renewal: the *pros* and cons", cols: ["Pros", "Cons"], points: [{ text: "No gaps in service", b: "Price creeps up" }, { text: "Less admin", b: "Easy to forget" }, { text: "Locked-in rates", b: "Hard to exit" }] } },
  { id: "pyramid", group: "Layers", name: "Pyramid", hint: "Top matters most, base holds it up", min: 3, max: 5, text: "Level (top first)", b: "Keywords, comma separated",
    sample: { title: "The contract *pyramid*", points: [{ text: "Strategy", b: "Which vendors matter" }, { text: "Negotiation", b: "Price, Terms" }, { text: "Process", b: "Approvals, Templates" }, { text: "Foundation", b: "One repository, Owners" }] } },
  { id: "stats", group: "Numbers", name: "Big numbers", hint: "A few numbers that land", min: 2, max: 6, text: "What it counts", b: "Number",
    sample: { title: "Contracts by the *numbers*", points: [{ text: "contracts renewed without anyone deciding", b: "31" }, { text: "to get a signature by email", b: "4 days" }, { text: "contract types cover most weeks", b: "6" }, { text: "notice most vendors need", b: "90 days" }] } },
  { id: "bars", group: "Numbers", name: "Bar chart", hint: "Compare amounts", min: 3, max: 7, text: "Label", b: "Number", labels: ["Source or note"], cols: ["Hours a month, teams of 20–50"],
    sample: { title: "Where contract *time* goes", cols: ["Hours a month, teams of 20–50"], points: [{ text: "Finding contracts", b: "6" }, { text: "Chasing signatures", b: "4" }, { text: "Checking renewal dates", b: "3" }, { text: "Redlining", b: "2" }, { text: "Filing", b: "1" }] } },
  { id: "spectrum", group: "Numbers", name: "Scale", hint: "From one end to the other", min: 3, max: 6, text: "Item", b: "Keywords, comma separated", labels: ["Left end", "Right end"], cols: ["Low risk", "High risk"],
    sample: { title: "How *risky* is that contract?", cols: ["Low risk", "High risk"], points: [{ text: "NDA", b: "Standard" }, { text: "Order form", b: "Price" }, { text: "MSA", b: "Liability" }, { text: "DPA", b: "Data" }, { text: "Exclusive deal", b: "Lock-in" }] } },
  { id: "cycle", group: "Cycles", name: "Cycle", hint: "A loop that repeats", min: 3, max: 6, text: "Stage", b: "Keywords, comma separated", labels: ["Note in the middle"], cols: ["Every 12 months"],
    sample: { title: "The *renewal* loop", cols: ["Every 12 months"], points: [{ text: "Review usage", b: "Seats, Logins" }, { text: "Negotiate", b: "Price, Terms" }, { text: "Sign", b: "E-sign" }, { text: "Track", b: "Owner, Alerts" }] } },
  { id: "venn", group: "Cycles", name: "Venn", hint: "Where things overlap", min: 2, max: 3, text: "Circle", b: "Keywords, comma separated", labels: ["The overlap"], cols: ["Renew"],
    sample: { title: "When to *renew* a vendor", cols: ["Renew"], points: [{ text: "Price fits", b: "Budget, Cap" }, { text: "Team uses it", b: "Seats, Logins" }, { text: "Terms are fair", b: "Exit, Data" }] } },
];
/** Older saves may name a format that's gone: fall back to the first. */
export const fmt = (id: FormatId) => FORMATS.find((f) => f.id === id) ?? FORMATS[0]!;
/** The small boxes a point's keywords become. */
export const chipsOf = (s?: string) => (s ?? "").split(",").map((x) => x.trim()).filter(Boolean);

/** Which formats fit an idea, best first. Live, the customer's Claude picks from the same list with their saved examples. */
export function suggestFormats(idea: string, fill = true): FormatId[] {
  const s = idea.toLowerCase(); const out: FormatId[] = [];
  const add = (id: FormatId, re: RegExp) => { if (re.test(s) && !out.includes(id)) out.push(id); };
  add("versus", /\bvs\.?\b|versus/);
  add("proscons", /pros|cons|trade-?off|worth it/);
  add("comparison", /compare|difference|\bvs\.?\b/);
  add("timeline", /days?|weeks?|months?|quarter|year|roadmap|timeline|first \d+/);
  add("stairs", /ladder|maturity|level up|stages?/);
  add("pyramid", /pyramid|hierarchy|foundation/);
  add("stats", /numbers|stats|data|by the/);
  add("bars", /where .* goes|time|spend|split|share/);
  add("cycle", /loop|cycle|flywheel|repeat|every (month|year|quarter)/);
  add("venn", /sweet spot|overlap|where .* meet|intersection/);
  add("spectrum", /how (risky|hard|good)|scale|spectrum|from .* to/);
  add("cards", /habits|tips|ways|lessons|rules/);
  add("iceberg", /iceberg|behind|hidden|under the|surface|nobody sees/);
  add("beforeafter", /don'?t need|instead of|at once|overwhelm|small steps|goal/);
  add("mistakes", /mistake|wrong|avoid|don'?t|stop|killing|lose/);
  add("steps", /how (to|we|i)|steps?|process|playbook|guide/);
  add("heatmap", /when|best time|day|hour|week|calendar/);
  add("funnel", /funnel|leak|drop|stage|pipeline/);
  add("layers", /layers?|levels?|nested|root/);
  add("rings", /parts?|pillars?|core|strategy|model/);
  add("framework", /framework|matrix|prioriti|which|sort|2x2/);
  add("checklist", /check|before you|list|things|tips|rules/);
  if (fill) for (const d of ["steps", "iceberg", "layers"] as FormatId[]) if (!out.includes(d)) out.push(d);
  return out.slice(0, 3);
}

const words = (s: string) => s.trim().split(/\s+/).filter(Boolean).length;
/** Checks before it goes in a post: the post's own rules (3–7 points, keywords only) plus the workspace's red lines. */
export function igChecks(ig: Infographic, competitors: string[]): { level: "red" | "amber"; text: string }[] {
  const f = fmt(ig.format); const out: { level: "red" | "amber"; text: string }[] = [];
  const pts = ig.points.filter((p) => p.text.trim());
  if (pts.length < f.min) out.push({ level: "amber", text: `${pts.length} point${pts.length === 1 ? "" : "s"}: ${f.name} needs ${f.min}${f.min === f.max ? "" : " or more"}` });
  if (pts.length > f.max) out.push({ level: "amber", text: `${pts.length} points: keep it to ${f.max}` });
  const long = pts.filter((p) => words(p.text) > 6 || [...chipsOf(p.b), ...chipsOf(p.c)].some((c) => words(c) > 5)).length;
  if (long) out.push({ level: "amber", text: `${long} point${long > 1 ? "s" : ""} too wordy: keywords only` });
  if (words(ig.title.replace(/\*/g, "")) > 10) out.push({ level: "amber", text: "Headline over 10 words" });
  const all = `${ig.title} ${pts.map((p) => `${p.text} ${p.b ?? ""} ${p.c ?? ""}`).join(" ")} ${(ig.cols ?? []).join(" ")}`.toLowerCase();
  const named = competitors.find((c) => c.length > 2 && all.includes(c));
  if (named) out.push({ level: "red", text: `Names a competitor (${named}): needs your yes` });
  const pct = all.match(/\b\d{2,3}%/);
  if (pct) out.push({ level: "red", text: `"${pct[0]}" has no source in your proof` });
  return out;
}

const STOP = new Set(["about", "after", "before", "their", "there", "these", "those", "which", "while", "would", "could", "should", "things", "every", "small", "teams", "make", "makes"]);
/** Put the highlight on the headline's key word, if it has none. */
export function autoHighlight(t: string, context = ""): string {
  if (t.includes("*")) return t;
  const ws = t.split(" "); let best = -1; const ctx = context.toLowerCase();
  const score = (w: string) => { const k = w.toLowerCase().replace(/[^a-z]/g, ""); if (k.length < 4 || STOP.has(k)) return -1; return (ctx.includes(k.slice(0, Math.max(4, k.length - 2))) ? 100 : 0) + k.length; };
  ws.forEach((w, i) => { if (score(w) > 0 && (best < 0 || score(w) >= score(ws[best]!))) best = i; });
  if (best < 0) return t;
  ws[best] = `*${ws[best]}*`; return ws.join(" ");
}

/** Demo stand-in for the customer's Claude: a headline and points for the idea, in the chosen format. */
export function demoPoints(format: FormatId, idea: string): { title: string; points: IgPoint[]; cols?: string[] } {
  const s = fmt(format).sample; const t = idea.trim().replace(/[.?!]+$/, "");
  const title = t ? autoHighlight(t.length > 60 ? `${t.slice(0, 57)}…` : t[0]!.toUpperCase() + t.slice(1)) : s.title;
  return { title, points: structuredClone(s.points), cols: s.cols ? [...s.cols] : undefined };
}

/** Demo stand-in for the customer's Claude writing the post after the picture: a short hook, the points, a save line. */
export function demoCaption(ig: Infographic): string {
  if (ig.plan) { const t = ig.plan.slides.flatMap((s) => s.texts).filter((x) => x !== ig.plan!.title && !/^\d+$/.test(x)).slice(0, 8); return `${ig.plan.title}.\n\nI put it on one page so you don't have to:\n\n${t.map((x) => `→ ${x}`).join("\n")}\n\nWhich one would you add?\n\n♻️ Save it for later, or send it to someone who needs it.`; }
  const pts = ig.points.filter((p) => p.text.trim());
  const lines = ig.format === "mistakes" ? pts.map((p) => `✕ ${p.text} → ✓ ${p.b ?? ""}`.trim())
    : ig.format === "comparison" ? pts.map((p) => `→ ${p.text}: ${p.b ?? ""} vs ${p.c ?? ""}`)
    : pts.map((p, i) => `${ig.format === "steps" ? `${i + 1}.` : "→"} ${p.text}${p.b ? ` (${chipsOf(p.b).join(", ")})` : ""}`);
  return `${ig.title.replace(/\*/g, "")}.\n\nI put it on one page so you don't have to:\n\n${lines.join("\n")}\n\nWhich one would you add?\n\n♻️ Save it for later, or send it to the person who owns your contracts.`;
}

// ---- from the post ------------------------------------------------------------------------------------------------
export type IgDraft = { format: FormatId; title: string; points: IgPoint[]; cols?: string[]; why: string };

/** Demo posts: what the customer's Claude would turn each one into (stand-in, same as demoPostText). */
const FROM_DEMO: Record<string, { lead: string; d: IgDraft }> = {
  renewals: { lead: "Last quarter one of our customers found 31", d: { format: "beforeafter", why: "A fix in 3 habits", title: "Stop *surprise* renewals", cols: ["You don't need", "You need", "Expensive and slow", "Three boring habits"], points: [{ text: "A lawyer to read every contract" }, { text: "Every contract in one place" }, { text: "An owner for each one" }, { text: "Reminders at 90, 60, 30 days" }] } },
  checklist: { lead: "5 things to check before you sign", d: { format: "checklist", why: "A 5-point checklist", title: "Check these 5 before you *sign*", points: [{ text: "Renewal date", b: "Notice period, Auto-renew?" }, { text: "Price at renewal", b: "Cap, Index" }, { text: "Data ownership", b: "Export, Deletion" }, { text: "Missed SLAs", b: "Credits, Exit right" }, { text: "An owner on your side", b: "One name" }] } },
  templates: { lead: "We looked at the contracts small teams send most", d: { format: "checklist", why: "A list of 6", title: "The 6 *contracts* you'll send all year", points: [{ text: "NDA", b: "Before any talk" }, { text: "MSA", b: "The rules" }, { text: "Order form", b: "What they buy" }, { text: "SOW", b: "The work, Dates" }, { text: "DPA", b: "Their data" }, { text: "Contractor agreement", b: "Freelancers, IP" }] } },
  signature: { lead: "The slowest part of most contracts", d: { format: "mistakes", why: "Old way vs new way", title: "Get *4 days* back on every contract", cols: ["Stop", "Start"], points: [{ text: "Printing", b: "Send in one click" }, { text: "Scanning", b: "Sign on any device" }, { text: "Which version is final?", b: "One final version" }, { text: "Chasing signatures", b: "Automatic reminders" }] } },
  story: { lead: "A customer told us", d: { format: "comparison", why: "A before and after", title: "*400* contracts, one place", cols: ["Before", "After"], points: [{ text: "Where", b: "Email, Drive, Filing cabinet", c: "One place" }, { text: "Renewal dates", b: "Unknown", c: "Every one known" }, { text: "Surprises", b: "Auto-renewals", c: "None" }, { text: "Time to fix", b: "Never started", c: "Two weeks" }] } },
};

const MARK = /^\s*(\d{1,2}[.)]|[-•*→✓✔✅❌✕✗]|[a-z][.)])\s+/i;
const cap = (s: string) => (s ? s[0]!.toUpperCase() + s.slice(1) : s);
const trimWords = (s: string, n: number) => s.split(/\s+/).slice(0, n).join(" ");
/** One list line → a label (≤7 words) and keywords. "X → Y" keeps both sides; "Label: a, b and c" becomes boxes. */
function pointFrom(line: string, arrow: boolean): IgPoint {
  const t = line.replace(MARK, "").replace(/[.!]+$/, "").trim();
  if (arrow && t.includes("→")) { const [l, r] = t.split("→").map((x) => x.trim()); return { text: cap(trimWords(l!, 7)), b: cap(trimWords(r ?? "", 7)) }; }
  const m = t.match(/^(.{3,60}?)(?:\s*[:—–(?]\s*|\s+-\s+)(.+)$/);
  const label = m ? m[1]!.replace(/[?:(]+$/, "") : t; const detail = m ? m[2]!.replace(/[)?]+$/, "") : "";
  const chips = detail.split(/,\s*|\s+and\s+|\s+or\s+/).map((x) => x.trim()).filter((x) => x.length > 1 && x.split(/\s+/).length <= 4).slice(0, 3);
  return { text: cap(label), b: chips.length ? chips.map(cap).join(", ") : undefined };
}

/** Does this post have a shape worth drawing (a list, steps, a fix, a before/after, numbers)? Returns the infographic
 *  its words make, or null. Live, the customer's Claude makes it from the same text; this is the demo stand-in. */
export function fromPost(text: string, angle?: string): IgDraft | null {
  const demo = angle ? FROM_DEMO[angle] : undefined;
  if (demo && text.trim().startsWith(demo.lead)) return structuredClone(demo.d);
  // The demo's website starter (a feature list): what their Claude would make of it, a before / after table.
  if (text.includes("Stores every contract in one searchable place")) { const co = text.match(/^([^:\n]{2,30}):/)?.[1] ?? "us"; return { format: "comparison", why: "What changes, before and after", title: `Your contracts, before and *after*`, cols: ["Before", `With ${co}`], points: [{ text: "Where they live", b: "Inboxes, Drive, Desks", c: "One searchable place" }, { text: "Renewals", b: "Found on the invoice", c: "Alerts 90/60/30 days" }, { text: "Templates", b: "Old copies", c: "Clause library, 40 templates" }, { text: "Signing", b: "Print, Scan, Email", c: "Built-in e-signature" }] }; }
  const lines = text.split("\n").map((l) => l.trim());
  const idx = lines.map((l, i) => (MARK.test(l) ? i : -1)).filter((i) => i >= 0);
  if (idx.length < 3) return null;
  const items = idx.map((i) => lines[i]!);
  // A product's feature list ("Stores…", "Sends…", "Has…") reads as an ad, not something people save: don't suggest it.
  const FEATURE = /^(has|have|is|are|stores?|sends?|offers?|provides?|includes?|lets|helps?|gives?|supports?|integrates?|comes with|approval)\b/i;
  if (items.filter((l) => FEATURE.test(l.replace(MARK, ""))).length >= Math.ceil(items.length / 2)) return null;
  const hook = lines.find((l) => l) ?? ""; const intro = (lines.slice(0, idx[0]).filter((l) => l).at(-1) ?? "").replace(/:$/, "");
  const numbered = items.filter((l) => /^\d/.test(l)).length >= items.length - 1;
  const arrows = items.filter((l) => /\S\s*→\s*\S/.test(l.replace(MARK, ""))).length >= Math.ceil(items.length / 2);
  const crosses = items.some((l) => /^[❌✕✗]/.test(l));
  const ticks = items.every((l) => /^[✓✔✅]/.test(l));
  const nums = items.map((l) => Number((l.replace(MARK, "").match(/^[\d,.]+/)?.[0] ?? "").replace(/,/g, "")));
  const falling = nums.every((n, i) => n > 0 && (i === 0 || n < nums[i - 1]!));
  const guess = suggestFormats(`${hook} ${intro}`, false).find((f) => ["layers", "rings", "iceberg", "checklist", "steps"].includes(f));
  const TIME = /^(day|week|month|year|q[1-4]|phase|step)\s*\d+|^\d{4}\b|^(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)/i;
  const timed = items.filter((l) => TIME.test(l.replace(MARK, ""))).length >= items.length - 1;
  const counted = !falling && nums.filter((n) => n > 0).length >= items.length - 1;
  if (timed) { const pts = items.map((l) => { const t = l.replace(MARK, ""); const m2 = t.match(/^([^:—–-]{2,20})[:—–-]\s*(.+)$/); return m2 ? { text: cap(m2[2]!.replace(/[.!]+$/, "")), b: m2[1]!.trim() } : { text: cap(t) }; });
    const head0 = [hook.split(/(?<=[.!?])\s/)[0]!.replace(/[.:!]+$/, ""), intro].find((t) => t.split(/\s+/).length >= 3 && t.split(/\s+/).length <= 9);
    if (head0 && pts.every((p) => p.text.split(/\s+/).length <= 8)) return { format: "timeline", title: autoHighlight(head0, pts.map((p) => p.text).join(" ")), points: pts.slice(0, 6), why: `${Math.min(6, pts.length)} milestones in this post` }; }
  const format: FormatId = falling ? "funnel" : counted ? "stats" : arrows || crosses ? "mistakes" : ticks ? "checklist" : numbered ? (/\?\s*$/.test(items[0]!) || /check|before you/i.test(`${hook} ${intro}`) ? "checklist" : "steps") : guess ?? "checklist";
  const f = fmt(format);
  const points = format === "funnel" || format === "stats" ? items.map((l, i) => ({ text: cap(trimWords(l.replace(MARK, "").replace(/^[\d,.]+\s*/, ""), 5)), b: nums[i]!.toLocaleString("en-US") }))
    : items.map((l) => pointFrom(l, arrows));
  const words = (s: string) => s.split(/\s+/).filter(Boolean).length;
  const first = hook.split(/(?<=[.!?])\s/)[0]!.replace(/[.:!]+$/, "");
  const head = [first, intro].find((t) => words(t) >= 3 && words(t) <= 9);
  // Quality bar: a short headline and short points, or no suggestion at all (nothing gets cut off with "…").
  if (!head || points.length < 3 || points.some((p) => words(p.text) > 8)) return null;
  const title = autoHighlight(head, points.map((p) => p.text).join(" "));
  const outro = (lines.slice(idx.at(-1)! + 1).find((l) => l) ?? "").replace(/[.!]+$/, "");
  const cols = f.cols ? [...f.cols] : undefined; if (format === "funnel" && cols && outro && words(outro) <= 10) cols[0] = outro;
  return { format, title, points: points.slice(0, f.max), cols, why: `${Math.min(points.length, f.max)} ${format === "steps" ? "steps" : format === "funnel" ? "numbers that drop" : format === "mistakes" ? "fixes" : "points"} in this post` };
}

/** The drawn SVG painted onto a canvas at full size (1080×1350), as a PNG data URL: the blueprint for the illustrated version. */
export async function pngDataUrl(svg: SVGSVGElement): Promise<string> {
  const xml = new XMLSerializer().serializeToString(svg);
  const url = URL.createObjectURL(new Blob([xml], { type: "image/svg+xml;charset=utf-8" }));
  try {
    const img = new Image(); img.decoding = "async";
    await new Promise<void>((ok, bad) => { img.onload = () => ok(); img.onerror = () => bad(new Error("Couldn't draw the picture")); img.src = url; });
    const c = document.createElement("canvas"); c.width = 1080; c.height = 1350; c.getContext("2d")!.drawImage(img, 0, 0, 1080, 1350);
    return c.toDataURL("image/png");
  } finally { URL.revokeObjectURL(url); }
}
const fileName = (name: string, ext: string) => `${name.replace(/\*/g, "").replace(/[^\w-]+/g, "-").replace(/^-|-$/g, "").slice(0, 60) || "infographic"}.${ext}`;
/** Download a file the server made (the AI-made picture, or a carousel PDF). */
export async function downloadUrl(src: string, name: string, ext = "png") {
  const r = await fetch(src); if (!r.ok) throw new Error("Couldn't download");
  const a = document.createElement("a"); a.href = URL.createObjectURL(await r.blob()); a.download = fileName(name, ext); a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

/** A clean carousel as a PDF: each drawn slide painted to a JPEG, one page each. */
export async function downloadPdf(svgs: SVGSVGElement[], name: string) {
  const { pdfFromJpegs } = await import("./pdf");
  const jpgs = await Promise.all(svgs.map(async (svg) => {
    const png = await pngDataUrl(svg); const img = new Image(); await new Promise<void>((ok, bad) => { img.onload = () => ok(); img.onerror = () => bad(new Error("Couldn't draw a slide")); img.src = png; });
    const c = document.createElement("canvas"); c.width = 1080; c.height = 1350; c.getContext("2d")!.drawImage(img, 0, 0);
    return Uint8Array.from(atob(c.toDataURL("image/jpeg", 0.9).split(",")[1]!), (ch) => ch.charCodeAt(0));
  }));
  const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([pdfFromJpegs(jpgs) as unknown as BlobPart], { type: "application/pdf" })); a.download = fileName(name, "pdf"); a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

/** The infographic as a PNG, at full size (1080×1350): the drawn SVG painted onto a canvas. */
export async function downloadPng(svg: SVGSVGElement, name: string) {
  const xml = new XMLSerializer().serializeToString(svg);
  const url = URL.createObjectURL(new Blob([xml], { type: "image/svg+xml;charset=utf-8" }));
  try {
    const img = new Image(); img.decoding = "async";
    await new Promise<void>((ok, bad) => { img.onload = () => ok(); img.onerror = () => bad(new Error("Couldn't draw the picture")); img.src = url; });
    const c = document.createElement("canvas"); c.width = 1080; c.height = 1350;
    c.getContext("2d")!.drawImage(img, 0, 0, 1080, 1350);
    const blob = await new Promise<Blob | null>((ok) => c.toBlob(ok, "image/png"));
    if (!blob) throw new Error("Couldn't make the PNG");
    const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = `${name.replace(/\*/g, "").replace(/[^\w-]+/g, "-").replace(/^-|-$/g, "").slice(0, 60) || "infographic"}.png`; a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  } finally { URL.revokeObjectURL(url); }
}
