// Search's views worked out from its data, once, for both sides of the seam (C12: one source per
// number). The demo (lib/data/demo/search.ts) passes the fixtures; the server (pipeline/views/search.ts) passes the
// company's warehouse rows in the same record shapes. So the demo and the live app can't count the same thing two ways.
// Pure: no imports of data, no I/O.
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { Change, CompKeyword, Competitor, EngineAnswer } from "@/components/agent-search/scenes/fixtures";
import type { CompetitorRow, TablePart } from "@/contracts/search";
import type { ListQuery, Page, TablePage, TableSummary } from "@/contracts/shape";

export type Prompt = { id: string; p: string; topic: string; chatgpt: string; gemini: string; overview: string; vol: string };
export type Tracked = { kw: string; pos?: number; change: number; best?: number; sv: number; page?: string; serp: string; country: string; spark: string };
export type PlanItem = { id: string; title: string; kw: string; stage: string; due: string; brief?: string; draft?: string; url?: string; note?: string };
export type AuditRow = { id: string; url: string; title: string; score: number; target: number; clicks: number; change: number; pos: number; kw: string; group: "optimize" | "page2" | "fine"; fixes: string[] };
type Dom = { domain?: string };
export type SearchData = {
  site: string;
  competitors: Competitor[];
  changes: Change[];
  /** A competitor's keywords, pages, links and folders; rows without a domain are shared (the demo's one list). */
  compKeywords: (CompKeyword & Dom)[];
  compPages: ({ id: string; url: string; title: string; traffic: number; keywords: number; top: string } & Dom)[];
  compLinks: ({ id: string; from: string; dr: number; anchor: string; to: string; first: string } & Dom)[];
  compStructure: ({ folder: string; pages: number; traffic: number } & Dom)[];
  compAds: ({ id: string; where: string; kw: string; text: string; lp: string } & Dom)[];
  prompts: Prompt[];
  promptSuggestions: string[];
  /** Each engine's answer; `prompt` names its prompt (none = the same for every prompt, as in the demo). */
  answers: (EngineAnswer & { prompt?: string })[];
  fanout: ({ id: string; engine: string; q: string; top: string; prompt?: string })[];
  namedWeeks: { label: string; chatgpt: number; gemini: number; overview: number }[];
  tracked: Tracked[];
  kwResearch: { id: string; keyword: string; sv: number; kd: number; cpc: string; intent: string }[];
  clicksWeeks: { label: string; clicks: number }[];
  queries: { id: string; q: string; clicks: number; imp: number; ctr: string; pos: number; d: number }[];
  rankPages: { id: string; url: string; clicks: number; imp: number; pos: number; d: number }[];
  bands: [string, number, number][];
  goal: { goal: string; now: string; nowSub: string; path: string };
  bing: string;
  audit: AuditRow[];
  pagesOnSite: number;
  plan: PlanItem[];
  serp: { id: string; pos: number; domain: string; title: string; words: number; dr: number; score: number; type: string }[];
  cannibal: { id: string; kw: string; a: string; b: string; pos: string }[];
};

export type Pager = <S, R = never>(summary: S, rows?: R[], nextCursor?: string | null) => Page<S, R>;
export type PagerOf = <S, R>(summary: S, all: R[], q?: ListQuery) => Page<S, R>;

/* ------------------------------------------------------------------ table helpers (columns travel with the data) */

export const t = (id: string, label: string, kind: TCol["kind"] = "text", width = 160, num = false, extra: Partial<TCol> = {}): TCol => ({ id, label, kind, width, num, ...extra });
export const rowsOf = (list: Record<string, string | number | undefined>[]): TRow[] => list.map((x, i) => ({ id: String(x.id ?? `r${i + 1}`), cells: Object.fromEntries(Object.entries(x).filter(([k]) => k !== "id").map(([k, v]) => [k, v === undefined ? "—" : String(v)])) }));
export const part = (name: string, noun: [string, string], columns: TCol[], rows: TRow[], total = rows.length): TablePart => ({ summary: { name, noun, total, columns }, rows });
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
const n = (c: TRow["cells"][string]) => Number(typeof c === "object" ? c?.v : c) || 0;
const cell = (r: TRow, k: string) => String(r.cells[k] ?? "");
const SPARK = "▁▂▃▄▅▆▇";
export const spark = (seed: number) => Array.from({ length: 8 }, (_, i) => SPARK[(seed * (i + 3)) % 7]).join("");
export const PER_SITE = 0.22;
const money = (x: number) => `$${x.toFixed(2)}`;
const mine = <T extends Dom>(list: T[], domain: string) => { const own = list.filter((x) => x.domain === domain); return own.length ? own : list.filter((x) => !x.domain); };

export function buildSearch(d: SearchData, page: Pager, pageOf: PagerOf) {
  const tablePage = (p: TablePart): TablePage => page(p.summary, p.rows);

  /* -------------------------------------------------------------- competitors */
  function competitorRows(): CompetitorRow[] {
    return d.competitors.map((c) => {
      const ch = d.changes.filter((x) => x.site === c.domain);
      const last = ch[0];
      return {
        domain: c.domain, name: c.name, dr: c.dr, traffic: c.traffic, keywords: c.keywords, pages: c.pages, links: c.links,
        gaps: c.gaps, watch: c.watch, failed: !!c.failed, read: c.read, ads: c.ads, ai: c.ai, prompts: d.prompts.length,
        newPages: ch.filter((x) => x.kind === "new").length,
        latestChange: last ? { kind: last.kind, title: last.title, when: last.when } : null,
      };
    });
  }
  function competitorsTable(): TablePart {
    return part("Competitors", ["competitor", "competitors"], [t("name", "Competitor", "text", 170, false, { frozen: true }), t("watch", "Watched", "pick", 100, false, { options: ["Yes", "No"] }), t("dr", "DR", "number", 60, true), t("traffic", "Traffic a month", "number", 130, true), t("keywords", "Keywords", "number", 100, true), t("gaps", "Gaps for you", "number", 110, true), t("read", "Read", "date", 80)],
      rowsOf(d.competitors.map((c) => ({ id: c.domain, name: c.name, watch: c.watch ? "Yes" : "No", dr: c.dr, traffic: c.traffic.toLocaleString("en-US"), keywords: c.keywords.toLocaleString("en-US"), gaps: c.gaps, read: c.failed ? "Failed" : c.read }))));
  }

  /* -------------------------------------------------------------- AI prompts */
  const topics = () => [...new Set(d.prompts.map((x) => x.topic))];
  const fanoutOf = (id: string) => d.fanout.filter((f) => !f.prompt || f.prompt === id);
  function promptsTable(): TablePart {
    return part("AI prompts", ["prompt", "prompts"], [t("p", "Prompt", "text", 360, false, { frozen: true }), t("topic", "Topic", "pick", 150, false, { options: topics() }), t("chatgpt", "ChatGPT", "text", 140), t("gemini", "Gemini", "text", 140), t("overview", "AI Overview", "text", 130), t("vol", "Volatility", "text", 130), t("searches", "Searches", "number", 100, true)], rowsOf(d.prompts.map((x) => ({ ...x, searches: fanoutOf(x.id).length }))));
  }

  /* -------------------------------------------------------------- tracked keywords */
  const isTracked = (kw: string) => d.tracked.some((x) => x.kw.toLowerCase() === kw.trim().toLowerCase());
  function trackedTable(): TablePart {
    const cols = [t("kw", "Keyword", "text", 260, false, { frozen: true }), t("pos", "Position", "number", 90, true), t("change", "Change (week)", "number", 120, true), t("best", "Best", "number", 70, true), t("spark", "8 weeks", "text", 110), t("sv", "SV", "number", 80, true), t("page", "Your page", "url", 240), t("serp", "SERP features", "text", 220), t("country", "Country", "pick", 140, false, { options: ["United States", "United Kingdom", "Canada"] })];
    return part("Tracked keywords", ["keyword", "keywords"], cols, rowsOf(d.tracked.map((x, i) => ({ id: `t${i}`, kw: x.kw, pos: typeof x.pos === "number" ? Math.round(x.pos) : (x.pos ?? "Monday"), change: x.change > 0 ? `+${x.change}` : x.change, best: x.best, spark: x.spark || "—", sv: x.sv || "—", page: x.page, serp: x.serp, country: x.country }))));
  }
  const suggestions = () => d.kwResearch.map((r) => r.keyword).filter((k) => !isTracked(k)).slice(0, 6);

  /* -------------------------------------------------------------- competitor rankings, audit, plan */
  function compRankingsTable(): TablePart {
    const comps = d.competitors.filter((c) => c.watch);
    const shared = d.compKeywords.filter((k) => !k.domain);
    const base = shared.length ? shared : d.compKeywords.filter((k) => k.domain === comps[0]?.domain);
    const pos = (kw: string, i: number) => { const k = base.find((x) => x.keyword === kw); return k ? Math.max(1, k.them + i * 2 - 1) : undefined; };
    return part("Competitor rankings", ["keyword", "keywords"], [t("kw", "Keyword", "text", 260, false, { frozen: true }), t("sv", "SV", "number", 80, true), t("you", "You", "number", 70, true), ...comps.map((c) => t(c.domain, c.name, "number", 110, true))],
      rowsOf(base.map((k) => ({ id: k.id, kw: k.keyword, sv: k.sv, you: k.you, ...Object.fromEntries(comps.map((c, i) => [c.domain, pos(k.keyword, i)])) }))));
  }
  function auditTable(): TablePart {
    const cols = [t("url", "Page", "url", 260, false, { frozen: true }), t("kw", "Keyword", "text", 200), t("score", "Content Score", "number", 120, true), t("target", "Target", "number", 80, true), t("clicks", "Clicks (28 days)", "number", 130, true), t("change", "Change", "number", 90, true), t("pos", "Position", "number", 90, true), t("fixes", "Fixes", "text", 380), t("group", "Group", "pick", 110, false, { options: ["Optimize", "Page 2", "Fine"] })];
    const g = { optimize: "Needs work", page2: "Ranking on page 2", fine: "Good as is" } as const;
    return part("Content audit", ["page", "pages"], cols, rowsOf(d.audit.map((a) => ({ id: a.id, url: a.url, kw: a.kw, score: a.score, target: a.target, clicks: a.clicks, change: `${a.change > 0 ? "+" : ""}${a.change}%`, pos: a.pos, fixes: a.fixes.length ? a.fixes.join(" · ") : "None", group: g[a.group] }))), d.pagesOnSite);
  }
  function planTable(): TablePart {
    return part("Plan", ["page", "pages"], [t("title", "Page", "text", 300, false, { frozen: true }), t("kw", "Keyword", "text", 220), t("stage", "Stage", "pick", 120), t("due", "Due", "date", 100)], rowsOf(d.plan.map((x) => ({ id: x.id, title: x.title, kw: x.kw, stage: x.stage, due: x.due }))));
  }

  /* -------------------------------------------------------------- a competitor's page */
  function competitorThing(domain: string) {
    const c = d.competitors.find((x) => x.domain === domain);
    const name = c?.name ?? domain;
    const kws = mine(d.compKeywords, domain);
    // One source: this competitor's keywords are the ones you both rank for plus exactly its gaps (the card's number).
    const theirKw = [...kws.filter((k) => k.you), ...kws.filter((k) => !k.you).slice(0, c?.gaps ?? 0)];
    const keywords = part(`${name} · keywords`, ["keyword", "keywords"], [t("kw", "Keyword", "text", 260, false, { frozen: true, panel: true }), t("sv", "SV", "number", 80, true, { panel: true }), t("kd", "KD", "number", 60, true, { panel: true }), t("them", "Theirs", "number", 100, true, { panel: true }), t("you", "Yours", "number", 80, true, { panel: true }), t("url", "Their page", "url", 240), t("intent", "Buying stage", "pick", 140)], rowsOf(theirKw.map((k) => ({ id: k.id, kw: k.keyword, sv: k.sv, kd: k.kd, them: k.them, you: k.you, url: k.url, intent: k.intent }))));
    const pg = mine(d.compPages, domain), links = mine(d.compLinks, domain);
    const pages = part(`${name} · pages`, ["page", "pages"], [t("url", "Page", "url", 280, false, { frozen: true }), t("title", "Title", "text", 260), t("traffic", "Traffic", "number", 100, true), t("keywords", "Keywords", "number", 100, true), t("top", "Top keyword", "text", 220)], rowsOf(pg.map(({ domain: _d, ...x }) => x)));
    const backlinks = part(`${name} · backlinks`, ["link", "links"], [t("from", "From", "url", 200, false, { frozen: true }), t("dr", "DR", "number", 60, true), t("anchor", "Anchor", "text", 220), t("to", "To", "url", 240), t("first", "First seen", "date", 110)], rowsOf(links.map(({ domain: _d, ...x }) => x)), c?.links ?? 4);
    const structure = part(`${name} · structure`, ["folder", "folders"], [t("folder", "Folder", "text", 180), t("pages", "Pages", "number", 90, true), t("traffic", "Traffic", "number", 110, true)], rowsOf(mine(d.compStructure, domain).map(({ domain: _d, ...x }) => x)));
    const myChanges = d.changes.filter((x) => x.site === domain);
    const changes = part(`${name} · changes`, ["change", "changes"], [t("when", "When", "date", 90), t("kind", "What", "pick", 100), t("url", "Page", "url", 240), t("what", "Change", "text", 380)], rowsOf(myChanges.map((x) => ({ id: x.id, when: x.when, kind: x.kind, url: x.url, what: x.what }))));
    const adRows = mine(d.compAds, domain).map(({ domain: _d, ...x }) => ({ ...x, text: x.text.replace(/\{name\}/g, name), lp: x.lp.replace(/\{domain\}/g, domain) }));
    const ads = part(`${name} · ads`, ["ad", "ads"], [t("where", "Where", "pick", 120), t("kw", "Keyword or audience", "text", 220), t("text", "Ad", "text", 360), t("lp", "Landing page", "url", 220)], rowsOf(adRows.slice(0, c?.ads ?? 3)));
    const ai = part(`${name} · AI answers`, ["prompt", "prompts"], [t("p", "Prompt", "text", 340, false, { frozen: true }), t("chatgpt", "ChatGPT", "text", 120), t("gemini", "Gemini", "text", 120), t("overview", "AI Overview", "text", 120)], rowsOf(d.prompts.map((q, i) => ({ id: q.id, p: q.p, chatgpt: i < (c?.ai ?? 0) ? "Named" : "Not named", gemini: i < (c?.ai ?? 0) - 1 ? "Named" : "Not named", overview: i === 0 && (c?.ai ?? 0) > 0 ? "Cited" : "Not named" }))));
    const gapsKw = theirKw.filter((k) => !k.you);
    const fresh = myChanges.filter((x) => x.kind === "new");
    const named = ai.rows.filter((r) => ["chatgpt", "gemini", "overview"].some((k) => !/Not named/.test(String(r.cells[k]))));
    return page({
      name, domain, read: c?.read ?? null,
      sections: {
        keywords: { count: `${(c?.keywords ?? 0).toLocaleString("en-US")} · ${plural(c?.gaps ?? 0, "gap")} for you`, lines: theirKw.slice(0, 3).map((k) => ({ id: k.id, text: k.keyword, value: `#${k.them}${k.you ? ` · you #${k.you}` : " · you don't rank"}` })), note: gapsKw.length > 0 ? `Gaps: ${gapsKw.slice(0, 3).map((k) => k.keyword).join(", ")}${gapsKw.length > 3 ? ` and ${gapsKw.length - 3} more` : ""}` : null },
        pages: { count: `${(c?.pages ?? 0).toLocaleString("en-US")} · ${fresh.length} new this week`, lines: (fresh.length ? fresh.map((x) => ({ id: x.id, text: x.title, value: x.when })) : pg.slice(0, 2).map((x) => ({ id: x.id, text: x.title, value: `${x.traffic.toLocaleString("en-US")} a month` }))).slice(0, 2) },
        changes: { count: myChanges.length ? `latest ${myChanges[0]!.when}` : "none since the last read", lines: myChanges.slice(0, 2).map((x) => ({ id: x.id, text: x.what, value: x.when })) },
        ads: { count: ads.rows.length ? `${ads.rows.length} running` : "none running", lines: ads.rows.slice(0, 2).map((r) => ({ id: r.id, text: String(r.cells.text), value: String(r.cells.where) })) },
        ai: { count: `named in ${named.length} of ${ai.rows.length}`, lines: named.slice(0, 2).map((r) => ({ id: r.id, text: String(r.cells.p) })) },
        backlinks: { count: `${(c?.links ?? 0).toLocaleString("en-US")} · DR ${c?.dr ?? "—"}`, lines: links.slice(0, 2).map((l) => ({ id: l.id, text: l.from, value: l.first })) },
      },
      tabs: { keywords, pages, changes, ads, ai, backlinks, structure },
    });
  }

  /* -------------------------------------------------------------- an AI prompt's page */
  function promptThing(id: string) {
    const q = d.prompts.find((x) => x.id === id) ?? d.prompts[0]!;
    const fanout = part("Searches the AI ran", ["search", "searches"], [t("engine", "Engine", "pick", 130), t("q", "Search it ran", "text", 340), t("top", "Top result", "url", 220)], rowsOf(fanoutOf(q.id).map(({ prompt: _p, ...f }) => ({ ...f, q: f.q === "{prompt}" ? q.p.toLowerCase() : f.q }))));
    const volatility = part("Volatility", ["week", "weeks"], [t("week", "Week", "text", 120), t("chatgpt", "ChatGPT", "text", 140), t("gemini", "Gemini", "text", 140), t("overview", "AI Overview", "text", 130)], rowsOf([
      { week: "Dec 1", chatgpt: q.chatgpt, gemini: q.gemini, overview: q.overview }, { week: "Nov 24", chatgpt: "Named · 1 of 3", gemini: q.gemini, overview: "Not named" },
      { week: "Nov 17", chatgpt: "Not named", gemini: "Named · 1 of 3", overview: "Not named" }, { week: "Nov 10", chatgpt: "Not named", gemini: "Not named", overview: "Not named" },
    ]));
    const ans = d.answers.filter((a) => a.prompt === q.id).length ? d.answers.filter((a) => a.prompt === q.id) : d.answers.filter((a) => !a.prompt);
    return page({
      p: q.p, sub: `AI prompt · ${q.topic} · ${q.vol}`,
      answers: ans.map((a) => ({ engine: a.engine, named: a.named ? "Yes" : "No", runs: a.runs, brands: a.brands.join(", "), cites: a.cites.join(", "), quote: `“${a.quote}”` })),
      fanout, volatility,
    });
  }

  const ideasFor = (seed: string) => d.kwResearch.map((r, i) => ({ id: r.id, kw: i ? r.keyword : seed, sv: r.sv, kd: r.kd, cpc: r.cpc, intent: r.intent }));

  return {
    views: {
      "search.competitors": () => {
        const rows = competitorRows();
        const watched = rows.filter((r) => r.watch).length;
        const tb = competitorsTable();
        return page({ watched, total: rows.length, gaps: rows.reduce((s, r) => s + r.gaps, 0), readOn: rows.find((r) => !r.failed)?.read ?? null, readPrice: money(watched * PER_SITE), readPerSite: money(PER_SITE), table: tb.summary, tableRows: tb.rows }, rows);
      },
      "search.rankings": () => {
        const tb = trackedTable();
        const rows = tb.rows;
        const ranked = rows.filter((r) => n(r.cells.pos) > 0);
        const top10 = ranked.filter((r) => n(r.cells.pos) <= 10).length;
        const avg = ranked.reduce((s, r) => s + n(r.cells.pos), 0) / Math.max(1, ranked.length);
        const clicks = d.clicksWeeks.map((w) => w.clicks);
        const month = clicks.slice(-4).reduce((a, b) => a + b, 0), before = clicks.slice(-8, -4).reduce((a, b) => a + b, 0);
        const up = rows.filter((r) => n(r.cells.change) > 0).length, down = rows.filter((r) => n(r.cells.change) < 0).length;
        return page({
          table: tb.summary, suggestions: suggestions(),
          clicksMonth: month.toLocaleString("en-US"), clicksChange: before ? Math.round(((month - before) / before) * 100) : 0, clicksSpark: clicks,
          weeks: d.clicksWeeks.map((w) => ({ label: w.label, clicks: w.clicks })), lastWeekClicks: (clicks.at(-1) ?? 0).toLocaleString("en-US"), chartCaption: `Search Console · week of ${d.clicksWeeks.at(-1)?.label ?? "—"}`,
          onPageOne: `${top10} of ${rows.length}`, onPageOneSpark: [1, 1, 2, 1, 2, 2, 2, top10],
          avgPosition: avg.toFixed(1), avgSpark: [13.2, 12.8, 12.1, 11.9, 11.4, 11.0, 10.6, +avg.toFixed(1)].map((x) => -x), ranking: ranked.length,
          moved: `${up} up · ${down} down`,
        }, rows);
      },
      "search.rankingsDetail": () => page({
        queries: part("Queries", ["query", "queries"], [t("q", "Query", "text", 260, false, { frozen: true }), t("clicks", "Clicks", "number", 90, true), t("imp", "Impressions", "number", 110, true), t("ctr", "CTR", "text", 70, true), t("pos", "Position", "number", 90, true), t("d", "Change", "number", 90, true)], rowsOf(d.queries.map((x) => ({ ...x, d: x.d > 0 ? `+${x.d}` : x.d })))),
        pages: part("Pages", ["page", "pages"], [t("url", "Page", "url", 300, false, { frozen: true }), t("clicks", "Clicks", "number", 90, true), t("imp", "Impressions", "number", 110, true), t("pos", "Position", "number", 90, true), t("d", "Change", "number", 90, true)], rowsOf(d.rankPages.map((x) => ({ ...x, d: x.d > 0 ? `+${x.d}` : x.d })))),
        bands: part("Keyword bands", ["band", "bands"], [t("band", "Position", "text", 140), t("n", "Keywords", "number", 110, true), t("d", "Change (week)", "number", 130, true)], rowsOf(d.bands.map(([band, k, dd]) => ({ band, n: k, d: dd > 0 ? `+${dd}` : dd })))),
        goal: d.goal, bing: d.bing,
      }),
      "search.ai": () => {
        const tb = promptsTable();
        const rows = tb.rows;
        const named = (k: string) => rows.filter((r) => !/Not named/.test(cell(r, k))).length;
        const now = d.namedWeeks.at(-1) ?? { label: "", chatgpt: 0, gemini: 0, overview: 0 }, prev = d.namedWeeks.at(-2) ?? now;
        const total = (w: SearchData["namedWeeks"][number]) => w.chatgpt + w.gemini + w.overview;
        const engines = [["chatgpt", "ChatGPT"], ["gemini", "Gemini"], ["overview", "AI Overview"]] as const;
        return page({
          table: { ...tb.summary, topics: topics() }, suggestions: d.promptSuggestions,
          named: `${engines.reduce((s, [k]) => s + named(k), 0)} of ${rows.length * 3}`, namedChange: total(now) - total(prev), namedSpark: d.namedWeeks.map(total),
          engines: engines.map(([k, label]) => ({ key: k, label, value: `${named(k)} of ${rows.length}`, change: now[k] - prev[k], spark: d.namedWeeks.map((w) => w[k]) })),
          weeks: d.namedWeeks.map((w) => ({ label: w.label, chatgpt: w.chatgpt, gemini: w.gemini, overview: w.overview })), nowTotal: String(total(now)), chartCaption: `${d.prompts.length} questions × 3 engines · checked Mondays`,
        }, rows);
      },
      "search.pages": () => {
        const tb = auditTable();
        const rows = tb.rows;
        return page({ table: tb.summary, pages: plural(tb.summary.total, "page"), toOptimize: rows.filter((r) => cell(r, "group") === "Optimize").length, avgScore: Math.round(rows.reduce((s, r) => s + n(r.cells.score), 0) / Math.max(1, rows.length)) }, rows);
      },
      "search.plan": () => {
        const tb = planTable();
        const rows = tb.rows;
        return page({ table: tb.summary, planned: `${plural(rows.length, "page")} planned`, writing: rows.filter((r) => cell(r, "stage") === "Writing").length, yours: rows.filter((r) => cell(r, "stage") === "Your turn").length, nextDue: rows[0] ? cell(rows[0], "due") : null }, rows);
      },
    },
    things: { "search.competitor": competitorThing, "search.prompt": promptThing },
    lists: {
      "search.tracked": (q: ListQuery) => { const tb = trackedTable(); return pageOf({ ...tb.summary, suggestions: suggestions(), keywords: d.tracked.map((x) => x.kw.toLowerCase()) }, tb.rows, q); },
      "search.prompts": (q: ListQuery) => { const tb = promptsTable(); return pageOf({ ...tb.summary, topics: topics(), suggestions: d.promptSuggestions }, tb.rows, q); },
      "search.compRankings": (q: ListQuery) => { const tb = compRankingsTable(); return pageOf(tb.summary, tb.rows, q); },
      "search.audit": (q: ListQuery) => { const tb = auditTable(); return pageOf(tb.summary, tb.rows, q); },
    },
    tools: {
      "search.tool.keywords": (v: Record<string, string>, ideas = ideasFor(v.seed || "contract renewal")) => tablePage(part(`Ideas for “${v.seed}”`, ["keyword", "keywords"], [t("kw", "Keyword", "text", 280), t("sv", "SV", "number", 90, true), t("kd", "KD", "number", 70, true), t("cpc", "CPC", "text", 80), t("intent", "Buying stage", "pick", 140)], rowsOf(ideas))),
      "search.tool.serp": (v: Record<string, string>) => tablePage(part(`Top 10 · ${v.kw}`, ["result", "results"], [t("pos", "#", "number", 50, true), t("domain", "Site", "text", 170), t("title", "Title", "text", 320), t("words", "Words", "number", 80, true), t("dr", "DR", "number", 60, true), t("type", "Type", "pick", 100)], rowsOf(d.serp))),
      "search.tool.topicalMap": () => tablePage(part("Topical map", ["keyword", "keywords"], [t("topic", "Topic", "pick", 160), t("kw", "Keyword", "text", 260), t("sv", "SV", "number", 80, true), t("covered", "Your page", "url", 240)], rowsOf([...d.compKeywords.filter((k) => !k.domain || k.domain === d.competitors[0]?.domain), ...d.kwResearch.map((r) => ({ id: r.id, keyword: r.keyword, sv: r.sv, you: undefined }))].map((k) => ({ id: k.id, topic: /renew|evergreen|notice/.test(k.keyword) ? "Renewals" : /clause/.test(k.keyword) ? "Clauses" : /approv|workflow|redlin/.test(k.keyword) ? "Approvals" : "Choosing a tool", kw: k.keyword, sv: k.sv, covered: "you" in k && k.you ? `/guides/${k.keyword.replace(/\s+/g, "-")}` : "Not covered" }))))),
      "search.tool.cannibalisation": () => tablePage(part("Cannibalisation", ["keyword", "keywords"], [t("kw", "Keyword", "text", 240), t("a", "Page A", "url", 240), t("b", "Page B", "url", 240), t("pos", "Positions", "text", 100)], rowsOf(d.cannibal))),
    },
    isTracked,
  };
}

export type { TableSummary };
