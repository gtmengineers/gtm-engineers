// Contracts for the Search & AI answers area: the response types its screens read (augmenting contracts/shape.ts) and
// the runtime list used by check:contracts, check:data and -endpoint-list.md.
//
// Not here yet: Search's chat, plan board, page review and publishing read the Search store (lib/store: the engine
// and the live poller). They move to contracts when that store does (see the seam report).
import type { TRow } from "@/components/agent-ui/kit/table/types";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { State as SearchState } from "@/lib/types";
import type { Action, AreaContracts, Page, TablePage, TableSummary } from "./shape";

/** One table inside a bigger response (a thing page's tab, a detail view's tab). */
export type TablePart = { summary: TableSummary; rows: TRow[] };

/* ------------------------------------------------------------------ competitors */

/** A watched competitor as Search tracks it (one row of the Competitors view). */
export type CompetitorRow = {
  domain: string; name: string; dr: number; traffic: number; keywords: number; pages: number; links: number;
  /** Keywords they rank for that you don't. */
  gaps: number;
  watch: boolean; failed: boolean; read: string;
  ads: number;
  /** AI answers that name them, of `prompts`. */
  ai: number; prompts: number;
  newPages: number;
  latestChange: { kind: "new" | "changed" | "removed"; title: string; when: string } | null;
};

export type SearchCompetitorsView = Page<{
  watched: number; total: number;
  /** Sum of every competitor's gaps. */
  gaps: number;
  readOn: string | null;
  /** "Read them now" price for the watched ones. */
  readPrice: string;
  readPerSite: string;
  /** The same competitors as the shared table ("Compare in a table"). */
  table: TableSummary;
  tableRows: TRow[];
}, CompetitorRow>;

type Line = { id: string; text: string; value?: string };
/** A competitor's page: header, the Overview's sections (each one's count and first lines) and every tab's table. */
export type SearchCompetitorThing = Page<{
  name: string; domain: string; read: string | null;
  sections: {
    keywords: { count: string; lines: Line[]; note: string | null };
    pages: { count: string; lines: Line[] };
    changes: { count: string; lines: Line[] };
    ads: { count: string; lines: Line[] };
    ai: { count: string; lines: Line[] };
    backlinks: { count: string; lines: Line[] };
  };
  tabs: { keywords: TablePart; pages: TablePart; changes: TablePart; ads: TablePart; ai: TablePart; backlinks: TablePart; structure: TablePart };
}>;

/* ------------------------------------------------------------------ rankings */

export type SearchRankingsView = Page<{
  table: TableSummary;
  /** Search Console's weekly clicks are in (false: not connected yet, so no clicks to show). */
  connected?: boolean;
  /** How many keywords are tracked. */
  tracked?: number;
  /** Keyword ideas not tracked yet (Add many's suggestions). */
  suggestions: string[];
  clicksMonth: string; clicksChange: number; clicksSpark: number[];
  weeks: { label: string; clicks: number }[]; lastWeekClicks: string; chartCaption: string;
  onPageOne: string; onPageOneSpark: number[];
  avgPosition: string; avgSpark: number[]; ranking: number;
  moved: string;
}, TRow>;

/** Tracked keywords as a table, plus every tracked keyword (for "Tracked" on Track buttons). */
export type SearchTrackedList = Page<TableSummary & { suggestions: string[]; keywords: string[] }, TRow>;

export type SearchRankingsDetail = Page<{
  queries: TablePart; pages: TablePart; bands: TablePart;
  goal: { goal: string; now: string; nowSub: string; path: string };
  bing: string;
}>;

/* ------------------------------------------------------------------ AI answers */

export type SearchAiView = Page<{
  table: TableSummary & { topics: string[] };
  suggestions: string[];
  named: string; namedChange: number; namedSpark: number[];
  engines: { key: "chatgpt" | "gemini" | "overview"; label: string; value: string; change: number; spark: number[] }[];
  weeks: { label: string; chatgpt: number; gemini: number; overview: number }[]; nowTotal: string; chartCaption: string;
}, TRow>;

export type SearchPromptsList = Page<TableSummary & { topics: string[]; suggestions: string[] }, TRow>;

export type SearchPromptThing = Page<{
  p: string; sub: string;
  answers: { engine: string; named: string; runs: string; brands: string; cites: string; quote: string }[];
  fanout: TablePart; volatility: TablePart;
}>;

/* ------------------------------------------------------------------ pages, plan, schedules, profile */

export type SearchPagesView = Page<{ table: TableSummary; pages: string; toOptimize: number; avgScore: number }, TRow>;
export type SearchPlanView = Page<{ table: TableSummary; planned: string; writing: number; yours: number; nextDue: string | null }, TRow>;
export type SearchProfileView = Page<{ profile: ProfileSpec }>;

/* ------------------------------------------------------------------ live calls (Search on a real workspace) */

// Search's live mode reads and writes the app's existing endpoints. Screens call these actions; the data side makes
// the request and answers with its status and body (a failed connection rejects, like fetch).
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type LiveRes = { ok: boolean; status: number; body: any };
export type LiveReqs = {
  "search.live.wallet": Record<string, never>;
  "search.live.topup": { amount: number };
  "search.live.ask": { message: string };
  "search.live.askThread": Record<string, never>;
  "search.live.trackCompetitor": { identify: string };
  "search.live.performance": { domain: string };
  "search.live.planImport": { form?: FormData; link?: string; text?: string };
  "search.live.promptSuggest": Record<string, never>;
  "search.live.aiVisibility": Record<string, never>;
  "search.live.aiVisibilityRun": Record<string, never>;
  "search.live.wordpress": Record<string, never>;
  "search.live.wordpressSave": { site: string; user: string; password: string };
  "search.live.wordpressRemove": Record<string, never>;
  "search.live.members": Record<string, never>;
  "search.live.creditsHistory": Record<string, never>;
  "search.live.schedules": Record<string, never>;
  "search.live.scheduleSave": { key: string; body: Record<string, unknown> };
  "search.live.setupIcps": { icps: unknown[]; offer?: string };
  "search.live.account": Record<string, never>;
  "search.live.creditsMe": Record<string, never>;
  "search.live.activity": Record<string, never>;
  "search.live.competitors": Record<string, never>;
};
export type LiveName = keyof LiveReqs;
type LiveActions = { [K in LiveName]: Action<LiveReqs[K], LiveRes> };
/** Each live action and the app endpoint it answers from today. */
export const LIVE_ROUTES: Record<LiveName, string> = {
  "search.live.wallet": "GET /api/wallet/topup", "search.live.topup": "POST /api/wallet/topup",
  "search.live.ask": "POST /api/search/ask", "search.live.askThread": "GET /api/search/ask",
  "search.live.trackCompetitor": "POST /api/competitors/track", "search.live.performance": "GET /api/search/performance",
  "search.live.planImport": "POST /api/search/plan-import", "search.live.promptSuggest": "GET /api/search/suggest?for=prompts",
  "search.live.aiVisibility": "GET /api/search/ai-visibility", "search.live.aiVisibilityRun": "POST /api/search/ai-visibility",
  "search.live.wordpress": "GET /api/search/wordpress", "search.live.wordpressSave": "POST /api/search/wordpress", "search.live.wordpressRemove": "DELETE /api/search/wordpress",
  "search.live.members": "GET /api/access/members", "search.live.creditsHistory": "GET /api/credits/history",
  "search.live.schedules": "GET /api/schedules", "search.live.scheduleSave": "POST /api/schedules",
  "search.live.setupIcps": "POST /api/outbound/icps", "search.live.account": "GET /api/account", "search.live.creditsMe": "GET /api/credits/me",
  "search.live.activity": "GET /api/activity?agent=search", "search.live.competitors": "GET /api/search/competitors",
};

/** The Search workspace: everything Search's chat, setup, plan board, page review and publishing show (pages, ideas,
 *  plan, drafts, publishing state). One view, refreshed when the engine changes it. */
export type SearchWorkspaceView = Page<SearchState>;

declare module "./shape" {
  interface ViewContracts {
    "search.workspace": SearchWorkspaceView;
    "search.competitors": SearchCompetitorsView;
    "search.rankings": SearchRankingsView;
    "search.rankingsDetail": SearchRankingsDetail;
    "search.ai": SearchAiView;
    "search.pages": SearchPagesView;
    "search.plan": SearchPlanView;
    "search.profile": SearchProfileView;
  }
  interface ThingContracts {
    "search.competitor": SearchCompetitorThing;
    "search.prompt": SearchPromptThing;
  }
  interface ListContracts {
    "search.tracked": SearchTrackedList;
    "search.prompts": SearchPromptsList;
    "search.compRankings": TablePage;
    "search.audit": TablePage;
  }
  // eslint-disable-next-line @typescript-eslint/no-empty-object-type
  interface ActionContracts extends LiveActions {
    /** One of the Search engine's steps by name (lib/store/act: addOwn, startPage, publish…), with its arguments. */
    /** `seed`: the new ids the step makes ("<seed>0", "<seed>1"…), so the browser's quick copy and the server agree. */
    "search.act": Action<{ name: string; args: unknown[]; seed?: string }, { result: unknown }>;
    "search.readCompetitors": Action<{ domains?: string[] }, { reading: number; readyIn: string }>;
    /** The write flow on a plan item: plan it (review 1), write it (brief → draft), approve the draft (review 2), publish. */
    "search.write": Action<{ id: string; step: "plan" | "write" | "approve" | "publish" }, { ok: true; stage: string; jobId?: string }>;
    /** Background reads now: the rank check, the AI answers run, Search Console. */
    "search.run": Action<{ job: "rankCheck" | "aiAnswers" | "gscSync" | "keywordResearch"; seed?: string }, { ok: true; jobId: string }>;
    "search.track": Action<{ keywords: string[]; country?: string }, { added: number; restored?: number; already?: number }>;
    "search.untrack": Action<{ keywords: string[] }, { removed: number; notTracked?: string[] }>;
    "search.addPrompts": Action<{ prompts: string[] }, { added: number; restored?: number; already?: number }>;
    "search.removePrompts": Action<{ prompts: string[] }, { removed: number }>;
    "search.tool.keywords": Action<Record<string, string>, TablePage>;
    "search.tool.serp": Action<Record<string, string>, TablePage>;
    "search.tool.topicalMap": Action<Record<string, string>, TablePage>;
    "search.tool.cannibalisation": Action<Record<string, string>, TablePage>;
  }
}

export const searchContracts: AreaContracts = {
  area: "search",
  views: {
    "search.workspace": { summary: ["pages", "candidates", "context"], note: "Search workspace: chat, setup, plan board, page review, publishing. Pages come light (no research, results, older versions); params full=<page ids> gives those pages whole" },
    "search.competitors": { summary: ["watched", "total", "gaps", "readOn", "readPrice", "readPerSite", "table"], note: "Competitors view: cards, focus line, Read them now, Compare in a table" },
    "search.rankings": { summary: ["table", "suggestions", "clicksMonth", "clicksChange", "clicksSpark", "weeks", "lastWeekClicks", "chartCaption", "onPageOne", "onPageOneSpark", "avgPosition", "avgSpark", "ranking", "moved"], note: "Rankings view: stat cards, clicks chart, tracked keywords" },
    "search.rankingsDetail": { summary: ["queries", "pages", "bands", "goal", "bing"], note: "Rankings detail: queries, pages, bands, goal, Bing" },
    "search.ai": { summary: ["table", "suggestions", "named", "namedChange", "namedSpark", "engines", "weeks", "nowTotal", "chartCaption"], note: "AI answers view: stat cards, weekly chart, prompts" },
    "search.pages": { summary: ["table", "pages", "toOptimize", "avgScore"], note: "Pages view: content audit with its focus line" },
    "search.plan": { summary: ["table", "planned", "writing", "yours", "nextDue"], note: "Plan view: what gets written next" },
    "search.profile": { summary: ["profile"], note: "Search's profile card" },
  },
  things: {
    "search.competitor": { summary: ["name", "domain", "read", "sections", "tabs"], note: "A competitor's page", sample: "ironclad.com" },
    "search.prompt": { summary: ["p", "sub", "answers", "fanout", "volatility"], note: "An AI prompt's page", sample: "q1" },
  },
  lists: {
    "search.tracked": { summary: ["name", "noun", "total", "columns", "suggestions", "keywords"], note: "Tracked keywords (Library › Keywords)" },
    "search.prompts": { summary: ["name", "noun", "total", "columns", "topics", "suggestions"], note: "AI prompts we track (Library › AI prompts)" },
    "search.compRankings": { summary: ["name", "noun", "total", "columns"], note: "Your keywords × competitors (Library › Competitors)" },
    "search.audit": { summary: ["name", "noun", "total", "columns"], note: "Every page's Content Score (Library › Pages)" },
  },
  actions: {
    "search.act": { note: "A Search engine step by name (add a page, start a brief, approve, publish…); prices are on each step's button" },
    "search.readCompetitors": { price: "$0.22 a site", note: "Read the watched competitors now" },
    "search.write": { note: "Plan, write (brief → draft on your AI), approve or publish a page" },
    "search.run": { price: "rank check $0.01 a keyword · AI answers $0.02 an answer", note: "Run the rank check, AI answers or Search Console now" },
    "search.track": { price: "$0.01 a keyword a week", note: "Track keywords", sample: { keywords: [] } },
    "search.untrack": { note: "Stop tracking keywords", sample: { keywords: [] } },
    "search.addPrompts": { price: "$0.03 a prompt a week", note: "Add AI prompts to check", sample: { prompts: [] } },
    "search.removePrompts": { note: "Stop checking AI prompts", sample: { prompts: [] } },
    "search.tool.keywords": { sample: {}, price: "$0.02 a keyword", note: "Tool: keyword research" },
    "search.tool.serp": { sample: {}, price: "$0.01 a check", note: "Tool: SERP check" },
    "search.tool.topicalMap": { sample: {}, price: "$0.10 a map", note: "Tool: topical map" },
    "search.tool.cannibalisation": { sample: {}, price: "$0.05 a check", note: "Tool: cannibalisation check" },
    ...Object.fromEntries(Object.entries(LIVE_ROUTES).map(([k, route]) => [k, { note: `Live: ${route}` }])),
  },
};
