// Every state in phase-a/frame/flows.md (F0–F26 + the shared states, §0.2) as one entry with its own address, so each
// can be opened, clicked through and screenshotted. `/agent?state=<id>` (Chief of staff), or the page named in `page`.
// Texts are the exact words from flows.md / dashboards.md.
import type { Work } from "./steps-card";
import type { AgentDef, BlobState } from "@/components/agent-ui/kit";
import { greetingLine } from "@/components/agent-ui/kit/greeting";
import type { CardSpec, Step } from "./cards";
import type { AgentKey } from "./registry";
import { walletOn } from "@/lib/mode";

/** `ask`: an ask sent to the AI (chief.ask id); its words come from chief.asks when it's answered. */
export type Msg = { you: string } | { from?: AgentKey; say?: string | string[]; card?: CardSpec; face?: BlobState; ask?: string; /** Working on it: the animated Thinking line with this label. */ thinking?: string; /** What it did so far, and Stop, in one block with that line. */ work?: Work };
export type Scene = {
  id: string; flow: string; title: string;
  page?: "chief" | "signin" | "setup" | "share" | "agent";
  /** For page "agent": which agent. */
  agent?: AgentKey;
  msgs?: Msg[];
  open?: string[]; x?: boolean; profile?: boolean;
  settings?: string;
  greeting?: "home" | "short" | "none" | "loading" | "new" | "fresh";
  full?: "paused" | "loading";
  offline?: boolean;
  role?: "owner" | "editor" | "viewer";
  agents?: Partial<Record<AgentKey, Partial<AgentDef>>>;
  /** Extra address bits for pages outside the Chief (setup step, share kind). */
  q?: string;
};

const you = (t: string): Msg => ({ you: t });
const cos = (say?: string | string[], card?: CardSpec, face?: BlobState): Msg => ({ from: "chief", say, card, face });
const ag = (from: AgentKey, say?: string | string[], card?: CardSpec, face?: BlobState): Msg => ({ from, say, card, face });

const ARTICLE: Step[] = [{ name: "Keyword", s: "done" }, { name: "Brief", price: "$0.04", s: "done" }, { name: "You approve the outline", s: "now" }, { name: "Your AI writes" }, { name: "You review the draft" }, { name: "Publish" }];
const at = (steps: Step[], i: number, s: Step["s"] = "now"): Step[] => steps.map((x, j) => ({ ...x, s: j < i ? "done" : j === i ? s : undefined }));

const ALL_SCENES: Scene[] = [
  // ---------------------------------------------------------------- the frame + shared states (§0, §0.2)
  { id: "home", flow: "Frame", title: "Chief of staff: Home (greeting + Needs you across agents)", greeting: "home" },
  { id: "fresh-chat", flow: "Frame", title: "Fresh chat: one question, 3 quiet suggestions", greeting: "fresh" },
  { id: "loading", flow: "Shared states", title: "Loading (first paint): frame shapes + skeleton rows", full: "loading" },
  { id: "loading-slow", flow: "Shared states", title: "Loading over 5 s: Still loading…", greeting: "loading" },
  { id: "empty", flow: "Shared states", title: "Empty: nothing needs you", greeting: "short", msgs: [cos(undefined, { k: "needs", empty: "2 running" })], open: ["work:empty"] },
  { id: "running", flow: "Shared states", title: "Running: flow card with the current step", greeting: "short", agents: { search: { needs: 0, running: 1 } }, msgs: [you("Write about contract renewal checklists"), ag("search", "Search will do this. Reading the top 10 now.", { k: "flow", from: "search", name: "Write an article · contract renewal checklist", steps: at(ARTICLE, 1), line: "Reading your competitors · 6 of 10 pages…", meta: "Step 2 of 6 · $0.02 so far" }, "thinking")], open: ["work"] },
  { id: "needs-you", flow: "Shared states", title: "Needs you: decision card", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Approve the outline: Clause library guide", line: "9 headings, 1,800 words, answers 6 buyer questions. Your AI writes after you approve.", primary: "Approve the outline", secondary: "Edit", result: "Approved · your AI is writing" }, "needs")] },
  { id: "waiting", flow: "Shared states", title: "Waiting on someone", greeting: "short", msgs: [ag("outbound", undefined, { k: "decide", from: "outbound", title: "Sent to Jordan to approve: Legal-ops sequence", line: "Waiting for Jordan since Tue · reminded today 9:00", primary: "Remind Jordan", secondary: "Take it back", result: "Reminded Jordan" }, "waiting")], open: ["work"] },
  { id: "done", flow: "Shared states", title: "Done: card turns calm green", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Publish: Contract approval workflow", state: "done", result: "Published · fernway.io/guides/contract-approval-workflow", primary: "Publish" }, "done")] },
  { id: "failed-provider", flow: "Shared states", title: "Failed: provider (tool names yes, gateway never)", greeting: "short", msgs: [ag("search", undefined, { k: "stop", from: "search", job: "reading your competitors", reason: "DataForSEO didn't answer and the backup (Ahrefs) failed too.", fix: "Try again", fixPrice: "$0.22" }, "stopped")] },
  { id: "failed-timeout", flow: "Shared states", title: "Failed: timeout", greeting: "short", msgs: [ag("abm", undefined, { k: "stop", from: "abm", job: "scoring 60 accounts", reason: "It took too long and we stopped it. Nothing was charged.", fix: "Try again", fixPrice: "$0.42" }, "stopped")] },
  { id: "failed-ai-silent", flow: "Shared states", title: "Failed: their AI silent", greeting: "short", msgs: [ag("search", undefined, { k: "stop", from: "search", job: "the draft of Clause library guide", reason: "Your AI didn't answer in 10 minutes. Your comments are kept.", fix: "Send your comments again", fixPrice: undefined }, "stopped")] },
  { id: "failed-permission", flow: "Shared states", title: "Failed: no permission", role: "editor", greeting: "short", msgs: [ag("abm", undefined, { k: "decide", from: "abm", title: "Hand Brightwell Legal to Jordan", line: "You can view ABM but not approve. Ask Sarah to approve, or ask for access.", primary: "Ask Sarah to approve", secondary: "Ask for access", result: "Sent to Sarah" })] },
  { id: "failed-job-lost", flow: "Shared states", title: "Failed: job lost after 6 h", greeting: "short", msgs: [ag("linkedin", undefined, { k: "stop", from: "linkedin", job: "carousel: 5 clauses to check", reason: "It stopped before it finished. Nothing was charged for the unfinished part.", fix: "Try again", fixPrice: "$0.12" }, "stopped")] },
  { id: "wallet-empty", flow: "Shared states", title: "Wallet empty: before queueing, Add money in place", greeting: "short", msgs: [you("Run the keyword plan"), ag("search", undefined, { k: "money", need: "$0.20", have: "$0.04" }, "stopped")] },
  { id: "budget-used", flow: "Shared states", title: "Budget used up", role: "editor", greeting: "short", msgs: [ag("outbound", undefined, { k: "decide", from: "outbound", title: "Outbound budget is used up for December", line: "It resets Jan 1.", primary: "Ask Sarah for more", secondary: "Pay from Everything else", result: "Asked Sarah for $50" }, "stopped")] },
  { id: "connection-missing", flow: "Shared states", title: "Connection missing (D14 inside the step)", greeting: "short", msgs: [you("Which pages are losing clicks?"), ag("search", undefined, { k: "connect", from: "search", tool: "Search Console", line: "Connect Search Console to see clicks.", waiting: "1 waiting" })] },
  { id: "connection-broken", flow: "Shared states", title: "Connection broken (D21)", greeting: "short", agents: { linkedin: { stopped: "LinkedIn signed out" } }, msgs: [ag("linkedin", undefined, { k: "stop", from: "linkedin", job: "posting", reason: "LinkedIn signed out · 2 posts held.", fix: "Reconnect LinkedIn", fixPrice: undefined }, "stopped")] },
  { id: "ai-not-connected", flow: "Shared states", title: "AI not connected: writing waits", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "your AI", line: "Connect your AI so it can write ‘Clause library guide’.", waiting: "1 draft waiting", key: true })] },
  { id: "ai-not-connected-ask", flow: "Shared states", title: "AI not connected: free question", greeting: "short", msgs: [you("Why did our traffic dip in November?"), cos("Connect your AI to ask free questions. These are closest:", { k: "closest", flows: ["search.rankings", "chief.results", "search.refresh"] })] },
  { id: "teammate-edit", flow: "Shared states", title: "Teammate (edit only): Send to Jordan to approve", role: "editor", greeting: "short", msgs: [ag("outbound", undefined, { k: "decide", from: "outbound", title: "Approve 38 emails · Legal ops Q1", line: "You can edit these. Jordan approves.", primary: "Send to Jordan to approve", secondary: "Edit", result: "Waiting for Jordan" })] },
  { id: "teammate-view", flow: "Shared states", title: "Teammate (view only): read-only cards", role: "viewer", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Approve the outline: Clause library guide", line: "9 headings, 1,800 words.", state: "readonly", result: "Sarah decides this", primary: "Approve" })] },
  { id: "refresh-payment", flow: "Shared states", title: "Refresh mid-payment: Adding $100…", greeting: "short", msgs: [ag("search", undefined, { k: "money", state: "adding" })] },
  { id: "two-people", flow: "Shared states", title: "Two people: already decided", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Approve the outline: Clause library guide", state: "done", result: "Sarah already approved this at 10:42", primary: "Approve" })] },
  { id: "stale", flow: "Shared states", title: "Stale save: changed since you opened it", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "This changed since you opened it", line: "Jordan edited the outline at 10:51.", primary: "Reload", result: "Reloaded" })] },
  { id: "huge", flow: "Shared states", title: "Huge lists: Work with 212 needs-you items", greeting: "short", msgs: [cos(undefined, { k: "needs", grouped: true })], open: ["work:huge"] },
  { id: "offline", flow: "Shared states", title: "Offline: composer disabled", offline: true, greeting: "home" },

  // ---------------------------------------------------------------- F0 get in
  { id: "signin", flow: "F0 Get in", title: "Sign in", page: "signin" },
  { id: "signin-wrong-password", flow: "F0 Get in", title: "Wrong password", page: "signin" },
  { id: "signin-code", flow: "F0 Get in", title: "Code sent", page: "signin" },
  { id: "signin-code-expired", flow: "F0 Get in", title: "Code expired", page: "signin" },
  { id: "signin-not-approved", flow: "F0 Get in", title: "Not on a company yet", page: "signin" },
  { id: "signin-request-sent", flow: "F0 Get in", title: "Request sent", page: "signin" },
  { id: "join", flow: "F0 Get in", title: "Join from an invite", page: "signin" },
  { id: "join-expired", flow: "F0 Get in", title: "Invite expired", page: "signin" },
  { id: "join-used", flow: "F0 Get in", title: "Invite already used", page: "signin" },
  { id: "join-off", flow: "F0 Get in", title: "Invite turned off", page: "signin" },
  { id: "company-paused", flow: "F0 Get in", title: "Company paused (full frame)", full: "paused" },

  // ---------------------------------------------------------------- F1 first run
  { id: "setup-website", flow: "F1 Setup", title: "Step 1 · Your website (empty, button disabled)", page: "setup" },
  { id: "setup-bad-url", flow: "F1 Setup", title: "Bad URL", page: "setup" },
  { id: "setup-reading", flow: "F1 Setup", title: "Reading your site (Setup panel filling)", page: "setup" },
  { id: "setup-unreachable", flow: "F1 Setup", title: "Site unreachable", page: "setup" },
  { id: "setup-thin", flow: "F1 Setup", title: "Thin site (<3 pages)", page: "setup" },
  { id: "setup-wallet", flow: "F1 Setup", title: "Wallet empty (live)", page: "setup" },
  { id: "setup-payment", flow: "F1 Setup", title: "Payment in progress", page: "setup" },
  { id: "setup-company", flow: "F1 Setup", title: "Step 3 · Company card", page: "setup" },
  { id: "setup-buyers", flow: "F1 Setup", title: "Step 4 · Who do you sell to (ICP cards)", page: "setup" },
  { id: "setup-competitors", flow: "F1 Setup", title: "Step 5 · Competitors", page: "setup" },
  { id: "setup-team", flow: "F1 Setup", title: "Step 6 · Meet your team (nothing ticked)", page: "setup" },
  { id: "setup-managed", flow: "F1 Setup", title: "Managed: approve your setup", page: "setup" },
  { id: "setup-start", flow: "F1 Setup", title: "Step 7 · Start: each agent's first card", greeting: "none", msgs: [cos("You're set up. Here's where each agent starts.", undefined, "done"), ag("search", undefined, { k: "decide", from: "search", title: "Run your first keyword plan", line: "Reads fernway.io and 4 competitors, then lists what to write next.", price: "$0.20", primary: "Run your first keyword plan", result: "Running" }), ag("linkedin", undefined, { k: "connect", from: "linkedin", tool: "LinkedIn", line: "Connect LinkedIn so posts can go out after you approve them." })] },
  { id: "setup-teammate-join", flow: "F1 Setup", title: "Teammate joining a set-up company", role: "editor", greeting: "none", msgs: [cos(undefined, { k: "welcome", name: "Marcus", can: "You can edit LinkedIn and Outbound and post on LinkedIn as yourself; Jordan approves. You see ABM hand-offs for your accounts." })] },

  // ---------------------------------------------------------------- F2 daily check
  { id: "needs-empty", flow: "F2 Daily check", title: "Nothing needs you (2 running)", greeting: "short", msgs: [cos(undefined, { k: "needs", empty: "2 running" })] },
  { id: "new-workspace", flow: "F2 Daily check", title: "New workspace: setup card", greeting: "none", msgs: [cos(greetingLine("Sarah", 0, new Date(2026, 11, 7, 9)), { k: "setup-left" })] },
  { id: "decided-elsewhere", flow: "F2 Daily check", title: "Item decided elsewhere (Done by Marcus)", greeting: "short", msgs: [cos(undefined, { k: "needs", fading: "Done by Marcus" })] },
  { id: "needs-huge", flow: "F2 Daily check", title: "200+ items: grouped by agent, bulk where allowed", greeting: "short", msgs: [cos(undefined, { k: "needs", grouped: true })] },
  { id: "needs-teammate", flow: "F2 Daily check", title: "Teammate: own items first, Sarah's read-only", role: "editor", greeting: "short", msgs: [cos(undefined, { k: "needs", teammate: true })], open: ["work:teammate"] },
  { id: "work", flow: "F2 Daily check", title: "Work panel (all agents)", open: ["work"] },
  { id: "work-x", flow: "F2 Daily check", title: "Work expanded", open: ["work"], x: true },
  { id: "work-board", flow: "F2 Daily check", title: "Work › Board view", open: ["work:board"], x: true },
  { id: "work-loading", flow: "F2 Daily check", title: "Work loading", open: ["work:loading"] },
  { id: "work-new", flow: "F2 Daily check", title: "Work on a new workspace", open: ["work:new"] },

  // ---------------------------------------------------------------- F3 weekly review
  { id: "review-card", flow: "F3 Weekly review", title: "Monday card: 3 moves, 1 bet", greeting: "short", msgs: [cos("Your Monday review is ready.", { k: "review" })] },
  { id: "review-doc", flow: "F3 Weekly review", title: "Review document (Ghost-style, Inter)", greeting: "short", msgs: [cos("Your Monday review is ready.", { k: "review" })], open: ["review"] },
  { id: "review-doc-x", flow: "F3 Weekly review", title: "Review document expanded", open: ["review"], x: true },
  { id: "review-none", flow: "F3 Weekly review", title: "Nothing put out yet", greeting: "short", msgs: [cos("No review yet: nothing has gone out. Your first one comes the Monday after.")] },
  { id: "review-no-ai", flow: "F3 Weekly review", title: "AI not connected: numbers only", greeting: "short", msgs: [cos(undefined, { k: "review", state: "numbers" })], open: ["review:numbers"] },
  { id: "review-ai-failed", flow: "F3 Weekly review", title: "AI failed", greeting: "short", msgs: [cos(undefined, { k: "review", state: "failed" })] },
  { id: "review-partial", flow: "F3 Weekly review", title: "Data partly missing", greeting: "short", msgs: [cos(undefined, { k: "review", state: "partial" })] },

  // ---------------------------------------------------------------- F4 ask
  { id: "ask-flow", flow: "F4 Ask", title: "Hand a job to an agent (flow card + price)", greeting: "short", msgs: [you("Refresh the pages that are losing clicks"), cos("Search will do this. 3 pages lost clicks for 4 weeks.", { k: "flow", from: "search", name: "Refresh 3 pages", steps: [{ name: "Pick the pages", s: "done" }, { name: "Score against top 10", price: "$0.01", s: "now" }, { name: "Refresh them", price: "$0.12" }, { name: "You review" }, { name: "Publish the updates" }], line: "Search runs it; you approve each rewrite.", open: "/agent/search" })] },
  { id: "ask-numbers", flow: "F4 Ask", title: "Numbers answer + Results", greeting: "short", msgs: [you("How are we doing this quarter?"), cos("Good quarter so far: pipeline up 18%, ABM and Search lead.", { k: "results" })], open: ["results"] },
  { id: "ask-free", flow: "F4 Ask", title: "Free question answered by your AI (sources on hover)", greeting: "short", msgs: [you("What should our December newsletter lead with?"), cos(["Lead with the Brightwell story: zero renewal misses in 3 months. It's your strongest proof and it ties to the clause library page that now ranks #3.", "Then the renewal checklist, and a short note on the January price change."])] },
  { id: "ask-no-ai", flow: "F4 Ask", title: "Free question, AI not connected", greeting: "short", msgs: [you("What should our December newsletter lead with?"), cos("Connect your AI to ask free questions. These are closest:", { k: "closest", flows: ["newsletter.issue", "chief.results", "chief.review"] })] },
  { id: "ask-unknown", flow: "F4 Ask", title: "Unknown: closest flows", greeting: "short", msgs: [you("Book me a flight to Austin"), cos("I can't do that one yet. These are closest:", { k: "closest", flows: ["chief.invite", "chief.tool", "chief.connect"] })] },
  { id: "ask-thinking", flow: "F4 Ask", title: "Thinking (blob thinking face + stop)", greeting: "short", agents: { chief: { running: 1, needs: 3 } }, msgs: [you("Which agent brought the most pipeline?"), cos(undefined, { k: "thinking" }, "thinking")] },
  { id: "ask-timeout", flow: "F4 Ask", title: "Timeout 90 s: Try again", greeting: "short", msgs: [you("Which agent brought the most pipeline?"), cos(undefined, { k: "thinking", slow: true }, "stopped")] },
  { id: "ask-no-data", flow: "F4 Ask", title: "No data for the question", greeting: "short", msgs: [you("How much pipeline did we create?"), cos("I don't have pipeline numbers yet. Connect your CRM to see them.", { k: "connect", from: "chief", tool: "HubSpot", line: "Pipeline, meetings and won deals." })] },
  { id: "ask-no-access", flow: "F4 Ask", title: "Teammate without access to an agent", role: "editor", greeting: "short", msgs: [you("How is ABM doing?"), cos("I can't show ABM to you. Ask Sarah for access.")] },

  // ---------------------------------------------------------------- F5 suggested changes
  { id: "suggest", flow: "F5 Suggested changes", title: "Suggested change (D18)", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Refresh ‘CLM software’: clicks down 31% in 4 weeks", price: "$0.04", primary: "Refresh it", secondary: "Not now", third: "Why", result: "Refresh started · step 1 of 5" })] },
  { id: "suggest-why", flow: "F5 Suggested changes", title: "Why: saw · matters · suggest · if yes · if no", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Refresh ‘CLM software’: clicks down 31% in 4 weeks", rows: [["Saw", "Clicks 412 → 284 in 4 weeks; position 6 → 9"], ["Matters", "It's your 3rd biggest page for buyers"], ["Suggest", "Rewrite against today's top 10, same address"], ["If yes", "$0.04 now; you review before it goes live"], ["If no", "It's kept in Activity; asked again in 4 weeks"]], price: "$0.04", primary: "Refresh it", secondary: "Not now", result: "Refresh started" })] },
  { id: "suggest-done-by", flow: "F5 Suggested changes", title: "Already done by someone", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Refresh ‘CLM software’", state: "done", result: "You started this on Tue.", primary: "Refresh it" })] },
  { id: "suggest-gone", flow: "F5 Suggested changes", title: "Page gone", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Refresh ‘CLM software’", state: "sent", result: "That page no longer exists, so this suggestion was closed.", primary: "Refresh it" })] },
  { id: "suggest-wallet", flow: "F5 Suggested changes", title: "Suggested change, wallet empty", greeting: "short", msgs: [ag("search", undefined, { k: "money", need: "$0.04", have: "$0.01" })] },

  // ---------------------------------------------------------------- F6 board
  { id: "board", flow: "F6 Board", title: "Board (large view)", open: ["board"], x: true },
  { id: "board-panel", flow: "F6 Board", title: "Board in the panel", open: ["board"] },
  { id: "board-empty", flow: "F6 Board", title: "Board, empty columns", open: ["board:empty"], x: true },
  { id: "board-confirm", flow: "F6 Board", title: "Drop into In progress: confirm with price", open: ["board:confirm"], x: true },
  { id: "board-blocked", flow: "F6 Board", title: "Drop not allowed: snaps back", open: ["board:blocked"], x: true },
  { id: "board-huge", flow: "F6 Board", title: "Board, 340 ideas", open: ["board:huge"], x: true },

  // ---------------------------------------------------------------- F7 results + dashboard
  { id: "results", flow: "F7 Results", title: "Results panel", greeting: "short", msgs: [you("How are we doing?"), cos(undefined, { k: "results" })], open: ["results"] },
  { id: "results-nocrm", flow: "F7 Results", title: "Results panel without a CRM", open: ["results:nocrm"] },
  { id: "dashboard", flow: "F7 Dashboard", title: "Executive dashboard (large view)", open: ["results"], x: true },
  { id: "dashboard-share", flow: "F7 Dashboard", title: "Share dialog", open: ["results:share"], x: true },
  { id: "dashboard-nocrm", flow: "F7 Dashboard", title: "No CRM: clicks, AI answers share, replies, spend", open: ["results:nocrm"], x: true },
  { id: "dashboard-empty", flow: "F7 Dashboard", title: "Empty (nothing connected)", open: ["results:empty"], x: true },
  { id: "dashboard-syncing", flow: "F7 Dashboard", title: "First sync running", open: ["results:syncing"], x: true },
  { id: "dashboard-partial", flow: "F7 Dashboard", title: "Partly connected", open: ["results:partial"], x: true },
  { id: "dashboard-failing", flow: "F7 Dashboard", title: "Sync failing (last good numbers, greyed)", open: ["results:failing"], x: true },
  { id: "dashboard-zero", flow: "F7 Dashboard", title: "No activity in period (a real zero)", open: ["results:zero"], x: true },
  { id: "dashboard-currency", flow: "F7 Dashboard", title: "Mixed currencies", open: ["results:currency"], x: true },
  { id: "dashboard-slow", flow: "F7 Dashboard", title: "Loading slow (>10 s)", open: ["results:slow"], x: true },
  { id: "share-view", flow: "F7 Dashboard", title: "Share view (public link, read-only)", page: "share", q: "view" },
  { id: "share-view-empty", flow: "F7 Dashboard", title: "Share view: nothing to show yet", page: "share", q: "empty" },
  { id: "share-off", flow: "F7 Dashboard", title: "Share link turned off", page: "share", q: "off" },
  { id: "share-domain", flow: "F7 Dashboard", title: "Domain-only link, wrong domain", page: "share", q: "domain" },

  // ---------------------------------------------------------------- F8 activity
  { id: "activity", flow: "F8 Activity", title: "Activity: spend, schedules, runs", greeting: "short", msgs: [you("What did we spend?"), cos("$412.30 this month across agents. Search is the biggest at $186.")], open: ["activity"] },
  { id: "activity-x", flow: "F8 Activity", title: "Activity expanded", open: ["activity"], x: true },
  { id: "activity-empty", flow: "F8 Activity", title: "Nothing has run yet", open: ["activity:empty"] },
  { id: "activity-noschedules", flow: "F8 Activity", title: "Nothing scheduled", open: ["activity:noschedules"] },
  { id: "activity-huge", flow: "F8 Activity", title: "Huge: grouped runs", open: ["activity:huge"], x: true },
  { id: "schedule-on", flow: "F8 Activity", title: "Turn a schedule on (D12 with price)", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Check AI answers every Friday", line: "Automatic, $0.24 a run, $1.04 a month. Pause or skip any week.", price: "$0.24 a run", primary: "Turn it on", secondary: "Not now", result: "On · next Fri 6:00" })] },

  // ---------------------------------------------------------------- F9–F11 company
  { id: "company", flow: "F9 Company", title: "Company › Brain", open: ["company:brain"] },
  { id: "company-notread", flow: "F9 Company", title: "Site not read yet", open: ["company:brain:notread"] },
  { id: "brand", flow: "F9 Company", title: "Company › Brand", open: ["company:brand"] },
  { id: "brand-check", flow: "F9 Company", title: "Check your brand (D18)", greeting: "short", msgs: [cos(undefined, { k: "brand-check" })] },
  { id: "brand-logo-error", flow: "F9 Company", title: "Logo too big / wrong type", open: ["company:brand:logo-error"] },
  { id: "style", flow: "F9 Company", title: "Company › Style", open: ["company:style"] },
  { id: "style-none", flow: "F9 Company", title: "No saved style", open: ["company:style:nostyle"] },
  { id: "knowledge", flow: "F10 Knowledge", title: "Knowledge (large view): Needs a look first", open: ["company:knowledge"], x: true },
  { id: "knowledge-panel", flow: "F10 Knowledge", title: "Knowledge in the panel", open: ["company:knowledge"] },
  { id: "knowledge-empty", flow: "F10 Knowledge", title: "Knowledge empty", open: ["company:knowledge:empty"] },
  { id: "knowledge-unreadable", flow: "F10 Knowledge", title: "File unreadable", open: ["company:knowledge:unreadable"] },
  { id: "facts-card", flow: "F10 Knowledge", title: "Batched learned facts (D18)", greeting: "short", msgs: [cos(undefined, { k: "facts", n: 4 })] },
  { id: "icps", flow: "F11 ICPs", title: "Company › ICPs", open: ["company:icps"] },
  { id: "icps-none", flow: "F11 ICPs", title: "No ICP yet", open: ["company:icps:noicp"] },
  { id: "icp-build", flow: "F11 ICPs", title: "Build an ICP: questions one at a time", greeting: "short", msgs: [you("Build an ICP from our customers"), cos("Question 1 of 4.", { k: "decide", title: "Which of these customers are a good fit?", line: "Brightwell Legal · Northwind Ops · Harbor & Pine · Mesa Health", primary: "All four", secondary: "Pick some", result: "Saved. Question 2: what size are they?" })] },

  // ---------------------------------------------------------------- F12 connect a tool
  { id: "connections", flow: "F12 Connections", title: "Connections", open: ["connections"] },
  { id: "connect-card", flow: "F12 Connections", title: "Connect at the moment of need (D14)", greeting: "short", msgs: [ag("abm", undefined, { k: "connect", from: "abm", tool: "HubSpot", waiting: "3 waiting", line: "ABM needs deals and contacts to score accounts.", key: false })] },
  { id: "connect-done", flow: "F12 Connections", title: "Back from sign-in: connected, step resumes", greeting: "short", msgs: [ag("abm", undefined, { k: "connect", from: "abm", tool: "HubSpot", state: "done", waiting: "3 waiting" })] },
  { id: "connect-pick", flow: "F12 Connections", title: "Pick an account/property (D15)", greeting: "short", msgs: [ag("search", undefined, { k: "decide", from: "search", title: "Which Search Console property?", line: "sc-domain:fernway.io · https://www.fernway.io/ · https://blog.fernway.io/", primary: "sc-domain:fernway.io", secondary: "Another one", result: "Using sc-domain:fernway.io" })] },
  { id: "connect-cancelled", flow: "F12 Connections", title: "Sign-in cancelled", greeting: "short", msgs: [ag("abm", undefined, { k: "connect", from: "abm", tool: "HubSpot", error: "You didn't finish signing in to HubSpot." })] },
  { id: "connect-wrong", flow: "F12 Connections", title: "Wrong account", open: ["connections:wrong"] },
  { id: "connect-key-invalid", flow: "F12 Connections", title: "Key invalid", greeting: "short", msgs: [ag("newsletter", undefined, { k: "connect", from: "newsletter", tool: "Mailchimp", signin: false, key: true, error: "That key didn't work (Mailchimp said: unauthorised). Paste a new key." })] },
  { id: "sync-failing", flow: "F12 Connections", title: "Sync failing (D21)", greeting: "short", msgs: [cos(undefined, { k: "stop", from: "chief", job: "reading HubSpot", reason: "HubSpot sync failing since Dec 3.", fix: "Reconnect HubSpot", fixPrice: undefined, open: "connections" }, "stopped")] },
  { id: "disconnect", flow: "F12 Connections", title: "Disconnect: what stops", open: ["connections:disconnect"] },
  { id: "connect-soon", flow: "F12 Connections", title: "Soon tool: Tell me when it's ready", open: ["connections"] },

  // ---------------------------------------------------------------- F13 your AI
  { id: "ai-connect", flow: "F13 Your AI", title: "Connect your AI (D14)", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "your AI", waiting: "1 draft waiting", line: "Claude or ChatGPT on your own plan, or an API key.", key: true })] },
  { id: "ai-setting-up", flow: "F13 Your AI", title: "Setting up your private computer…", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "Claude", state: "setting-up" })] },
  { id: "ai-code", flow: "F13 Your AI", title: "Paste the code", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "Claude", state: "code" })] },
  { id: "ai-code-wrong", flow: "F13 Your AI", title: "Code wrong", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "Claude", state: "code", error: "That code didn't work. Copy a fresh one from Claude." })] },
  { id: "ai-connected", flow: "F13 Your AI", title: "Connected: writing starts", greeting: "short", msgs: [ag("search", undefined, { k: "connect", from: "search", tool: "Claude", state: "done", waiting: "1 draft waiting" })] },
  { id: "ai-limit", flow: "F13 Your AI", title: "Plan limit hit", settings: "ai:limit" },
  { id: "ai-both", flow: "F13 Your AI", title: "Both connected: Writes first", settings: "ai:both" },
  { id: "ai-signed-out", flow: "F13 Your AI", title: "AI signed out (D21)", greeting: "short", msgs: [cos(undefined, { k: "stop", from: "chief", job: "writing", reason: "Your AI signed out · 3 drafts waiting.", fix: "Reconnect", fixPrice: undefined }, "stopped")] },

  // ---------------------------------------------------------------- F14 wallet
  { id: "money-pick", flow: "F14 Wallet", title: "Add money: $49 · $100 · $250 · other", greeting: "short", msgs: [ag("search", undefined, { k: "money" })] },
  { id: "money-added", flow: "F14 Wallet", title: "Added $100 · Try again · offer auto top-up", greeting: "short", msgs: [{ from: "chief", card: { k: "hear", text: "Added $100 to your wallet." } }, ag("search", undefined, { k: "money", state: "added" })] },
  { id: "money-failed", flow: "F14 Wallet", title: "Payment failed", greeting: "short", msgs: [ag("search", undefined, { k: "money", state: "failed" })] },
  { id: "money-off", flow: "F14 Wallet", title: "Payments off (live config)", greeting: "short", msgs: [ag("search", undefined, { k: "money", state: "off" })] },
  { id: "money-big", flow: "F14 Wallet", title: "Above $10,000", greeting: "short", msgs: [ag("search", undefined, { k: "money", state: "big" })] },
  { id: "money-low", flow: "F14 Wallet", title: "Low wallet (Needs you)", greeting: "short", msgs: [cos(undefined, { k: "money", state: "low" })] },
  { id: "money-teammate", flow: "F14 Wallet", title: "Teammate (not admin): Ask Sarah", role: "editor", greeting: "short", msgs: [ag("search", undefined, { k: "money", state: "teammate" })] },
  { id: "wallet", flow: "F14 Wallet", title: "Settings › Wallet & budgets", settings: "wallet" },
  { id: "wallet-payment-failed", flow: "F14 Wallet", title: "Settings › Wallet: payment failed", settings: "wallet:payment-failed" },
  { id: "wallet-empty-settings", flow: "F14 Wallet", title: "Settings › Wallet: nearly empty", settings: "wallet:empty" },

  // ---------------------------------------------------------------- F15 budgets
  { id: "budget-new", flow: "F15 Team budgets", title: "New budget", settings: "wallet:new-budget" },
  { id: "budget-alert", flow: "F15 Team budgets", title: "Budget at 80% (Needs you, admins)", greeting: "short", msgs: [cos(undefined, { k: "decide", from: "chief", title: "Search budget at 80%", line: "$400 of $500 · resets in 9 days.", primary: "Raise the limit", secondary: "Not now", result: "Raised to $600" })] },
  { id: "budget-ask", flow: "F15 Team budgets", title: "Marcus asks $50 more", settings: "wallet:budget-ask" },
  { id: "budget-ask-card", flow: "F15 Team budgets", title: "Budget ask in the chat", greeting: "short", msgs: [ag("outbound", undefined, { k: "decide", from: "outbound", title: "Marcus asks $50 more on Outbound", line: "“The legal-ops play is booking meetings; I'd like 500 more contacts this month.”", primary: "Give $50 once", secondary: "Raise the limit", third: "Decline", result: "Gave $50 once" })] },
  { id: "budget-delete", flow: "F15 Team budgets", title: "Delete budget (undo)", settings: "wallet:delete" },

  // ---------------------------------------------------------------- F16 team
  { id: "team", flow: "F16 Team", title: "Settings › Team", settings: "team" },
  { id: "invite", flow: "F16 Team", title: "Invite a teammate", settings: "team:invite" },
  { id: "invite-free-email", flow: "F16 Team", title: "Free email", settings: "team:free-email" },
  { id: "invite-already", flow: "F16 Team", title: "Already a member", settings: "team:already" },
  { id: "invite-email-failed", flow: "F16 Team", title: "Email didn't send: copy join link", settings: "team:email-failed" },
  { id: "invited", flow: "F16 Team", title: "Invited · expires in 7 days", settings: "team:invited" },
  { id: "remove-member", flow: "F16 Team", title: "Remove Marcus? (D19)", settings: "team:remove" },
  { id: "view-as", flow: "F16 Team", title: "Viewing as Marcus", settings: "team:viewas" },
  { id: "invite-chat", flow: "F16 Team", title: "Invite by asking", greeting: "short", msgs: [you("Invite alex@fernway.io as an SDR"), cos(undefined, { k: "decide", from: "chief", title: "Invite Alex Kim", rows: [["Email", "alex@fernway.io"], ["Role", "Member"], ["Outbound", "Can approve"], ["ABM", "View"]], primary: "Send invite", secondary: "Edit", result: "Invited · expires in 7 days" })] },

  // ---------------------------------------------------------------- F17–F19 settings
  { id: "settings", flow: "F17 Settings", title: "Settings › Account", settings: "account" },
  { id: "settings-delete", flow: "F17 Settings", title: "Delete my account", settings: "account:delete" },
  { id: "appearance", flow: "F17 Settings", title: "Appearance", settings: "appearance" },
  { id: "org-transfer", flow: "F17 Settings", title: "Transfer ownership", settings: "org:transfer" },
  { id: "workspaces-switching", flow: "F17 Settings", title: "Switching workspace", settings: "workspaces:switching" },
  { id: "use-from-ai", flow: "F18 Use from your AI", title: "Your AI › MCP, apps, skills", settings: "ai" },
  { id: "use-from-ai-none", flow: "F18 Use from your AI", title: "No apps connected yet", settings: "ai:noapps" },
  { id: "developers-key", flow: "F18 Use from your AI", title: "API key shown once", settings: "developers:key" },
  { id: "providers", flow: "F19 Data providers", title: "Data providers per job", settings: "providers" },
  { id: "providers-member", flow: "F19 Data providers", title: "Members read-only", settings: "providers:member" },

  // ---------------------------------------------------------------- F20 tools
  { id: "tools", flow: "F20 Data tools", title: "Run a data tool (price on Run)", greeting: "short", msgs: [you("Find who engaged with our last LinkedIn post")], open: ["tools"] },
  { id: "tools-result", flow: "F20 Data tools", title: "Result + next step", open: ["tools:result"] },
  { id: "tools-partial", flow: "F20 Data tools", title: "Partial result", open: ["tools:partial"] },
  { id: "tools-noresult", flow: "F20 Data tools", title: "Nothing found (nothing charged)", open: ["tools:noresult"] },
  { id: "tools-notool", flow: "F20 Data tools", title: "No tool does that yet", open: ["tools:notool"] },

  // ---------------------------------------------------------------- F21 agents
  { id: "flows", flow: "F21 Agents", title: "Flows panel (every agent)", open: ["flows"] },
  { id: "add-agent", flow: "F21 Agents", title: "Add an agent", open: ["add-agent"] },
  { id: "locked-agent", flow: "F21 Agents", title: "Locked agent: profile + Ask for access", page: "agent", agent: "pr", profile: true },
  { id: "unlocked", flow: "F21 Agents", title: "Hear: PR & Media is unlocked", greeting: "short", agents: { pr: { off: undefined, last: "Unlocked today" } }, msgs: [{ from: "chief", card: { k: "hear", text: "PR & Media is unlocked. Ads: not this time, Google Ads access isn't approved for your account yet." } }] },
  { id: "chief-profile", flow: "F21 Agents", title: "Chief of staff profile", profile: true },

  // ---------------------------------------------------------------- F22 notifications
  { id: "notifications", flow: "F22 Notifications", title: "Settings › Notifications", settings: "notifications" },

  // ---------------------------------------------------------------- F23 share with people outside
  { id: "draft-link", flow: "F23 Share outside", title: "Draft review link (read-only + Leave a comment)", page: "share", q: "draft" },
  { id: "draft-link-off", flow: "F23 Share outside", title: "This link was turned off.", page: "share", q: "off" },
  { id: "draft-link-missing", flow: "F23 Share outside", title: "Link not found.", page: "share", q: "missing" },

  // ---------------------------------------------------------------- F24/F25 (owned by ABM / Ads; frame rules)
  { id: "visitor-tag", flow: "F24 Website visits (ABM)", title: "Visitor tag: price and cap before switching on", greeting: "short", msgs: [ag("abm", undefined, { k: "decide", from: "abm", title: "Turn on company-level website visits", line: "Shows which companies visited (never named people). $0.30 per identified company, capped at $150 a month.", price: "$0.30 each · cap $150/mo", primary: "Turn it on", secondary: "Use HubSpot instead", result: "On · cap $150 a month" })] },
  { id: "meta-connect", flow: "F25 Meta (Ads)", title: "Connect Meta (D14)", greeting: "short", msgs: [ag("ads", undefined, { k: "connect", from: "ads", tool: "Meta", line: "Ads needs your Meta ad account to draft campaigns there." })] },

  // ---------------------------------------------------------------- F26 admin-caused moments
  { id: "admin-grant", flow: "F26 Admin", title: "GTM Engineers added money", greeting: "short", msgs: [{ from: "chief", card: { k: "hear", text: "GTM Engineers added $50 to your wallet · onboarding credit" } }] },
  { id: "admin-locked", flow: "F26 Admin", title: "Module locked", greeting: "short", agents: { abm: { off: "Locked", running: 0 } }, msgs: [you("Score our target accounts"), cos("ABM is locked for your workspace.")] },
  { id: "admin-action-off", flow: "F26 Admin", title: "Action turned off", greeting: "short", msgs: [ag("outbound", undefined, { k: "decide", from: "outbound", title: "Send the legal-ops sequence", state: "off", primary: "Send" })] },
  { id: "admin-limit", flow: "F26 Admin", title: "Module monthly limit reached", greeting: "short", msgs: [ag("abm", undefined, { k: "stop", from: "abm", job: "scoring accounts", reason: "ABM's monthly limit is reached. It resets Jan 1. Ask your GTM Engineers team to raise it.", fix: "Ask to raise it" }, "stopped")] },
  { id: "admin-schedule-locked", flow: "F26 Admin", title: "Schedule set by your GTM Engineers team", open: ["activity"] },

  // ---------------------------------------------------------------- other agents (placeholders until their builders land)
  { id: "agent-abm", flow: "Agents", title: "ABM (placeholder chat)", page: "agent", agent: "abm" },
  { id: "agent-outbound", flow: "Agents", title: "Outbound (placeholder chat)", page: "agent", agent: "outbound" },
  { id: "agent-linkedin", flow: "Agents", title: "LinkedIn (placeholder chat, stopped)", page: "agent", agent: "linkedin" },
  { id: "agent-newsletter", flow: "Agents", title: "Newsletter (placeholder chat)", page: "agent", agent: "newsletter" },
  { id: "agent-creatives", flow: "Agents", title: "Creatives (placeholder chat)", page: "agent", agent: "creatives" },
  { id: "agent-pr", flow: "Agents", title: "PR & Media (locked)", page: "agent", agent: "pr" },
  { id: "agent-ads", flow: "Agents", title: "Ads (set up)", page: "agent", agent: "ads" },
  { id: "agent-profile", flow: "Agents", title: "Agent profile (ABM)", page: "agent", agent: "abm", profile: true },
  { id: "agent-flows", flow: "Agents", title: "Agent flows (Outbound)", page: "agent", agent: "outbound", open: ["flows"] },
];
/** No wallet (self-hosted): no add-money scenes, and Settings says Spend & budgets. */
const WALLET_ONLY = new Set(["money-pick", "money-added", "money-failed", "money-off", "money-big", "money-low", "money-teammate", "wallet-payment-failed", "wallet-empty-settings", "wallet-empty", "setup-wallet", "setup-payment", "admin-grant"]);
export const SCENES: Scene[] = walletOn() ? ALL_SCENES
  : ALL_SCENES.filter((s) => !WALLET_ONLY.has(s.id)).map((s) => (s.id === "wallet" ? { ...s, flow: "F15 Team budgets", title: "Settings › Spend & budgets" } : s));

export const sceneById = (id?: string | null) => SCENES.find((s) => s.id === id);

/** The address that opens a scene. */
export function sceneHref(s: Scene): string {
  const p = new URLSearchParams();
  if (s.open?.length) p.set("open", s.open.join(","));
  if (s.x) p.set("x", "1");
  if (s.profile) p.set("profile", "1");
  const qs = () => (p.toString() ? `&${p.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}` : "");
  if (s.page === "signin") return `/agent/sign-in?state=${s.id}`;
  if (s.page === "setup") return `/agent/setup?state=${s.id}`;
  if (s.page === "share") return `/agent/r/${s.q === "draft" ? "d-clause-library" : "fw-q4-7k2m"}?state=${s.q}`;
  if (s.page === "agent") return `/agent/${s.agent}?state=${s.id}${qs()}`;
  return `/agent?state=${s.id}${qs()}`;
}
