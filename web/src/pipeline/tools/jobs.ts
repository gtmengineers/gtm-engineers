// What each More-tools tool is for, in its agent. The next step comes from where you are and why you ran the tool,
// never only from the kind of result: company news in Outbound is a reason to reach out (a column on your accounts), in
// PR it's a story idea. Where a result opens:
//   screen  the agent's own screen does this job; the tool opens it (with the search filled in where the screen takes it)
//   column  a look-up about one company or person you already have: one answer here, and "Run on a whole table"
//   list    a full results page, one line per item          cards   a full results page of picture cards (ads, videos)
//   table   a new Outbound table (new lists of accounts or people)        answer  one result, in the side panel
// Actions: table = open as an Outbound table · watch = the same on a weekly schedule · column = run on a whole table ·
// swipe = Save to Swipe files · keywords = Add to keyword research · go = open a screen · copy = copy the row's text.

export type Opens = "screen" | "column" | "list" | "cards" | "table" | "answer";
export type Act = { do: "table" | "watch" | "column" | "swipe" | "keywords" | "go" | "copy"; label: string; href?: string };
export type Job = {
  why: string; opens: Opens; screen?: { label: string; href: string }; next: Act | null; also: Act[]; never?: string;
  /** An Outbound column that already does this (Run on a whole table adds that column, not a copy). */
  column?: string; later?: boolean;
  /** Not listed in More tools (the sidebar screen does it); your AI can still run it by name. */
  hide?: boolean;
};

const go = (label: string, href: string): Act => ({ do: "go", label, href });
const T: Act = { do: "table", label: "Open as a table" };
const W = (label = "Watch weekly"): Act => ({ do: "watch", label });
const C = (label = "Run on a whole table"): Act => ({ do: "column", label });
const SW: Act = { do: "swipe", label: "Save to Swipe files" };
const KW: Act = { do: "keywords", label: "Add to keyword research" };
const CP = (label = "Copy"): Act => ({ do: "copy", label });
const MAKE_AD = go("Make an ad like it", "/creatives/ads");
const OWN_POST = go("Turn into our own post", "/social/write");
const BRIEF = go("Write a brief", "/tools/serp?q={keyword}");
const STORY = go("Draft a comment for a journalist", "/pr/story-ideas?story={title}&url={url}&outlet={by}");
const PODCAST = go("Pitch the show", "/pr/podcasts?q={title}");
const LINKS = go("Add to a link pitch", "/pr/guest-posts");

export const JOBS: Record<string, Job> = {
  // ---- Outbound: reach the right accounts and people, with a reason to reach out now -----------------------------------
  "companies-search": { why: "Build a list of accounts that fit", opens: "screen", hide: true, screen: { label: "Find companies", href: "/outbound/find/companies?q={q}" }, next: null, also: [] },
  "companies-similar": { why: "More accounts like a customer you won", opens: "table", next: T, also: [W("Watch for new lookalikes")], never: "Find people before scoring fit" },
  "companies-enrich": { why: "Fill in one company you already have", opens: "column", next: C(), also: [], column: "company" },
  "companies-tech-stack": { why: "Does this account use a tool you replace or plug into?", opens: "column", next: C(), also: [CP("Copy for the first line")] },
  "companies-tech-stack-users": { why: "Every company on a tool you replace or integrate with", opens: "table", next: T, also: [W("Watch for new users")] },
  "companies-funding": { why: "Why now: did they just raise?", opens: "column", next: C(), also: [CP("Copy for the first line")], never: "Find the journalist (PR's job)" },
  "companies-headcount-trend": { why: "Are they growing the team you sell to?", opens: "column", next: C(), also: [] },
  "companies-jobs": { why: "Why now: an open role that shows the need", opens: "column", next: C(), also: [CP("Copy for the first line")] },
  "companies-jobs-search": { why: "Find companies hiring for a role that shows the need", opens: "table", next: T, also: [W("Watch for new postings")] },
  "companies-buying-intents": { why: "Which tools a company is hiring people to use", opens: "column", next: C(), also: [] },
  "companies-news": { why: "Why now: something just happened at an account", opens: "column", next: C(), also: [CP("Copy for the first line")], never: "Find the journalist (PR's job)" },
  "companies-founders": { why: "Who to write to at a startup", opens: "column", next: C(), also: [T] },
  "companies-products": { why: "What they sell, to judge fit and write the first line", opens: "column", next: C(), also: [] },
  "companies-connections": { why: "Who their customers, partners and investors are", opens: "table", next: T, also: [] },
  "companies-acquisitions": { why: "Why now: they just bought a company", opens: "column", next: C(), also: [] },
  "companies-identify-ip": { why: "Who is the visitor behind an IP", opens: "answer", next: T, also: [go("Turn on visitor look-up", "/outbound/abm")] },
  "companies-website-evolution": { why: "Why now: they launched or removed pages", opens: "column", next: C(), also: [] },
  "companies-linkedin-find": { why: "Fill in a missing LinkedIn page", opens: "column", next: C(), also: [] },
  "companies-domain-find": { why: "Fill in a missing website", opens: "column", next: C(), also: [], column: "domain" },
  "companies-email-pattern": { why: "How emails are written at a company", opens: "answer", next: CP("Copy the pattern"), also: [] },
  "companies-emails-list": { why: "Every email on a company's site", opens: "table", next: T, also: [], never: "Send before the emails are checked" },
  "companies-businesses-search": { why: "Local businesses as accounts", opens: "table", next: T, also: [W()] },
  "google-serp-maps": { why: "Local businesses on Google Maps", opens: "table", next: T, also: [W("Watch for new places")] },
  "people-search": { why: "A list of people by role and company", opens: "screen", hide: true, screen: { label: "Find people", href: "/outbound/find/people?q={q}" }, next: null, also: [] },
  "people-enrich": { why: "Fill in one person you have", opens: "column", next: C(), also: [] },
  "linkedin-user-profile": { why: "Read one person before writing to them", opens: "answer", next: T, also: [] },
  "people-email-find": { why: "A work email", opens: "column", next: C("Add the Work email column"), also: [], column: "work_email" },
  "people-email-verify": { why: "Is this email safe to send to?", opens: "column", next: C("Add the Verify email column"), also: [], column: "verify_email" },
  "people-phone-find": { why: "A direct or mobile number", opens: "column", next: C("Add the Mobile phone column"), also: [], column: "phone" },
  "people-signals": { why: "Why now: a champion changed jobs", opens: "column", next: C("Add the Job change column"), also: [], column: "job_change" },
  "people-profile-url": { why: "Fill in a missing LinkedIn link", opens: "column", next: C("Add the LinkedIn URL column"), also: [], column: "linkedin" },
  "linkedin-profile-from-email": { why: "LinkedIn from an email you have", opens: "column", next: C("Add the LinkedIn URL column"), also: [], column: "linkedin" },
  "people-personality-analyze": { why: "How to write to this person", opens: "column", next: C(), also: [] },
  "hackernews-jobs-hiring": { why: "Startups hiring for a role (Hacker News)", opens: "table", next: T, also: [W("Watch monthly")] },

  // ---- Search & AI: get found in Google and in AI answers ------------------------------------------------------------------
  "google-serp-organic": { why: "Who ranks for a keyword, and why", opens: "screen", hide: true, screen: { label: "SERP analyzer", href: "/tools/serp?q={q}" }, next: null, also: [] },
  "google-keywords-volume": { why: "SV, KD and CPC for keywords you have", opens: "list", next: KW, also: [BRIEF] },
  "google-keywords-ideas": { why: "New keywords around a topic", opens: "screen", hide: true, screen: { label: "Keyword research", href: "/tools/keywords?q={q}" }, next: null, also: [] },
  "google-keywords-trends": { why: "Is interest rising or seasonal?", opens: "answer", next: KW, also: [] },
  "google-serp-autocomplete": { why: "What people type after a phrase", opens: "list", next: KW, also: [BRIEF] },
  "google-domain-overview": { why: "How big a competitor is in search", opens: "answer", next: go("Add as a competitor", "/competitors?add={site}"), also: [] },
  "google-domain-ranked-keywords": { why: "The keywords a competitor ranks for", opens: "list", next: KW, also: [BRIEF] },
  "google-domain-competitors": { why: "Who you really compete with in Google", opens: "list", next: go("Add as a competitor", "/competitors?add={site}"), also: [], never: "Find people at them (Outbound's job)" },
  "google-domain-paid-keywords": { why: "What a competitor pays to show for", opens: "list", next: KW, also: [] },
  "web-backlinks-summary": { why: "How strong a site's links are", opens: "answer", next: null, also: [] },
  "web-backlinks-list": { why: "Where a competitor gets links", opens: "list", next: LINKS, also: [] },
  "web-linking-domains-list": { why: "Sites that link to a competitor", opens: "list", next: LINKS, also: [] },
  "web-backlinks-intersect": { why: "Sites that link to your competitors but not you", opens: "list", next: LINKS, also: [] },
  "web-anchors-list": { why: "The words sites use when linking", opens: "list", next: null, also: [], later: true },
  "web-url-metrics": { why: "Authority of a URL", opens: "answer", next: null, also: [] },
  "web-site-top-pages": { why: "A site's strongest pages", opens: "list", next: go("Write a better page", "/tools/serp"), also: [] },
  "web-page-audit": { why: "What's wrong on one page", opens: "answer", next: go("Fix it in Content audit", "/audit"), also: [] },
  "web-map": { why: "Every page on a site", opens: "list", next: go("Audit these pages", "/audit"), also: [] },
  "web-extract": { why: "Read a page as text", opens: "answer", next: CP("Copy as a source"), also: [] },
  "web-screenshot": { why: "See a page as it looks", opens: "answer", next: null, also: [] },
  "google-serp-ai-overview": { why: "Does Google's AI answer cite you? Read the answer, the brands it names and its sources", opens: "list", next: go("Write a page to get cited", "/tools/serp?q={q}"), also: [go("Track it in AI visibility", "/ai/prompts")] },
  "google-serp-ai-mode": { why: "Google AI Mode's answer, the brands it names and its sources", opens: "list", next: go("Write a page to get cited", "/tools/serp?q={q}"), also: [go("Track it in AI visibility", "/ai/prompts")] },
  "ai-search-chatgpt-scrape": { why: "ChatGPT's answer: the brands it names and the sources it cites", opens: "list", next: go("Write a page to get cited", "/tools/serp?q={q}"), also: [go("Track it in AI visibility", "/ai/prompts")] },
  "ai-search-perplexity-answer": { why: "Perplexity's answer: the brands it names and the sources it cites", opens: "list", next: go("Write a page to get cited", "/tools/serp?q={q}"), also: [go("Track it in AI visibility", "/ai/prompts")] },
  "ai-search-gemini-answer": { why: "Gemini's answer: the brands it names and the sources it cites", opens: "list", next: go("Write a page to get cited", "/tools/serp?q={q}"), also: [go("Track it in AI visibility", "/ai/prompts")] },
  "ai-search-mentions-summary": { why: "How often AI answers name a brand", opens: "answer", next: go("Track it in AI visibility", "/ai/prompts"), also: [] },
  "ai-search-mentions-top-brands": { why: "Which brands AI recommends for a topic", opens: "list", next: go("Add as a competitor", "/competitors?add={site}"), also: [] },
  "ai-search-mentions-top-pages": { why: "Which pages AI answers cite", opens: "list", next: go("Write a page to beat it", "/tools/serp"), also: [LINKS] },
  "ai-search-keywords-volume": { why: "How often a question is asked in AI tools", opens: "list", next: KW, also: [] },
  "google-serp-local": { why: "Who shows in the local pack", opens: "list", next: null, also: [], later: true },
  "google-serp-videos": { why: "Which videos rank for a keyword", opens: "cards", next: SW, also: [] },
  "youtube-search-suggestions": { why: "What people search on YouTube", opens: "list", next: KW, also: [] },

  // ---- Creatives: make ads and videos that work -----------------------------------------------------------------------------
  "meta-ads-library-search": { why: "Ads others run on a theme", opens: "cards", next: SW, also: [MAKE_AD], never: "A text table of ads" },
  "meta-ads-library-advertiser": { why: "Every ad one competitor runs on Meta", opens: "cards", next: SW, also: [MAKE_AD, go("Watch in Competitors", "/watch?add={site}")] },
  "linkedin-search-ads": { why: "A competitor's LinkedIn ads", opens: "cards", next: SW, also: [MAKE_AD, go("Watch in Competitors", "/watch?add={site}")] },
  "linkedin-ad-detail": { why: "One LinkedIn ad in full", opens: "answer", next: SW, also: [MAKE_AD] },
  "google-ads-transparency": { why: "A competitor's Google ads", opens: "cards", next: SW, also: [go("Watch in Competitors", "/watch?add={site}")] },
  "google-domain-ad-history": { why: "How long a competitor kept each ad (long means it works)", opens: "cards", next: SW, also: [MAKE_AD] },
  "tiktok-search-videos": { why: "Short videos on your topic, for hooks", opens: "cards", next: SW, also: [go("Make a presenter video", "/creatives/presenter")] },
  "tiktok-trends-hashtags": { why: "What's trending on TikTok now", opens: "list", next: null, also: [], later: true },
  "tiktok-trends-searches": { why: "What people search on TikTok now", opens: "list", next: null, also: [], later: true },
  "tiktok-video-captions": { why: "A video's words, to study the hook", opens: "answer", next: CP("Copy the words"), also: [go("Write a script like it", "/creatives/presenter")] },
  "tiktok-video-comments": { why: "What viewers say about a video", opens: "list", next: CP("Copy their words"), also: [], never: "A people table (viewers aren't B2B buyers)" },
  "instagram-search-reels": { why: "Reels on your topic", opens: "cards", next: SW, also: [] },
  "instagram-user-reels": { why: "One account's reels", opens: "cards", next: SW, also: [] },
  "youtube-search-videos": { why: "YouTube videos on your topic", opens: "cards", next: SW, also: [] },
  "youtube-search-shorts": { why: "YouTube Shorts on your topic", opens: "cards", next: SW, also: [] },
  "youtube-video-comments": { why: "What viewers ask under a video", opens: "list", next: CP("Copy their words"), also: [OWN_POST], never: "A people table" },
  "ugc-clips-search": { why: "Clips you can license for ads", opens: "cards", next: SW, also: [] },
  "creators-search": { why: "Creators who could talk about you", opens: "list", next: SW, also: [] },
  "creators-profile": { why: "One creator's reach and contact", opens: "answer", next: CP("Copy the contact"), also: [] },
  "companies-brand-assets": { why: "A brand's logo and colors", opens: "answer", next: go("Use for your Brand", "/creatives/brand"), also: [] },
  "companies-brand-fonts": { why: "A brand's fonts", opens: "answer", next: go("Use for your Brand", "/creatives/brand"), also: [] },
  "companies-brand-styleguide": { why: "A site's design system", opens: "answer", next: go("Use for your Brand", "/creatives/brand"), also: [] },
  "web-search-images": { why: "Images on the web", opens: "cards", next: SW, also: [], never: "Use in ads (rights unknown)" },

  // ---- LinkedIn and social: post well and start conversations --------------------------------------------------------------
  "linkedin-search-posts": { why: "Posts on your topic, to learn what works or join in", opens: "list", next: go("Draft a comment", "/social/engage"), also: [OWN_POST, T] },
  "linkedin-user-posts": { why: "What one person posts: a prospect, or a voice you admire", opens: "list", next: null, also: [T, OWN_POST, W("Watch their new posts")] },
  "linkedin-company-posts": { why: "What a competitor or account posts", opens: "list", next: T, also: [OWN_POST, W("Watch their new posts")] },
  "linkedin-post-engagement": { why: "Everyone who reacted or commented on a post", opens: "table", next: T, also: [W("Watch for new engagers")] },
  "linkedin-post-comments": { why: "Only the commenters on a post", opens: "table", next: T, also: [] },
  "x-search-posts": { why: "Posts on X on your topic", opens: "list", next: go("Draft a reply", "/social/engage"), also: [OWN_POST] },
  "x-user-posts": { why: "One account's X posts", opens: "list", next: OWN_POST, also: [] },
  "x-trending-topics": { why: "What's trending on X", opens: "list", next: null, also: [], later: true },
  "reddit-search-posts": { why: "Threads where buyers describe the problem", opens: "list", next: CP("Copy their words"), also: [], never: "A people table (Reddit users are anonymous)" },
  "reddit-subreddit-posts": { why: "What a community is talking about", opens: "list", next: CP("Copy their words"), also: [] },
  "hackernews-search-stories": { why: "What builders say about a topic", opens: "list", next: CP("Copy their words"), also: [OWN_POST] },
  "producthunt-launches-today": { why: "New products launching today", opens: "list", next: T, also: [] },
  "medium-posts-list": { why: "Posts by a tag or author on Medium", opens: "list", next: OWN_POST, also: [] },
  "substack-publication-posts": { why: "A newsletter's latest posts", opens: "list", next: OWN_POST, also: [go("Pitch a guest post", "/pr/guest-posts")] },
  "youtube-trending-videos": { why: "Trending on YouTube", opens: "cards", next: null, also: [], later: true },

  // ---- PR & Media: get covered ---------------------------------------------------------------------------------------------
  "web-search-news": { why: "News on your topic, to comment on", opens: "list", next: STORY, also: [] },
  "google-serp-news": { why: "Google News on your topic", opens: "list", next: STORY, also: [] },
  "companies-news-feed": { why: "News across all companies, today", opens: "list", next: STORY, also: [] },
  "research-papers-search": { why: "Studies to cite in your content and pitches", opens: "list", next: CP("Copy the citation"), also: [] },
  "web-search-publications": { why: "Reports and research", opens: "list", next: CP("Copy the citation"), also: [] },
  "web-search-podcasts": { why: "Episodes where hosts discussed your topic", opens: "list", next: PODCAST, also: [] },
  "spotify-search": { why: "Podcasts on Spotify", opens: "list", next: PODCAST, also: [] },
  "spotify-podcast-episodes": { why: "A show's recent episodes, before pitching", opens: "list", next: PODCAST, also: [] },
  "web-answer": { why: "A quick answer with sources", opens: "answer", next: CP("Copy with sources"), also: [] },
  "glassdoor-company-reviews": { why: "What employees say about a company", opens: "list", next: CP("Copy the themes"), also: [] },
  "web-feed-read": { why: "Any RSS feed", opens: "list", next: STORY, also: [] },
  "web-search": { why: "Search the web", opens: "list", next: null, also: [] },
};

/** Tools taken out: no job for a B2B customer, or the same as another (Google Scholar = Academic papers). */
// companies-website-evolution: the provider's endpoint answers 404 (live test, 20 Nov); back when it works again.
export const DROPPED = new Set(["jobs-salary-benchmark", "companies-investors-search", "google-serp-patents", "google-serp-scholar", "companies-website-evolution",
  // Not needed: Product Hunt launches and Openmart business search (Google Maps covers local businesses).
  "producthunt-launches-today", "companies-businesses-search"]);

/** A screen address with the run's words filled in: {q} = the main input, {key} = that input or row value. */
export function fill(href: string, vals: Record<string, unknown>) {
  return href.replace(/\{(\w+)\}/g, (_, k) => encodeURIComponent(String(vals[k] ?? "")).replace(/%20/g, "+")).replace(/[?&]\w+=(?=&|$)/g, "").replace(/\?$/, "");
}
