// The things the SEO + AEO flow works on.

export type SellerType = "product" | "agency" | "local";

export type Context = {
  site: string;
  company: string;
  /** What the company does, in one line (from the site read). */
  pitch?: string;
  offerings: string[];
  buyers: string;
  country: string;
  /** The country is only our guess (the site gave no sign): shown as one until the person confirms or changes it. */
  countryGuessed?: boolean;
  language: string;
  /** Other countries the company sells in; competitor research covers these too (main market first). */
  /** The company's LinkedIn page, when the lookup from the website can't find it. */
  linkedinPage?: string;
  markets?: string[];
  /** The one market competitor research reads. Unset = United States. */
  competitorMarket?: string;
  sellerType: SellerType;
  voice: string;
  productFacts: string[];
  /** Brand Kit tone choices and a page to write like. */
  tones?: string[]; voiceSample?: string;
};

export type ProofKind = "file" | "drive" | "notion" | "dropbox" | "youtube" | "loom" | "url" | "text";
export type ProofSource = { id: string; kind: ProofKind; label: string; status: "reading" | "read" | "error"; error?: string };
export type ProofItem = { id: string; sourceId: string; fact: string; type: "number" | "case study" | "quote" | "video" | "chart"; date: string; topics: string[] };

export type Competitor = { domain: string; why: string; on: boolean; mine?: boolean; /** When it was last read (Read them now). */ readAt?: string; /** Being read after you added it: when it started, or that it failed. */ reading?: { at: number; failed?: boolean } };
export type Prompt = { id: string; text: string; source?: string; /** Added after the last check: answered from the next one, not before (QA2). */ waiting?: boolean };

export type Section = "quick" | "new" | "later" | "notfor" | "strong";
export type Topic = { id: string; name: string; offering: string; why: string; on: boolean; mine?: boolean };
export type Gap = "missing" | "weak" | "untapped" | "strong";
export type Action = "new" | "improve" | "merge";

/** A proposed page (one main keyword and its cluster), before and after approval. */
export type Candidate = {
  id: string;
  keyword: string;
  related: string[];
  volume: number;
  tp: number;
  kd: number;
  bp: 0 | 1 | 2 | 3;
  bpWhy: string;
  contentType: string;
  level: 1 | 2 | 3 | 4 | 5;
  action: Action;
  url?: string;
  position?: number;
  /**: the site's own page on this topic (a service or product page). A new article links to it; it never
   *  replaces it. */
  linksTo?: string;
  /**: the person confirmed this rewrite replaces their live article at `url` (only articles can be rewritten). */
  replaceOk?: boolean;
  /** Live: Search Console impressions over 3 months for this page's searches, when the site has them. */
  impressions?: number;
  aiOverview: boolean;
  why: string;
  section: Section;
  notForReason?: string;
  /** Where it was before you marked it not relevant, to put it back. */
  was?: Section;
  ticked: boolean;
  mine?: boolean;
  topic?: string;
  /** Google position per site for this search (null = not in the top 100). Key "you" = this site. */
  ranks?: Record<string, number | null>;
  gap?: Gap;
  /** Where the searcher is: ready to buy, comparing options, or learning. Ideas rank by it first. */
  stage?: Stage;
  /** Searches a month per market, when the plan covered more than one country. */
  volumes?: Record<string, number>;
};
export type Stage = "buy" | "compare" | "learn";

export type PageState =
  | "proposed" | "queued" | "researching" | "writing" | "review" | "changes" | "approved"
  | "pr" | "published" | "paused" | "waiting_claude" | "stopped";

export type SerpRow = { mine?: boolean; pos: number; url: string; title: string; /** Site strength 0–100 and sites linking to it; null until fetched ("–"). */ authority: number | null; refDomains: number | null; words: number; headings: number; faq: boolean; updated: string; readable: boolean; excluded?: boolean; /** Live: this page's own Content Score, measured from its text. */ score?: number };
export type Research = {
  serp: SerpRow[];
  wordRange: [number, number];
  headings: { h: string; share: number }[];
  terms: { term: string; min: number; max: number }[];
  questions: string[];
  entities: string[];
  contentType: string;
  aiOverview: { present: boolean; text: string; cited: string[] };
  aiAnswers: { engine: string; says: string; cited: string[] }[];
  /** The terms went through the one check on the customer's own AI (quality.ts vetTerms). */
  vetted?: boolean;
  /** The keyword can mean two things: its short form, what the top results mean by it, and the meanings
   *  to pick from (`fits` = found in the company's own words). */
  meaning?: { term: string; top: string; options: { label: string; fits: boolean; results: number }[] };
};

export type OutlineSection = { h: string; orig?: string; added?: boolean; tag: "everyone" | "gap" | "ours" | "needs"; note?: string; question: string; proofId?: string; terms: string[]; block: "definition" | "steps" | "table" | "faq" | "paragraph" };
export type Outline = {
  angle: string;
  angles: string[];
  titles: string[];
  title: string;
  meta: string;
  sections: OutlineSection[];
  linksOut: { url: string; anchor: string; placed?: boolean }[];
  linksIn: { url: string; sentence: string; accepted: boolean | null }[];
  schema: string;
  target: number;
};

export type Block = { id: string; kind: "h1" | "h2" | "p" | "list" | "table" | "faq" | "video" | "image"; text: string; changed?: boolean; source?: string;
  /** An image block's picture: uploaded or made in the brand's look; key in company storage, alt text, file slug, caption. */
  img?: { key: string; alt: string; file: string; caption?: string; by: "upload" | "made" | "library" } };
export type Flag = { id: string; level: "red" | "amber"; blockId: string; kind: string; text: string; fix: string; state: "open" | "fixed" | "dismissed"; reason?: string; auto?: boolean; was?: string };
export type Version = { v: number; at: string; blocks: Block[]; by: "claude" | "you"; /** Ids of the Company › Knowledge facts this draft used. */ facts?: string[] };

export type NoteStatus = "draft" | "sent" | "changed" | "differently" | "declined" | "needs" | "ok" | "nochange";
export type Note = { id: string; n: number; round: number; blockId?: string; quote?: string; text: string; status: NoteStatus; reply?: string; ruleOffered?: boolean };


export type PublishInfo = { kind: "github" | "webflow" | "wordpress" | "export"; downloaded?: boolean; /** Download picked on purpose although the site is connected. */ chose?: boolean; checking?: string; checkError?: string; prUrl?: string; prOpenedAt?: number; liveUrl?: string; publishedAt?: string;
  /** Live: when a publish started; the Webflow item; the file path in the repo; the address we expect it at. */
  publishing?: number; itemId?: string; slug?: string; path?: string; liveGuess?: string;
  /** WordPress: the draft post's edit screen (they publish it there). */
  editUrl?: string;
  /** GitHub: the pull request's number and repository; when we saw it merged; closed without merging; the
   *  live checks run on their own after the merge (count, last one). */
  prNumber?: number; prRepo?: string; merged?: number; prClosed?: boolean; afterMergeChecks?: number; afterMergeAt?: number };
export type WeekResult = { week: string; position: number | null; clicks: number; impressions: number };
export type AiResult = { promptId: string; engine: string; cited: number; who: string };

export type Page = Candidate & {
  state: PageState;
  /** A job started from the chat is writing it: the engine leaves it alone until the draft lands. */
  byJob?: { id: string; at: number; was: string; rewrite?: boolean; about?: string };
  /** Its address, when it isn't its keyword's (a second page on the same keyword never replaces the first). */
  slug?: string;
  order: number;
  due: string;
  research?: Research;
  outline?: Outline;
  versions: Version[];
  flags: Flag[];
  notes: Note[];
  round: number;
  publish?: PublishInfo;
  results?: { weeks: WeekResult[]; ai: AiResult[] };
  proofIds: string[];
  askProof: "no" | "waiting" | "answered" | "skipped";
  reviewer?: string;
  /** "Ask a teammate": who was asked to approve the outline or the draft, when the email went (Remind
   *  sends it again, once an hour), and why it didn't go out. Cleared when the step is approved. */
  ask?: { what: "outline" | "draft"; email: string; sentAt: string; by?: string; invited?: boolean; error?: string; sending?: boolean };
  /** A keyword that can mean two things: the meaning picked ("go-to-market", not "Google Tag Manager"). */
  meaning?: { term: string; label: string; not: string[] };
  /** The search the brief ran for instead of the keyword, after a meaning was picked ("how go-to-market works"). */
  searchAs?: string;
  log: { at: string; text: string }[];
  /** Why the last start didn't go (Board shows "Can't start: …" until it's started again). */
  startError?: string;
  refresh?: boolean;
  doneAt?: number;
  /** Added to the plan automatically (new competitor rankings); the person can remove it. */
  auto?: boolean;
  checkAttempts?: number;
  /** When the current automatic step started (demo timing). */
  t?: number;
  /** You pressed Start, or picked a day to start on. */
  go?: boolean; startOn?: string;
  /** Checkpoint "approve the outline before Claude writes": set once you approve it. */
  briefOk?: boolean;
  /** Which data tools the brief took and what each cost (SPEC decision 1): named on screen, with the
   *  one that refused and the backup that answered. Where we buy the data is never in here. */
  sources?: PlanSources;
  /** Content Editor: folder, content type, writing mode ("you" = an empty draft from the outline), notes for Claude. */
  folder?: string; template?: string; selfWrite?: boolean; instructions?: string; /** They chose to rewrite this page although it isn't an article (a pricing or product page). */ rewriteOk?: boolean; sourceUrls?: string[]; done?: boolean;
  /** Where this page should rank, when it differs from the workspace default (New content: country and language). */
  market?: { country: string; language: string };
  /** Which top pages set the targets: the top 3, 5 or 10 readable results. */
  basisTop?: 3 | 5 | 10;
  /** A share link for someone without an account (view and comment). */
  shareId?: string;
  /** Once approved, the customer's Claude turns the page into these formats. */
  repurpose?: Repurpose[];
  startedOn?: string;
  plannedFor?: string;
  /** From an uploaded plan: its type ("comparison", "case study"…), which also names the page for the writer. */
  kind?: string;
  /** Uploaded-plan items that wait for something before writing: "Customer notes or numbers", "Your yes to name Ironclad". */
  needs?: string[];
  /** The title the uploaded plan gave it, shown until the outline has one. */
  planTitle?: string;
  /** The date came from an uploaded plan: kept as is when the plan is re-dated. */
  dueFixed?: boolean;
  /** Case studies: the customer said yes to publishing it. */
  customerOk?: boolean;
  /** Competitor names the customer said yes to naming in this page (product rule: naming a competitor needs their yes). */
  competitorsOk?: string[];
  /** White papers made into a download: the ebook (its PDF) and the sign-up page that sends it. */
  download?: { pdf: string; page: string };
  /** New content › "I already have it": the customer's own article, brought in as is (no brief, no writing).
   *  `name` is the file name or link. */
  imported?: { from: "paste" | "file" | "link"; name?: string };
  /** "Check it against the top 10" is running for an imported page (when it started). */
  checkingTop?: number;
};

/** The blog we found on their Webflow site. Field values are the collection's field slugs. */
export type WebflowTarget = {
  kind: "webflow"; found: boolean; siteId: string; siteName: string; collectionId: string; collectionName: string; collectionSlug?: string;
  fields: { name: string; slug: string; body: string; summary?: string; image?: string; date?: string; author?: string };
  alternatives: { id: string; name: string }[];
  /** Every site the Webflow account has, when it has more than one (they pick). */
  sites?: { id: string; name: string }[];
};
/** The posts folder we found in their GitHub repository, and how their posts are written. */
export type GithubTarget = {
  kind: "github"; found: boolean; repo: string; branch: string; folder: string; ext: string; filename: "date-slug" | "slug" | "slug/index";
  /** "html": a plain HTML site (one folder per page); pages are copied from one of their own posts. */
  format?: "html";
  /** Front-matter keys in their order, each with an example value as written in their newest post. */
  frontMatter: Record<string, string>; fmStyle?: "yaml" | "toml";
  alternatives: { folder: string; count: number }[];
  /** When no repository matched the website: the ones they can pick from. */
  repos?: string[];
  /** Markdown posts already in the folder (0 = a folder they chose for their first post). */
  posts?: number;
  /** No posts folder yet: where we'd put them (content/blog, src/content/blog). */
  suggest?: string;
  /** "app": the repository holds no pages, posts or site generator (app code); shown as Not a website. */
  look?: "app";
  /** Their newest post's title ("new pages look like ‘…’"). */
  newest?: string;
  /** When the place was saved for the team (ISO). */
  savedAt?: string;
  /** Read back from the team's saved place (savedAt may be missing on places saved before 1 Dec). */
  saved?: boolean;
};
export type PublishTarget = WebflowTarget | GithubTarget;

export type Connections = {
  searchConsole: boolean;
  claude: boolean;
  publish: { kind: "github" | "webflow" | "wordpress" | "export"; merger?: string; repo?: string; folder?: string; branch?: string; site?: string; collection?: string;
    /** WordPress: the site and username saved on the server (the application password never comes to the browser). */
    wpSite?: string; wpUser?: string;
    /** Live: where we found their blog after they connected (pipeline/search/publish-detect.ts).
     * Absent = not looked yet; `found: false` = looked, they pick from the alternatives.
     */
    detected?: PublishTarget } | null;
  /** Workspace › Connections: tools with no agent-side state of their own (Analytics, ads, Slack…).
   * Absent = the demo's starting set (lib/connections.ts).
   */
  tools?: Record<string, { as: string; at: string; expired?: boolean } | null>;
  /** Disconnects waiting for a run to finish: tool key → when it happens ("after today's sends, 17:00"). */
  pending?: Record<string, string>;
};

export type Notif = { id: string; at: string; text: string; href: string; read: boolean };

// Onboarding: website → what we found → goals → agents → your AI → one step per picked agent → invite → Home.
// "review" is the managed (concierge) path's single check screen. Older steps stay in the union so saved
// workspaces load.
export type SetupStep = "website" | "found" | "goals" | "agents" | "team" | "ai" | "agent" | "invite" | "review"
  | "understand" | "proof" | "connect" | "competitors" | "prompts" | "cadence" | "done";
export type Outcome = "demos" | "organic" | "linkedin" | "email" | "outbound" | "close" | "launch" | "unsure";
export type Onboard = {
  managed?: boolean;
  goalKind?: "pipeline" | "meetings"; target?: number; outcomes?: Outcome[];
  agents?: AgentId[]; agentIdx?: number;
  ai?: "claude" | "chatgpt" | "key";   // "key": their own API key
  answers?: {
    search?: { pace: number };
    social?: { who: string[]; perWeek: number };
    newsletter?: { every: string; list: string };
    outbound?: { icp: string; perWeek: number };
    creatives?: { where: string[] };
    pr?: { aims: string[] };
    abm?: { accounts: number; plays: string[] };
  };
  reviewers?: Partial<Record<AgentId, string>>;
  /** The setup chat: where it is, the "Who do you sell to?" answer, and the ICP cards (id once saved). */
  chat?: "website" | "company" | "buyers" | "icps" | "competitors" | "agents" | "ai";
  buyersText?: string;
  icps?: { id?: string; name: string; titles: string[]; employees_min?: number; employees_max?: number; countries?: string[]; industries?: string[] }[];
  /** Home's "Your first plan" cards: shown after onboarding until dismissed. */
  firstPlan?: "open" | "done";
  /** Home's setup checklist hidden after "All set up". */
  setupHidden?: boolean;
};

export type State = {
  setup: SetupStep;
  readingSite: boolean;
  /** The website read at signup: its steps as they land, and why it failed if it did. */
  siteRead?: { id?: string; domain: string; steps: import("./site-read").SiteStep[]; status: "running" | "done" | "failed"; error?: string; pages?: number; demo?: boolean; market?: import("./site-read").Market; lastRereadAt?: string };
  /** What the weekly website re-read found: Home shows it until dismissed; the Brain already has the facts. */
  siteChanges?: import("./site-read").SiteChange[];
  context: Context | null;
  proofSources: ProofSource[];
  proof: ProofItem[];
  connections: Connections;
  competitors: Competitor[];
  prompts: Prompt[];
  cadence: number;
  discovery: "idle" | "running" | "done";
  /** Why the last keyword plan failed (cleared when it runs again): Search says so instead of "Finding ideas". */
  planError?: string;
  /** The providers the last keyword plan took and, when a source refused, one line saying who answered instead. */
  planSources?: PlanSources | null;
  discoveryStep: number;
  candidates: Candidate[];
  keywordNotes: Note[];
  keywordRound: number;
  pages: Page[];
  rules: string[];
  /** Demo ideas (not candidates) you marked not relevant, by keyword. */
  hiddenIdeas?: string[];
  paused: boolean;
  notifs: Notif[];
  demoSpeed: boolean;
  /** "manual" (default) = nothing starts until you press Start or its start day comes; "auto" = at your pace. */
  mode?: "manual" | "auto";
  /** Optional checkpoints ("Check with me before…"). */
  checks?: { start?: boolean; outline?: boolean; publish?: boolean };
  /** Background work that must survive a reload or leaving the page (run by the engine when due). */
  topics: Topic[];
  /** Live: Search jobs in flight on the server, keyed `kind:ref` (lib/search-live.ts). */
  jobs?: Record<string, import("./search-live").LiveJob>;
  kwStep: "map" | "competition" | "pages";
  /** Content Audit of the pages already on the site, run on request. */
  /** Keywords added from Performance › Keywords ("Track"), checked each Monday with the plan's keywords. */
  trackedKeywords?: { keyword: string; volume?: number; at: string }[];
  /** The AIs the weekly check asks; unset = ChatGPT, Gemini and AI Overview. */
  aiEngines?: string[];
  /** A clicks goal on Performance. */
  trafficGoal?: { pct: number; months: 1 | 3; from: number; set: string };
  /** Outreach to sites AI cites (Recommendations › Mentions): Claude drafts, the person sends. */
  outreach?: { domain: string; subject: string; body: string; state: "writing" | "draft" | "sent"; at: string; facts?: string[]; error?: string; brand?: string; /** PR › Earn mentions: the page it asks them to mention. */ page?: string; /** Which agent asked for it. */ from?: "search" | "pr"; /** When it was marked sent (the 10-a-week count). */ sentAt?: string }[];
  removedCompetitor?: { c: Competitor; i: number; at?: number };
  /** People in the workspace. */
  members?: Member[];
  /** Invite links and "anyone at our domain can join". */
  inviteLinks?: InviteLink[];
  domainJoin?: { on: boolean; domain: string };
  /** "View as": see the app as one member, with their access. Empty = you (Owner). */
  viewAs?: string;
  /** Who on the team owns each Board/Home card. Card id → member email; unset = the person who approves
   * that agent.
   */
  assignees?: Record<string, string>;
  /** Home: the goal, its targets, which numbers show, the period, and a demo-only preview of connection states. */
  home?: HomePrefs;
  onboard?: Onboard;
  /** Last visit per landing, on the demo clock: none = first visit. home/search update on each visit; watch
   * only on "Mark seen"; watchIntro once competitors are confirmed.
   */
  seen?: Partial<Record<"home" | "search" | "watch" | "watchIntro", number>>;
  /** A short confirmation after an action (e.g. "Added to your plan: starts Thu 12 Nov…"). */
  toast?: { text: string; href?: string; at: number };
  /** Server work that stopped: said in the chat and kept in Work until it's done again or dismissed. */
  stops?: Stop[];
  /** Live "Read them now": marked read only when the server's run has finished. */
  compRead?: { at: number; domains: string[]; state: "running" | "done" | "failed"; error?: string };
  /** Drafts other agents make from a published page ("Share it"): a LinkedIn post, a newsletter item. */
  shares?: { id: string; agent: "Social" | "Email"; pageId: string; title: string; text: string; state: "draft" | "done"; at: string; facts?: string[] }[];
  audit?: { state: "running" | "done"; ranAt?: string; pages: SitePage[] };
  /** Content audit choices per page URL: suggestions switched off, notes for Claude, or the page skipped. */
  auditChoices?: Record<string, { off: string[]; notes: string; skipped?: boolean }>;
  /** Page Audits: one URL + keyword, checked against the top pages. Newest first. */
  pageChecks?: PageCheck[];
  /** Demo: Tools › SERP analyzer and Keyword research runs, kept when you leave the page. Newest first. */
  toolRuns?: { id: string; kind: "serp" | "keywords"; ref: string; state: "running" | "done"; startedAt: string; doneAt?: string }[];
  pending: { kind: "readSite" | "proofSource" | "demoProof" | "keywordNotes" | "checkLive" | "audit" | "pageCheck" | "toolRun" | "checkTop"; due: number; data: Record<string, unknown> }[];
  discoveryAt?: number;
  /** Demo only: days jumped ahead. */
  dayOffset?: number;
  /** Competitor watching, workspace level: how often each source is checked, alerts, dismissed changes. */
  watch?: WatchSettings;
  /** Company Brain: the memories the agents read. */
  brain?: import("./brain").BrainState;
  /** Brand › Knowledge: files and drive links the agents can quote (metadata only, plus a short text excerpt). */
  knowledge?: import("./brain").KnowSource[];
  knowRemoved?: { k: import("./brain").KnowSource; at: number };
  /** "New Search": this workspace uses the chat-first Search at /agent/search. Off by default. */
  newSearch?: boolean;
};

export type WatchFreq = "Daily" | "Weekly";
export type WatchSettings = { freq: Record<string, WatchFreq>; email: boolean; slack: boolean; home: boolean; dismissed: string[] };

/** One existing page on the customer's site, as the Content Audit sees it. */
export type SitePage = {
  url: string; title: string; keyword: string; volume: number;
  position: number | null; clicks: number; impressions: number;
  words: number; wordRange: [number, number]; headings: number; headingRange: [number, number]; images: number; imageRange: [number, number];
  score: number; topAvg: number;
  /** What it was scored against ("Scored against “contract management” · top 5 pages"), or why it wasn't (unscored). */
  basis?: string; unscored?: boolean;
  missingTerms: { term: string; used: number; min: number; max: number }[];
  linkIdeas: { from: string; sentence: string; anchor: string }[];
  titleLength: number; metaLength: number; lcp: number; updated: string;
};

export type RepurposeKind = "li-post" | "li-carousel" | "video" | "newsletter" | "ads" | "x-thread" | "ig-carousel";
export type Repurpose = { kind: RepurposeKind; text: string; readyAt: number; state: "draft" | "sent" | "copied"; postId?: string; /** where it went */ href?: string;
  /** Live: the customer's AI is writing it with the format's skill; what it returned; rules it didn't meet; why it failed. */
  writing?: boolean; data?: any; unmet?: string[]; error?: string; facts?: string[] };

export type PageCheck = {
  id: string; url: string; keyword: string; state: "running" | "done"; ranAt?: string; shareId?: string;
  score: number; topAvg: number;
  words: { body: number; headings: number; paragraphs: number; bold: number }; wordRange: [number, number];
  terms: { term: string; used: number; min: number; max: number; action: "add" | "remove" | "keep" }[];
  exact: { title: number; h1: number; body: number; range: [number, number] }; partial: { body: number; range: [number, number] };
  structure: { h1: number; h2: number; h2Range: [number, number]; images: number; imageRange: [number, number]; missingAlt: number };
  titleLength: number; metaLength: number;
  linkIdeas: { from: string; sentence: string; anchor: string }[];
  ttfb: number; load: number; wrongPage?: string;
  /** "Scored against “contract management” · top 5 pages". */
  basis?: string;
  /** Which data tools the check ran on and what each cost (SPEC decision 1). Live: the chain the job recorded. */
  sources?: PlanSources | null;
};

/** Team access by module. Owners and Admins can do everything; a Member gets a level per agent. */
export type AgentId = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm" | "ads" | "app";
export type Access = "none" | "view" | "edit" | "approve";
export type Member = { email: string; role: "Owner" | "Admin" | "Member"; state: "active" | "invited"; access?: Partial<Record<AgentId, Access>>;
  /** Display name and the role card they were invited with. */ name?: string; card?: RoleCard; lastActive?: string; invitedAt?: string };
/** Role cards for inviting: a preset of per-agent access. */
export type RoleCard = "marketing" | "sdr" | "designer" | "freelancer" | "viewer" | "admin";
/** An invite link. Only a SHA-256 hash of the token is kept; the link itself is shown once, to copy. */
export type InviteLink = { id: string; hash: string; card: RoleCard; access?: Partial<Record<AgentId, Access>>; createdAt: number; expiresAt: number; revoked?: boolean; usedBy?: string };

export type HomeTile = string;
export type HomePrefs = { goal?: "pipeline" | "meetings"; targets?: { pipeline?: number; meetings?: number }; tiles?: HomeTile[]; range?: 7 | 28 | 90; preview?: "none" | "partial" | "full" };

/** A provider a run tried (pipeline/engine/providers/attempts.ts Step): folded per provider, job and outcome. */
export type SourceStep = { provider: string; what: string; outcome: "answered" | "refused" | "nothing" | "error"; usd: number; rows?: number; reason?: string; calls: number };
export type PlanSources = { steps: SourceStep[]; line: string | null; /** You closed the line; a new plan brings it back. */ closed?: boolean };

/** One stopped job: what, why, and the one next step (try again, add money, connect your AI or Search Console). */
export type Stop = { id: string; at: number; kind: string; ref: string; text: string; next: "retry" | "money" | "ai" | "gsc"; done?: boolean };
