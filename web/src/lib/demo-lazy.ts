// Demo data loads only in demo mode: a live browser never downloads it. The demo modules (lib/demo.ts, gtm-demo,
// abm-demo, pr-demo, gsc-demo, lp-demo, results-demo) are imported here only with import(), so they become their own
// files. Browser code imports the demo values from here: each is a live binding that loadDemoData() fills in.
// app/providers.tsx (DemoGate) waits for it before rendering anything in demo. In live nothing loads, and a stray use
// of demo data throws instead of showing made-up numbers. Only types come from the demo modules statically; server code
// may import them directly.
import { isLive } from "./mode";

type D = typeof import("./demo");
type G = typeof import("./gtm-demo");
type A = typeof import("./abm-demo");
type P = typeof import("./pr-demo");
type S = typeof import("./gsc-demo");
type L = typeof import("./lp-demo");
type R = typeof import("./results-demo");

const why = (name: string) => `Demo data "${name}" used before it loaded${isLive() ? " (live mode)" : ""}`;
/** A demo function's stand-in until the demo data is in: calling it throws. */
function notLoaded<T>(name: string): T { return ((..._args: unknown[]) => { throw new Error(why(name)); }) as T; }
/** A demo list or record's stand-in: reading it throws. `live` is what live gets instead, for the lists the demo module
 *  itself left empty in live (`isLive() ? [] : [...]`). */
function notLoadedData<T extends object>(name: string, live?: T): T {
  if (live !== undefined && isLive()) return live;
  return new Proxy([] as unknown as T, { get(_t, k) { if (k === "then" || typeof k === "symbol") return undefined; throw new Error(why(name)); } });
}

// ---- lib/demo.ts (Search & AI) --------------------------------------------------------------------------------------
export let demoAi: D["demoAi"] = notLoaded("demoAi");
export let demoCandidates: D["demoCandidates"] = notLoaded("demoCandidates");
export let demoCompetitorOnly: D["demoCompetitorOnly"] = notLoaded("demoCompetitorOnly");
export let demoCompetitors: D["demoCompetitors"] = notLoaded("demoCompetitors");
export let demoContext: D["demoContext"] = notLoaded("demoContext");
export let demoDraft: D["demoDraft"] = notLoaded("demoDraft");
export let demoFacts: D["demoFacts"] = notLoaded("demoFacts");
export let demoMembers: D["demoMembers"] = notLoaded("demoMembers");
export let demoOutline: D["demoOutline"] = notLoaded("demoOutline");
export let demoPageCheck: D["demoPageCheck"] = notLoaded("demoPageCheck");
export let demoProofItems: D["demoProofItems"] = notLoaded("demoProofItems");
export let demoProofSources: D["demoProofSources"] = notLoadedData("demoProofSources");
export let demoPrompts: D["demoPrompts"] = notLoaded("demoPrompts");
export let demoResearch: D["demoResearch"] = notLoaded("demoResearch");
export let demoSitePages: D["demoSitePages"] = notLoaded("demoSitePages");
export let demoStructures: D["demoStructures"] = notLoaded("demoStructures");
export let demoTopics: D["demoTopics"] = notLoaded("demoTopics");
export let demoWeeks: D["demoWeeks"] = notLoaded("demoWeeks");
export let homeNumbers: D["homeNumbers"] = notLoaded("homeNumbers");
export let HOME_QUARTER: D["HOME_QUARTER"] = notLoadedData("HOME_QUARTER");
export let questionVolume: D["questionVolume"] = notLoaded("questionVolume");
export let replyToNote: D["replyToNote"] = notLoaded("replyToNote");
export let scoreOwnKeywordDemo: D["scoreOwnKeywordDemo"] = notLoaded("scoreOwnKeywordDemo");
export let TERM_SENTENCE: D["TERM_SENTENCE"] = notLoadedData("TERM_SENTENCE");
export let TOPIC_OF: D["TOPIC_OF"] = notLoaded("TOPIC_OF");

// ---- lib/gtm-demo.ts (LinkedIn, Newsletter, Creatives) --------------------------------------------------------------
export let BUYER_TOPICS: G["BUYER_TOPICS"] = notLoadedData("BUYER_TOPICS");
export let COMMENTS: G["COMMENTS"] = notLoadedData("COMMENTS", []);
export let demoAnalytics: G["demoAnalytics"] = notLoaded("demoAnalytics");
export let demoBrand: G["demoBrand"] = notLoaded("demoBrand");
export let demoCopy: G["demoCopy"] = notLoaded("demoCopy");
export let demoPostText: G["demoPostText"] = notLoaded("demoPostText");
export let demoProducts: G["demoProducts"] = notLoaded("demoProducts");
export let demoTeam: G["demoTeam"] = notLoaded("demoTeam");
export let demoVoice: G["demoVoice"] = notLoaded("demoVoice");
export let demoViral: G["demoViral"] = notLoaded("demoViral");
export let growth: G["growth"] = notLoaded("growth");
export let GTM_NAMES: G["GTM_NAMES"] = notLoadedData("GTM_NAMES");
export let IDEA_CARDS: G["IDEA_CARDS"] = notLoadedData("IDEA_CARDS", []);
export let IDEAS: G["IDEAS"] = notLoadedData("IDEAS");
export let NL_IDEAS: G["NL_IDEAS"] = notLoadedData("NL_IDEAS", []);
export let nlBlocks: G["nlBlocks"] = notLoaded("nlBlocks");
export let pastIssues: G["pastIssues"] = notLoaded("pastIssues");
export let pastPosts: G["pastPosts"] = notLoaded("pastPosts");
export let SUBJECTS: G["SUBJECTS"] = notLoadedData("SUBJECTS");
export let SUGGESTED_PROFILES: G["SUGGESTED_PROFILES"] = notLoadedData("SUGGESTED_PROFILES", []);
export let watchPostsDemo: G["watchPosts"] = notLoaded("watchPosts");

// ---- lib/abm-demo.ts ------------------------------------------------------------------------------------------------
export let accountFromRec: A["accountFromRec"] = notLoaded("accountFromRec");
export let CUSTOMERS: A["CUSTOMERS"] = notLoadedData("CUSTOMERS");
export let demoAbm: A["demoAbm"] = notLoaded("demoAbm");
export let draftText: A["draftText"] = notLoaded("draftText");
export let FOUNDER_POSTS: A["FOUNDER_POSTS"] = notLoadedData("FOUNDER_POSTS");
export let NEW_SIGNALS: A["NEW_SIGNALS"] = notLoaded("NEW_SIGNALS");
export let personFromRec: A["personFromRec"] = notLoaded("personFromRec");

// ---- the rest ---------------------------------------------------------------------------------------------------------
export let demoPr: P["demoPr"] = notLoaded("demoPr");
export let demoQueries: S["demoQueries"] = notLoaded("demoQueries");
export let demoSuggestInput: S["demoSuggestInput"] = notLoaded("demoSuggestInput");
export let DEMO_BRAND: L["DEMO_BRAND"] = notLoadedData("DEMO_BRAND");
export let demoResults: R["demoResults"] = notLoaded("demoResults");

// ---- loading --------------------------------------------------------------------------------------------------------
let loaded = false;
let loading: Promise<void> | null = null;
const waiting: (() => void)[] = [];
/** True once the demo data is in (never in live). */
export const demoLoaded = () => loaded;
/** Run `fn` once the demo data is in (now, if it already is). Never runs in live. For a store whose starting state
 *  holds demo data: its module loads before the data does. */
export function whenDemoLoaded(fn: () => void) { if (loaded) fn(); else waiting.push(fn); }

/** Demo mode: load every demo module once and fill in the values above. Live: nothing. */
export function loadDemoData(): Promise<void> {
  if (isLive()) return Promise.resolve();
  loading ??= Promise.all([import("./demo"), import("./gtm-demo"), import("./abm-demo"), import("./pr-demo"), import("./gsc-demo"), import("./lp-demo"), import("./results-demo")])
    .then(([d, g, a, p, s, l, r]) => {
      demoAi = d.demoAi; demoCandidates = d.demoCandidates; demoCompetitorOnly = d.demoCompetitorOnly; demoCompetitors = d.demoCompetitors;
      demoContext = d.demoContext; demoDraft = d.demoDraft; demoFacts = d.demoFacts; demoMembers = d.demoMembers;demoOutline = d.demoOutline; demoPageCheck = d.demoPageCheck;
      demoProofItems = d.demoProofItems; demoProofSources = d.demoProofSources; demoPrompts = d.demoPrompts; demoResearch = d.demoResearch;
      demoSitePages = d.demoSitePages; demoStructures = d.demoStructures; demoTopics = d.demoTopics; demoWeeks = d.demoWeeks; homeNumbers = d.homeNumbers; HOME_QUARTER = d.HOME_QUARTER;
      questionVolume = d.questionVolume; replyToNote = d.replyToNote; scoreOwnKeywordDemo = d.scoreOwnKeywordDemo; TERM_SENTENCE = d.TERM_SENTENCE; TOPIC_OF = d.TOPIC_OF;

      BUYER_TOPICS = g.BUYER_TOPICS; COMMENTS = g.COMMENTS; demoAnalytics = g.demoAnalytics; demoBrand = g.demoBrand; demoCopy = g.demoCopy;
      demoPostText = g.demoPostText; demoProducts = g.demoProducts; demoTeam = g.demoTeam; demoViral = g.demoViral; growth = g.growth; demoVoice = g.demoVoice; GTM_NAMES = g.GTM_NAMES;
      IDEA_CARDS = g.IDEA_CARDS; IDEAS = g.IDEAS; NL_IDEAS = g.NL_IDEAS; nlBlocks = g.nlBlocks; pastIssues = g.pastIssues; pastPosts = g.pastPosts;
      SUBJECTS = g.SUBJECTS; SUGGESTED_PROFILES = g.SUGGESTED_PROFILES; watchPostsDemo = g.watchPosts;

      accountFromRec = a.accountFromRec; CUSTOMERS = a.CUSTOMERS; demoAbm = a.demoAbm; draftText = a.draftText; FOUNDER_POSTS = a.FOUNDER_POSTS;
      NEW_SIGNALS = a.NEW_SIGNALS; personFromRec = a.personFromRec;

      demoPr = p.demoPr; demoQueries = s.demoQueries; demoSuggestInput = s.demoSuggestInput; DEMO_BRAND = l.DEMO_BRAND; demoResults = r.demoResults;

      loaded = true;
      for (const fn of waiting.splice(0)) fn();
    })
    .catch((e) => { loading = null; throw e; });   // a failed page-file load can be tried again (and the stale-build reload sees it)
  return loading;
}
