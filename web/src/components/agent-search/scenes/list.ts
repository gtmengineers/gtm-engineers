// Every Search state Phase A storyboards (phase-a/search/flows.md: shared states S1–S23, flows F0–F23, gap list
// G1–G92) as one entry with its own address: /agent/search?state=<id> (+ the panels it opens). Texts are the exact
// words from flows.md ("code" strings as they are, "new" ones as proposed there). The 93 screens already in the
// gallery (refs/LIST.md) keep their own addresses on the live store; scripts/gallery-search.ts shoots both.
import type { AgentDef } from "@/components/agent-ui/kit";
import type { Step } from "@/components/agent-frame/cards";
import { TOP10_TOOLS } from "./fixtures";
import type { SMsg } from "./chat";
import type { DialogId } from "./views-doc";

export type SearchScene = {
  id: string; flow: string; title: string;
  /** Gap ids from flows.md §4 this state closes (G1…G92) and the shared/flow state it shows (S1…S23). */
  gaps?: string;
  msgs?: SMsg[];
  greeting?: "full" | "new" | "none" | "loading" | "calm" | "fresh";
  open?: string[]; x?: boolean;
  /** Agent profile open: "1" = the profile as built, or a variant (autonomy, notifications). */
  profile?: string;
  dialog?: DialogId;
  /** Add money sheet open on the live layout ("pay"), or with payments off ("off"). */
  money?: "pay" | "off";
  role?: "editor" | "viewer";
  offline?: boolean;
  /** Search's own row in the agents list. */
  row?: Partial<AgentDef>;
  /** A page outside the chat (first run, share page, emails): its address. */
  href?: string;
  /** Also shoot it in dark. */
  dark?: boolean;
};

const you = (t: string): SMsg => ({ you: t });
const ARTICLE_STEPS: Step[] = [{ name: "Keyword" }, { name: "Brief", price: "$0.04" }, { name: "You approve the outline" }, { name: "Your AI writes" }, { name: "You review the draft" }, { name: "Publish" }];
const at = (i: number, s: Step["s"] = "now"): Step[] => ARTICLE_STEPS.map((x, j) => ({ ...x, s: j < i ? "done" : j === i ? s : undefined }));
const ART = "Write an article · contract renewal checklist";
const top10 = (open?: boolean): SMsg => ({ card: { k: "tools", label: "The top 10", total: "$0.05", steps: TOP10_TOOLS, open } });
const stopped = { stopped: "1 job" } as Partial<AgentDef>;
const GROW: Step[] = [{ name: "Rising page" }, { name: "One change", price: "$0.04" }, { name: "You approve before / after" }, { name: "Publish" }, { name: "28-day watch" }, { name: "Earn mentions" }];

export const SEARCH_SCENES: SearchScene[] = [
  // ------------------------------------------------------------------ shared states (S1–S23)
  { id: "calm-home", flow: "Calm pass", title: "Search home with needs: one sentence, 2 plain rows", greeting: "calm", msgs: [{ card: { k: "needs", ids: ["w2", "w4"], more: 0 } }], dark: true },
  { id: "calm-fresh", flow: "Calm pass", title: "Search fresh chat: one question, 3 quiet suggestions", greeting: "fresh", dark: true },
  { id: "calm-rankings", flow: "Calm pass", title: "Rankings panel: one focus, grey label–value groups", greeting: "calm", msgs: [{ you: "How are my rankings?" }, { say: "812 clicks in the last 28 days, 5% fewer. Average position 20.4." }], open: ["rankings:calm"] },
  { id: "fresh", flow: "Shared states", gaps: "S1", row: { needs: 0, running: 0, preview: "Set up" }, title: "Empty: a new workspace with no numbers yet (never claims results)", greeting: "new", msgs: [{ card: { k: "setup-plan" } }] , dark: true },
  { id: "panel-empty", flow: "Shared states", gaps: "S2", row: { needs: 0, running: 0, preview: "Set up" }, title: "Empty artifact: one line + one button (Plan, nothing planned)", greeting: "new", msgs: [{ card: { k: "decide", title: "Nothing planned yet", line: "The first keyword plan lists what to write next.", price: "$0.20", primary: "Run your first keyword plan", result: "Finding keyword ideas…" } }], open: ["ideas:running"] },
  { id: "loading", flow: "Shared states", gaps: "S3", title: "Loading: skeleton rows at final height, no “0 need you” flash", greeting: "loading", row: { needs: undefined, running: undefined, preview: "" } },
  { id: "running", flow: "Shared states", gaps: "S4 · G4", title: "Running: flow card step line with a spinner, Work row with cost so far", row: { running: 3, needs: 0 }, msgs: [you("Write about contract renewal checklists"), { say: "I read the top 10 and build the brief; you approve it before anything is written.", card: { k: "flow", from: "search", name: ART, steps: at(1), line: "Brief · Reading the top 10…", meta: "Step 2 of 6 · $0.03 so far" }, face: "thinking" }], open: ["work:running"] },
  { id: "needs-you", flow: "Shared states", gaps: "S5", title: "Needs you: the outline to approve (decision card)", row: { needs: 1 }, msgs: [{ say: `The brief for “Contract renewal checklist” is ready. Approve the outline to start writing.`, card: { k: "decide", from: "search", title: "Approve the outline: Contract renewal checklist", line: "11 headings · 1,900 words · answers 6 buyer questions.", meta: "Step 3 of 6", primary: "Approve the outline", secondary: "Edit", third: "Ask a teammate", result: "Approved · your AI is writing" }, face: "needs" }, top10()] , dark: true },
  { id: "waiting", flow: "Shared states", gaps: "S6 · G63", title: "Waiting on someone: Remind · Ask someone else · Approve it yourself", row: { waiting: "Waiting for Jordan", needs: 4, running: 1 }, msgs: [{ card: { k: "decide", from: "search", title: "Waiting for Jordan to approve the outline", line: "Auto-renewal clauses · since Tue · reminded today 9:00", primary: "Remind Jordan", secondary: "Ask someone else", third: "Approve it yourself", result: "Reminded Jordan · next reminder in an hour at the earliest" }, face: "waiting" }], open: ["work:stops"] },
  { id: "done", flow: "Shared states", gaps: "S7", title: "Done: a new message at the bottom, Done this week row with cost", row: { last: "Published: Contract approval workflow" }, msgs: [{ say: "“Contract approval workflow” is live at fernway.io/guides/contract-approval-workflow. First ranking check on Monday.", card: { k: "decide", from: "search", title: "Repurpose it", line: "LinkedIn post, carousel, newsletter section, white paper.", primary: "Repurpose it", result: "Your AI is drafting 3 pieces" }, face: "done" }] },
  { id: "failed-tool", flow: "Shared states", gaps: "S8 · G5 · G71", title: "Failed: data tool down (tool names yes, gateway never)", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "the brief for “Contract renewal checklist”", reason: "We couldn't get the search results. DataForSEO didn't answer; Ahrefs (backup) was out of capacity. Nothing was charged.", fix: "Try again", fixPrice: "$0.04" }, face: "stopped" }] , dark: true },
  { id: "failed-timeout", flow: "Shared states", gaps: "S9", title: "Failed: timed out / picked up again after a restart", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "the brief for “NDA template refresh”", reason: "It took too long and was stopped. Nothing was charged.", fix: "Try again", fixPrice: "$0.04" }, face: "stopped" }, { say: "Picked up again after a restart: the brief for “Clause library guide” · reading the top 10" }] },
  { id: "failed-ai-silent", flow: "Shared states", gaps: "S10 · G10 · G70", title: "Failed: your AI silent 10 min (chat never says “ready”)", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "the draft of “Contract renewal checklist”", reason: "Your AI hasn't answered for 10 minutes. Nothing was lost.", fix: "Send your comments again", alt: "Check your AI", altOpen: "ai-connect" }, face: "stopped" }] },
  { id: "failed-input", flow: "Shared states", gaps: "S11", title: "Failed: input unreadable (“Couldn't read it” + what to try)", msgs: [you("Bring in my article"), { card: { k: "decide", title: "Couldn't read it", line: "contract-guide.pages isn't a file we can read. Try a .docx, .md or .html file, or paste the text.", primary: "Upload another file", secondary: "Paste the text", result: "Opened" } }], open: ["import:link-failed"] },
  { id: "failed-expired", flow: "Shared states", gaps: "S12", title: "Failed: connection expired, work held", row: { stopped: "Search Console signed out" }, msgs: [{ card: { k: "stop", from: "search", job: "Rankings", reason: "Search Console stopped answering: the sign-in ran out. 2 checks waiting.", fix: "Reconnect Search Console" }, face: "stopped" }] },
  { id: "refused", flow: "Shared states", gaps: "S13 · G90", title: "Refused by the server (403): reason inline, button back", role: "editor", msgs: [{ card: { k: "refused", title: "Approve the outline: Contract renewal checklist", line: "11 headings · 1,900 words.", button: "Approve the outline", reason: "Only someone who can approve on Search can do this. Ask a teammate. Nothing was saved." } }] },
  { id: "wallet-empty", flow: "Shared states", gaps: "S14 · G6 · G69", title: "Wallet empty: stop card before queueing, Add money in place", row: { ...stopped, needs: 4, running: 1 }, msgs: [you("Write the brief for contract renewal checklist"), { card: { k: "wallet", need: "$0.04", have: "$0.01", what: "the brief for “Contract renewal checklist”" }, face: "stopped" }], open: ["work:stops"], dark: true },
  { id: "add-money", flow: "Shared states", gaps: "S14 · G72", title: "Add money sheet: amounts, the card fee on its own line", money: "pay", msgs: [{ card: { k: "wallet", need: "$0.20", have: "$0.04", what: "the keyword plan" }, face: "stopped" }] },
  { id: "add-money-off", flow: "Shared states", gaps: "S14 · G72", title: "Add money sheet: payments off (Pay disabled, who to ask)", money: "off", msgs: [{ card: { k: "wallet", need: "$0.20", have: "$0.04", what: "the keyword plan" }, face: "stopped" }] },
  { id: "add-money-teammate", flow: "Shared states", gaps: "S14", title: "Wallet empty for a teammate: only owners and admins add money", role: "editor", msgs: [{ card: { k: "decide", title: "Not enough in your wallet", line: "The keyword plan needs $0.20; the wallet has $0.04. Only owners and admins add money.", primary: "Ask Sarah to add money", result: "Asked Sarah · it runs when the money lands" }, face: "stopped" }] },
  { id: "connection-missing", flow: "Shared states", gaps: "S15", title: "Connection missing, inside the step that needs it", msgs: [you("How are my rankings?"), { card: { k: "connect", from: "search", tool: "Search Console", line: "Rankings need your own Search Console: clicks, impressions, positions.", waiting: "1 waiting" } }] },
  { id: "ai-missing", flow: "Shared states", gaps: "S16", title: "AI not connected: writing waits (“Approved, waiting for your AI”)", msgs: [{ say: "The outline for “Clause library guide” is approved · Approved, waiting for your AI.", card: { k: "connect", from: "search", tool: "your AI", line: "Next, your own Claude or ChatGPT writes the draft from this outline, on your plan.", waiting: "1 draft waiting", key: true } }] },
  { id: "ai-missing-ask", flow: "Shared states", gaps: "S16 · Q57", title: "Free question without AI: data answer + 3 closest flows", msgs: [you("How many clicks did we get last week?"), { say: "188 clicks last week, 5% fewer than the week before (Search Console). Connect your AI to ask free questions; these are closest:", card: { k: "closest", flows: ["search.rankings", "search.refresh", "search.keywords"] } }] },
  { id: "teammate", flow: "Shared states", gaps: "S17 · G64", title: "Teammate opens the email link: the card in the same frame", role: "editor", msgs: [{ say: "Sarah asked you to approve the outline for “Contract renewal checklist”.", card: { k: "decide", from: "search", title: "Approve the outline: Contract renewal checklist", line: "Sarah: “Can you check the notice-period section? Approve if it reads right.”", primary: "Approve the outline", secondary: "Send comments", result: "Approved · Sarah is told" }, face: "needs" }] , dark: true },
  { id: "teammate-view", flow: "Shared states", gaps: "S17 · G64", title: "View-only teammate: the card read-only", role: "viewer", msgs: [{ card: { k: "decide", from: "search", title: "Approve the outline: Contract renewal checklist", line: "You can view this. Someone who can approve on Search has to OK it.", state: "readonly", result: "Sarah or Jordan decides this", primary: "Approve" } }] },
  { id: "refresh-back", flow: "Shared states", gaps: "S18", title: "Refresh mid-flow: card keeps its form, job keeps running, one queue", row: { running: 3 }, msgs: [you("Write an article about contract renewal checklist"), { card: { k: "flow", from: "search", name: ART, steps: at(1), line: "Brief · Reading the top 10…", meta: "Step 2 of 6 · $0.02 so far" }, face: "thinking" }, { say: "Picked up where you left off. The paid step was queued once." }], open: ["work:running"] },
  { id: "huge", flow: "Shared states", gaps: "S19 · G91", title: "Huge: 203 pages, one summary line, list with search", msgs: [{ card: { k: "moves", text: "12 pages moved this week: 4 to review, 6 approved, 2 published.", open: "plan:huge", label: "Open the plan" } }], open: ["plan:huge"], x: true },
  { id: "offline", flow: "Shared states", gaps: "S22 · G88", title: "Offline: composer says so, paid buttons wait", offline: true, msgs: [{ card: { k: "decide", title: "Approve the outline: Contract renewal checklist", line: "11 headings · 1,900 words.", primary: "Approve the outline", result: "Approved" } }] },
  { id: "paused", flow: "Shared states", gaps: "S23 · G89", title: "Search paused: agent row, every card says so, Resume", row: { preview: "Paused", needs: 0, running: 0 }, msgs: [{ card: { k: "paused", title: "2 jobs paused", line: `${ART} and the keyword plan wait until you resume.` } }] },

  // ------------------------------------------------------------------ F0 First run
  { id: "first-dark", flow: "F0 First run", gaps: "G1", title: "First run in dark (website step)", href: "/agent/start?theme=dark" },
  { id: "first-read-failed", flow: "F0 First run", gaps: "G2", title: "Site read failed: try again · $0.03 or tell me instead", href: "/agent/search/first-run?state=failed" , dark: true },
  { id: "first-blocked", flow: "F0 First run", gaps: "G2", title: "Site blocks bots: tell me in a line", href: "/agent/search/first-run?state=blocked" },
  { id: "first-wallet", flow: "F0 First run", gaps: "G2", title: "Wallet empty at the site read: never stalls on money", href: "/agent/search/first-run?state=wallet" },
  { id: "first-setup-card", flow: "F0 First run", gaps: "G3 · G25", row: { needs: 0, running: 0, preview: "Set up" }, title: "Setup card after first run: Run your first keyword plan · $0.20", greeting: "new", msgs: [{ say: "Your workspace is ready. Nothing has run yet: Search waits for your first keyword plan.", card: { k: "setup-plan" } }] },

  // ------------------------------------------------------------------ F1 Write an article
  { id: "write-duplicate", flow: "F1 Write an article", gaps: "G17", title: "Keyword already in your plan: open it, no duplicate", msgs: [you("Write an article about contract renewal checklist"), { card: { k: "decide", title: "Already in your plan", line: "contract renewal checklist is already in your plan (Brief).", primary: "Open it", result: "Opened", open: "doc:review" } }] },
  { id: "write-existing", flow: "F1 Write an article", gaps: "G17 · Q10", title: "Keyword already ranks with a live page: Refresh it (safe default)", msgs: [you("Write an article about saas contract"), { card: { k: "decide", title: "Refresh that page instead?", line: "You already have /guides/saas-contracts at #11 for saas contract. A new page would compete with it.", primary: "Refresh it", price: "$0.04", secondary: "Write a new one anyway", result: "Refreshing /guides/saas-contracts" } }] },
  { id: "write-meaning", flow: "F1 Write an article", title: "Meaning check: Which CLM do you mean?", msgs: [you("Write about CLM"), { card: { k: "pick", title: "Which CLM do you mean?", options: [["Contract lifecycle management", "6,600 SV · what Ironclad and Juro rank for"], ["Customer lifecycle management", "1,300 SV · marketing software, not you"]] } }] },
  { id: "write-researching", flow: "F1 Write an article", gaps: "G4", title: "Brief running: Reading the top 10…", row: { running: 3 }, msgs: [{ card: { k: "flow", from: "search", name: ART, steps: at(1), line: "Brief · Reading the top 10…", meta: "Step 2 of 6 · $0.02 so far" }, face: "thinking" }], open: ["work:running"] },
  { id: "write-tools", flow: "F1 Write an article", gaps: "G16", title: "Data-tools line under the top 10, opened to each step (closed: see Needs you)", msgs: [{ say: "The brief for “Contract renewal checklist” is ready.", card: { k: "decide", from: "search", title: "Approve the outline: Contract renewal checklist", line: "11 headings · 1,900 words · the top 10 average 1,900.", primary: "Approve the outline", secondary: "Edit", result: "Approved" } }, top10(true)] },
  { id: "write-competitor", flow: "F1 Write an article", gaps: "G7", title: "Outline names a competitor: needs your yes (counts as 1 to fix)", msgs: [{ card: { k: "decide", from: "search", title: "Name Ironclad in this article?", line: "The outline cites Ironclad's 2026 renewal report. Naming a competitor in published copy needs your yes, once for this page and its pieces.", warn: "Names a competitor (Ironclad) · needs your yes before publishing", primary: "Yes, OK to name Ironclad", secondary: "Leave it out", result: "OK to name Ironclad on this page" }, face: "needs" }] },
  { id: "write-ask", flow: "F1 Write an article", gaps: "G8 · G62", title: "Ask a teammate: the sheet (who, note, reminders)", dialog: "ask-outline", msgs: [{ card: { k: "decide", from: "search", title: "Approve the outline: Contract renewal checklist", line: "11 headings · 1,900 words.", primary: "Approve the outline", secondary: "Ask a teammate" } }] , dark: true },
  { id: "write-ask-failed", flow: "F1 Write an article", gaps: "F14", title: "Ask a teammate: the email failed", dialog: "ask-failed" },
  { id: "write-ai-writing", flow: "F1 Write an article", gaps: "G9", title: "Your AI is writing · taking longer than usual (after 3 min)", row: { running: 1 }, msgs: [{ say: "Your AI is writing “Contract renewal checklist”.", card: { k: "flow", from: "search", name: ART, steps: at(3), line: "Your AI is writing… Your AI is taking longer than usual.", meta: "Step 4 of 6" }, face: "thinking" }] },
  { id: "write-ai-key", flow: "F1 Write an article", gaps: "F1", title: "Your AI key stopped working: reconnect inside the frame", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "the draft of “Contract renewal checklist”", reason: "Your AI key stopped working. Paste a new key or sign in again.", fix: "Reconnect your AI", open: "ai-connect:broken" }, face: "stopped" }], open: ["ai-connect:broken"] },
  { id: "write-review", flow: "F1 Write an article", gaps: "G13 · G15 · G18", title: "Editor: must-fix checks block Approve (Inter, one calm column)", msgs: [{ say: "The draft of “Contract renewal checklist” is ready for your review.", card: { k: "decide", from: "search", title: "Review the draft", line: "2 to fix · score 74, target 78.", primary: "Review the draft", open: "doc:review" } }], open: ["doc:review"], x: true, dark: true },
  { id: "write-v2", flow: "F1 Write an article", gaps: "G11", title: "Version 2: Your AI changed 3 things · Show changes", msgs: [{ say: "Your AI changed 3 things · version 2.", card: { k: "decide", from: "search", title: "Review version 2", line: "Sent 2 comments · your AI changed 3 things.", primary: "Show changes", open: "doc:v2" } }], open: ["doc:v2"], x: true },
  { id: "write-unchanged", flow: "F1 Write an article", gaps: "F1 · M1", title: "Comments sent, AI changed nothing: say so", msgs: [{ say: "Sent 3 comments to your AI." }, { say: "Your AI didn't change anything. Reply on the comment to try again.", card: { k: "decide", title: "Review the draft", line: "Still version 1 · 3 comments open.", primary: "Open the comments", open: "doc:review" } }] },
  { id: "write-yourself", flow: "F1 Write an article", gaps: "G14", title: "Write it yourself: empty editor with the outline headings", open: ["doc:yourself"], x: true },
  { id: "write-approve-github", flow: "F1 Write an article", gaps: "G12", title: "Approve dialog: GitHub (where, address, score, links in)", dialog: "approve-github", open: ["doc:ready"], x: true, dark: true },
  { id: "write-approve-wordpress", flow: "F1 Write an article", gaps: "G12", title: "Approve dialog: WordPress draft", dialog: "approve-wordpress", open: ["doc:ready"], x: true },
  { id: "write-approve-webflow", flow: "F1 Write an article", gaps: "G12 · Q5", title: "Approve dialog: Webflow (“Approve and publish live on fernway.io”)", dialog: "approve-webflow", open: ["doc:ready"], x: true },

  // ------------------------------------------------------------------ F2 Bring in
  { id: "import-unscored", flow: "F2 Bring in an article", gaps: "G19", title: "Brought in: editor not scored yet · Check against the top 10 · $0.04", open: ["doc:unscored"], x: true },
  { id: "import-link-failed", flow: "F2 Bring in an article", gaps: "G20", title: "Link couldn't be read: paste the text instead", msgs: [you("Bring in https://docs.google.com/document/d/1x…")], open: ["import:link-failed"] },
  { id: "import-live", flow: "F2 Bring in an article", gaps: "F2", title: "Brought-in article is live already: update vs new address", open: ["import:live"] },

  // ------------------------------------------------------------------ F3 Refresh
  { id: "refresh-no-sc", flow: "F3 Refresh a page", gaps: "G21", title: "Refresh without Search Console (chat)", msgs: [you("Which pages are losing clicks?"), { card: { k: "connect", from: "search", tool: "Search Console", line: "This is the job that needs Search Console: which pages lost clicks over 28 days.", waiting: "Refresh waits" } }] },
  { id: "refresh-too-new", flow: "F3 Refresh a page", gaps: "F3 · m5", title: "Page too new to refresh", msgs: [you("Refresh /guides/clause-library"), { say: "/guides/clause-library went live Dec 2. Refresh works on pages live 4 weeks or more.", card: { k: "decide", title: "Check it again on Dec 30", line: "I'll tell you if it's losing clicks by then.", primary: "Remind me Dec 30", result: "I'll check Dec 30" } }] },
  { id: "refresh-replace", flow: "F3 Refresh a page", gaps: "G22", title: "Replace-live confirm on approve", dialog: "replace-live" },

  // ------------------------------------------------------------------ F4 Repurpose
  { id: "repurpose-sent", flow: "F4 Repurpose", gaps: "G23", title: "Sent to LinkedIn drafts · open in the LinkedIn agent", msgs: [{ say: "Sent to LinkedIn drafts. LinkedIn reviews each post before it goes out.", card: { k: "flow", from: "linkedin", name: "LinkedIn post · Contract approval workflow", steps: [{ name: "Draft", s: "done" }, { name: "You approve", s: "now" }, { name: "Post" }], line: "In LinkedIn's review", open: "/agent/linkedin" } }], open: ["repurposed:sent"] },
  { id: "repurpose-no-ai", flow: "F4 Repurpose", gaps: "G24", title: "Repurpose without your AI", open: ["repurposed:no-ai"] },
  { id: "repurpose-no-linkedin", flow: "F4 Repurpose", gaps: "F4", title: "Destination not connected: open the LinkedIn agent", msgs: [{ card: { k: "decide", title: "Connect LinkedIn in the LinkedIn agent to send this", line: "The post and carousel are ready; they wait here.", primary: "Open LinkedIn", result: "Opened" } }] },

  // ------------------------------------------------------------------ F5 Keyword plan & ideas
  { id: "plan-first", flow: "F5 Keyword plan & ideas", gaps: "G25", row: { needs: 0, running: 0, preview: "Set up" }, title: "First keyword plan decision", greeting: "new", msgs: [you("What should I write next?"), { card: { k: "decide", from: "search", title: "Run your first keyword plan", line: "Reads fernway.io and 5 competitors, then lists what to write next by buying stage. It doesn't need Search Console.", price: "$0.20", primary: "Run your first keyword plan", secondary: "Not now", result: "Finding keyword ideas…" } }] },
  { id: "plan-running", flow: "F5 Keyword plan & ideas", gaps: "G26", title: "Keyword plan running", row: { running: 1 }, msgs: [{ card: { k: "flow", from: "search", name: "Keyword plan", steps: [{ name: "Read site + competitors", price: "$0.20", s: "now" }, { name: "Pick ideas" }], line: "Finding keyword ideas…", meta: "$0.06 so far" }, face: "thinking" }], open: ["ideas:running"] },
  { id: "plan-stopped", flow: "F5 Keyword plan & ideas", gaps: "G27", title: "Keyword plan stopped", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "the keyword plan", reason: "The last run stopped. It doesn't need Search Console: run it again.", fix: "Run it again", fixPrice: "$0.20" }, face: "stopped" }], open: ["ideas:stopped"] },
  { id: "plan-wallet", flow: "F5 Keyword plan & ideas", gaps: "F5 · m9", title: "Ideas card with wallet empty: Add money", msgs: [{ card: { k: "wallet", need: "$0.20", have: "$0.04", what: "the keyword plan" }, face: "stopped" }] },
  { id: "plan-tools", flow: "F5 Keyword plan & ideas", gaps: "G28", title: "Plan data tools (one failed, backup worked)", msgs: [{ say: "18 ideas from the Dec 4 plan. Top 3:", card: { k: "decide", title: "auto renewal clause · 1,900 SV · KD 18", line: "Ironclad is #6 and you don't rank.", price: "$0.04", primary: "Write the brief", secondary: "Add to plan", result: "Writing the brief" } }], open: ["ideas:tools"] },
  { id: "ideas-hidden", flow: "F5 Keyword plan & ideas", gaps: "G29", title: "Hidden ideas: 4 hidden by you · Show", open: ["ideas:hidden"] },
  { id: "ideas-filter", flow: "F5 Keyword plan & ideas", gaps: "G30", title: "Ideas Large: buying-stage filter + sort", open: ["ideas:filter"], x: true },
  { id: "ideas-weekly", flow: "F5 Keyword plan & ideas", gaps: "F5", title: "Weekly rerun: “3 new ideas this week” (Monday)", msgs: [{ say: "Monday · 3 new ideas this week from the plan rerun", card: { k: "decide", title: "contract expiration tracking · 390 SV · KD 19", line: "Buyers choosing a tool · from what you sell.", price: "$0.04", primary: "Write the brief", secondary: "Hide", result: "Writing the brief" } }] },
  { id: "ideas-bulk", flow: "F5 Keyword plan & ideas", gaps: "Q46", title: "Bulk: Write 5 briefs · $0.20 (pace decides when writing starts)", msgs: [{ card: { k: "decide", title: "Write 5 briefs", line: "auto renewal clause, evergreen contract, contract renewal letter and 2 more. Writing starts at your pace (2 a week).", price: "$0.20", primary: "Write 5 briefs", secondary: "Pick again", result: "5 briefs queued" } }] },
  { id: "ideas-compete", flow: "F5 Keyword plan & ideas", gaps: "Q17 · G48", title: "Two pages compete for one keyword: Merge · Keep both", msgs: [{ card: { k: "decide", title: "2 pages compete for “contract renewal”", line: "/guides/contract-renewal-checklist (#12) and /guides/contract-renewals (#18).", price: "$0.04", primary: "Merge them", secondary: "Keep both", result: "Merging", open: "plan:merge" } }], open: ["plan:merge"] },

  // ------------------------------------------------------------------ F6 Competitors
  { id: "comp-report", flow: "F6 Competitors", gaps: "G31", title: "Competitor report (Large, Ahrefs-style): overview", open: ["report:ironclad.com"], x: true, dark: true },
  { id: "comp-report-keywords", flow: "F6 Competitors", gaps: "G31", title: "Competitor report: keywords they rank for", open: ["report:ironclad.com:keywords"], x: true },
  { id: "comp-report-compare", flow: "F6 Competitors", gaps: "G31", title: "Competitor report: compare 4 sites", open: ["report:ironclad.com:compare"], x: true },
  { id: "comp-tracking", flow: "F6 Competitors", gaps: "G82", title: "Tracking grid per competitor", open: ["report:ironclad.com:tracking"], x: true },
  { id: "comp-reading", flow: "F6 Competitors", gaps: "G32", title: "Competitor read running", row: { running: 1 }, msgs: [{ say: "Reading them now. The gaps show up in the chat when it's done.", card: { k: "flow", from: "search", name: "Read 4 competitors", steps: [{ name: "Read", price: "$0.88", s: "now" }, { name: "Gaps to the plan" }], line: "Reading your competitors · 2 of 4…", meta: "$0.44 so far" }, face: "thinking" }], open: ["competitors:reading"] },
  { id: "comp-wallet", flow: "F6 Competitors", gaps: "G33", title: "Competitor read, wallet empty (server checks before queueing)", open: ["competitors:wallet"] },
  { id: "comp-failed", flow: "F6 Competitors", gaps: "G34", title: "One site couldn't be read · Try again · $0.22", open: ["competitors:failed"] },
  { id: "comp-markets", flow: "F6 Competitors", gaps: "Q45", title: "Extra markets multiply the read price", open: ["competitors:markets"] },
  { id: "comp-gaps", flow: "F6 Competitors", gaps: "F6", title: "Found 3 new gaps · Add 3 to the plan", msgs: [{ say: "Read 4 competitors. Found 3 new gaps.", card: { k: "decide", title: "Add 3 to the plan", line: "auto renewal clause (1,900 SV) · contract obligations tracking (480) · redlining software (1,300).", primary: "Add 3 to the plan", secondary: "Open the report", open: "report:ironclad.com", result: "Added 3 to your plan" }, face: "done" }] },

  // ------------------------------------------------------------------ F7 Rankings
  { id: "rank-large", flow: "F7 Rankings check", gaps: "G35", title: "Large rankings: Queries · Pages · Keyword bands · Bing · Goal", open: ["rankings:large"], x: true, dark: true },
  { id: "rank-property", flow: "F7 Rankings check", gaps: "G36", title: "Search Console property picker", open: ["rankings:property"] },
  { id: "rank-first-days", flow: "F7 Rankings check", gaps: "G37", title: "Search Console first days: numbers in 2–3 days", open: ["rankings:first-days"] },
  { id: "rank-weekly", flow: "F7 Rankings check", gaps: "F7", title: "Monday: Rankings 2 up, 1 down", msgs: [{ card: { k: "hear", text: "Monday 6:00 · Rankings: 2 up, 1 down. Biggest: contract repository #3, 1 down." } }] },

  // ------------------------------------------------------------------ F8 AI answers
  { id: "ai-running", flow: "F8 AI answers check", gaps: "G38", title: "AI answers check running", row: { running: 1 }, msgs: [{ card: { k: "flow", from: "search", name: "AI answers check", steps: [{ name: "Pick questions", s: "done" }, { name: "Run", price: "$0.24", s: "now" }], line: "Asking ChatGPT, Gemini and AI Overview · 3 runs each…", meta: "$0.09 so far" }, face: "thinking" }], open: ["ai:running"] },
  { id: "ai-engine-down", flow: "F8 AI answers check", gaps: "G39", title: "One engine down: share from the other two", open: ["ai:engine-down"] },
  { id: "ai-question", flow: "F8 AI answers check", gaps: "G40", title: "One question's answers per engine (who AI names, sites it cites)", open: ["answers"], x: true , dark: true },
  { id: "ai-wallet", flow: "F8 AI answers check", gaps: "G41", title: "AI answers check, wallet empty", msgs: [you("Run the AI answers check"), { card: { k: "wallet", need: "$0.24", have: "$0.04", what: "the AI answers check" }, face: "stopped" }] },
  { id: "ai-schedule", flow: "F8 AI answers check", gaps: "G66 · Q11", title: "Turn on weekly AI checks: priced confirm", dialog: "schedule-on" },

  // ------------------------------------------------------------------ F9 Set up Search
  { id: "setup-github", flow: "F9 Set up Search", gaps: "G42", title: "GitHub repository picker (product code flagged)", open: ["setup:github"] , dark: true },
  { id: "setup-github-none", flow: "F9 Set up Search", gaps: "F9", title: "GitHub: no repositories on this account", open: ["setup:github-none"] },
  { id: "setup-wordpress", flow: "F9 Set up Search", gaps: "G43", title: "WordPress form", open: ["setup:wordpress"] },
  { id: "setup-wordpress-error", flow: "F9 Set up Search", gaps: "G43", title: "WordPress: wrong password", open: ["setup:wordpress-error"] },
  { id: "setup-webflow", flow: "F9 Set up Search", gaps: "G44 · Q31", title: "Webflow collection pick (live on your site)", open: ["setup:webflow"] },
  { id: "setup-test-sent", flow: "F9 Set up Search", gaps: "G45", title: "Test page sent as a pull request", open: ["setup:test-sent"] },
  { id: "setup-ai", flow: "F9 Set up Search", gaps: "G46 · Q53", title: "Your AI connect inside the frame", open: ["ai-connect"] },

  // ------------------------------------------------------------------ F10 Plan
  { id: "plan-menu", flow: "F10 Plan", gaps: "G47", title: "Page ⋯ menu", open: ["plan:menu"] },
  { id: "plan-merge", flow: "F10 Plan", gaps: "G48", title: "Merge picker", open: ["plan:merge"] },
  { id: "plan-removed", flow: "F10 Plan", gaps: "G49 · Q58", title: "Removed pages (90 days) · Bring back", msgs: [{ card: { k: "undo", text: "Removed “Contract management for startups” from the plan." } }], open: ["plan:removed"] },
  { id: "plan-calendar", flow: "F10 Plan", gaps: "G50", title: "Calendar drag (desktop)", open: ["plan:calendar"], x: true , dark: true },

  // ------------------------------------------------------------------ F11 Upload a plan
  { id: "upload-rows", flow: "F11 Upload a plan", gaps: "G51", title: "Upload: rows to tick, titles cleaned, other agents' rows", open: ["upload:rows"] , dark: true },
  { id: "upload-added", flow: "F11 Upload a plan", gaps: "G52", title: "Added 3 items to your plan", msgs: [you("Upload my content plan"), { say: "Added 3 items to your plan. 2 rows went to LinkedIn and Newsletter as ideas.", card: { k: "decide", title: "Open the plan", line: "3 planned for Jan 6 – Jan 20.", primary: "Open the plan", open: "plan" } }] },
  { id: "upload-private", flow: "F11 Upload a plan", gaps: "G53", title: "Private Google Sheet", open: ["upload:private"] },

  // ------------------------------------------------------------------ F12 Publish
  { id: "pub-wordpress", flow: "F12 Publish", gaps: "G54", title: "Saved as a draft in WordPress", open: ["publish:wordpress"] },
  { id: "pub-webflow", flow: "F12 Publish", gaps: "G55 · Q5", title: "Published live to Webflow · Unpublish", msgs: [{ say: "Published to Webflow. Check it's live on your site.", face: "done" }], open: ["publish:webflow"] , dark: true },
  { id: "pub-pr", flow: "F12 Publish", gaps: "Q29", title: "Pull request open: waiting for Dev to merge, reminders", open: ["publish:pr"] },
  { id: "pub-pr-closed", flow: "F12 Publish", gaps: "G56", title: "Pull request closed without merging", row: stopped, msgs: [{ card: { k: "stop", from: "search", job: "publishing “Contract renewal checklist”", reason: "The pull request was closed without merging.", fix: "Open a new pull request", alt: "Download" }, face: "stopped" }], open: ["publish:pr-closed"] },
  { id: "pub-live-failing", flow: "F12 Publish", gaps: "G57 · Q30", title: "Live check failing: checked 3 times, capped", open: ["publish:live-failing"] },
  { id: "pub-error", flow: "F12 Publish", gaps: "G58", title: "Publish error in the tool's own words", open: ["publish:error"] },
  { id: "pub-download", flow: "F12 Publish", gaps: "G59", title: "Download checklist + Paste its live address", open: ["publish:download"] },

  // ------------------------------------------------------------------ F13 Free question
  { id: "ask-actions", flow: "F13 Free question", gaps: "G60 · Q19", title: "Free answer ending in priced action cards", msgs: [you("Why did saas contract drop?"), { say: ["/guides/saas-contracts fell from #7 to #11 in two weeks. The top 10 changed: Ironclad and Juro now cover auto-renewal, and 5 of the 10 answer “what is a SaaS agreement?”. Your page does neither.", "Written on your Claude."], card: { k: "decide", title: "Refresh /guides/saas-contracts", line: "Same address, the 3 changes listed.", price: "$0.04", primary: "Refresh it", result: "Refreshing" } }] },
  { id: "ask-timeout", flow: "F13 Free question", gaps: "G61", title: "Your AI didn't answer: Try again", msgs: [you("What should our Q1 content focus on?"), { say: "Your AI didn't answer in 90 seconds. Nothing was charged.", card: { k: "decide", title: "Ask again", primary: "Try again", result: "Asking again" } }] },
  { id: "ask-unknown", flow: "F13 Free question", gaps: "F13", title: "I can't tell from the data yet (no made-up reason)", msgs: [you("Why did traffic drop on Tuesday?"), { say: "I can't tell from the data yet: Tuesday's Search Console numbers arrive Thursday. Ask me again then, or look at the last 28 days.", card: { k: "closest", flows: ["search.rankings", "search.refresh", "search.ai"] } }] },
  { id: "ask-thumbs", flow: "F13 Free question", gaps: "Q23", title: "Thumbs down asks once: What was wrong?", msgs: [you("How are rankings this week?"), { say: "Average position 20.4, 0.9 worse. Biggest move: saas contract #11, 4 down." }, { say: "Thanks. What was wrong with that answer?", card: { k: "closest", flows: ["search.rankings"], line: "Or open the numbers" } }] },

  // ------------------------------------------------------------------ F14 Teammate review
  { id: "team-share", flow: "F14 Teammate review", gaps: "G65 · Q28", title: "Outsider share page: Ghost read view, comments in the margin", href: "/agent/search/share/renewal-checklist" , dark: true },

  // ------------------------------------------------------------------ F15 Work & schedules
  { id: "work-stops", flow: "F15 Work & schedules", gaps: "G67 · G63 · Q24", title: "Work: stopped jobs first, waiting on someone, Done this week", row: { needs: 4, running: 1, stopped: "1 job" }, open: ["work:stops"], x: true, dark: true },
  { id: "work-running", flow: "F15 Work & schedules", gaps: "G68 · Q9", title: "Work: running rows with cost so far + Stop", row: { running: 3 }, open: ["work:running"] },
  { id: "work-stop-job", flow: "F15 Work & schedules", gaps: "Q9", title: "Stopped a running job: charged only what was spent", msgs: [{ card: { k: "hear", text: "Stopped the brief for “Contract renewal checklist” · $0.01 spent, $0.03 back" } }] },

  // ------------------------------------------------------------------ F17–F21 one-off and new work views
  { id: "audit-decide", flow: "F17 Content audit", gaps: "G73", title: "Audit your pages · $0.007 a page", msgs: [you("Audit my pages"), { card: { k: "decide", from: "search", title: "Audit your pages", line: "52 pages scored against today's top 10. Shows what to optimize and what's on page two.", price: "$0.36", primary: "Audit 52 pages", secondary: "Not now", result: "Auditing · results in about 4 minutes" } }] },
  { id: "audit-large", flow: "F17 Content audit", gaps: "G74", title: "Content audit (Large): To optimize · Page two · All", open: ["audit"], x: true, dark: true },
  { id: "audit-item", flow: "F17 Content audit", gaps: "G75", title: "One page to optimize: changes, notes, Rewrite · $0.04", open: ["optimize"] },
  { id: "tool-keywords", flow: "F18 One-off tools", gaps: "G76", title: "Keyword research run (DataForSEO named)", msgs: [you("Find keywords around contract renewal"), { card: { k: "decide", title: "Run keyword research", line: "Around “contract renewal” · United States · runs on DataForSEO.", price: "$0.02", primary: "Run it", result: "Done · 214 keywords" } }], open: ["tool:keywords"], x: true },
  { id: "tool-serp", flow: "F18 One-off tools", gaps: "G77", title: "SERP analysis", open: ["tool:serp"], x: true },
  { id: "tool-pagecheck", flow: "F18 One-off tools", gaps: "G78", title: "Page check report", open: ["tool:pagecheck"] },
  { id: "outreach", flow: "F19 Link outreach", gaps: "G79 · Q37", title: "Outreach email: you send it yourself (Copy · Mark as sent)", open: ["outreach"] },
  { id: "changes", flow: "F20 Competitor watch", gaps: "G80", title: "Competitor change feed (Hear → Look)", msgs: [{ card: { k: "hear", text: "Ironclad changed 2 pages this week; Juro cut its Starter price." } }], open: ["changes"] },
  { id: "changes-diff", flow: "F20 Competitor watch", gaps: "G81", title: "A change's before and after", open: ["changes:c2"] , dark: true },
  { id: "aisite", flow: "F21 AI site check", gaps: "G83 · Q36", title: "AI site check: each bot, llms.txt, markup → Draft the fix", open: ["aisite"] },
  { id: "monthly-read", flow: "F21 AI site check", gaps: "Q18", title: "Monthly read from Search, ending in decision cards", msgs: [{ say: ["December read: renewals season is your biggest bet. 3 of your 5 top ideas are renewal searches, and Ironclad just refreshed its checklist.", "Written on your Claude."], card: { k: "decide", title: "Write 3 renewal briefs", price: "$0.12", primary: "Write 3 briefs", result: "3 briefs queued" } }] },

  // ------------------------------------------------------------------ F22 Agent profile
  { id: "profile-autonomy", flow: "F22 Agent profile", gaps: "G84 · Q4 · Q11", title: "Profile: what it does by itself (autonomy per action)", profile: "autonomy" },
  { id: "profile-notifications", flow: "F22 Agent profile", gaps: "G85 · Q51 · Q52", title: "Profile: notifications and the Monday digest", profile: "notifications" },

  // ------------------------------------------------------------------ F23 Notifications
  { id: "email-needs", flow: "F23 Notifications", gaps: "G86", title: "Email: something needs you (with its buttons)", href: "/agent/search/email?kind=needs" },
  { id: "email-teammate", flow: "F23 Notifications", gaps: "G86", title: "Email: Sarah asked you to approve", href: "/agent/search/email?kind=teammate" },
  { id: "email-digest", flow: "F23 Notifications", gaps: "G86 · Q52", title: "Email: Monday digest", href: "/agent/search/email?kind=digest" , dark: true },
  { id: "push", flow: "F23 Notifications", gaps: "G87", title: "Phone push: needs you only", href: "/agent/search/email?kind=push" },

  // ------------------------------------------------------------------ Website pilot, step A: grow a rising page on fernway.com
  { id: "grow-start", flow: "Improve an existing page", title: "Flow: rising pages from Search Console", msgs: [you("Improve an existing page"), { say: "4 pages on fernway.com climbed for 4 weeks. One change per page, then 28 days to read it.", card: { k: "flow", from: "search", name: "Improve an existing page", steps: GROW.map((x, i) => ({ ...x, s: i === 0 ? "now" : undefined })), line: "Pick a page; I propose one change" } }], open: ["grow"] },
  { id: "grow-suggest", flow: "Improve an existing page", title: "Suggestion card: saw · why · suggestion · on yes · on no", msgs: [{ card: { k: "decide", from: "search", title: "Grow /agents/seo: position 14 → 10 in 4 weeks", rows: [["Saw", "Position 14.2 → 9.8; 1,840 impressions, 31 clicks (1.7%)"], ["Why", "Page 1 is close; the top 3 answer “what does an SEO agent do” in their first lines"], ["Suggestion", "Rewrite the hero line, add 5 questions with FAQ markup, link to it from /agents/aeo"], ["On yes", "$0.04 to read the top 10; you see before / after with a preview link before anything goes live"], ["On no", "Kept in Activity; asked again in 4 weeks"]], price: "$0.04", primary: "Review the change", secondary: "Not now", third: "Why", open: "grow-review" } }] },
  { id: "grow-review", flow: "Improve an existing page", title: "Before / after with the preview link (compare view)", msgs: [{ card: { k: "flow", from: "search", name: "Grow /agents/seo", steps: GROW.map((x, i) => ({ ...x, s: i < 2 ? "done" : i === 2 ? "now" : undefined })), line: "Ready for your review · preview link inside" } }], open: ["grow-review"], x: true },
  { id: "grow-edit", flow: "Improve an existing page", title: "Edit the page yourself (Puck editor)", msgs: [you("I'll change the hero line myself")], open: ["grow-edit"], x: true },
  { id: "grow-ai", flow: "Improve an existing page", title: "AI answers tracked for fernway.com", msgs: [you("Are we named in AI answers?"), { say: "Named in 6 of 20 answers this week, cited twice. Two questions miss everywhere." }], open: ["grow-ai"] },
  { id: "grow-fixes", flow: "Improve an existing page", title: "Technical, FAQ markup and llms.txt proposals", msgs: [{ say: "5 fixes for fernway.com. Each one is a change you approve, with before / after." }], open: ["grow-fixes"] },
  { id: "grow-watch", flow: "Improve an existing page", title: "Published: the 28-day watch (rolls back by itself)", row: { running: 1 }, msgs: [{ say: "/agents/seo is live. I'm watching it for 28 days and roll it back by itself if clicks fall more than 20%.", card: { k: "flow", from: "search", name: "Grow /agents/seo", steps: GROW.map((x, i) => ({ ...x, s: i < 4 ? "done" : i === 4 ? "now" : undefined })), line: "Day 9 of 28 · clicks up 42% so far", open: "grow-watch" } }], open: ["grow-watch"] },
  { id: "grow-rolled-back", flow: "Improve an existing page", title: "Clicks fell: rolled back by itself", row: { needs: 1 }, msgs: [{ card: { k: "decide", from: "search", title: "Rolled back /agents/aeo: clicks fell 24%", line: "1,210 impressions in 28 days, clicks 19 → 14. The page is back to the version before; the change is saved.", primary: "Keep it anyway", secondary: "Open the numbers", open: "grow-watch:rolled-back", result: "Kept · watching 28 more days" }, face: "needs" }], open: ["grow-watch:rolled-back"] },
  { id: "grow-handoff", flow: "Improve an existing page", title: "Kept: hand-off to PR & Media for earned mentions", msgs: [{ say: "/agents/seo kept its gains for 28 days: clicks up 38%, position 8.4.", card: { k: "decide", from: "search", title: "Earn mentions for /agents/seo", line: "PR & Media finds the sites and people who should mention it. You approve every email; at most 10 a week.", primary: "Hand to PR & Media", secondary: "Not now", result: "Handed to PR & Media · 8 to approach (in PR & Media › Work)" } }] },
];

export const searchSceneById = (id?: string | null) => (id ? SEARCH_SCENES.find((s) => s.id === id) : undefined);

export function searchSceneHref(s: SearchScene): string {
  if (s.href) return s.href;
  const q = new URLSearchParams({ state: s.id });
  if (s.open?.length) q.set("open", s.open.join(","));
  if (s.x) q.set("x", "1");
  if (s.profile) q.set("profile", "1");
  return `/agent/search?${q.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}`;
}
