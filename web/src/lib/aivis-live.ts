// AI visibility in live mode: the same `Vis` the screens already read (lib/aivis.ts), built from the weekly ai_checks
// rows (pipeline/search/weekly.ts) instead of demo data. Pure: no fetches, so the browser and tests share it.
// Sentiment is "neutral" (not measured); volatility compares this week's answers with last week's for your own prompts
// (empty until there are two weeks).
import type { Answer, Vis } from "./aivis";
import type { State } from "./types";

export type AiRow = {
  week: string; prompt_id: string; question: string; engine: string; run: number; text: string;
  brands: string[]; named: string[]; you_at: number | null; cited: boolean; sources: { domain: string; url: string }[]; rank_pos: number | null;
};

const host = (u: string) => { try { return new URL(/^https?:\/\//.test(u) ? u : `https://${u}`).hostname.replace(/^www\./, "").toLowerCase(); } catch { return ""; } };
const label = (d: string) => new Date(`${d}T00:00:00Z`).toLocaleDateString("en-US", { day: "numeric", month: "short", timeZone: "UTC" });
const r1 = (n: number) => Math.round(n * 10) / 10;
/** Score: mention rate, discounted the further down the answer you're named. */
const score = (mention: number, pos: number | null) => (pos ? Math.round(mention * Math.max(0.3, 1 - (pos - 1) * 0.15)) : 0);

/** A topic per prompt: the company's offering it's about, else "Other". */
function topicOf(q: string, offerings: string[]) {
  const t = q.toLowerCase();
  for (const o of offerings) if (o.toLowerCase().split(/\W+/).filter((w) => w.length >= 4).some((w) => t.includes(w.replace(/s$/, "")))) return o;
  return "Other";
}

/** The brands to compare against: competitors that are on, named as the answers name them when we've seen it. */
function brandList(rows: AiRow[], s: Pick<State, "competitors" | "context">) {
  const site = host(s.context?.site ?? "");
  const seen = new Map<string, string>();
  // The assistants' own spelling ("PandaDoc") beats the domain's ("Pandadoc").
  for (const r of rows) for (const n of r.named ?? []) { const k = n.toLowerCase().replace(/\s+/g, ""); if (!seen.has(k)) seen.set(k, n); }
  return (s.competitors ?? []).filter((c) => c.on !== false && host(c.domain) && host(c.domain) !== site).map((c) => {
    const d = host(c.domain); const first = d.split(".")[0]!; const fallback = first.charAt(0).toUpperCase() + first.slice(1);
    return { domain: d, name: fallback, shown: seen.get(first) ?? fallback };
  });
}

type Stat = { mention: number; position: number | null; visibility: number };
function statFor(rows: AiRow[], match: (r: AiRow) => number | null): Stat {
  if (!rows.length) return { mention: 0, position: null, visibility: 0 };
  const at = rows.map(match).filter((x): x is number => x !== null);
  const mention = Math.round((at.length / rows.length) * 100);
  const position = at.length ? r1(at.reduce((n, x) => n + x, 0) / at.length) : null;
  return { mention, position, visibility: score(mention, position) };
}

export function visFromChecks(rows: AiRow[], s: Pick<State, "competitors" | "context" | "prompts">): Vis {
  const company = s.context?.company || host(s.context?.site ?? "") || "You";
  const site = host(s.context?.site ?? "");
  const weeks = [...new Set(rows.map((r) => r.week))].sort();
  const latest = weeks.at(-1);
  const now = rows.filter((r) => r.week === latest);
  const brands = brandList(rows, s);
  const brandAt = (r: AiRow, name: string) => { const i = (r.brands ?? []).findIndex((b) => b.toLowerCase() === name.toLowerCase()); return i >= 0 ? i + 1 : null; };
  const youAt = (r: AiRow) => r.you_at ?? null;
  const offerings = s.context?.offerings ?? [];
  const pName = new Map((s.prompts ?? []).map((p) => [p.id, p.text]));
  const show = (n: string) => brands.find((b) => b.name.toLowerCase() === n.toLowerCase())?.shown ?? (n.toLowerCase() === company.toLowerCase() ? company : n);

  // One Answer per prompt × assistant: the runs folded together.
  const groups = new Map<string, AiRow[]>();
  for (const r of now) { const k = `${r.prompt_id}|${r.engine}`; groups.set(k, [...(groups.get(k) ?? []), r]); }
  const answers: Answer[] = [...groups.values()].map((runs) => {
    const first = [...runs].sort((a, b) => a.run - b.run).find((r) => r.text) ?? runs[0]!;
    const named = runs.map(youAt).filter((x): x is number => x !== null);
    // Brands in their average order across the runs.
    const order = new Map<string, number[]>();
    runs.forEach((r) => (r.brands ?? []).forEach((b, i) => order.set(b, [...(order.get(b) ?? []), i])));
    const list = [...order.entries()].sort((a, b) => b[1].length - a[1].length || a[1].reduce((n, x) => n + x, 0) / a[1].length - b[1].reduce((n, x) => n + x, 0) / b[1].length).map(([b]) => show(b));
    const src = new Map<string, { domain: string; url: string; sentiment: "neutral" }>();
    runs.forEach((r) => (r.sources ?? []).forEach((x) => { if (!src.has(x.domain)) src.set(x.domain, { ...x, sentiment: "neutral" }); }));
    const question = pName.get(first.prompt_id) ?? first.question;
    return {
      promptId: first.prompt_id, question, topic: topicOf(question, offerings), engine: first.engine, runsCited: named.length,
      brands: list, youAt: named.length ? Math.min(...named) : null, sources: [...src.values()], text: first.text || "No answer shown for this question this week.",
    };
  });

  const you = statFor(now, youAt);
  const brandStats = brands.map((b) => ({ name: b.shown, domain: b.domain, ...statFor(now, (r) => brandAt(r, b.name)) }))
    .map((b) => ({ ...b, position: b.position ?? 0 })).sort((a, b) => b.visibility - a.visibility || b.mention - a.mention);

  // Sources: cited how often (every run counts), named alongside which brands.
  const compDomains = new Set(brands.map((b) => b.domain));
  const srcMap = new Map<string, { times: number; mentionsYou: boolean; brands: Set<string> }>();
  for (const r of now) for (const x of r.sources ?? []) {
    const e = srcMap.get(x.domain) ?? { times: 0, mentionsYou: false, brands: new Set<string>() };
    e.times++; if (r.you_at || x.domain === site || x.domain.endsWith(`.${site}`)) e.mentionsYou = true;
    (r.brands ?? []).forEach((b) => e.brands.add(show(b)));
    srcMap.set(x.domain, e);
  }
  const sources = [...srcMap.entries()].map(([domain, e]) => ({ domain, times: e.times, mentionsYou: e.mentionsYou, brands: [...(e.mentionsYou ? [company] : []), ...[...e.brands].filter((b) => b !== company).slice(0, 3)], sentiment: "neutral" }))
    .sort((a, b) => b.times - a.times);
  const gap = sources.filter((x) => !x.mentionsYou && x.domain !== site && !compDomains.has(x.domain) && x.brands.length > 0).map((x) => ({ domain: x.domain, brand: x.brands[0]!, times: x.times }));

  // Up to 8 weeks: you vs the brand leading this week.
  const top = brandStats[0];
  const history = weeks.slice(-8).map((w) => { const wr = rows.filter((r) => r.week === w); return { week: label(w), you: statFor(wr, youAt).visibility, top: top ? statFor(wr, (r) => brandAt(r, brands.find((b) => b.shown === top.name)?.name ?? top.name)).visibility : 0 }; });

  const topicNames = [...new Set(answers.map((a) => a.topic))];
  const topics = topicNames.map((topic) => {
    const as = answers.filter((a) => a.topic === topic);
    const runs = now.filter((r) => as.some((a) => a.promptId === r.prompt_id && a.engine === r.engine));
    return { topic, questions: new Set(as.map((a) => a.promptId)).size, mention: statFor(runs, youAt).mention };
  }).sort((a, b) => b.questions - a.questions);

  // Volatility: how much each assistant's brand lists changed vs last week, on your own prompts (0 = identical).
  const prevWeek = weeks.at(-2);
  const volatility = prevWeek ? [...new Set(now.map((r) => r.engine))].map((engine) => {
    const set = (w: string, pid: string) => new Set(rows.filter((r) => r.week === w && r.engine === engine && r.prompt_id === pid).flatMap((r) => r.brands ?? []));
    const pids = [...new Set(now.filter((r) => r.engine === engine).map((r) => r.prompt_id))].filter((pid) => rows.some((r) => r.week === prevWeek && r.engine === engine && r.prompt_id === pid));
    const d = pids.map((pid) => { const a = set(latest!, pid), b = set(prevWeek, pid); const u = new Set([...a, ...b]); return u.size ? 1 - [...a].filter((x) => b.has(x)).length / u.size : 0; });
    const sc = d.length ? Math.round((d.reduce((n, x) => n + x, 0) / d.length) * 100) : 0;
    return { engine, score: sc, band: sc <= 20 ? "Flat" : sc <= 40 ? "Rippling" : sc <= 60 ? "Choppy" : sc <= 80 ? "Swell" : "Storm" };
  }) : [];

  return { answers, live: you.mention > 0, you: { visibility: you.visibility, mention: you.mention, position: you.position }, brands: brandStats, sources, gap, history, topics, volatility };
}
