// Contracts for the frame area (the shared frame, Chief of staff, the workspace): the response types its screens read
// (augmenting contracts/shape.ts) and the runtime list used by check:contracts, check:data and the endpoint list.
// "chief.*" ids belong to this area too.
import type { Picked } from "@/lib/any-goal";
import type { AgentDef, AgentFace, BlobAgent, ProfileSpec, RecipeStep, ResultStat } from "@/components/agent-ui/kit";
import type { TRow } from "@/components/agent-ui/kit/table/types";
import type { ScheduleEntry } from "@/components/agent-ui/kit/patterns/registry";
import type { MediaSamplesView } from "./linkedin";
import type { AgentTrigger, Playbook } from "@/lib/playbooks";
import type { Booster, FinderGroup, FinderSummary, FinderToday, Launch } from "@/lib/influencers";
import type { Action, AreaContracts, ListId, Page, Params, TablePage, TableSummary } from "./shape";

export type AgentKey = BlobAgent;

/* ------------------------------------------------------------------ the workspace */

/** `id`: the person's id in team chats (a user id live; "sarah" in the demo). */
export type Me = { id?: string; name: string; first: string; email: string; role: string };
export type Company = { name: string; site: string; pitch: string; market: string; /** "Who you sell to": the person's words, else the buyer groups the site read found. */ audience?: string };

export type WorkGroup = "needs" | "running" | "waiting" | "scheduled" | "done";
/** Something that may have gone out before a backup was restored. `said`: how it was answered. */
export type HeldItem = { id: string; title: string; when?: string | null; said?: string };
export type WorkRow = {
  id: string; agent: AgentKey; group: WorkGroup; title: string; sub?: string;
  /** `open`: the button opens this panel of the card's agent (e.g. "post:p12") instead of deciding on the server. */
  primary?: { label: string; price?: string; open?: string; /** After a restore: each thing held, answered on its own. */ made?: string; items?: HeldItem[] }; secondary?: { label: string; price?: string; open?: string };
  urgent?: "stopped" | "money" | "reply"; who?: string; progress?: string;
  /** Needs-you items: the title without its "Draft ready:" prefix, what it is ("LinkedIn post"), the
   *  chat it came from (`chat` id, `project` its title), and older versions of the same piece folded under it. */
  name?: string; kind?: string; chat?: string; project?: string; older?: { id: string; name: string; open: string }[];
};
export type BoardCard = { id: string; agent: AgentKey; title: string; who?: string; due?: string; price?: string; col: "ideas" | "planned" | "progress" | "turn" | "live" };
export type Run = { id: string; what: string; agent: AgentKey; when: string; cost: string; tool?: string; why: string; failed?: string; /** When it ran (ISO), shown in this computer's time. */ at?: string; /** The chat it was asked in, for somebody who may read it: opens at that message (`said`, and how many times the same words came later). */ chat?: string; chatAgent?: AgentKey; said?: string; saidLater?: number };
export type Schedule = { id: string; what: string; agent: AgentKey; when: string; price?: string; state: "on" | "off" | "failed" | "money" | "locked" | "connect"; note?: string };
export type Conn = { id: string; tool: string; domain: string; state: "on" | "off" | "failing" | "soon" | "signedout"; who?: string; used: string; sync?: string; how?: "signin" | "key" };
export type Member = { id: string; name: string; email: string; role: "Owner" | "Admin" | "Member" | "Viewer" | "Executive"; access: string; state?: "invited" };
export type Budget = { id: string; name: string; used: number; cap: number; people: string; resets: string; state?: "paused" | "alert" | "used" };
export type Fact = { id: string; section: string; text: string; source: string; readBy: AgentKey[]; look?: "new" | "clash" | "replaced"; pinned?: boolean };
export type Icp = { id: string; name: string; titles: string; size: string; where: string; industry: string; usedBy: string;
  /** Set with the customer: accounts fitting this ICP get this tier. */ tier?: 1 | 2 | 3 };
export type Headline = { key: string; label: string; value: string; delta: string; good: boolean; spark: number[]; source: string };
export type WeekRow = { week: string; search: number; abm: number; outbound: number; linkedin: number; ads: number; other: number };
export type SpendRow = { label: string; used: number; cap: number; note?: string };
export type AgentCard = { agent: AgentKey; nums: { label: string; value: string; delta?: string; good?: boolean; missing?: string }[]; moved: string; source: string };
export type Win = { name: string; amount: string; from: string; when: string };
export type Style = { id: string; name: string; main?: boolean; kind: string };
export type Product = { name: string; line: string; url: string; price: string };
export type ToolKey = { tool: string; key: string; by: string; used: string; for: string };
export type Brand = { colours: string[]; heading: string; body: string; voice: string; look: string; products: string[] };

/** One agent row's status in the agents list (its counts come from Work: one source for needs-you). */
export type AgentStatus = Pick<AgentDef, "needs" | "running" | "stopped" | "waiting" | "last" | "off" | "line"> & { key: AgentKey;
  /** The agent's own status as it reports it (before Work counts are added): what it waits on, a running job, off. */
  own: Pick<AgentDef, "running" | "stopped" | "waiting" | "last" | "off"> };
export type FlowDef = { id: string; agent: AgentKey; name: string; line: string; group: string; steps: { name: string; price?: string }[]; price?: string; ask: string };

/* ------------------------------------------------------------------ added agents (from a skill) */

export type SkillTool = "web" | "browser" | "files" | "connections";
export type Skill = {
  slug: string; name: string;
  /** What it says it does, from the skill's own description. */
  does: string[];
  source: string; author: string; version: string;
  /** The skill's full text (SKILL.md), shown collapsed on the review screen. */
  text: string;
  /** Tools the skill asks for. */
  asks: SkillTool[];
  installs?: string;
  /** Why it can't be added as it is (asks for every connection, sends data elsewhere). */
  risk?: { line: string; tools: SkillTool[]; quote?: string };
};
export type CustomAgent = {
  id: string; name: string; face: AgentFace; does: string[];
  skill?: Pick<Skill, "source" | "author" | "version" | "slug">;
  tools: SkillTool[];
  /** A newer version of the skill is out and waits for a yes. */
  update?: { version: string; changed: string[] };
  added: string;
};

/* ------------------------------------------------------------------ team chats */

/** A teammate (a user id live; the demo's sarah, jordan, marcus, priya). */
export type Person = { id: string; name: string; first: string; role: string };
/** An agent's key event, posted into the chat as a card that opens the right place. */
export type ChatEvent =
  | { k: "approve"; title: string; line: string; price?: string; open: string; done?: string;
      /** The real action an agent proposes: it runs on Approve, as the person who approves (their role must allow it). */
      action?: { name: string; body: Record<string, unknown> }; need?: "viewer" | "editor" | "owner"; failed?: string }
  | { k: "handoff"; title: string; line: string; open: string }
  | { k: "win"; title: string; line: string; open: string };
export type TMsg = {
  id: string;
  /** A person id ("sarah") or an agent key / custom agent id. */
  from: string; at: string; text?: string; event?: ChatEvent; replies?: TMsg[];
  /** Changed by its author after posting; deleted keeps its place with no text. */
  edited?: boolean; deleted?: boolean;
  /** An agent still working on its answer. */
  thinking?: boolean;
};
export type TeamChat = {
  id: string; name: string; goal?: { title: string; due?: string; line?: string };
  people: Person["id"][]; agents: string[]; msgs: TMsg[]; unread?: boolean; mentions?: number;
  /** The last 50 messages come with the chat; older ones page in with frame.chatHistory from this cursor. */
  older?: string;
};
/** Older messages of one chat, newest first, 50 a page (params chatId, before: the chat's `older`, then nextCursor). */
export type FrameChatHistoryView = Page<{ chatId: string }, TMsg>;
/** A live signal in a chat (the live channel's "signal" event; nothing is stored): who's here, who's typing, an @mention. */
export type ChatSignal = { chat: string; user: string; name: string; kind: "here" | "leave" | "typing" | "stop" | "mention"; to?: string; text?: string };

/* ------------------------------------------------------------------ the responses */

/** The company switcher: each group with the companies this person can open and their role on each. */
export type SwitcherGroup = { id: string; name: string; companies: { id: string; name: string; role: "owner" | "editor" | "viewer"; current: boolean }[] };
/** Who's signed in, the company they're working in, their role on it (buttons follow it) and the switcher. */
export type FrameSessionView = Page<{ me: Me; company: Company & { id: string }; role: "owner" | "editor" | "viewer"; groups: SwitcherGroup[] }>;
/** The morning briefing (wh_mart.daily_brief): a template line on a quiet day, the company AI's on a busy one. */
/** A proactive suggestion from Chief of staff or one agent, made only from data already in (menu bar panel, Chief's
 *  "For today"). `paid`: running it costs money, so it asks first. `done`: the line once it's done ("Email sent"). */
export type SuggestionOpen = { agent: AgentKey; panel?: string; params?: Record<string, string> };
export type Suggestion = {
  id: string; agent: AgentKey; kind: string; title: string; why: string; when: string;
  action: { label: string; open?: SuggestionOpen; run?: { action?: string; job?: string; schedule?: string; args?: Record<string, unknown> } };
  /** `monthly`: a weekly check turned on by the yes (about `cents` a month, never more than `cap`). */
  paid?: { cents: number; label: string; monthly?: boolean; cap?: number }; urgent?: boolean; status: "open" | "done" | "hidden"; created_at: string; done?: string;
  /** This kind was hidden 3 times in 2 weeks: the card asks "Stop suggesting this?". */
  ask_mute?: boolean;
};
/** Chief of staff's morning brief (once a day, at or after its time): what happened, what needs you, what runs today. */
export type MorningBrief = { id: string; day: string; made_at: string; title: string; happened: string[]; needs: string[]; open: number; today: string[]; /** Nothing came in since the last one. */ quiet?: boolean };
export type ChiefSuggestionsView = Page<{ items?: Suggestion[]; open_count: number; checked_at: string; brief?: MorningBrief | null; brief_at?: string; quiet?: boolean }, Suggestion>;
/** Settings › Notifications: each kind of suggestion (muted or not), quiet hours (local hours, both or neither) and the
 *  morning brief's time ("HH:MM" in the company's time zone, or "off"). */
export type SuggestionPrefs = { kinds: { kind: string; agent: AgentKey; muted: boolean }[]; quietFrom: number | null; quietTo: number | null; briefAt: string } & Partial<SuggestionPrefsMore>;
export type ChiefSuggestionPrefsView = Page<SuggestionPrefs>;
/** The agents' own messages (the inbox): what each agent noticed in data already in, by lane. `now` comes at the next
 *  break with a desktop notification when `notify`; `next` waits for the next open or break; `digest` goes in the brief.
 *  `delivered`: already shown in a chat. `away`: one roll-up after the app was closed. */
export type InboxLane = "now" | "next" | "digest";
export type InboxRow = {
  id: string; agent: AgentKey; kind: string; lane: InboxLane; at: string; text: string; why: string;
  button?: { label: string; action: string; args?: Record<string, unknown> };
  wordsBy?: "Claude" | "ChatGPT" | null; story?: { account: string; sources: string[] }; delivered: boolean; notify: boolean;
};
export type InboxAway = { since: string; text: string; ids: string[] };
export type ChiefInboxView = Page<{ away?: InboxAway | null }, InboxRow>;
export type InboxAnswer = "not_now" | "done" | "not_useful" | "wrong";
/** One thing an agent watches: on/off, lane, its threshold in words, a 90-day count, the person's score for it. */
export type WatchLane = "now" | "digest" | "off";
export type Watcher = {
  kind: string; agent: AgentKey; title: string; on: boolean; lane: WatchLane;
  threshold?: { value: number; unit: string; label: string }; preview?: { count: number };
  score: { acted: number; dismissed: number }; demoted: boolean; paused?: string;
};
export type ChiefWatchersView = Page<{ total?: number }, Watcher>;
export type KnownChange = { from: string; to: string; label: string };
export type SuggestionPrefsMore = { weekendsOff: boolean; urgentBreaksThrough: boolean; pausedUntil?: string | null; knownChanges: KnownChange[]; writer: "auto" | "claude" | "codex" };
export type ChiefActivityView = Page<{ total?: number }, { at: string; line: string }>;
export type SuggestStat = { kind: string; shown: number; acted: number; dismissed: number; ignored: number; expired: number; actedShare: number };
export type ChiefSuggestStatsView = Page<{ kinds: SuggestStat[] }>;
export type ChiefBriefView = Page<{ day: string; quiet: boolean; text: string; source: "template" | "ai"; items: { agent: AgentKey; line: string; open?: string }[] }>;
/** The weekly review (Mondays): the week before's numbers per agent, a few lines, what waits on you. None yet: week null. */
export type WeeklyNumber = { agent: AgentKey; label: string; now: number; before: number; spent: number; what: string[] };
export type ChiefWeeklyView = Page<{ week: string | null; headline: string; text: string; source: "template" | "ai"; numbers: WeeklyNumber[]; moves: { agent: AgentKey; line: string }[]; next: string | null }>;
/** A person's ask in the chat: answered on their own Claude Code in the Mac app ("desktop") or by the company AI on the
 *  server. A desktop ask whose app closed stays "desktop" (paused) until the Mac app opens again. */
/** What the person's own Claude account said about its usage. */
export type ClaudeUsage = "extra_usage" | "limit";
export type ChiefAsk = { id: string; agent: AgentKey; ask: string; via: "desktop" | "server"; state: "thinking" | "desktop" | "done" | "failed"; text?: string; at: string;
  /** A tool the team added wants to change something: Approve / Not now in the chat. */
  approve?: { callId: string; title: string; line?: string; state: "asked" | "running" | "done" | "failed" | "declined" | "expired" | "superseded" | "unknown"; /** "action": the agent's own work (chief.runCall), else an added tool. */ kind?: "action";
    /** The job its yes started, and how that job ended (neither yet: still going). */ jobId?: string; work?: "done" | "failed";
    /** Approved by the plan's "spend without asking" switch: its $X. */ auto?: number;
    /** The switch is on but this would pass $X or the plan's limit: why it still asks. */ autoNote?: string;
    /** What was different when a late yes was checked: nothing ran, the card waits for a new yes. */ changed?: string;
    /** How many times the card was updated: a yes says which one it saw. */ rev?: number };
  /** The Approve cards after the first, each with its own yes; `said`: what it came to. */
  cards?: (NonNullable<ChiefAsk["approve"]> & { said?: string })[];
  /** Which model answered, e.g. "Codex · GPT-6.2-Sol" or "Claude Sonnet 5.5". */
  by?: string;
  /** Stopped by the person (the text so far is kept); Continue resumes the AI's session when it has one. */
  stopped?: boolean; canContinue?: boolean;
  /** The app closed or the computer slept before it finished: Try again. `partial`: what it had written. */
  interrupted?: boolean; partial?: string;
  /** Why it failed: "account" (sign in again), "limit", "budget", "transient", "invalid". */
  failKind?: "account" | "limit" | "budget" | "transient" | "invalid";
  /** A monthly budget (used up or paused) stopped this, or something it wanted to pay for: ask for more, or use another. */
  budgetStop?: boolean;
  /** The person's own Claude account said something about its usage: extra usage or credits, or its plan limit. */
  usage?: ClaudeUsage;
  /** Notes the AI kept while answering (its remember tool): shown as "Noted · Undo". */
  noted?: { id: string; text: string }[];
  /** The Chief's question before a plan: tap a choice or Just go. */
  question?: PlanQuestion;
  /** The plan this answer showed, as it stands now. */
  plan?: GoalPlan };
/** A tap-to-answer question (one of up to 3 before a plan). */
export type PlanQuestion = { q: string; choices: string[]; n: number; of: number; /** Every question it has, on one card (older ones have only the first). */ all?: { q: string; choices: string[] }[] };
/** One step of a goal's plan, with what its latest run came to. */
export type GoalPlanStep = { n: number; agent: AgentKey; agentName: string; /** What it makes, in a few words (older plans have none). */ title?: string; what: string; cost: string; costUsd: number; /** About what its writing costs on the person's AI key; absent when it's free. */ writingUsd?: number; repeats: boolean; play?: string; count?: number;
  state: "todo" | "running" | "waiting" | "done" | "failed" | "skipped"; round?: number; note?: string; links?: { label: string; href: string }[]; chat?: string;
  /** A waiting step's Approve card (sends, posts, spends): answered on the plan card too. */
  approve?: ChiefAsk["approve"] };
/** A goal the Chief runs: its steps, repeat, costs and limit. `shownVersion` older than `version`: this card was changed later. */
/** A repeating plan's run that didn't start because the last run isn't finished: what happened, and until
 *  the person answers (`open`), the three choices. */
export type PlanSkip = { plan: string; occurrence: string; round: number; why: string; title: string; at: string; open: boolean; choice?: "finish" | "anyway" | "skip" };
export type GoalPlan = { id: string; title: string; goal: string; state: "draft" | "running" | "paused" | "done" | "cancelled"; version: number; shownVersion?: number; round: number;
  steps: GoalPlanStep[]; repeat?: { frequency: string; weekday?: number; monthDay?: number; time: string }; when?: string;
  firstUsd: number; againUsd: number; monthUsd: number; limitUsd: number; spentUsd: number;
  /** "Spend up to $X a month without asking": off by default; `autoUsd` is $X (the monthly limit until changed). */
  autoSpend?: boolean; autoUsd?: number; pausedWhy?: string; checkAt?: string; approvedAt?: string; chatId?: string;
  /** Its monthly limit stopped it: the higher one the card offers. */ raiseTo?: number;
  /** A skipped run still waiting for the person's choice. */ skip?: PlanSkip;
  /** What it is for, and its number. */ measure?: PlanGoal };
/** One playbook's goal: the number it should bring, where that is counted, how it stands. `ask`: what is still open. */
export type PlanGoal = { kind?: string; name?: string; target?: number; source?: string; sourceName?: string; trouble?: string;
  /** Since it started, and the same length of time before. */ now?: number | null; before?: number | null; days?: number; /** The last 30 days, on a draft. */ lately?: number;
  /** They give the number; due: a week has gone by. */ told?: boolean; due?: boolean;
  choices?: { source?: string; connect?: string; kind?: string; /** A page of ours. */ open?: string; name: string }[];
  ask?: { say: string; why: "goal" | "which" | "nowhere" | "out"; tool?: string; kinds?: { key: string; name: string }[] } };
export type ChiefPlansView = Page<{ total: number }, GoalPlan>;
/** The sidebar's Playbooks: approved plans with several steps and written playbooks, in the person's own order. */
export type PlaybookRow = { id: string; name: string; state: string; href: string; steps: number; done: number; waits: boolean; when?: string; /** What it has brought so far. */ brought?: { name: string; n: number } };
export type ChiefPlaybookListView = Page<{ total: number }, PlaybookRow>;
/** Their own posts and what works for them. */
export type PostPlatform = "linkedin" | "x" | "threads" | "instagram" | "substack" | "newsletter";
export type PostAccount = { id: string; platform: PostPlatform; handle: string; via: "public" | "connected" | "given"; on: boolean; posts: number; readAt?: string | null; error?: string | null };
export type OwnPost = { key: string; platform: PostPlatform; url?: string | null; text: string; at?: string | null; numbers: Record<string, number>; source: "public" | "connected" | "given"; score?: number | null; /** The platform's middle result. */ usual?: number | null };
export type Lesson = { id: string; platform: PostPlatform; rule: string; why: string; posts: string[]; with: number; without: number; metric: string; state: "suggested" | "on" | "off"; outcome?: { at: string; posts: number; after: number; before: number } | null };
/** One place the company's numbers come from. */
export type DataTool = { id: string; name: string; state: "ok" | "loading" | "failing" | "off"; updatedAt?: string | null; records: number; canUpdate: boolean; daily?: boolean; /** Minutes between updates; none when it can't be picked. */ every?: number | null; error?: string | null;
  /** A large CRM whose older records aren't in: being copied, waiting for next month's free calls, left out, or for the person to choose; and the calls the rest needs. */ coming?: { what: "companies" | "contacts"; have: number; total: number; state: "copying" | "paused" | "recent" | "ask"; calls: number }[]; /** Waits for next month's free Composio calls. */ paused?: boolean };
/** One table of what is inside. */
export type DataInside = { table: string; name: string; what: string; rows: number; from?: string | null; to?: string | null };
export type FrameDataView = Page<{ tools: number; failing: number; live: string[]; /** Read only when somebody asks: nothing of theirs is copied by itself. */ asked?: string[]; inside: DataInside[];
  /** Composio calls: sent this month, what the updates use in a month as set now, and the free plan's limit. */ calls?: { sent: number; month: number; free: number } | null }, DataTool>;
export type FrameDataRowsView = Page<{ table: string; name: string; what: string; columns: string[]; more: boolean; offset: number }, Record<string, unknown>>;
export type ChiefPostsView = Page<{ accounts: PostAccount[]; lessons: Lesson[]; review?: { said: string; posts: number; found: number; at: string } | null;
  platforms: { key: PostPlatform; name: string; add: boolean; monthUsd: number; connect?: string | null }[]; enough: number; igConnected: boolean; newsletter: boolean }, OwnPost>;
/** One event of a running answer (chief.runEvents): text as it arrives, a tool step, a retry, the end. */
export type RunEvent = { seq: number; kind: "status" | "text" | "tool" | "retry" | "session" | "done" | "failed" | "stopped"; data: { t?: string; name?: string; state?: string; in_s?: number; why?: string; message?: string; by?: string }; at: string };
/** Added tools. */
export type AddedToolFound = { name: string; title?: string; description?: string; kind: "read" | "change" };
export type AddedTool = { id: string; name: string; transport: "http" | "stdio" | "app"; url?: string | null; command?: string | null; args: string[]; preset?: string | null;
  agents: string[]; status: "new" | "ok" | "failed"; error?: string | null; checkedAt?: string | null;
  /** Header and setting names only: values never leave the server. */
  headers: string[]; env: string[]; tools: (AddedToolFound & { auto?: "read" | "change"; flipped?: boolean })[] };
/** A tool in the directory. row: the Connections row that reads it by itself. how: what signing in takes. */
export type DirectoryTool = { slug: string; name: string; about: string; logo?: string | null; actions?: number | null; how: "sign-in" | "key" | "none" | "own-app"; row?: string | null; on?: boolean };
export type ClarityState = { can: boolean; state: "off" | "starting" | "waiting" | "pick" | "failed" | "on"; url?: string | null; projects?: { id: string; name: string }[]; /** The one it reads now. */ current?: string | null; project?: string | null; error?: string };
export type AddedToolCall = { id: string; server: string; tool: string; agent: string; kind: "read" | "change"; state: string; error?: string | null; at: string };
export type AddedToolForm = { name?: string; url?: string; command?: string; key?: string; preset?: string; headers?: { name: string; value: string }[]; env?: { name: string; value: string }[] };
export type AddedToolsView = { tools: AddedTool[]; calls: AddedToolCall[]; presets: { id: string; name: string; url: string; hasKey: boolean }[]; desktop: boolean };
export type ChiefAsksView = Page<{ total: number }, ChiefAsk>;
/** A note the agents keep and read in every chat (Company › Memory). personal: only this person's chats read it. */
export type MemoryNote = { id: string; text: string; kind: "fact" | "decision" | "preference" | "correction"; agent?: AgentKey; personal?: boolean; /** In every chat's prompt (company facts, standing rules). */ pinned?: boolean;
  source: { agent: AgentKey; chatId?: string; at: string; /** Said or added by this person. */ mine?: boolean; label: string }; updatedAt: string };
export type ChiefMemoryView = Page<{ total: number; /** Notes no longer in use: replaced by a correction, or forgotten. Kept as history. */ history?: MemoryHistory[] }, MemoryNote>;
export type MemoryHistory = { id: string; text: string; kind: MemoryNote["kind"]; at: string; why: "replaced" | "forgotten" | "ended"; /** What replaced it. */ replacedBy?: string };
/** One message of an agent chat (one row each on the server). A question still open carries its state. */
export type ChatMsgRow = { seq: number; role: "user" | "assistant" | "tool"; text: string; at: string; job?: string; state?: "thinking" | "failed"; error?: string;
  /** A settled answer whose job still has something for the person: its Approve card, or a Stop with Continue. */
  approve?: ChiefAsk["approve"]; cards?: ChiefAsk["cards"]; stopped?: boolean; canContinue?: boolean; question?: PlanQuestion; plan?: GoalPlan;
  /** A line saying a plan's run was skipped: its card with the choices. */ skip?: PlanSkip;
  /** What the answer kept as facts ("Noted · Undo"). */ noted?: ChiefAsk["noted"]; usage?: ClaudeUsage; /** Which AI answered. */ by?: string;
  /** A budget stopped something in it: the ways on show under it. */ budgetStop?: boolean };
/** A chat page, oldest first: the newest 50, earlier ones by nextCursor (params chatId, before). */
export type ChiefChatView = Page<{ chatId: string; title?: string | null; agent?: AgentKey; more: boolean }, ChatMsgRow>;
/** A person's past chat with one agent. `line`: its last message, or the one that matched a search. */
export type PastChat = { id: string; title: string; agent: AgentKey; count: number; line: string; archived: boolean; updatedAt: string; createdAt: string };
export type ChiefChatsView = Page<{ total: number; agent: AgentKey }, PastChat>;
/** Work the person's AI wrote in a chat and saved (save_draft): an email, a plan or other text, newest first. */
/** What a chat wrote for a maker (Creatives make_image / make_video / open_maker): every maker opens with it. */
export type MakerFill = { maker: "ad" | "video_ad" | "cartoon" | "slide" | "social" | "carousel" | "demo" | "explainer" | "talking_head" | "video"; kind: "image" | "video";
  about: string; headline: string; button: string; size: string; versions: number; motion: string; script: string };
export type ChiefDraft = { id: string; agent: AgentKey; kind: "email" | "plan" | "other" | "post"; title: string; body: string; at: string;
  /** A brief for a maker. */ fill?: MakerFill;
  /** The agent whose own tab shows it (the server works it out: the writing agent, else what it is). */
  place?: AgentKey };
export type ChiefDraftsView = Page<{ total: number }, ChiefDraft>;
/** Playbooks written in plain English. */
export type ChiefPlaybooksView = Page<{ total: number; on: number; steps: number;
  /** For "When something happens": the CRMs connected, their deal stage names, budgets a run can pay from. */
  crm?: string[]; stages?: string[]; budgets?: { id: string; name: string }[] }, Playbook>;
/** Schedules & triggers: every trigger, a playbook's or an agent's. */
type TriggerEventName = "crm.deal.created" | "crm.deal.stage" | "crm.deal.won" | "crm.deal.lost" | "webhook" | "reply" | "page.changed";
type TriggerRef = { id: string; trigger?: never } | { trigger: string; id?: never };
export type ChiefTriggersView = Page<{ total: number; on: number; crm?: string[]; stages?: string[]; budgets?: { id: string; name: string }[] }, AgentTrigger>;
/** One hit of Find (the sidebar's search, ⌘K) over the company's own work. */
export type FindHit = { kind: "chat" | "draft" | "work" | "note" | "account" | "competitor"; id: string; title: string; line: string; agent: AgentKey; href: string };
export type FrameFindView = Page<{ q: string; total: number }, FindHit>;
export type FrameWorkView = Page<{ needs: number; running: number; waiting: number; scheduled: number; done: number; total: number; /** "Work · 23" */ label: string }, WorkRow>;
export type FrameAgentsView = Page<{ total: number }, AgentStatus>;
export type FrameFlowsView = Page<{ total: number }, FlowDef>;
export type FrameBoardView = Page<{ total: number }, BoardCard>;
/** Activity: runs plus the scheduled jobs it lists (one response for the view). */
export type FrameActivityView = Page<{ total: number; failed: number; schedules: Schedule[] }, Run>;
/** Scheduled jobs as Flows › Scheduled, Activity and the profiles list them (what, when, state). */
export type FrameScheduledJobsView = Page<{ total: number; on: number }, Schedule>;
/** Every schedule in the workspace as the schedule editor edits it (Library › Scheduled, an agent's Schedules view). */
export type FrameSchedulesView = Page<{ total: number; on: number }, ScheduleEntry>;
export type FrameConnectionsView = Page<{ total: number; on: number; failing: number }, Conn>;
export type FrameTeamView = Page<{ total: number; invited: number; budgets: Budget[] }, Member>;
/** writeIn: the language agents write the company's content in (a code from lib/i18n LANGS); `saved` false = the market's. */
export type FrameCompanyView = Page<{ company: Company; brand: Brand; styles: Style[]; icps: Icp[]; products: Product[]; writeIn?: { lang: string; saved: boolean; market: string } }, Fact>;
export type FrameKeysView = Page<{ total: number }, ToolKey>;
export type ChiefResultsView = Page<{ headline: Headline[]; headlineNoCrm: Headline[]; spend: { used: number; cap: number; rows: SpendRow[] }; agentCards: AgentCard[]; wins: Win[]; shipped: string }, WeekRow>;
export type FrameSkillsView = Page<{ total: number }, Skill>;
export type FrameCustomAgentsView = Page<{ total: number }, CustomAgent>;
/** Chief's Dashboard: the stat row, the weekly chart, the breakdown by agent (rows). */
export type ChiefDashboardView = Page<{
  stats: (Omit<ResultStat, "value"> & { value: string })[];
  chart: { value: string; caption: string; data: { label: string; all: number; abm: number; search: number }[] };
  table: TableSummary;
  /** Why there are no numbers yet (no CRM, its first sync still loading, or failing); null or absent when there are. */
  empty?: "crm" | "loading" | "failing" | null;
  /** The CRM the numbers come from ("HubSpot"), when one is linked. */
  crmName?: string;
}, TRow>;
/** The Library's counts (its items are the registries' list endpoints). */
/** One saved thing in the Library, with its own count: the index never depends on another agent's data being loaded. */
export type LibraryIndexRow = { id: string; kind: string; name: string; by: string; rows: number; updated: string; list?: ListId; params?: Params; open?: string };
/** One saved set-up of an agent (Settings and each agent's set-up panels): `value` is what the form saved, null before. */
export type FrameSetupView = Page<{ agent: string; part: string; value: unknown; saved: boolean }>;
/** What the first run's site read learned: each fact with the page it came from (sources: field → "/path"). */
export type SiteFacts = {
  name?: string; sell: string; buyers: { name: string; titles?: string; size?: string; industry?: string }[]; proof: string[];
  competitors: { name: string; site?: string; guess?: boolean }[]; tone: string; topics: string[]; keywords: string[]; market: string; /** The site gave no sign of the country: `market` is our guess. */ marketGuessed?: boolean;
  sources: Record<string, string>; logo?: string; colour?: string;
};
/** A site read in progress: its live lines, then the facts (or why it failed; reason "no-ai" when no AI is set up). */
export type SiteRead = { state: "reading" | "done" | "failed"; lines: string[]; facts?: SiteFacts; error?: string; reason?: string; progress?: SiteReadProgress };
/** Where a whole-site read is: pages the site lists, planned, read (each with its kind), what failed, facts found, and
 *  when the AI started summing it up. Reads saved before it have only `lines`. */
export type SiteReadProgress = {
  phase: "listing" | "reading" | "thinking" | "done" | "failed"; found: number; planned: number; read: number;
  failed: string[]; pages: { path: string; kind: string; title?: string }[]; facts: string[]; thinkingSince?: string;
  /** Pages past the first 1,000 (or cut off by the time limit), read in the background: how many, and how it's going. */
  rest?: number; restState?: "queued" | "reading" | "done"; restFailed?: boolean;
  /** Pages the sitemap lists that aren't read: the same pages in other languages (`jobs`: reads saved before 0.1.8, when job pages were left out). */
  skipped?: { translations: number; jobs?: number };
};
/** The set-up parts a company can save, by agent (frame.saveSetup). */
export type SetupPart = { agent: "outbound" | "abm" | "linkedin" | "newsletter" | "creatives" | "pr" | "ads" | "search" | "chief"; part: string };
export type FrameLibraryView = Page<{ items: number; kinds: number; rows: number; schedules: number; byKind: Record<string, number>; competitors: { name: string; domain: string }[] }, LibraryIndexRow>;
/** The frame's demo competitor pages and campaign recipe (open by id until each agent wires its own). */
export type DemoCompetitor = { slug: string; name: string; domain: string; shared: number; beats: number; ai: string };
export type FrameCompetitorsView = Page<{ total: number }, DemoCompetitor>;
export type FrameRecipeView = Page<{ name: string }, RecipeStep>;
export type FrameProfileView = Page<{ profile: ProfileSpec }>;
export type FrameTeamChatsView = Page<{ people: Person[]; unread: number; mentions: number }, TeamChat>;

declare module "./shape" {
  interface ViewContracts {
    "frame.session": FrameSessionView;
    "frame.work": FrameWorkView;
    "frame.find": FrameFindView;
    "frame.agents": FrameAgentsView;
    "frame.flows": FrameFlowsView;
    "frame.board": FrameBoardView;
    "frame.activity": FrameActivityView;
    "frame.schedules": FrameSchedulesView;
    "frame.scheduledJobs": FrameScheduledJobsView;
    "frame.connections": FrameConnectionsView;
    "frame.team": FrameTeamView;
    "frame.company": FrameCompanyView;
    "frame.keys": FrameKeysView;
    "chief.results": ChiefResultsView;
    "frame.skills": FrameSkillsView;
    "frame.customAgents": FrameCustomAgentsView;
    "frame.teamChats": FrameTeamChatsView;
    "frame.chatHistory": FrameChatHistoryView;
    "frame.profile": FrameProfileView;
    "frame.competitors": FrameCompetitorsView;
    "frame.recipe": FrameRecipeView;
    "chief.dashboard": ChiefDashboardView;
    "chief.brief": ChiefBriefView;
    "chief.suggestions": ChiefSuggestionsView;
    "chief.suggestionPrefs": ChiefSuggestionPrefsView;
    "chief.inbox": ChiefInboxView;
    "chief.watchers": ChiefWatchersView;
    "chief.activity": ChiefActivityView;
    "chief.suggestStats": ChiefSuggestStatsView;
    "chief.weekly": ChiefWeeklyView;
    "chief.asks": ChiefAsksView;
    "chief.chat": ChiefChatView;
    "chief.chats": ChiefChatsView;
    "chief.drafts": ChiefDraftsView;
    "chief.plans": ChiefPlansView;
    "chief.memory": ChiefMemoryView;
    "chief.playbooks": ChiefPlaybooksView;
    "chief.playbookList": ChiefPlaybookListView;
    "chief.posts": ChiefPostsView;
    "frame.data": FrameDataView;
    "frame.dataRows": FrameDataRowsView;
    "chief.triggers": ChiefTriggersView;
    "chief.finder": Page<FinderSummary & { launchList: Launch[]; state: FinderGroup; counts: Record<FinderGroup, number>; today: FinderToday }, Booster>;
    "frame.library": FrameLibraryView;
    "frame.setup": FrameSetupView;
    /** A site read started by frame.readSite (param id). */
    "frame.siteRead": Page<SiteRead>;
    /** The demo carousel and ads every media agent shows (post previews, Creatives, Ads): in the frame so any agent can read them. */
    "frame.samples": MediaSamplesView;
  }
  interface ListContracts {
    "frame.launchCreatives": TablePage;
  }
  interface ActionContracts {
    "frame.addCustomAgent": Action<Omit<CustomAgent, "id" | "added">, CustomAgent>;
    "frame.updateCustomAgent": Action<{ id: string; patch: Partial<CustomAgent> }, { ok: true }>;
    "frame.removeCustomAgent": Action<{ id: string }, { ok: true }>;
    "frame.createTeamChat": Action<Omit<TeamChat, "id" | "msgs">, TeamChat>;
    "frame.postInChat": Action<{ chatId: string; thread?: string; msgs: TMsg[] }, { ok: true }>;
    "frame.updateChat": Action<{ id: string; patch: Partial<Pick<TeamChat, "name" | "goal" | "people" | "agents">> }, { ok: true }>;
    "frame.approveInChat": Action<{ chatId: string; msgId: string; done: string }, { ok: true; jobId?: string; failed?: string }>;
    "frame.editChatMessage": Action<{ chatId: string; msgId: string; text: string }, { ok: true }>;
    "frame.deleteChatMessage": Action<{ chatId: string; msgId: string }, { ok: true }>;
    /** Who's here and typing (sent to the chat's open tabs through the live channel; nothing is stored). */
    "frame.chatSignal": Action<{ chatId: string; kind: "here" | "leave" | "typing" | "stop" }, { ok: true }>;
    "frame.markChatRead": Action<{ id: string }, { ok: true }>;
    "frame.askInChat": Action<{ chatId: string; msgId: string; agent: string; ask: string; thread?: string; afterMs?: number }, { ok: true }>;
    "frame.tool.news": Action<Record<string, string>, TablePage>;
    "frame.addMoney": Action<{ amount: number }, { ok: true; balance?: number }>;
    "frame.saveSchedule": Action<{ id: string; state: Schedule["state"] }, { ok: true }>;
    "frame.switchCompany": Action<{ companyId: string }, { ok: true; role: "owner" | "editor" | "viewer" }>;
    /** The company's own facts (Settings › Company): any part given replaces that part. */
    "frame.saveCompany": Action<{ company?: Partial<Company>; brand?: Partial<Brand>; products?: Product[]; styles?: Style[]; icps?: Icp[]; facts?: Fact[]; writeIn?: string | null }, { ok: true }>;
    "frame.saveCompetitors": Action<{ competitors: { name: string; domain: string }[] }, { ok: true; total: number }>;
    /** A tool's connection as the company sees it (record and status); the sign-in itself is the provider's. */
    "frame.saveConnection": Action<{ id: string; tool: string; domain?: string; state: Conn["state"]; how?: "signin" | "key"; who?: string; sync?: string }, { ok: true }>;
    "frame.removeConnection": Action<{ id: string }, { ok: true }>;
    /** Start a tool's sign-in (Composio or Nango): the link to open, a dry run, or which setting is missing. */
    "frame.connectTool": Action<{ id: string }, { state: "missing" | "dry-run" | "link" | "not-here"; say?: string; url?: string; missing?: string[] }>;
    /** A tool's API key: kept sealed on the server, never sent back; the answer shows only its last 4 characters. */
    "frame.saveKey": Action<{ tool: string; key: string; for?: string }, { ok: true; masked: string }>;
    "frame.saveAdApp": Action<{ platform: "google-ads" | "linkedin"; values: Record<string, string> }, { ok: true }>;
    "frame.removeKey": Action<{ tool: string }, { ok: true }>;
    /** One agent's set-up part (ICPs, voice, topics, offers…): the form's value, read back with frame.setup. */
    "frame.saveSetup": Action<SetupPart & { value: unknown }, { ok: true }>;
    "frame.saveBoard": Action<{ cards: BoardCard[] }, { ok: true }>;
    /** The first open: a free look at the company's homepage (name, one line, logo) for the person to confirm. */
    "frame.peekSite": Action<{ url: string }, { ok: boolean; domain: string; site: string; name?: string; pitch?: string; logo?: string; error?: string }>;
    /** The first run: read the whole site on the company's own AI; poll frame.siteRead with the id. */
    "frame.readSite": Action<{ site: string }, { id: string }>;
    /** The first run: the read-back facts as the person corrected them (edited fields are theirs), and their CRM. */
    "frame.confirmProfile": Action<{ facts: SiteFacts; edited: string[]; crm?: string | null }, { ok: true }>;
    /** The signed-in person's own name. */
    "frame.saveMe": Action<{ name?: string; lang?: string }, { ok: true; name?: string; lang?: string | null }>;
    "frame.invite": Action<{ email: string; role: "owner" | "editor" | "viewer" }, { ok: true; emailed: boolean; link?: string; note?: string }>;
    "frame.skipSchedule": Action<{ id: string; undo?: boolean }, { ok: true; nextAt: string | null }>;
    "frame.setRole": Action<{ userId: string; role: "owner" | "editor" | "viewer" }, { ok: true; role: string }>;
    "frame.removeMember": Action<{ userId: string }, { ok: true; removed: string }>;
    /** Chief hands an ask to an agent through that agent's own actions (same endpoints, same roles). */
    /** Ask the AI: `via` desktop when the Mac app has a signed-in Claude Code, else server. `id` null = no AI here (demo). */
    "chief.suggestionDone": Action<{ id: string }, { ok?: true; open?: SuggestionOpen; said?: string; jobId?: string }>;
    "chief.suggestionHide": Action<{ id: string }, { ok?: true }>;
    "chief.suggestionUndo": Action<{ id: string }, { ok?: true }>;
    "chief.suggestionSpend": Action<{ id: string; cents: number }, { ok?: true; jobId?: string; open?: SuggestionOpen; said?: string }>;
    "chief.suggestionsRun": Action<Record<string, never>, { ok?: true }>;
    "chief.suggestionsMute": Action<{ kind: string; on: boolean }, { ok?: true; muted?: string[] }>;
    "chief.suggestionsQuiet": Action<{ from: number | null; to: number | null }, { ok?: true }>;
    "chief.suggestionsBrief": Action<{ at: string }, { ok?: true; briefAt?: string }>;
    "chief.suggestionsKeep": Action<{ kind: string }, { ok?: true }>;
    "chief.inboxSeen": Action<{ ids: string[]; notified?: string[] }, { ok?: true }>;
    "chief.suggestionAnswer": Action<{ id: string; answer: InboxAnswer; note?: string }, { ok?: true; said?: string; until?: string }>;
    "chief.watcherSet": Action<{ kind: string; on?: boolean; lane?: WatchLane; threshold?: number }, { ok?: true }>;
    "chief.watcherPreview": Action<{ kind: string; threshold?: number }, { count: number; samples: { at: string; line: string }[] }>;
    "chief.steer": Action<{ text: string }, { ok?: true; said: string; changed: { kind?: string; what: string }[] }>;
    "chief.suggestionPrefsSet": Action<Partial<SuggestionPrefsMore>, { ok?: true }>;
    "chief.pauseToday": Action<Record<string, never>, { until: string }>;
    /** Tools a company adds itself (Settings › Connections › Add a tool): an MCP server by address or, in the Mac app, a local command. */
    "tools.added": Action<Record<string, never>, AddedToolsView>;
    "tools.test": Action<AddedToolForm | { id: string }, { ok: boolean; tools?: AddedToolFound[]; error?: string }>;
    "tools.add": Action<AddedToolForm & { agents: string[] }, { ok: true; tool: AddedTool }>;
    "tools.remove": Action<{ id: string }, { ok: true }>;
    "tools.directory": Action<{ q?: string; cursor?: string }, { ready: boolean; rows: DirectoryTool[]; next?: string | null; total: number }>;
    "tools.connectApp": Action<{ slug: string }, { state: "link" | "on" | "need-key"; url?: string }>;
    "tools.clarity": Action<{ start?: boolean; /** Sign in with another account. */ other?: boolean; stop?: boolean; project?: string }, ClarityState>;
    "tools.setAgents": Action<{ id: string; agents: string[] }, { ok: true }>;
    "tools.setKind": Action<{ id: string; tool: string; kind: "read" | "change" }, { ok: true }>;
    "tools.runCall": Action<{ callId: string }, { ok: true; result?: string; failed?: string; changed?: string }>;
    "tools.declineCall": Action<{ callId: string }, { ok: true }>;
    "tools.run": Action<{ toolId: string; tool: string; agent: string; args: unknown }, { ok: true; said?: string }>;
    /** Yes / not now to work an agent asked to start in its chat (callId: the ask's id). */
    "chief.runCall": Action<{ callId: string; seen?: number }, { ok: true; jobId?: string; failed?: string; changed?: string }>;
    "chief.prepareAgain": Action<{ callId: string }, { ok: true }>;
    "chief.declineCall": Action<{ callId: string }, { ok: true }>;
    /** What the app may change outside on its own: off until an owner switches it on. */
    "effects.rules": Action<Record<string, never>, { ok: true; rules: Record<string, boolean> }>;
    /** After a restore: this one went out, or send it now. item "*": all still open. */
    "effects.restored": Action<{ card: string; item: string; outcome: "done" | "now" }, { ok: true; said: string }>;
    /** After a restore, when that couldn't be worked out: try again. `paused`: nothing goes out yet. */
    "effects.holdAgain": Action<Record<string, never>, { ok: true; paused: boolean }>;
    "effects.setRule": Action<{ rule: string; on: boolean }, { ok: true; rule: string; on: boolean }>;
    /** Approve the plan on its card: it starts (once), its schedule is made, step 1 goes to its agent. */
    "chief.startPlan": Action<{ id: string; version: number; /** The monthly limit as left on the card. */ limitUsd?: number }, { ok: true; already?: boolean; say?: string }>;
    "chief.planGoalSet": Action<{ id: string; kind?: string; name?: string; target?: number; source?: string }, { ok: true; measure: PlanGoal }>;
    "chief.goalNumber": Action<{ id: string; /** New since the last one, */ value?: number; day?: string; /** or the total so far. */ total?: number }, { ok: true; kept: number }>;
    "chief.raisePlanLimit": Action<{ id: string; from: number; to: number }, { ok: true; say: string }>;
    "chief.planAutoSpend": Action<{ id: string; on: boolean; usd?: number | null }, { ok: true; on: boolean; autoUsd: number; say: string }>;
    "chief.playbookOrder": Action<{ ids: string[] }, { ok: true }>;
    "chief.postAccountAdd": Action<{ platform: PostPlatform; handle: string }, { ok: true; id: string; error?: string | null }>;
    "chief.postAccountSet": Action<{ id: string; on: boolean }, { ok: true }>;
    "chief.postAccountRemove": Action<{ id: string }, { ok: true }>;
    "frame.dataUpdate": Action<{ id: string }, { ok: true; upToDate: boolean; note?: string | null }>;
    "frame.dataEvery": Action<{ id: string; minutes: number }, { ok: true }>;
    "frame.dataAll": Action<{ id: string; /** Keep the last 3 months only. */ keep?: boolean }, { ok: true }>;
    "chief.postsRead": Action<Record<string, never>, { ok: true; read: number }>;
    "chief.postsReview": Action<Record<string, never>, { ok: true; said: string; found: number }>;
    "chief.postResults": Action<{ platform: PostPlatform; posts: Record<string, string | number>[] }, { ok: true; saved: number; leftOut: number; where: string }>;
    "chief.lessonDecide": Action<{ id: string; state: "on" | "off" | "no"; rule?: string }, { ok: true; rule: string }>;
    "chief.skipChoice": Action<{ plan: string; occurrence: string; choice: "finish" | "anyway" | "skip" }, { ok: true; already?: boolean; choice: string; say?: string }>;
    /** The Chief's first message in a new company's first chat (said in `chat` once, unless post is false). */
    /** A second company of the person's, switched to at once; it opens with the first run. */
    "frame.addCompany": Action<{ name?: string }, { ok: true; id: string }>;
    "chief.ask": Action<{ agent: string; ask: string; via: "desktop" | "server"; model?: string; /** The conversation on screen, oldest first. */ history?: { role: "user" | "assistant"; text: string }[]; /** The chat it belongs to; the server keeps each chat's whole conversation. */ chatId?: string; /** One id per send: the same send again returns the first one's answer. */ clientKey?: string; /** Continue a stopped answer (its AI session carries on). */ continueFrom?: string }, { id: string | null; /** Desktop asks: the agent's open cards for the prompt. */ context?: string; /** Where it's answered: "server" for every new ask (the Mac app's own AI answers through the server). */ via?: "desktop" | "server" }>;
    /** The Mac app's answer to a desktop ask (or why it couldn't). */
    "chief.askDone": Action<{ id: string; text?: string; error?: string; by?: string }, { ok: true }>;
    "chief.stopAsk": Action<{ id: string }, { ok: true; already?: string }>;
    "chief.runEvents": Action<{ id: string; after?: number }, { state: string; events: RunEvent[] }>;
    "chief.memoryEdit": Action<{ id: string; text: string }, { ok: true }>;
    "chief.memoryForget": Action<{ id: string }, { ok: true }>;
    "chief.memoryAdd": Action<{ text: string; agent?: AgentKey }, { ok: true }>;
    "chief.memoryPin": Action<{ id: string; pinned: boolean }, { ok: true }>;
    "chief.renameChat": Action<{ chatId: string; title: string }, { ok: true }>;
    "chief.archiveChat": Action<{ chatId: string; archived: boolean }, { ok: true }>;
    "chief.deleteChat": Action<{ chatId: string }, { ok: true }>;
    "chief.delegate": Action<{ agent: string; ask: string }, { ok: true; did: string; action?: string; jobId?: string }>;
    /** A saved table's changes (the shared table, spec.saveAs): changed or added rows, removed rows, columns, Keep/Skip. */
    "table.save": Action<{ table: string; rows?: import("@/components/agent-ui/kit/table/types").TRow[]; removed?: string[]; cols?: import("@/components/agent-ui/kit/table/types").TCol[]; kept?: Record<string, "Keep" | "Skip"> }, { ok: true }>;
    "chief.draftPlaybook": Action<{ text?: string; id?: string; change?: string; /** Any goal: the plays agreed in the chat. */ picked?: Picked }, Playbook>;
    "chief.pickPlays": Action<{ text: string }, Picked>;
    "chief.logGoal": Action<{ id: string; value: number }, { ok: true }>;
    "chief.updatePlaybook": Action<{ id: string; patch: { name?: string; state?: "on" | "off" } }, { ok: true }>;
    "chief.testPlaybook": Action<{ id: string }, { jobId: string }>;
    "chief.setPlaybookTrigger": Action<{ id: string; event: TriggerEventName; stages?: string[]; minAmount?: number; field?: string; contains?: string; intents?: string[]; url?: string; paid?: boolean; dailyCap?: number; budgetId?: string | null; enabled: boolean }, { ok: true }>;
    /** These take a playbook's id, or { trigger } for any trigger (an agent's trg_…). */
    "chief.testPlaybookTrigger": Action<TriggerRef, { event: string | null; would: string }>;
    "chief.removePlaybookTrigger": Action<TriggerRef, { ok: true }>;
    "chief.sendTestHook": Action<TriggerRef, { event: string | null; would: string }>;
    "chief.checkPlaybookPage": Action<TriggerRef, { event: string | null; would: string }>;
    "chief.newHookAddress": Action<TriggerRef, { url: string }>;
    "chief.saveAgentTrigger": Action<{ trigger?: string; name?: string; agent: string; say: string; event: TriggerEventName; stages?: string[]; minAmount?: number; field?: string; contains?: string; intents?: string[]; url?: string; paid?: boolean; dailyCap?: number; budgetId?: string | null; enabled: boolean }, { id: string }>;
    "chief.setTriggerOn": Action<{ trigger: string; on: boolean }, { ok: true }>;
    "chief.deletePlaybook": Action<{ id: string }, { ok: true }>;
    "chief.askForStep": Action<{ id: string; key: string }, { ok: true }>;
    "chief.planGoal": Action<{ id: string }, { jobId: string }>;
    "chief.finderStep": Action<{ id: string; what: "findLaunches" | "readPeople" | "askToday" | "pick" | "addLaunches" | "removeLaunch" | "setPrice" | "setState" | "sendEmails" | "dmSent" | "warmed"; links?: string; key?: string; price?: string; state?: Booster["state"]; on?: boolean }, { jobId?: string; added?: number; removed?: number; ok?: boolean }>;
    "chief.editSteps": Action<{ id: string; keys: string[]; add?: string[]; words?: string }, Playbook>;
    "chief.approvePlan": Action<{ id: string }, { jobId: string }>;
    "frame.decideWork": Action<{ id: string; choice: "primary" | "secondary" }, { ok: true; said: string; jobId?: string }>;
    "frame.updateSchedule": Action<{ id: string; value: { frequency: "every15" | "hourly" | "every4h" | "every6h" | "daily" | "weekdays" | "weekly" | "biweekly" | "monthly" | "custom"; weekday?: number; monthDay?: number; time: string; on: boolean; unit?: "day" | "week" | "month"; every?: number; weekdays?: number[]; monthDays?: number[]; nth?: { n: number; weekday: number }; times?: string[] } }, { ok: true; nextAt: string | null }>;
    "frame.runSchedule": Action<{ id: string }, { ok: true; jobId: string }>;
    "frame.scheduleBudget": Action<{ id: string; budgetId: string | null }, { ok: true }>;
  }
}

export const frameContracts: AreaContracts = {
  area: "frame",
  views: {
    "frame.session": { summary: ["me", "company", "role", "groups"], note: "Who's signed in, the company, their role on it and the company switcher (greetings, menus, settings)" },
    "frame.find": { summary: ["q", "total"], note: "Find over the company's own work: chats, drafts, Work, notes, accounts, competitors" },
    "frame.work": { summary: ["needs", "running", "waiting", "scheduled", "done", "total", "label"], note: "Every agent's Work items: needs-you counts, the sidebar's Work · N, Chief's Work" },
    "frame.agents": { summary: ["total"], note: "The agents list: each row's needs, running, line" },
    "frame.flows": { summary: ["total"], note: "Every agent's flows (Run a flow, Flows panel, router)" },
    "frame.board": { summary: ["total"], note: "The plan board" },
    "frame.activity": { summary: ["total", "failed", "schedules"], note: "Runs: what ran, when, cost, why" },
    "frame.schedules": { summary: ["total", "on"], note: "Every schedule, editor shape (param agent: the agent's name)" },
    "frame.scheduledJobs": { summary: ["total", "on"], note: "Scheduled jobs with their state (Flows › Scheduled, Activity)" },
    "frame.connections": { summary: ["total", "on", "failing"], note: "Connected tools" },
    "frame.team": { summary: ["total", "invited", "budgets"], note: "Members and team budgets" },
    "frame.company": { summary: ["company", "brand", "styles", "icps", "products"], note: "Company facts, brand, styles, ICPs, what you sell" },
    "frame.keys": { summary: ["total"], note: "Keys for tools billed to you directly (masked)" },
    "chief.results": { summary: ["headline", "headlineNoCrm", "spend", "agentCards", "wins", "shipped"], note: "Chief's dashboard and results" },
    "frame.skills": { summary: ["total"], note: "Skills you can add as an agent" },
    "frame.customAgents": { summary: ["total"], note: "Agents added from a skill" },
    "frame.teamChats": { summary: ["people", "unread", "mentions"], note: "Team chats, people directory" },
    "frame.chatHistory": { summary: ["chatId"], note: "A chat's older messages, 50 a page (params chatId, before)", sample: { chatId: "launch" } },
    "chief.suggestionPrefs": { summary: ["kinds", "quietFrom", "quietTo", "briefAt", "weekendsOff", "urgentBreaksThrough", "pausedUntil", "knownChanges", "writer"], note: "Settings › Notifications: which kinds of suggestion are off, quiet hours, the morning brief's time, weekends, urgent breaks through, paused until, known changes, which AI writes" },
    "chief.inbox": { summary: ["away"], note: "The agents' own messages for the chats, by lane (now, next, digest), with why, one button, who wrote the words and whether it was shown or notified; away: one roll-up after the app was closed" },
    "chief.watchers": { summary: ["total"], note: "What I watch: each watcher's on/off, lane, threshold in words, 90-day count, acted/dismissed score, moved to the digest (param agent)" },
    "chief.activity": { summary: ["total"], note: "What the agents checked lately, one line each, including passes with nothing worth saying" },
    "chief.suggestStats": { summary: ["kinds"], note: "Per kind of suggestion: shown, acted, dismissed, ignored, expired and the share acted on" },
    "chief.suggestions": { summary: ["open_count", "checked_at", "brief", "brief_at"], note: "Suggestions from Chief of staff and the agents, made from data already in (menu bar panel, Chief's For today)" },
    "chief.brief": { summary: ["day", "quiet", "text", "source", "items"], note: "The morning briefing" },
    "chief.weekly": { summary: ["week", "headline", "text", "source", "numbers", "moves", "next"], note: "The weekly review, Mondays: last week's work per agent and what's first this week" },
    "chief.asks": { summary: ["total"], note: "Your recent asks in the chat and their answers (param chatId: one chat's)" },
    "chief.chat": { summary: ["chatId", "title", "agent", "more"], note: "One chat's messages, 50 a page, oldest first (params chatId, before)", sample: { chatId: "c-demo" } },
    "chief.chats": { summary: ["total", "agent"], note: "Your past chats with one agent, newest first (params agent, q, archived)", sample: { agent: "chief" } },
    "chief.drafts": { summary: ["total"], note: "Work your AI wrote in a chat and saved as a draft, newest first (param id: one)" },
    "chief.plans": { summary: ["total"], note: "The goals the Chief runs, as projects: each plan's steps, who does each, what they made, the schedule, spend against the limit" },
    "chief.memory": { summary: ["total"], note: "What the agents remember: notes from chats and ones you added, each with where it came from" },
    "chief.finder": { summary: ["launches", "people", "asked", "prices", "picked", "spent", "budget", "test", "launchList", "state", "counts", "today"], note: "An influencer playbook's finder (params id, state): launches, one group of the people who quoted or reposted them (300 at most), every group's count", sample: { id: "pb-launch" } },
    "chief.triggers": { summary: ["total", "on"], note: "Every trigger: the playbook it runs or the agent it asks, its When in words, on or off, its last run" },
    "chief.playbookList": { summary: ["total"], note: "The sidebar's Playbooks in the person's order: approved plans with several steps and written playbooks" },
    "frame.data": { summary: ["tools", "failing", "live", "inside"], note: "Data: each tool the numbers come from, and what is inside" },
    "frame.dataRows": { summary: ["table", "name", "what", "columns", "more", "offset"], note: "The newest rows of one table (params table, offset)", sample: { table: "fct_post" } },
    "chief.posts": { summary: ["accounts", "lessons", "review", "platforms", "enough", "igConnected", "newsletter"], note: "Their own published posts with their numbers, the accounts read, the lessons and the last review" },
    "chief.playbooks": { summary: ["total", "on", "steps"], note: "Playbooks written in plain English: their steps (can do · partly · not possible), on or off, the last test and run" },
    "chief.dashboard": { summary: ["stats", "chart", "table"], note: "Chief › Dashboard: stat cards, pipeline a week, pipeline by agent" },
    "frame.samples": { summary: ["deck", "ads"], note: "The carousel and ads shown in post previews, Creatives and Ads" },
    "frame.library": { summary: ["items", "kinds", "rows", "schedules", "byKind", "competitors"], note: "The Library index: every saved thing with its count, whichever agent made it" },
    "frame.siteRead": { summary: ["state", "lines"], note: "A first-run site read: live lines, then the facts (param id)", sample: { id: "demo" } },
    "frame.setup": { summary: ["agent", "part", "value", "saved"], note: "One saved set-up part of an agent (params agent, part)", sample: { agent: "pr", part: "topics" } },
    "frame.competitors": { summary: ["total"], note: "Demo competitor pages (?open=thing:ironclad)" },
    "frame.recipe": { summary: ["name"], note: "Demo campaign recipe (?open=recipe:…)" },
    "frame.profile": { summary: ["profile"], note: "An agent's profile card (param agent: chief or an added agent's id)", sample: { agent: "chief" } },
  },
  lists: {
    "frame.launchCreatives": { summary: ["name", "noun", "total", "columns"], note: "Library › Creatives › Launch creatives" },
  },
  actions: {
    "frame.addCustomAgent": { note: "Add an agent from a skill" },
    "frame.updateCustomAgent": { note: "Change an added agent (accept an update, rename)" },
    "frame.removeCustomAgent": { note: "Remove an added agent" },
    "frame.createTeamChat": { note: "New team chat" },
    "frame.postInChat": { note: "Post messages in a team chat or a thread" },
    "frame.updateChat": { note: "Rename a chat, change its goal, people or agents" },
    "frame.approveInChat": { note: "Approve an agent's card in a team chat (runs the action it proposes, as you)" },
    "frame.editChatMessage": { note: "Change your own message", sample: { chatId: "launch", msgId: "m1", text: "Updated" } },
    "frame.deleteChatMessage": { note: "Delete your own message", sample: { chatId: "launch", msgId: "m1" } },
    "frame.chatSignal": { note: "Say you're here, leaving or typing in a chat (live only, nothing stored)", sample: { chatId: "launch", kind: "typing" } },
    "frame.markChatRead": { note: "Mark a team chat read" },
    "frame.askInChat": { note: "Ask an agent in a team chat; it answers into the thread" },
    "frame.tool.news": { price: "$0.02 a search", note: "Tool: news search" },
    "frame.addMoney": { note: "Add money to the wallet (card; 4% + $0.40 fee)" },
    "frame.saveSchedule": { note: "Pause, resume or change a scheduled job" },
    "frame.switchCompany": { note: "Work in another company of the same person (the company switcher)", sample: { companyId: "fernway" } },
    "frame.saveCompany": { note: "Save the company's facts: name, site, pitch, market, brand, products, styles, ICPs, facts", sample: { company: { pitch: "Contract software for small teams" } } },
    "frame.saveCompetitors": { note: "Save the company's competitors (name, domain)", sample: { competitors: [{ name: "Juro", domain: "juro.com" }] } },
    "frame.saveConnection": { note: "Save a tool's connection record and status", sample: { id: "hubspot", tool: "HubSpot", state: "on", how: "signin" } },
    "frame.removeConnection": { note: "Remove a tool's connection record", sample: { id: "hubspot" } },
    "frame.connectTool": { note: "Start a tool's sign-in from Connections (Composio or Nango); says what's missing when it can't", sample: { id: "gsc" } },
    "frame.saveKey": { note: "Save a tool's API key (sealed on the server, never sent back)", sample: { tool: "Firecrawl", key: "not-a-real-key-1234" } },
    "frame.saveAdApp": { note: "Save the company's own Google Ads or LinkedIn developer app (sealed, never sent back)", sample: { platform: "linkedin", values: { client_id: "not-real", client_secret: "not-real-either" } } },
    "frame.removeKey": { note: "Remove a tool's API key", sample: { tool: "Apollo" } },
    "frame.saveSetup": { note: "Save one agent's set-up part (ICPs, voice, topics, offers…)", sample: { agent: "pr", part: "topics", value: ["contract software"] } },
    "frame.saveBoard": { note: "Save the plan board's cards", sample: { cards: [] } },
    "frame.peekSite": { note: "Read a company's homepage for its name, one line and logo (free, nothing saved)", sample: { url: "example.com" } },
    "frame.readSite": { note: "Read the company's whole site on its own AI (first run); answers an id for frame.siteRead", sample: { site: "example.com" } },
    "frame.confirmProfile": { note: "Save the first run's read-back facts as corrected, and the CRM", sample: { facts: { sell: "", buyers: [], proof: [], competitors: [], tone: "", topics: [], keywords: [], market: "", sources: {} }, edited: [], crm: null } },
    "frame.saveMe": { note: "Save your own name, or your language (a code, \"\" for the Mac's)", sample: { name: "Jordan Hale" } },
    "frame.skipSchedule": { note: "Skip a schedule's next run (undo puts it back)", sample: { id: "" } },
    "frame.setRole": { note: "Change a teammate's role (owners; the last owner stays)", sample: { userId: "", role: "editor" } },
    "frame.removeMember": { note: "Take a teammate off the company (owners; their unused invite stops working)", sample: { userId: "" } },
    "frame.invite": { note: "Invite a teammate by email (owners): their role on this company and a one-use join link for 7 days, emailed when email is on, else given back to copy", sample: { email: "alex@example.com", role: "editor" } },
    "chief.suggestionDone": { note: "Do a suggestion (may answer the panel to open)", sample: { id: "s1" } },
    "chief.suggestionHide": { note: "Hide a suggestion for today", sample: { id: "s1" } },
    "chief.suggestionUndo": { note: "Put a done or hidden suggestion back", sample: { id: "s1" } },
    "chief.suggestionSpend": { note: "Yes to a paid suggestion at its price", sample: { id: "s1", cents: 36 } },
    "chief.suggestionsRun": { note: "Look at the data again for new suggestions (nothing paid runs)" },
    "chief.suggestionsMute": { note: "Turn a kind of suggestion off (on: true) or back on", sample: { kind: "search.rankDrop", on: true } },
    "chief.suggestionsQuiet": { note: "Quiet hours, local hours from–to (both null: none): no notifications then", sample: { from: 20, to: 8 } },
    "chief.suggestionsBrief": { note: "The morning brief's time, HH:MM in the company's time zone, or off", sample: { at: "08:30" } },
    "chief.suggestionsKeep": { note: "After \"Stop suggesting this?\": keep suggesting that kind (asks again only after 3 more hides)", sample: { kind: "search.rankDrop" } },
    "chief.inboxSeen": { note: "Mark the agents' messages shown in a chat (ids) or sent as a desktop notification (notified)", sample: { ids: ["in1"] } },
    "chief.suggestionAnswer": { note: "Not now, Already done, Not useful or Wrong on an agent's message: answers the line to show and until when", sample: { id: "in1", answer: "not_now" } },
    "chief.watcherSet": { note: "Turn a watcher on or off, move it between now, digest and off, or change its threshold", sample: { kind: "search.pageClicks", lane: "digest" } },
    "chief.watcherPreview": { note: "How often a watcher would have spoken in the last 90 days at this threshold, with sample lines (nothing is sent)", sample: { kind: "search.pageClicks", threshold: 20 } },
    "chief.steer": { note: "Change what the agents tell you in plain words (\"tell me less about rankings\"): answers what changed", sample: { text: "tell me less about rankings" } },
    "chief.suggestionPrefsSet": { note: "Weekends off, urgent can break through, known changes (date ranges), which AI writes", sample: { weekendsOff: true } },
    "chief.pauseToday": { note: "Pause suggestions until tomorrow morning" },
    "tools.added": { note: "Tools the company added (MCP servers): their tools with read/change labels, which agents use them, the latest calls; never a key" },
    "tools.test": { note: "Test connection: list a tool's tools (a saved one by id, or the form before saving)" },
    "tools.add": { note: "Add a tool (tested first; key or headers kept sealed)" },
    "tools.remove": { note: "Remove an added tool and its key" },
    "tools.clarity": { note: "Microsoft Clarity: sign in in this computer's browser, pick the company's project, or how it's going" },
    "tools.setAgents": { note: "Which agents may use an added tool" },
    "tools.setKind": { note: "Flip a tool between read (runs freely) and change (asks first)" },
    "tools.runCall": { note: "Yes to an agent's change through an added tool: it runs now" },
    "tools.run": { note: "Yes to a change an agent proposed in a chat, through an added tool: it runs now" },
    "tools.declineCall": { note: "Not now to an agent's change through an added tool" },
    "chief.prepareAgain": { note: "A card nobody answered in 30 days: checked against today's price and state, and waiting for a yes again" },
    "chief.runCall": { note: "Yes to work an agent asked to start in chat (sends, posts, spends): it starts now, as you" },
    "chief.declineCall": { note: "Not now to work an agent asked to start in chat" },
    "effects.rules": { note: "What the app may change outside on its own (standing rules, all off at first)" },
    "effects.restored": { note: "Answer something held after a backup was restored" },
    "effects.holdAgain": { note: "Try again to hold what may have gone out before a restore" },
    "effects.setRule": { note: "Switch a standing rule on or off (owner)" },
    "chief.startPlan": { note: "Approve a goal's plan: it starts once, its schedule is made and step 1 goes to its agent" },
    "chief.planGoalSet": { note: "What a playbook is for (demos booked, website visits, post views…), its target, and where that is counted" },
    "chief.goalNumber": { note: "The number a playbook is judged on, given by the person when nothing connected counts it" },
    "chief.raisePlanLimit": { note: "The person's yes to a higher monthly limit: from the old one shown to the new one; a plan or step the limit stopped carries on" },
    "chief.planAutoSpend": { note: "A plan's \"Spend up to $X a month without asking\" switch: paid data, pictures, videos and research inside the plan are approved automatically while they fit; sends and posts still ask" },
    "chief.playbookOrder": { note: "The order of the playbooks in the sidebar, the most important first (the Chief is told it)" },
    "chief.postAccountAdd": { note: "Read this account's own posts once a day (its price is on the button); reads it now" },
    "chief.postAccountSet": { note: "Daily reads of an account on or off" },
    "chief.postAccountRemove": { note: "Remove an account and the posts read from it" },
    "frame.dataUpdate": { note: "Read a connected tool again now", sample: { id: "google_ads" } },
    "frame.dataAll": { note: "Copy the rest of a large CRM now, past half of Composio's free calls", sample: { id: "hubspot" } },
    "frame.dataEvery": { note: "How often a connected tool is read", sample: { id: "google_ads", minutes: 1440 } },
    "chief.postsRead": { note: "Read the accounts now (not again within 10 minutes)" },
    "chief.postsReview": { note: "Look at the results now and suggest what to do differently" },
    "chief.postResults": { note: "Save numbers the person typed, pasted or uploaded for their posts" },
    "chief.lessonDecide": { note: "A lesson: use it from now on, stop using it, or no" },
    "chief.skipChoice": { note: "A repeating plan's skipped run: finish the last run first, run the new one now anyway, or skip it" },
    "frame.addCompany": { note: "Add a company from the company menu: made, switched to, set up with the first run" },
    "chief.ask": { note: "Ask the AI (in the Mac app the model picked or Auto's for the job; else the company AI, model = a Claude model id or Auto)" },
    "chief.askDone": { note: "The Mac app returns a desktop ask's answer and which model gave it" },
    "chief.stopAsk": { note: "Stop a running answer or job (the CLI's whole process group); a chat answer keeps its text" },
    "chief.runEvents": { note: "A run's events after a seq: text as it arrives, tool steps, retries, the end" },
    "chief.memoryEdit": { note: "Change a note the agents remember" },
    "chief.memoryForget": { note: "The agents forget a note" },
    "chief.memoryAdd": { note: "Add a note every agent remembers (or one agent)" },
    "chief.memoryPin": { note: "Put a note in every chat's prompt, or take it out" },
    "chief.renameChat": { note: "Rename one of your chats" },
    "chief.archiveChat": { note: "Archive one of your chats, or bring it back" },
    "chief.deleteChat": { note: "Delete one of your chats for good" },
    "chief.delegate": { note: "Chief hands an ask to an agent (runs that agent's action)" },
    "table.save": { note: "Save a table's edits (rows, columns, Keep/Skip) for everyone" },
    "chief.draftPlaybook": { note: "Write a playbook in plain English (or change one in words): the steps it becomes, each can do · partly · not possible", sample: { text: "1. Watch https://www.linkedin.com/company/acme-legal/ for who comments\n2. Judge their ICP fit\n3. Reps send a connect request" } },
    "chief.updatePlaybook": { note: "Rename a playbook, or turn it on (a daily run) or off" },
    "chief.setPlaybookTrigger": { note: "Run a playbook when a CRM deal is created, moves stage, is won or lost, a form or webhook arrives, a reply comes in (only some kinds) or a watched page changes, with stage and amount filters, a daily limit and the budget it pays from" },
    "chief.testPlaybookTrigger": { note: "What a playbook's trigger would do with the last CRM event it matches; nothing runs" },
    "chief.checkPlaybookPage": { note: "Look at a playbook's watched page now (free; the paid reader under $0.01 if switched on for it) and say what changed and what it would do" },
    "chief.sendTestHook": { note: "Send a sample form (or a sample reply) to a playbook's address and say what it would do; nothing runs" },
    "chief.newHookAddress": { note: "A new webhook address for a playbook; the old one stops at once" },
    "chief.removePlaybookTrigger": { note: "Stop running a playbook when something happens (or remove an agent's trigger)" },
    "chief.saveAgentTrigger": { note: "When something happens (the same events as a playbook's), ask an agent to do something: its proposal waits on Work for a yes, else its answer lands on Work" },
    "chief.setTriggerOn": { note: "Switch any trigger on or off from Schedules & triggers" },
    "chief.testPlaybook": { note: "Test a playbook on 10 people: what each step would do, nothing sent or spent (a job)" },
    "chief.deletePlaybook": { note: "Delete a playbook and its schedule" },
    "chief.askForStep": { note: "Ask our team for a step no catalogue step does (it waits on Work)" },
    "chief.finderStep": { note: "An influencer playbook's finder: launches picked or pasted, who boosted them, today's DMs on the X account's ramp (the person sends each), price-ask emails through their Instantly or Smartlead inboxes, prices, picks within budget" },
    "chief.logGoal": { note: "Any goal: today's number (or 1 for done), logged by the customer; the review runs again" },
    "chief.pickPlays": { note: "Any goal: which plays and tools get there, picked by the company's AI from every agent's plays; parts nothing covers listed with why", sample: { text: "Get on 20 podcasts by June." } },
    "chief.editSteps": { note: "A playbook's own steps: reorder, remove, add from every step we can run, or describe one in words" },
    "chief.planGoal": { note: "A goal playbook: research, then the plan to approve (a job; its usual cost is shown first)" },
    "chief.approvePlan": { note: "Approve a goal playbook's plan: it turns on and the daily review starts" },
    "frame.decideWork": { note: "A Work card's button: runs what the card was made with (a job, a to-do done, not now → marketing decides), then the card moves to Done" },
    "frame.updateSchedule": { note: "Save a schedule from the editor (how often, day, time, on)" },
    "frame.runSchedule": { note: "Run a schedule's job now (its price is on Run now)" },
    "frame.scheduleBudget": { note: "Which budget a schedule's runs pay from (null = whoever set it up)" },
  },
};
