// A competitor's site explored: strength, traffic, keywords, top pages, backlinks, the gap against you and their AI
// citations. The keyword positions come from the same ranks keyword research shows, so the numbers agree across
// screens; the rest is demo data per domain.
import { aiVisibility } from "./aivis";
import { demoCompetitorOnly } from "./demo-lazy";
import { isLive } from "./mode";
import type { State } from "./types";

const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };
const AUTH: Record<string, number> = { "ironclad.com": 72, "pandadoc.com": 78, "juro.com": 62, "contractworks.com": 55, "spotdraft.com": 58 };
const ctr = (pos: number) => (pos === 1 ? 0.28 : pos === 2 ? 0.16 : pos === 3 ? 0.1 : pos <= 5 ? 0.06 : pos <= 10 ? 0.025 : pos <= 20 ? 0.006 : 0.001);
export const nameOf = (d: string) => ({ "pandadoc.com": "PandaDoc", "contractworks.com": "ContractWorks", "spotdraft.com": "SpotDraft" } as Record<string, string>)[d] ?? d.split(".")[0]!.replace(/^./, (c) => c.toUpperCase());

export type KwRow = { keyword: string; pos: number; change: number; volume: number; kd: number; traffic: number; url: string; features: string[]; you: number | null; inMap: boolean; topic?: string };
export type Explored = {
  domain: string; mine: boolean; strength: number; traffic: number; keywords: number; refDomains: number; value: number;
  history: { month: string; traffic: number }[]; buckets: { label: string; n: number }[];
  rows: KwRow[]; pages: { url: string; traffic: number; keywords: number; top: string; refDomains: number }[];
  links: { from: string; strength: number; anchor: string; to: string; seen: string; state: "new" | "lost" | "live" }[];
  ai: { question: string; engine: string; cited: number }[];
};

export function explore(s: State, domain: string): Explored {
  const site = s.context?.site ?? "fernway.io";
  const mine = domain === site;
  const key = mine ? "you" : domain;
  const h = hash(domain);
  const strength = mine ? 41 : AUTH[domain] ?? 30 + (h % 50);
  const slug = (k: string) => k.replace(/\s+/g, "-");
  const name = nameOf(domain).toLowerCase();
  // Keywords: everything in your map and plan that this site ranks for, plus searches only competitors win, plus their brand.
  const known = [...s.candidates, ...s.pages.filter((p) => p.state !== "stopped")];
  const seen = new Set<string>();
  const rows: KwRow[] = [];
  for (const c of known) {
    if (seen.has(c.keyword)) continue; seen.add(c.keyword);
    const pos = c.ranks?.[key]; if (pos == null) continue;
    const you = c.ranks?.you ?? null;
    rows.push({ keyword: c.keyword, pos, change: ((hash(c.keyword + domain) % 7) - 3), volume: c.volume, kd: c.kd, traffic: Math.round(c.volume * ctr(pos)), url: mine && c.url ? c.url : `/${pos <= 3 ? "blog" : "resources"}/${slug(c.keyword)}`, features: [c.aiOverview ? "AI Overview" : "", hash(c.keyword) % 3 === 0 ? "People also ask" : "", pos === 1 && hash(c.keyword) % 2 === 0 ? "Featured snippet" : ""].filter(Boolean), you, inMap: true, topic: c.topic });
  }
  if (!mine) for (const x of (isLive() ? [] : demoCompetitorOnly()).filter((x) => x.who === domain)) {
    if (seen.has(x.keyword)) continue; seen.add(x.keyword);
    rows.push({ keyword: x.keyword, pos: x.pos, change: 1, volume: x.volume, kd: x.kd, traffic: Math.round(x.volume * ctr(x.pos)), url: `/${x.pos <= 3 ? "blog" : "resources"}/${slug(x.keyword)}`, features: ["People also ask"], you: null, inMap: false, topic: x.topic });
  }
  const brand = mine ? [[name, 590], [`${name} pricing`, 90], [`${name} login`, 70]] : [[name, 4400 + (h % 9000)], [`${name} pricing`, 880], [`${name} reviews`, 590], [`${name} alternatives`, 1300], [`${name} login`, 720]];
  for (const [k, v] of brand as [string, number][]) rows.push({ keyword: k, pos: k.endsWith("alternatives") ? 4 : 1, change: 0, volume: v, kd: 10 + (hash(k) % 30), traffic: Math.round(v * ctr(k.endsWith("alternatives") ? 4 : 1)), url: k.endsWith("pricing") ? "/pricing" : k.endsWith("login") ? "/login" : "/", features: ["Sitelinks"], you: k.startsWith(name) && !mine ? null : 1, inMap: false });
  rows.sort((a, b) => b.traffic - a.traffic);
  const sample = rows.reduce((n, r) => n + r.traffic, 0);
  // The site ranks for far more than the searches we track; totals are scaled from its strength.
  const keywords = mine ? 140 + rows.length * 9 : Math.round(strength * strength * 1.4 + (h % 900));
  const traffic = Math.round(sample * (mine ? 2.2 : 3 + strength / 12));
  const months = ["Nov", "Dec", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct"];
  const history = months.map((m, i) => ({ month: m, traffic: Math.round(traffic * (0.72 + i * 0.025 + ((hash(domain + m) % 9) - 4) / 100)) }));
  history[history.length - 1]!.traffic = traffic;
  const b1 = rows.filter((r) => r.pos <= 3).length, b2 = rows.filter((r) => r.pos > 3 && r.pos <= 10).length, b3 = rows.filter((r) => r.pos > 10 && r.pos <= 20).length;
  const scaleK = keywords / Math.max(1, rows.length);
  // Split the total across position bands so they add up: the top 20 in the same mix as the tracked searches, the rest deeper.
  const top20 = Math.round(keywords * (mine ? 0.3 : 0.38)); const bsum = Math.max(1, b1 + b2 + b3);
  const n1 = Math.round((top20 * b1) / bsum), n2 = Math.round((top20 * b2) / bsum), n3 = top20 - n1 - n2, n4 = Math.round((keywords - top20) * 0.45);
  const buckets = [{ label: "1–3", n: n1 }, { label: "4–10", n: n2 }, { label: "11–20", n: n3 }, { label: "21–50", n: n4 }, { label: "51–100", n: keywords - top20 - n4 }];
  const byUrl = new Map<string, { traffic: number; keywords: number; top: string; topT: number }>();
  rows.forEach((r) => { const e = byUrl.get(r.url) ?? { traffic: 0, keywords: 0, top: r.keyword, topT: -1 }; e.traffic += r.traffic; e.keywords += 1; if (r.traffic > e.topT) { e.top = r.keyword; e.topT = r.traffic; } byUrl.set(r.url, e); });
  const pages = [...byUrl.entries()].map(([url, e]) => ({ url, traffic: Math.round(e.traffic * (traffic / Math.max(1, sample))), keywords: e.keywords * (6 + (hash(url + domain + "k") % 40)) + (url === "/" ? Math.round(scaleK) : 0), top: e.top, refDomains: 5 + (hash(url + domain) % (strength * 4)) })).sort((a, b) => b.traffic - a.traffic);
  const refDomains = mine ? 60 : Math.round(strength * strength * 0.9 + (h % 400));
  const sources = ["g2.com", "capterra.com", "techcrunch.com", "forbes.com", "producthunt.com", "zapier.com", "hubspot.com", "medium.com", "reddit.com", "getapp.com", "softwareadvice.com", "lawgeex.com"];
  const links = sources.filter((x) => x !== domain).slice(0, mine ? 5 : 10).map((from, i) => ({ from, strength: 60 + (hash(from) % 36), anchor: i % 3 === 0 ? nameOf(domain) : i % 3 === 1 ? pages[i % pages.length]?.top ?? domain : `${domain}`, to: pages[i % Math.max(1, pages.length)]?.url ?? "/", seen: ["Oct 2026", "Sep 2026", "Aug 2026", "Jun 2026", "Mar 2026"][i % 5]!, state: (i === 1 ? "new" : i === 6 ? "lost" : "live") as "new" | "lost" | "live" }));
  const ai = aiVisibility(s).answers.filter((a) => (mine ? a.runsCited > 0 : a.brands.includes(nameOf(domain)))).map((a) => ({ question: a.question, engine: a.engine, cited: mine ? a.runsCited : 3 }));
  return { domain, mine, strength, traffic, keywords, refDomains, value: Math.round(traffic * 3.4), history, buckets, rows, pages, links, ai };
}
