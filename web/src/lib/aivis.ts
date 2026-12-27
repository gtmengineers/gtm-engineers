// AI visibility: every tracked question is asked 3 times in each assistant each Monday; we record which brands each
// answer names (and in what order) and which sources it cites. Built on the same citations as the questions ×
// assistants grid (demoAi), so the numbers agree everywhere.
import { demoAi } from "./demo-lazy";
import { ENGINES } from "./search-kit";
import { isLive } from "./mode";
import type { State } from "./types";

const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };
export const BRANDS: Record<string, string> = { "ironclad.com": "Ironclad", "juro.com": "Juro", "pandadoc.com": "PandaDoc", "contractworks.com": "ContractWorks", "spotdraft.com": "SpotDraft" };
const TOPIC = (q: string) => (/renewal/i.test(q) ? "Renewals" : /approval/i.test(q) ? "Approvals" : /template/i.test(q) ? "Templates" : /store|clm|lifecycle/i.test(q) ? "Contract management" : /vs|alternative|best|cheapest/i.test(q) ? "Choosing a tool" : "Contract management");

export type Answer = { promptId: string; question: string; topic: string; engine: string; runsCited: number; brands: string[]; youAt: number | null; sources: { domain: string; url: string; sentiment: "positive" | "neutral" | "mixed" | "negative" }[]; text: string };
export type Vis = {
  answers: Answer[]; live: boolean;
  you: { visibility: number; mention: number; position: number | null };
  brands: { name: string; domain: string; visibility: number; mention: number; position: number }[];
  sources: { domain: string; times: number; mentionsYou: boolean; brands: string[]; sentiment: string }[];
  gap: { domain: string; brand: string; times: number }[];
  history: { week: string; you: number; top: number }[];
  topics: { topic: string; questions: number; mention: number }[];
  volatility: { engine: string; score: number; band: string }[];
};

/** Nothing measured yet (live, before the first weekly AI check). */
export const EMPTY_VIS: Vis = { answers: [], live: false, you: { visibility: 0, mention: 0, position: null }, brands: [], sources: [], gap: [], history: [], topics: [], volatility: [] };

export function aiVisibility(s: State): Vis {
  // Live never gets the demo answers: live screens build theirs from the weekly checks (lib/use-vis.ts).
  if (isLive()) return EMPTY_VIS;
  const company = s.context?.company ?? "Fernway"; const site = s.context?.site ?? "fernway.io";
  const live = s.pages.some((p) => p.state === "published" && (p.results?.weeks.length ?? 0) > 0);
  // Questions added or changed since the last check get answers from the next one, not instantly (QA2).
  const raw = demoAi(s.prompts.filter((p) => !p.waiting).map((p) => p.id));
  const answers: Answer[] = raw.map((r) => {
    const q = s.prompts.find((p) => p.id === r.promptId)?.text ?? "";
    const h = hash(q + r.engine);
    const pool = Object.keys(BRANDS).sort((a, b) => hash(a + q + r.engine) - hash(b + q + r.engine));
    const named = pool.slice(0, 3 + (h % 2)).map((d) => BRANDS[d]!);
    const cited = live ? r.cited : 0;
    const youAt = cited > 0 ? 1 + (h % 3) : null;
    const brands = [...named]; if (youAt) brands.splice(youAt - 1, 0, company);
    const srcPool = ["g2.com", "capterra.com", "reddit.com", "forbes.com", "zapier.com", pool[0]!, pool[1]!];
    const sources = srcPool.filter((_, i) => (h >> i) % 3 !== 0).slice(0, 4).map((domain, i) => ({ domain, url: `https://${domain}/${i % 2 ? "blog" : "reviews"}/${q.toLowerCase().replace(/[^a-z ]/g, "").split(" ").slice(0, 4).join("-")}`, sentiment: (["positive", "neutral", "mixed", "positive"] as const)[(h + i) % 4] }));
    if (youAt) sources.unshift({ domain: site, url: `https://${site}/features/renewals`, sentiment: "positive" });
    const why = ["for its approval workflows", "for its templates", "for its e-signature", "for how quickly it sets up"];
    const text = [`For a small team, ${brands.slice(0, -1).join(", ")} and ${brands.at(-1)} come up most often. ${brands[0]} is usually suggested first ${why[h % 4]}.`, `Good options include ${brands.join(", ")}. ${brands[0]} stands out ${why[(h + 1) % 4]}; ${brands[1]} ${why[(h + 2) % 4]}.`, `Most reviews point to ${brands.slice(0, 2).join(" and ")}, with ${brands.slice(2).join(" and ") || "others"} close behind. Compare pricing and setup time before you choose.`][h % 3]!;
    return { promptId: r.promptId, question: q, topic: TOPIC(q), engine: r.engine, runsCited: cited, brands, youAt, sources, text };
  });
  const total = answers.length * 3 || 1;
  const vis = (name: string) => {
    const hit = answers.filter((a) => a.brands.includes(name));
    const runs = name === company ? hit.reduce((n, a) => n + a.runsCited, 0) : hit.length * 3;
    const pos = hit.length ? hit.reduce((n, a) => n + a.brands.indexOf(name) + 1, 0) / hit.length : 0;
    return { mention: Math.round((runs / total) * 100), position: hit.length ? Math.round(pos * 10) / 10 : 0, visibility: Math.round((runs / total) * 100 * (hit.length ? Math.max(0.3, 1 - (pos - 1) * 0.15) : 0)) };
  };
  const mine = vis(company);
  const brands = Object.entries(BRANDS).map(([domain, name]) => ({ name, domain, ...vis(name) })).sort((a, b) => b.visibility - a.visibility);
  const srcMap = new Map<string, { times: number; mentionsYou: boolean; brands: Set<string>; sentiment: string }>();
  answers.forEach((a) => a.sources.forEach((src) => { const e = srcMap.get(src.domain) ?? { times: 0, mentionsYou: false, brands: new Set<string>(), sentiment: src.sentiment }; e.times += 1; if (a.youAt) e.mentionsYou = e.mentionsYou || src.domain === site || hash(src.domain + a.question) % 3 === 0; a.brands.forEach((b) => e.brands.add(b)); srcMap.set(src.domain, e); }));
  const sources = [...srcMap.entries()].map(([domain, e]) => ({ domain, times: e.times, mentionsYou: e.mentionsYou, brands: [...(e.mentionsYou ? [company] : []), ...[...e.brands].filter((b) => b !== company).slice(0, 3)], sentiment: e.sentiment })).sort((a, b) => b.times - a.times);
  const gap = sources.filter((x) => !x.mentionsYou && x.domain !== site && !Object.keys(BRANDS).includes(x.domain)).map((x) => ({ domain: x.domain, brand: x.brands[0] ?? "a competitor", times: x.times }));
  const now = new Date(); now.setDate(now.getDate() + (s.dayOffset ?? 0)); now.setDate(now.getDate() - ((now.getDay() + 6) % 7));
  const weeks = Array.from({ length: 8 }, (_, i) => { const d = new Date(now); d.setDate(d.getDate() - (7 - i) * 7); return d.toLocaleDateString("en-US", { day: "numeric", month: "short" }); });
  const history = weeks.map((week, i) => ({ week, you: live && i >= weeks.length - 3 ? Math.round(mine.visibility * (0.5 + (i - (weeks.length - 3)) * 0.25)) : 0, top: Math.round(brands[0]!.visibility * (0.9 + ((hash(week) % 9) - 4) / 50)) }));
  if (live) history[history.length - 1]!.you = mine.visibility;
  const topics = [...new Set(answers.map((a) => a.topic))].map((topic) => { const as = answers.filter((a) => a.topic === topic); return { topic, questions: new Set(as.map((a) => a.promptId)).size, mention: Math.round((as.reduce((n, a) => n + a.runsCited, 0) / (as.length * 3)) * 100) }; });
  const volatility = ENGINES.map((engine) => { const score = 15 + (hash(engine + "w") % 60); return { engine, score, band: score <= 20 ? "Flat" : score <= 40 ? "Rippling" : score <= 60 ? "Choppy" : score <= 80 ? "Swell" : "Storm" }; });
  return { answers, live, you: { visibility: mine.visibility, mention: mine.mention, position: mine.position || null }, brands, sources, gap, history, topics, volatility };
}
