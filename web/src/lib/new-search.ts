/** New Search (and the new-look first-run setup at /agent/start) is on unless the workspace switched it off. Live used
 *  to start off, which sent every new company to the old /start setup. The new look is the product now, demo and live alike. */
export function newSearchOn(s: { newSearch?: boolean }): boolean {
  return s.newSearch ?? true;
}

/** Old Search addresses with a home in the new Search: emails, notifications and old links land there when
 *  New Search is on. `?full=1` (the new UI's named links to the old screens) keeps the old page. Kept as they are,
 *  because the new UI has no equivalent: /topical-map, /competitors/<site> and /competitors/research, /ai/<tab> other
 *  than the overview, /tools/*, /keywords, /repurpose (the list), /search/settings. /search and /content/<id> redirect
 *  in their own pages. */
const OLD_TO_NEW: [RegExp, string][] = [
  [/^\/recommendations\/?$/, "ideas"],
  [/^\/content\/?$/, "plan"],
  [/^\/rankings\/?$/, "rankings"],
  [/^\/ai(\/overview)?\/?$/, "ai"],
  [/^\/audit\/?$/, "ideas"],
  [/^\/competitors\/?$/, "competitors"],
  [/^\/search\/connections\/?$/, "setup"],
];
export function newSearchTarget(path: string, search: string): string | null {
  if (/(^|[?&])full=1(&|$)/.test(search)) return null;
  const hit = OLD_TO_NEW.find(([re]) => re.test(path));
  return hit ? `/agent/search?open=${hit[1]}` : null;
}

/** Every other old-app address opens the same job in the new app. The new app never links to the old one; these are emails, alerts, to-do links from
 *  server code and bookmarks. Kept: the share/price links, /admin and /outbound/operator (already new), /swipe for the
 *  Chrome Web Store reviewer (the shell skips it for them). First match wins, so the exact pages come before each
 *  section's catch-all. */
const A = (agent: string, open?: string) => `/agent/${agent}${open ? `?open=${open}` : ""}`;
const SECTION: [RegExp, string][] = [
  [/^\/(settings|skills)\/(your-ai|ai)(\/|$)/, "/agent?settings=ai"],
  [/^\/settings\/developers(\/|$)/, "/agent?settings=developers"],
  [/^\/settings\/(team|members)(\/|$)/, "/agent?settings=team"],
  [/^\/settings\/(billing|credits|wallet)(\/|$)/, "/agent?settings=providers"],
  [/^\/(settings|skills)(\/|$)/, "/agent?settings=account"],
  [/^\/company\/brain(\/|$)/, "/agent?open=company:brain"],
  [/^\/company\/brand(\/|$)/, "/agent?open=company:brand"],
  [/^\/company\/icp(\/|$)/, "/agent?open=company:icps"],
  [/^\/company\/products(\/|$)/, "/agent?settings=products"],
  [/^\/company(\/|$)/, "/agent?open=company:brain"],
  [/^\/connections(\/|$)/, "/agent?open=flows:connections"],
  // Competitor research is the whole company's, not one agent's: Company › Competitors.
  [/^\/competitors\/(compare|research)(\/|$)/, "/agent?open=company:competitors"],
  [/^\/(watch)(\/|$)/, "/agent?open=company:competitors"],
  // ABM
  [/^\/abm\/command(\/|$)/, A("abm", "accounts:views")],
  [/^\/abm\/accounts(\/|$)/, A("abm", "accounts")],
  [/^\/abm\/handoffs(\/|$)/, A("abm", "accounts:handoffs")],
  [/^\/abm\/(ads)(\/|$)/, A("abm", "ads")],
  [/^\/abm\/creatives(\/|$)/, A("abm", "admaker")],
  [/^\/abm\/changes(\/|$)/, A("abm", "changes")],
  [/^\/abm\/list(\/|$)/, A("abm", "candidates")],
  [/^\/(abm\/pages|pages)\/new(\/|$)/, A("abm", "lp-pick")],
  [/^\/(abm\/pages|pages|outbound\/pages)(\/|$)/, A("abm", "lp-list")],
  [/^\/abm\/people(\/|$)/, A("abm", "people")],
  [/^\/abm\/plan(\/|$)/, A("abm", "plan")],
  [/^\/abm\/plays(\/|$)/, A("abm", "plays")],
  [/^\/abm\/results(\/|$)/, A("abm", "results")],
  [/^\/abm\/weekly(\/|$)/, A("abm", "monday")],
  [/^\/outbound\/ads(\/|$)/, A("abm", "ads")],
  // Outbound
  [/^\/outbound\/operator(\/|$)/, ""],
  [/^\/outbound\/abm(\/|$)/, A("abm")],
  [/^\/outbound\/(accounts|people)(\/|$)/, A("outbound", "records")],
  [/^\/outbound\/(agents|saved)(\/|$)/, A("outbound", "saved")],
  [/^\/outbound\/(find|search)(\/|$)/, A("outbound", "find")],
  [/^\/outbound\/icps(\/|$)/, A("outbound", "icps")],
  [/^\/outbound\/(inbox|replies)(\/|$)/, A("outbound", "replies")],
  [/^\/outbound\/plan(\/|$)/, A("outbound", "plan")],
  [/^\/outbound\/plays(\/|$)/, A("outbound", "plays")],
  [/^\/outbound\/results(\/|$)/, A("outbound", "results")],
  [/^\/outbound\/review(\/|$)/, A("outbound", "drafts")],
  [/^\/outbound\/sending(\/|$)/, A("outbound", "sending")],
  [/^\/outbound\/(tables|recipes|trash)(\/|$)/, A("outbound", "lists")],
  [/^\/outbound\/tools(\/|$)/, A("outbound", "flows:tools")],
  [/^\/outbound(\/|$)/, A("outbound")],
  [/^\/abm(\/|$)/, A("abm")],
  // LinkedIn (was Social)
  [/^\/social\/analytics(\/|$)/, A("linkedin", "results")],
  [/^\/social\/(drafts|posts|schedule)(\/|$)/, A("linkedin", "week")],
  [/^\/social\/engage(\/|$)/, A("linkedin", "comments")],
  [/^\/social\/infographics(\/|$)/, A("creatives", "infographic")],
  [/^\/social\/people(\/|$)/, A("linkedin", "people")],
  [/^\/social\/tools(\/|$)/, A("linkedin", "flows:tools")],
  [/^\/social\/viral(\/|$)/, A("linkedin", "trending")],
  [/^\/social\/write\/from(\/|$)/, A("linkedin", "talk")],
  [/^\/social\/write(\/|$)/, A("linkedin", "post")],
  [/^\/social(\/|$)/, A("linkedin")],
  // Newsletter
  [/^\/newsletter\/audience(\/|$)/, A("newsletter", "subscribers")],
  [/^\/newsletter\/issues(\/|$)/, A("newsletter", "issues")],
  [/^\/newsletter\/new(\/|$)/, A("newsletter", "plan")],
  [/^\/newsletter\/reports(\/|$)/, A("newsletter", "report")],
  [/^\/newsletter(\/|$)/, A("newsletter")],
  // Creatives
  [/^\/creatives\/ad-library(\/|$)/, A("creatives", "adlib")],
  [/^\/creatives\/(ads|make|photoshoot|sets)(\/|$)/, A("creatives", "make")],
  [/^\/creatives\/library(\/|$)/, A("creatives", "approved")],
  [/^\/creatives\/presenter(\/|$)/, A("creatives", "presenter")],
  [/^\/creatives\/video(\/|$)/, A("creatives", "editor")],
  [/^\/creatives\/webinars(\/|$)/, A("creatives", "webinar")],
  [/^\/creatives\/brand(\/|$)/, "/agent?open=company:brand"],
  [/^\/creatives\/products(\/|$)/, "/agent?settings=products"],
  [/^\/creatives\/tools(\/|$)/, A("creatives", "flows:tools")],
  [/^\/(pr\/inspiration|swipe)(\/|$)/, A("creatives", "swipe")],
  [/^\/creatives(\/|$)/, A("creatives")],
  // PR
  [/^\/pr\/(angles|story-ideas)(\/|$)/, A("pr", "ideas")],
  [/^\/pr\/coverage(\/|$)/, A("pr", "coverage")],
  [/^\/pr\/guest-posts(\/|$)/, A("pr", "guest")],
  [/^\/pr\/journalists(\/|$)/, A("pr", "journalists")],
  [/^\/pr\/(listings|reviews-lists)(\/|$)/, A("pr", "reviews")],
  [/^\/pr\/pitches(\/|$)/, A("pr", "pitches")],
  [/^\/pr\/podcasts(\/|$)/, A("pr", "podcasts")],
  [/^\/pr\/tools(\/|$)/, A("pr", "flows:tools")],
  [/^\/pr(\/|$)/, A("pr")],
  // Ads
  [/^\/ads\/keywords(\/|$)/, A("ads", "planner")],
  [/^\/ads(\/|$)/, A("ads", "campaigns")],
  // Search
  [/^\/(keywords|tools\/keywords)(\/|$)/, A("search", "flows:tools")],
  [/^\/tools\/serp(\/|$)/, A("search", "flows:tools")],
  [/^\/tools\/rank-tracker(\/|$)/, A("search", "tracked")],
  [/^\/tools\/ai-readiness(\/|$)/, A("search", "aisite")],
  [/^\/tools\/audit(\/|$)/, A("search", "content-audit")],
  [/^\/tools(\/|$)/, A("search", "flows:tools")],
  [/^\/topical-map(\/|$)/, A("search", "topical-map")],
  [/^\/rankings\/keywords(\/|$)/, A("search", "rankings-detail")],
  [/^\/repurpose(\/|$)/, A("search", "repurpose")],
  [/^\/ai\/prompts(\/|$)/, A("search", "prompts")],
  [/^\/ai\/(sources|competitors|fanout|volatility)\/?$/, ""],
  [/^\/competitors\/[^/]+/, "/agent?open=company:competitors"],
  [/^\/(search|content|rankings|ai|audit|competitors|recommendations|topic)(\/|$)/, A("search")],
  // Whole team
  [/^\/board(\/|$)/, "/agent?open=board"],
  [/^\/activity(\/|$)/, "/agent?open=activity"],
  [/^\/results(\/|$)/, "/agent?open=results"],
  [/^\/all(\/|$)/, "/agent?open=flows:tools"],
  [/^\/cmo(\/|$)/, "/agent/chief"],
  [/^\/home(\/|$)/, "/agent"],
];
export function newAppTarget(path: string, search: string, review = false): string | null {
  const s = newSearchTarget(path, search); if (s) return s;
  if (review && /^\/swipe(\/|$)/.test(path)) return null;
  // The Chrome extension's save hands over the ad in the query: never redirected (it lost the ad before, 14 Dec).
  if (/^\/swipe\/save(\/|$)/.test(path)) return null;
  // Landing pages are the frame's own panels now, each page and tab with its own link.
  const lp = path.match(/^\/(?:abm\/)?pages(?:\/(new|ebooks|[\w-]+))?(?:\/(companies|preview|compare|ads|results))?\/?$/);
  const eb = path.match(/^\/pages\/ebooks\/([\w-]{3,60})\/?$/); if (eb) return `/agent?open=${encodeURIComponent(`ebook:${eb[1]}`)}`;
  if (lp) return lp[1] === "ebooks" ? null : `/agent?open=${encodeURIComponent(lp[1] ? `landing:${lp[1]}${lp[2] ? `:${lp[2]}` : ""}` : "landing")}`;
  const ai = path.match(/^\/ai\/(sources|competitors|fanout|volatility)\/?$/); if (ai) return A("search", `ai:${ai[1]}`);
  const hit = SECTION.find(([re]) => re.test(path));
  return hit && hit[1] ? hit[1] : null;
}
