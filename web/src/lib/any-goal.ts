// Any goal. A goal no kind covers ("get on 20 podcasts", "launch in Germany") is planned from what
// the agents can actually run: every agent's plays and the data tools (lib/plays-catalogue.json, written by
// scripts/plays-catalogue.ts). The server asks the company's AI to pick the plays; this file checks its answer and,
// with AI off (and in the demo), picks them itself. A part no play covers is shown as one we can't do yet, never
// quietly dropped. Shared by the server and the demo; no imports from goals.ts (it imports this).
import CAT from "./plays-catalogue.json";

export type PlayAgent = "chief" | "search" | "abm" | "outbound" | "linkedin" | "newsletter" | "creatives" | "pr" | "ads";
export type Play = { id: string; agent: PlayAgent; name: string; line: string; cost?: string; off?: boolean };
export const PLAYS: Play[] = [...(CAT.plays as Play[]), ...(CAT.tools as Play[])];
export const playOf = (id: string) => PLAYS.find((p) => p.id === id);
/** A play as a playbook step: a play of an agent that isn't set up yet is only partly possible. */
export function playStep(p: Play) {
  return { id: p.id, agent: p.agent, label: p.name, often: "When the plan calls for it", ...(p.cost && p.cost !== "Included" ? { cost: p.cost } : {}),
    can: (p.off ? "partly" : "yes") as "yes" | "partly", note: p.off ? `${p.line} · ${AGENT_NAMES[p.agent]} isn't set up yet` : p.line };
}
export const AGENT_NAMES: Record<PlayAgent, string> = { chief: "Chief of staff", search: "Search & AI answers", abm: "ABM", outbound: "Outbound", linkedin: "LinkedIn", newsletter: "Newsletter", creatives: "Creatives", pr: "PR & Media", ads: "Ads" };

/** Words in a goal → the plays that move it, in the order they'd run. */
const TOPICS: [RegExp, string[]][] = [
  [/\b(?:launch|start|publish|record|host|run|grow)\w*\s+(?:a\s+|an\s+|our\s+|my\s+)?(?:own\s+|new\s+|customer\s+|company\s+|weekly\s+|monthly\s+)*podcast/i, ["creatives.short", "search.repurpose", "linkedin.post", "newsletter.plan"]],
  [/^(?!.*\b(?:launch|start|publish|record|host|run|grow)\w*\s+(?:a\s+|an\s+|our\s+|my\s+)?(?:own\s+|new\s+|customer\s+|company\s+|weekly\s+|monthly\s+)*podcast).*\bpodcasts?\b/i, ["pr.podcasts", "pr.pitch"]],
  [/\b(press|coverage|journalists?|media|featured|news|techcrunch|forbes)\b/i, ["pr.ideas", "pr.journalists", "pr.pitch", "pr.requests", "pr.coverage"]],
  [/\b(best[- ]of|top \d+ lists?|listicles?|round-?ups?)\b/i, ["pr.lists"]],
  [/\b(reviews?|g2|capterra|trustpilot|ratings?)\b/i, ["pr.reviews"]],
  [/\bguest[- ]posts?\b/i, ["pr.guest", "pr.write-guest"]],
  [/\b(webinars?|live session|workshop)\b/i, ["linkedin.post", "newsletter.plan", "outbound.campaign", "creatives.webinar"]],
  [/\b(events?|conference|summit|meetup|trade ?show)\b/i, ["outbound.find", "outbound.campaign", "linkedin.post"]],
  [/\b(newsletter|subscribers?|email list)\b/i, ["newsletter.plan", "linkedin.post", "newsletter.subscribers"]],
  [/\b(traffic|visitors|seo|organic|rank(ing)?s?|google search|page one)\b/i, ["search.keywords", "search.article", "search.refresh", "search.rankings"]],
  [/\b(ai answers?|chatgpt|perplexity|llms?|ai search|cited)\b/i, ["search.ai", "search.article"]],
  [/\b(sign-?ups?|trials?|demo requests?|leads?|inbound|mqls?)\b/i, ["search.keywords", "search.article", "ads.keywords", "ads.create", "outbound.campaign"]],
  [/\b(new market|country|countries|region|germany|france|uk|europe|emea|apac|latam|japan|india|expand\w*|international)\b/i, ["abm.icp", "outbound.plan", "outbound.find", "outbound.campaign", "ads.keywords"]],
  [/^(?!.*\b(?:in|into) (?:a new|new|the)?\s*(?:market|country|region|germany|france|uk|europe|emea|apac|latam|japan|india)\b).*\b(launch(es|ing)?|product hunt|release|new feature|go live)\b/i, ["linkedin.release", "pr.journalists", "pr.pitch", "newsletter.plan", "creatives.short"]],
  [/\b(target accounts?|enterprise|abm|logos?|fortune \d+)\b/i, ["abm.accounts", "abm.plan", "abm.group", "abm.ads", "abm.emails"]],
  [/\b(brand|awareness|known|thought leader\w*|mindshare)\b/i, ["linkedin.plan", "linkedin.post", "creatives.ads", "ads.meta"]],
  [/\b(videos?|youtube|reels?|shorts)\b/i, ["creatives.short", "creatives.presenter"]],
  [/\b(partners?|partnerships?|resellers?|agencies|integrations? partners?|affiliates?)\b/i, ["outbound.find", "outbound.campaign", "outbound.replies"]],
  [/\b(case stud(y|ies)|testimonials?|customer stories)\b/i, ["pr.reviews", "linkedin.post"]],
  [/\b(churn|retention|renewals?|upsell|expansion revenue)\b/i, ["abm.accounts", "abm.emails", "abm.handoff"]],
  [/\b(ads?|paid|ppc|cost per)\b/i, ["ads.keywords", "ads.ads", "ads.create", "ads.campaigns"]],
  [/\blinkedin\b/i, ["linkedin.plan", "linkedin.post", "linkedin.comment"]],
];
/** Parts people ask for that no agent does, with why: shown as steps we can't do yet. */
const CANT: [RegExp, string, string][] = [
  [/\b(cold )?call(s|ing)?\b|\bphone\b/i, "Calls", "Calls aren't part of the agents yet"],
  [/\b(booth|swag|print(ed)?|merch|billboards?|direct mail)\b/i, "Physical things (booths, print, swag)", "The agents don't order or ship physical things yet"],
  [/\b(translat\w*|locali[sz]\w*|in german|in french|in spanish|in japanese)\b/i, "Translating your site and copy", "No agent translates yet: your AI can draft, a native speaker should check"],
  [/\b(hire|hiring|recruit\w*|headcount)\b/i, "Hiring people", "Hiring isn't something the agents do"],
  [/\b(pricing page|change (our )?pric\w*|discount\w*)\b/i, "Changing your prices", "Pricing is your call; the agents can test the page copy"],
  // Our own show: the plays promote each episode; nobody records, edits the audio or lists it in podcast apps.
  [/\b(?:launch|start|publish|record|host|run)\w*\s+(?:a\s+|an\s+|our\s+|my\s+)?(?:own\s+|new\s+|customer\s+|company\s+|weekly\s+|monthly\s+)*podcast/i, "Recording and publishing the episodes", "No agent records, edits audio or lists a show in podcast apps yet; they promote each episode"],
];
const STOP = new Set("that this with from your their more have into than then they them what when where which will would about over just like some 2026 2027 goal want need make help find more get".split(" "));
const words = (s: string) => s.toLowerCase().match(/[a-z][a-z-]{3,}/g)?.filter((w) => !STOP.has(w)).map((w) => w.replace(/(ing|es|s|ed)$/, "")) ?? [];

export type Picked = { steps: { id: string; why?: string }[]; missing: { part: string; why: string }[] };
/** Set-up and money plays: never a step of a goal (set-up is done once; the daily check tracks the goal). */
const SETUP = /^chief\.|\.(setup|connect|metaconnect|gads|invite|pays|operators|autonomy|ask|ask-play)$/;
/** The plays for a goal without AI: topic words first, then the plays whose names share words with the goal. */
export function pickPlays(goal: string): Picked {
  const ids: string[] = [];
  for (const [re, ps] of TOPICS) if (re.test(goal)) for (const p of ps) if (!ids.includes(p) && playOf(p)) ids.push(p);
  if (!ids.length) {
    const w = new Set(words(goal));
    const scored = PLAYS.filter((p) => !ids.includes(p.id) && !/^chief\.|\.(setup|connect|invite|pays|operators|autonomy|ask)$/.test(p.id))
      .map((p) => ({ p, n: words(`${p.name} ${p.line}`).filter((x) => w.has(x)).length })).filter((x) => x.n > 0).sort((a, b) => b.n - a.n);
    for (const { p } of scored.slice(0, 3 - ids.length)) ids.push(p.id);
  }
  const missing = CANT.filter(([re]) => re.test(goal)).map(([, part, why]) => ({ part, why }));
  if (!ids.length && !missing.length) missing.push({ part: goal.split(/[.\n]/)[0]!.trim().slice(0, 80), why: "No play does this yet" });
  return { steps: ids.slice(0, 7).map((id) => ({ id })), missing };
}
/** The company AI's answer, checked: only plays that exist, at most 8, missing parts kept. Falls back to pickPlays. */
export function checkPicked(goal: string, ai: unknown): Picked {
  const j = (typeof ai === "string" ? lastJson(ai) : ai) as Partial<Picked> | undefined;
  const steps = (Array.isArray(j?.steps) ? j!.steps : []).filter((s) => s && typeof s.id === "string" && playOf(s.id) && !SETUP.test(s.id)).map((s) => ({ id: s.id, ...(typeof s.why === "string" ? { why: s.why.slice(0, 160) } : {}) }));
  const seen = new Set<string>(); const uniq = steps.filter((s) => (seen.has(s.id) ? false : (seen.add(s.id), true))).slice(0, 8);
  // Tracking the number is the goal's own daily check, not a gap.
  const missing = (Array.isArray(j?.missing) ? j!.missing : []).filter((m) => m && typeof m.part === "string" && !/\b(track|count|measur|report)\w*\b[^.]{0,40}\b(goal|target|progress|bookings|number)/i.test(`${m.part} ${m.why ?? ""}`)).map((m) => ({ part: String(m.part).slice(0, 80), why: short(String(m.why ?? "No play does this yet")) })).slice(0, 4);
  // Parts we know no play covers stay, whatever the AI said (it can't make the plan sound complete).
  for (const [re, part, why] of CANT) if (re.test(goal) && !missing.some((m) => m.part === part)) missing.push({ part, why });
  return uniq.length || missing.length ? { steps: uniq, missing } : pickPlays(goal);
}
/** The last JSON object in an AI's answer that reads (answers sometimes think out loud, or correct themselves). */
export function lastJson(text: string): unknown {
  const starts: number[] = []; let depth = 0; const found: string[] = [];
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "{") { if (!depth) starts.push(i); depth++; } else if (c === "}" && depth) { depth--; if (!depth) found.push(text.slice(starts.at(-1)!, i + 1)); }
  }
  for (const f of found.reverse()) { try { const j = JSON.parse(f); if (j && typeof j === "object" && ("steps" in j || "missing" in j)) return j; } catch { /* next */ } }
  return undefined;
}
/** What the company AI is asked (the server sends it; the answer goes through checkPicked). */
export function pickPrompt(): string {
  return `You plan a B2B company's goal from the plays its agents can run. Use only these ids, in the order they'd run, at most 8; skip set-up and chief.* plays (a daily check against the goal's number is added for you). A part of the goal no play covers goes in "missing" with why, in one short plain sentence. Answer with the JSON only.\n${PLAYS.map((p) => `${p.id}: ${p.name} (${p.line})`).join("\n")}\nAnswer JSON {"steps":[{"id":"…","why":"how it moves the goal, one short line"}],"missing":[{"part":"…","why":"…"}]}.`;
}

/** One sentence, at most 140 characters. */
const short = (s: string) => { const one = s.split(/(?<=[.!?])\s/)[0]!.trim(); return one.length > 140 ? `${one.slice(0, 138).replace(/\s+\S*$/, "")}…` : one; };
