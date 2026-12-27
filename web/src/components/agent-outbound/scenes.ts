// Every Outbound state in phase-a/outbound/flows.md (F0–F21 + the shared catalogue §2) as one entry with its own
// address: /agent/outbound?state=<id> (plus the panel it opens). Texts are the storyboard's exact words. FLOW_START is
// each flow's happy path; its decision cards carry `then`, so pressing the blue button posts the next step.
import type { BlobState } from "@/components/agent-ui/kit";
import type { Msg, OC, OStep } from "./cards";
import { DRAFTS, obFlow } from "./data";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { peekView } from "@/components/agent-ui/kit";

export type ObScene = {
  id: string; flow: string; title: string;
  msgs?: Msg[]; open?: string[]; x?: boolean; profile?: boolean;
  greeting?: "home" | "new" | "first" | "short" | "none" | "loading" | "before";
  role?: "rep";
};

const you = (t: string): Msg => ({ you: t });
const ob = (say?: string | string[], card?: OC, face?: BlobState): Msg => ({ say, card, face });
const st = (id: string, at: number, s: OStep["s"] = "now"): OStep[] => obFlow(id)!.steps.map((x, j) => ({ ...x, s: j < at ? "done" : j === at ? s : undefined }));
const flow = (id: string, at: number, line?: string, more: Partial<Extract<OC, { k: "flow" }>> = {}): OC => ({ k: "flow", name: more.name ?? obFlow(id)!.name, steps: st(id, at, at >= obFlow(id)!.steps.length ? undefined : "now"), line, ...more });
const d = (c: Omit<Extract<OC, { k: "d" }>, "k">): OC => ({ k: "d", ...c });
const hear = (text: string, undo?: boolean): OC => ({ k: "hear", text, undo });
const wallet = (need: string, have: string, fewer?: string): OC => d({ title: "Not enough in your wallet for this", line: `It needs ${need}; you have ${have}. Checked before anything was queued.`, primary: "Add $25", secondary: fewer ? `Do fewer (${fewer})` : undefined, third: "Not now", tone: "stop", result: "Added $25 · it runs now" });
const aiCard = (line: string): OC => d({ title: "Connect your AI", meta: "writing waits", line, primary: "Connect Claude or ChatGPT", secondary: "Paste an API key", third: "Later", result: "Connected · Claude · the writing started" });
const team = (who: string, what: string): OC => d({ title: `Waiting for ${who}`, line: `${what} · sent by email at 10:12 · reminded 15:00. ${who} can approve from the link or the phone.`, primary: `Remind ${who}`, secondary: "Take it back", result: `Reminded ${who}`, state: "waiting" });
const sample = { to: "Anika Rao · Brightwell Health", subject: DRAFTS[0]!.subject, body: DRAFTS[0]!.body };

/* ------------------------------------------------------------------ happy paths (posted by chips, cards, menu, typing) */

export const FLOW_START: Record<string, Msg[]> = {
  setup: [ob("I read fernway.io. You sell contract software to legal teams. I'd start with these 2 ICPs.", flow("setup", 0, undefined, { open: "icps" })), ob(undefined, d({ title: "Use these 2 ICPs", line: "Legal ops and Procurement · about 21,100 companies together.", primary: "Use these 2 ICPs", secondary: "Edit", third: "Not now", open: "icps", result: "Using Legal ops and Procurement", then: [
    ob("What do you offer in a first email? One line and a link.", { k: "pick", title: "Use this offer", line: "Your AI wrote 3. Pick one, or type your own.", options: [{ label: "Cut carrier contract review from a week to a day.", on: true }, { label: "Every clause and approval in one place, not 40 email threads." }, { label: "See which carrier contracts renew next quarter, in one view." }], primary: "Use this offer", secondary: "More like these", result: "Offer saved to Company › Offers & proof", then: [
      ob("Anyone we must never email? Drop your customer list or type domains.", d({ title: "Never contact", line: "1,204 customers · 6 domains found in your CRM export.", primary: "Use this list", secondary: "Upload customers", third: "Skip", open: "never", result: "1,204 on never contact", then: [
        ob("Ready for your first list?", d({ title: "Build your first list", line: "25 companies that fit Legal ops, with a decision maker each.", price: "$0.60", primary: "Build your first list", third: "Not now", result: "Building · 25 companies", then: [ob("Outbound is set up: 2 ICPs · offer saved · 1,204 on never contact. Sending tools are asked when you send.", flow("setup", 4), "done")] })),
      ] })),
    ] }),
  ] })), ],
  find: [ob(undefined, flow("find", 0, undefined, { open: "find" })), ob("About 3,840 people match. Here are 25.", d({ title: "Save 100 to a new list", line: "Heads of legal ops at 200–2,000 employee US companies.", price: "$1.00", primary: "Save 100 to a new list", secondary: "Do fewer", third: "Not now", open: "find", result: "Saving 100 to Legal ops heads · Dec 6", then: [
    ob("Saved 100 people to Legal ops heads. 0 already on your lists, 3 on never contact skipped.", d({ title: "Find work emails for 97", line: "Blitz first, then 5 more tools until one finds it; MillionVerifier checks each.", price: "up to $2.91", primary: "Find work emails for 97", third: "Not now", open: "list:heads", result: "Finding emails · 97", then: [ob(undefined, flow("emails", 1, "Finding emails · 64 of 97 · $1.20 so far…", { run: [64, 97], stop: true, open: "list:running" }), "thinking")] })),
  ] }))],
  plan: [ob(undefined, flow("plan", 0, "Your AI is breaking it down…", { name: "Plan a list · Logistics legal", open: "plan:who" }), "thinking"), ob("About 4,100 companies. That's Focused: segments of 1–5k, about 1,000 a day. I found 6 places they're listed.", d({ title: "Approve the plan", line: "6 sources · fit in plain words · 2 people per company.", price: "$3.10 to pull", primary: "Approve the plan", secondary: "Edit", third: "Not now", open: "plan", result: "Approved · pulling sources", then: [
    ob("Page 1 of the TIA member directory has 48 companies. Pull 10 pages?", d({ title: "Pull 10 pages", line: "TIA member directory · about 480 companies.", price: "$0.10", primary: "Pull 10 pages", third: "Skip it", result: "Pulled 480 companies", then: [
      ob("612 companies, 140 without a website.", d({ title: "Find 140 websites", price: "$1.40", primary: "Find 140 websites", third: "Not now", result: "Found 131 websites", then: [
        ob("Here's what fits, in plain words. A 40-row sample first.", d({ title: "Score the rest · 572 rows", line: "Sample: Keep 24 · Unsure 9 · Drop 7.", price: "$0.29", primary: "Score the rest · 572 rows", secondary: "Edit the fit rules", open: "plan:fit", result: "Scored: 438 keep", then: [
          ob("3 segments: Mid-size carriers (210) · 3PLs (140) · Brokers (88).", d({ title: "Find people and emails for 438 companies", line: "2 per company · email waterfall · verified.", price: "$22", primary: "Find people and emails for 438 companies", third: "Not now", result: "Finding · runs in the background", then: [ob("List score 78 (fit 85, niche 80, emails 70). Next: write the campaign.", flow("plan", 7))] })),
        ] })),
      ] })),
    ] })),
  ] }))],
  import: [ob(undefined, flow("import", 0, undefined, { open: "import" })), ob("I read webinar-leads.csv: 1,240 rows, columns guessed. Check them on the right, then create the list.", d({ title: "Create the list", line: "Webinar leads Nov · duplicates merged · never contact skipped.", primary: "Create the list", secondary: "Check the columns", open: "import", result: "Imported 1,240", then: [
    ob("Imported 1,240 · 37 duplicates merged · 12 on never contact skipped. 410 have no email.", d({ title: "Find emails for 410", line: "You pay only for emails found.", price: "up to $12.30", primary: "Find emails for 410", third: "Not now", result: "Finding emails · 410" })),
  ] }))],
  source: [ob(undefined, flow("source", 0, undefined, { name: "Leads from a post", open: "import:webhook" })), ob("Rows in: LinkedIn post · drop the company's own staff · cap 200.", d({ title: "Pull engagers", line: "About 180 people reacted or commented.", price: "$0.36", primary: "Pull engagers", third: "Not now", result: "Pulled 164 new people", then: [
    ob("164 new people (16 work at the poster's company, left out).", d({ title: "Check this post every day for a week", line: "New reactions only · Work › Scheduled with Run now, Skip, Pause.", price: "$0.05 a day · $0.35 total", primary: "Turn on", third: "Not now", result: "On · next check tomorrow 8:00" })),
  ] }))],
  emails: [ob("Find 2 people per company: Head of Legal Ops, GC.", d({ title: "Find people at 120 companies", line: "Mid-size carriers · 2 per company.", price: "up to $4.80", primary: "Find people at 120 companies", third: "Not now", open: "list:carriers", result: "204 people found", then: [
    ob("204 people found.", d({ title: "Find work emails for 204", line: "Blitz first, then Kitt, Findymail, Prospeo… until one finds it; MillionVerifier checks each.", price: "up to $6.12", primary: "Find work emails for 204", secondary: "Change the order", open: "column:email", result: "Done · $4.02", then: [
      ob("Done: 151 verified, 18 risky (catch-all), 35 not found · $4.02.", { k: "pick", title: "Find the 35 another way", options: [{ label: "Personal email", meta: "$0.05 a found" }, { label: "LinkedIn profile", meta: "$0.01 each", on: true }, { label: "Phone", meta: "$0.12 a found" }], primary: "Find the 35", price: "up to $0.35", multi: true }),
    ] })),
  ] }))],
  enrich: [ob(undefined, flow("enrich", 0, undefined, { name: "Enrich · Tech stack", open: "column:tech" })), ob("Test on row 3 (Ardent Capital): Salesforce, Ironclad, Slack.", d({ title: "Run on 412 rows", line: "Tech stack from BuiltWith.", price: "$16.48", primary: "Run 10 first", secondary: "Run on 412 rows", third: "Add without running", result: "10 done: 9 found, 1 no result", then: [
    ob("10 done: 9 found, 1 no result. Run the other 402?", d({ title: "Run on 402", price: "$16.08", primary: "Run on 402", third: "Not now", open: "list", result: "Done: 371 found, 31 no result · $14.84", then: [
      ob("Done: 371 found, 31 no result · $14.84.", { k: "pick", title: "Next step", options: [{ label: "Find work emails", meta: "$9.03", on: true }, { label: "Add a first line", meta: "Your AI" }, { label: "Score fit", meta: "$0.21" }], primary: "Add these", multi: true }),
    ] })),
  ] }))],
  segments: [ob("Your AI split Legal ops Q1 by angle.", { k: "pick", title: "Use these 3 segments", line: "Saved as views in the list.", options: [{ label: "Mid-size carriers · contract volume with carriers", meta: "210", on: true }, { label: "3PLs · customer contracts per lane", meta: "140", on: true }, { label: "Brokers · carrier onboarding paperwork", meta: "88", on: true }], primary: "Use these 3 segments", price: "Free (your AI)", multi: true, result: "3 segments saved as views", then: [
    ob("List score 64 · emails are the weak part.", d({ title: "Find 40 more emails", line: "The 40 with a fit of Keep and no verified email.", price: "$1.20", primary: "Find 40 more emails", third: "Not now", result: "Finding 40" })),
  ] })],
  records: [ob("3 accounts from Legal ops replied (6 people).", d({ title: "Accounts that replied", line: "Legal ops · 3 accounts · 6 people.", primary: "Open Accounts & People", open: "records:replied", secondary: "Send them to a play", result: "Sent 3 to Funding and news outbound" }))],
  lists: [ob("You have 6 lists. Legal ops Q1 is the newest.", d({ title: "Open your lists", primary: "Open your lists", open: "lists" }))],
  saved: [ob("Saved First line as a saved AI column. Test it before publishing.", d({ title: "Publish First line from recent news", line: "Used in 3 lists · your AI writes · Free.", primary: "Publish", secondary: "Edit the prompt", open: "saved:editor", result: "Published v1", then: [ob("Publishing v2 changes 3 lists. Re-run them?", { k: "chips", ids: ["Re-run all 3", "Only new rows", "Not now"] })] }))],
  campaign: [ob(undefined, flow("campaign", 0, undefined, { name: "Write a campaign · Mid-size carriers", open: "campaign" })), ob(undefined, d({ title: "Approve the plan", line: "210 people · Problem → proof → soft ask · 4 variants · follow-up after 3 days.", price: "Free · your AI writes", primary: "Approve the plan", secondary: "Edit", third: "Ask Jordan to review", open: "campaign", result: "Approved · writing 5 samples", then: [
    ob("5 samples ready. Write the other 205?", d({ title: "Write the rest", line: "Batches of 40, checked as they come.", primary: "Write the rest", secondary: "Open drafts", open: "drafts", result: "Writing 205", then: [
      ob("205 written · 7 need a fix (2 blanks, 5 too similar).", d({ title: "Approve 198 emails", line: "7 held for fixes · first email below.", sample, primary: "Approve 198 emails", secondary: "Open drafts", open: "drafts", result: "Approved 198", then: [
        ob("Approved 198. Include 18 risky (catch-all) emails?", d({ title: "Leave out 18 risky emails", line: "Catch-all domains bounce more often.", primary: "Leave them out", secondary: "Include them", result: "Left out 18", then: [
          ob(undefined, { k: "cl", title: "Send 198 emails · Smartlead", line: "Sending to Smartlead is coming soon. Your 198 approved emails wait here.", count: 198, instantly: true }),
        ] })),
      ] })),
    ] })),
  ] }))],
  review: [ob("198 emails for Mid-size carriers are ready.", d({ title: "Approve 198 emails", line: "First email for Anika Rao shown · 7 held for fixes.", sample, primary: "Approve 198 emails", secondary: "Open drafts", open: "drafts", result: "Approved 198", then: [ob(undefined, { k: "cl", title: "Send 198 emails · Smartlead", line: "Sending to Smartlead and Instantly is coming soon. Your 198 approved emails wait here.", count: 198, instantly: true })] }))],
  play: [ob(undefined, flow("play", 0, undefined, { name: "Run a play · Hiring-signal outbound", open: "play:draft" })), ob("Which roles signal it?", { k: "pick", title: "Roles that signal it", options: [{ label: "Legal Operations Manager", on: true }, { label: "Contract Manager", on: true }, { label: "Paralegal" }, { label: "Other" }], primary: "Use these roles", multi: true, secondary: "Skip (use the ICP)", result: "Roles: Legal Operations Manager, Contract Manager", then: [
    ob(undefined, d({ title: "Test on 10", line: "Nothing is sent. You see each row and why it fits.", price: "up to $0.62", primary: "Test on 10", third: "Not now", open: "play:test", result: "Tested · $0.58", then: [
      ob("10 tested: 7 fit, 6 emails found, first lines written. Results go to your Review.", d({ title: "Turn on Hiring-signal outbound", line: "Mondays 8:00. Results go to your Review.", price: "$1.10 a run", primary: "Turn on Hiring-signal outbound", secondary: "See the test", third: "Ask Jordan to approve", open: "play:test", result: "Live (v1) · next run Monday 8:00" })),
    ] })),
  ] })],
  "ask-play": [ob("None of the 16 ready plays does this. Send it to our team?", d({ title: "Send to our team", line: "“Find people who reviewed Ironclad or Juro on G2 and turn them into accounts.”", primary: "Send to our team", third: "Not now", result: "Sent · usually 2 working days", then: [ob(undefined, hear("Waiting for the GTM Engineers team since Dec 6 · usually 2 working days"))] }))],
  replies: [ob("Anika Rao replied: interested.", d({ title: "Answer Anika Rao", line: "“Sure, this is timely… Thursday works?” · drafted answer with 2 times.", primary: "Send", secondary: "Edit", third: "Snooze", open: "replies", result: "Sent to Anika from sarah@fernway-mail.com" }), "needs")],
  meetings: [ob("1 upcoming this week, show rate 62% (aim for 70–80%).", d({ title: "Open meetings", primary: "Open meetings", open: "meetings" }))],
  results: [ob("Last 30 days: 640 emailed · 3.1% replied · 6 positive · 2 meetings. One thing to fix: the offer.", d({ title: "Rework your offer", line: "3.1% reply, but only 30% of replies are positive (1 lead per 107 people).", primary: "Rework your offer", secondary: "Open results", open: "results", result: "Opened Company › Offers & proof" }))],
  sending: [ob("300 a day needs 20 Google mailboxes across 7 sending domains (fernway-mail.com plus 6 like it), ready Dec 21 (15-day warm-up), $180 a month at Smartlead/Google prices.", d({ title: "Open the planner", primary: "Open the planner", open: "sending:planner" }))],
  autonomy: [ob("Here's what I do by myself and what I ask first.", d({ title: "Open the profile", line: "Sending always asks. Spending outside a plan asks with the amount.", primary: "Open the profile", open: "profile" }))],
  ask: [ob("301 of 412 in Legal ops Q1 have a verified email; 18 are risky (catch-all) and 93 have none.", d({ title: "Find 93 emails", line: "You pay only for emails found.", price: "up to $2.79", primary: "Find 93 emails", third: "Not now", result: "Finding 93" }))],
  operators: [ob("Admin is for the GTM Engineers team.", d({ title: "Open Admin", primary: "Open Admin", open: "ops" }))],
};

/* ------------------------------------------------------------------ every state */

const F0 = "F0 Set up Outbound", F1 = "F1 Find leads", F2 = "F2 Plan a list", F3 = "F3 Import a list", F4 = "F4 Leads from a source", F5 = "F5 Enrich a list",
  F6 = "F6 Find people & emails", F7 = "F7 Segments & list score", F8 = "F8 Run a play", F9 = "F9 Ask for a play", F10 = "F10 Write a campaign",
  F11 = "F11 Review & send", F12 = "F12 Replies", F13 = "F13 Meetings", F14 = "F14 Results & rules", F15 = "F15 Sending health", F16 = "F16 Accounts & People",
  F17 = "F17 Saved AI columns", F18 = "F18 Manage lists", F19 = "F19 Ask anything", F20 = "F20 Operators", F21 = "F21 What Outbound may do", SH = "Frame & shared states";

const S = (id: string, flowName: string, title: string, msgs: Msg[], more: Partial<ObScene> = {}): ObScene => ({ id, flow: flowName, title, msgs, greeting: "short", ...more });

export const OB_SCENES: ObScene[] = [
  // ---------------------------------------------------------------- frame + shared (§0, §2)
  { id: "home", flow: SH, title: "Outbound chat: returning greeting + Needs you (top 3, +2 in Work)", greeting: "home" },
  { id: "new-chat", flow: SH, title: "New chat: 4 picture cards + chips", greeting: "new" },
  { id: "before-send", flow: SH, title: "Before any send: greeting never claims results", greeting: "before" },
  { id: "loading", flow: SH, title: "Loading: skeleton, then Still loading…", greeting: "loading" },
  S("work", SH, "Work · Outbound (Needs you · Running · Waiting · Scheduled · Done)", [ob(undefined, { k: "needs" })], { open: ["work"] }),
  S("work-empty", SH, "Work: nothing needs you", [ob(undefined, { k: "needs", empty: true })], { open: ["work:empty"] }),
  S("work-huge", SH, "Work: 140 need you, grouped by job", [ob("140 things need you. Grouped by job, oldest first.")], { open: ["work:huge"] }),
  S("work-x", SH, "Work full width", [], { open: ["work"], x: true }),
  S("flows", SH, "Flows panel: 22 flows grouped, priced", [], { open: ["flows"] }),
  S("flows-x", SH, "Flows full width: all 15 picture cards + every flow", [], { open: ["flows"], x: true }),
  S("running", SH, "RUN: job running (flow card + Stop, chat quiet)", [you("Find work emails for Mid-size carriers"), ob(undefined, flow("emails", 1, "Finding emails · 212 of 412 · $3.10 so far…", { run: [212, 412], stop: true, open: "list:running", name: "Find people & emails · Mid-size carriers" }), "thinking")], { open: ["list:running"] }),
  S("done-line", SH, "DONE: result line + one next step", [ob("Done: 19 fit, 14 emails found, 2 risky left out · $0.71.", d({ title: "Write the campaign", line: "Legal ops heads · 14 people with verified emails.", price: "Free · your AI writes", primary: "Write the campaign", third: "Not now", result: "Writing the plan" }), "done")]),
  S("f-prov", SH, "F-PROV: a data tool failed (partial)", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "work emails for Legal ops Q1", reason: "Findymail didn't answer; Prospeo tried next and found 8. 12 still missing. Details: Findymail 503 at 10:42.", fix: "Try again", fixPrice: "$0.40" } }, "stopped")]),
  S("f-prov-all", SH, "F-PROV: every tool in the order failed", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "work emails for Legal ops Q1", reason: "Every tool in your order failed (Blitz: timeout · Findymail: 500). Nothing was charged.", fix: "Try again", fixPrice: "$0.40" } }, "stopped")]),
  S("f-time", SH, "F-TIME: job ran too long / cut by a release", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "Plan a list for Legal ops", reason: "It ran too long. Nothing was charged for the unfinished part.", fix: "Try again", fixPrice: "$0.31" } }, "stopped")]),
  S("f-ai", SH, "F-AI: your AI didn't answer", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "first lines for Legal ops Q1", reason: "Your AI didn't answer in 10 minutes (Claude). 40 first lines are still waiting.", fix: "Send again", fixPrice: "" } }, "stopped")]),
  S("f-limit", SH, "F-LIMIT: spend limit hit", [ob(undefined, d({ title: "Stopped: Outbound's monthly limit ($100) is reached", line: "212 cells are held. They run again as soon as there's room.", primary: "Raise limit", secondary: "Pay from Everything else", third: "Not now", tone: "stop", result: "Limit raised to $150 · 212 cells running again" }), "stopped")]),
  S("wallet", SH, "WALLET: checked before queueing, Add money in place", [you("Find tech stack for Legal ops Q1"), ob(undefined, wallet("$2.40", "$0.85", "25 for $0.60"), "stopped")]),
  S("wallet-resumed", SH, "WALLET: topped up, held work resumes by itself", [ob(undefined, hear("Topped up · 212 cells running again")), ob(undefined, flow("enrich", 2, "Running 212 cells · $1.10 so far…", { run: [40, 212], stop: true, name: "Enrich · Tech stack" }), "thinking")]),
  S("conn", SH, "CONN: a connection missing for a step that exists", [you("Use our won deals to shape the ICP"), ob(undefined, { k: "frame", c: { k: "connect", from: "outbound", tool: "HubSpot", line: "Connect HubSpot to read your won deals. Or drop a CSV of them here.", waiting: "1 waiting", key: false } })]),
  S("cl", SH, "CL: connect later (never a dead button, not Needs you)", [ob(undefined, { k: "cl", title: "Send 38 emails · Smartlead", line: "Sending to Smartlead and Instantly is coming soon. Your 38 approved emails wait here.", count: 38, instantly: true })], { open: ["work"] }),
  S("ai-off", SH, "AI: your AI not connected (data runs, writing waits)", [ob(undefined, aiCard("Connect your AI to write 412 first lines. Data columns keep running; only the writing waits."))], { open: ["list:ai"] }),
  S("teammate", SH, "TEAM: ask a teammate (Jordan approves by link)", [ob(undefined, team("Jordan", "Plan for Legal ops Q1"), "waiting")], { open: ["work"] }),
  S("rep-view", SH, "Sales lead view (Jordan): own replies, meetings and drafts; no spending", [ob("1 reply and 3 drafts from your mailbox need you.", d({ title: "Answer Victor Hale · wrong person", line: "Suggests Ana Gomez, Head of Legal Ops · drafted answer ready.", primary: "Answer Victor", open: "replies:wrong" })), ob(undefined, d({ title: "Find work emails for 97", line: "Legal ops heads · you pay only for emails found.", primary: "Find work emails for 97", price: "up to $2.91", state: "disabled", reason: "Only editors can spend. Ask Sarah to approve?", secondary: "Ask Sarah" }))], { role: "rep" }),
  S("viewer", SH, "Sales lead view: Sarah's decisions are read-only for Jordan", [ob(undefined, d({ title: "Approve 38 emails · Legal ops Q1", line: "2 held for fixes.", state: "readonly", result: "Sarah decides this", primary: "Approve" }))], { role: "rep" }),
  S("refresh", SH, "REF: refresh mid-flow (card resumes, edit restored)", [ob(undefined, flow("setup", 2, "Unsaved edit restored", { meta: "Step 3 of 4 · Never contact" })), ob(undefined, hear("A paid step is never queued twice by a refresh."))]),
  S("paused", SH, "Outbound paused: banner in chat", [ob(undefined, { k: "banner", text: "Outbound is paused since Dec 6 · 2 plays and 1 schedule stopped", action: "Resume" }, "off")]),
  S("unknown", SH, "Unknown ask: 3 closest flows", [you("Can you post this on Reddit?"), ob("I can't do that one yet. These are closest:", { k: "closest", ids: ["source", "play", "ask-play"] })]),

  // ---------------------------------------------------------------- F0 Set up Outbound
  { id: "setup-first", flow: F0, title: "First open, no Company: website input", greeting: "first" },
  S("setup-reading", F0, "Loading: Reading fernway.io…", [you("fernway.io"), ob(undefined, flow("setup", 0, "Reading fernway.io…", { meta: "Step 1 of 4 · Check your ICPs" }), "thinking")], { greeting: "first" }),
  S("setup-icps", F0, "Step 1: D18 Use these 2 ICPs + ICP cards", FLOW_START.setup!, { open: ["icps"] }),
  S("setup-offer", F0, "Step 2: offer chips (Write 3 for me · Type my own)", [ob(undefined, flow("setup", 1)), ob("What do you offer in a first email? One line and a link.", { k: "chips", ids: ["Write 3 for me", "Type my own"] })], { open: ["offers"] }),
  S("setup-offer-pick", F0, "Step 2: D15 pick one of 3 offers", [ob(undefined, flow("setup", 1)), ob("Your AI wrote 3.", { k: "pick", title: "Use this offer", options: [{ label: "Cut carrier contract review from a week to a day.", on: true }, { label: "Every clause and approval in one place, not 40 email threads." }, { label: "See which carrier contracts renew next quarter, in one view." }], primary: "Use this offer", secondary: "More like these" })], { open: ["offers"] }),
  S("setup-offer-ai", F0, "Step 2: AI not connected (Write 3)", [ob(undefined, flow("setup", 1)), ob("Connect your AI to write offers. Or type your own.", aiCard("Connect your AI to write 3 offers."))]),
  S("setup-never", F0, "Step 3: never contact (upload / skip)", [ob(undefined, flow("setup", 2)), ob("Anyone we must never email? Drop your customer list or type domains.", { k: "chips", ids: ["Upload customers", "Skip"] })], { open: ["never"] }),
  S("setup-first-list", F0, "Step 4: D11 Build your first list · $0.60", [ob(undefined, flow("setup", 3)), ob("Ready for your first list?", d({ title: "Build your first list", line: "25 companies that fit Legal ops.", price: "$0.60", primary: "Build your first list", third: "Not now", result: "Building · 25 companies" }))]),
  S("setup-wallet", F0, "Step 4: wallet empty", [ob(undefined, flow("setup", 3)), ob(undefined, wallet("$0.60", "$0.00"), "stopped")]),
  S("setup-done", F0, "Done: Outbound is set up", [ob("Outbound is set up: 2 ICPs · offer saved · 1,204 on never contact. Sending tools are asked when you send.", flow("setup", 4), "done")]),
  S("setup-blocked", F0, "Failed: site unreadable", [you("fernway.io"), ob("I couldn't read fernway.io (it blocked us). Tell me in one line who you sell to.", { k: "chips", ids: ["Type it", "Try again"] }, "stopped")], { greeting: "first" }),
  S("setup-thin", F0, "Failed: site doesn't say who buys", [you("fernway.io"), ob("Your site doesn't say who buys. Who do you sell to?", { k: "chips", ids: ["Legal teams", "Procurement teams", "Operations leaders"] })], { greeting: "first" }),
  S("setup-teammate", F0, "Teammate: only admins change ICPs → Ask Sarah", [ob(undefined, d({ title: "Use these 2 ICPs", line: "Only admins can change ICPs. Ask Sarah?", primary: "Ask Sarah", third: "Not now" }))], { open: ["icps:teammate"], role: "rep" }),
  S("setup-refresh", F0, "Refresh mid-setup: resumes at Step 3 of 4", [ob(undefined, flow("setup", 2, "Picked up where you left off")), ob("Anyone we must never email? Drop your customer list or type domains.", { k: "chips", ids: ["Upload customers", "Skip"] })]),
  S("setup-already", F0, "Already set up: change one?", [you("Set up Outbound"), ob("You're set up (2 ICPs, offer, never contact). Change one?", { k: "chips", ids: ["ICPs", "Offer", "Never contact"] })]),

  // ---------------------------------------------------------------- F1 Find leads
  S("find", F1, "Filters + count + 25 matches (panel)", [you("Heads of legal ops at 200–2,000 employee US companies"), ...FLOW_START.find!], { open: ["find"] }),
  S("find-x", F1, "Large: filter rail left, results right", [], { open: ["find"], x: true }),
  S("find-empty", F1, "Empty: describe who you want", [you("Find leads"), ob("Describe who you want, or set filters.", flow("find", 0))], { open: ["find:empty"] }),
  S("find-counting", F1, "Loading count: Counting…", [you("Heads of legal ops in the US"), ob(undefined, flow("find", 0, "Counting…"), "thinking")], { open: ["find:counting"] }),
  S("find-none", F1, "No results: closest filter to drop", [you("Heads of legal ops, started in role under 6 months"), ob("No people match all of these. Closest: drop ‘Started in role < 6 months’ (adds about 1,100).", d({ title: "Drop it", primary: "Drop it", third: "Not now", result: "Dropped · about 1,100 match" }))], { open: ["find:none"] }),
  S("find-wide", F1, "Too many (>50,000): add a filter or plan a list", [you("Lawyers in the US"), ob("About 212,000 match. That's wide; add a filter or plan a list.", { k: "chips", ids: ["Add size", "Plan a list"] })], { open: ["find:wide"] }),
  S("find-running", F1, "Running: importing 64 of 100", [ob(undefined, flow("find", 2, "Importing 100 · 64 done…", { run: [64, 100], open: "list:heads" }), "thinking")], { open: ["list:heads"] }),
  S("find-done", F1, "Done: saved + next D11 Find work emails", [ob("Saved 100 people to Legal ops heads. 0 already on your lists, 3 on never contact skipped.", d({ title: "Find work emails for 97", line: "You pay only for emails found.", price: "up to $2.91", primary: "Find work emails for 97", secondary: "Open table", open: "list:heads", expand: true, third: "Not now", result: "Finding emails · 97" }), "done")], { open: ["list:heads"] }),
  S("find-partial", F1, "Partial import: a tool failed mid-way", [ob("Saved 64 of 100. The rest failed at the source.", d({ title: "Try the other 36", price: "$0.36", primary: "Try the other 36", third: "Not now", tone: "stop", result: "Saved 36 more" }), "stopped")]),
  S("find-wallet", F1, "Wallet short: Do fewer (25 for $0.25)", [ob(undefined, wallet("$1.00", "$0.40", "Save 25 for $0.25"), "stopped")]),
  S("find-big", F1, "Over $5: total in bold on the same card", [ob(undefined, d({ title: "Save 2,400 to a new list", line: "Heads of legal ops.", price: "$24.00", big: "$24.00", primary: "Save 2,400 to a new list", secondary: "Do fewer", third: "Not now", result: "Saving 2,400" }))]),
  S("find-dup", F1, "Duplicates: add the other 82?", [ob("18 of these are already in Legal ops Q1. Add the other 82?", d({ title: "Add 82", price: "$0.82", primary: "Add 82", third: "Not now", result: "Added 82" }))]),
  S("find-viewer", F1, "Teammate: only editors can spend", [ob(undefined, d({ title: "Save 100 to a new list", line: "Heads of legal ops.", price: "$1.00", primary: "Save 100 to a new list", state: "disabled", reason: "Only editors can spend. Ask Sarah to approve?", secondary: "Ask Sarah" }))], { role: "rep" }),
  S("find-huge", F1, "Huge: save all 38,400 in the background", [ob(undefined, d({ title: "Save all 38,400", line: "Runs in the background (about 20 min). Keeps going if you leave.", price: "$384", big: "$384", primary: "Save all 38,400", secondary: "Do fewer", result: "Importing 12,000 of 38,400" }))], { open: ["work"] }),
  S("find-companies", F1, "Company mode: target accounts", [you("Find target accounts for Procurement"), ob("About 1,920 companies match. Companies we already have show free.", d({ title: "Save 100 companies to a new list", price: "$0.50", primary: "Save 100 companies to a new list", third: "Not now", open: "find:companies", result: "Saved 100 companies" }))], { open: ["find:companies"] }),

  // ---------------------------------------------------------------- F2 Plan a list
  S("plan-who", F2, "Step 1: Who (your AI breaks it down)", [you("Plan a list of mid-size US logistics companies with in-house legal"), ob(undefined, flow("plan", 0, "Your AI is breaking it down…", { name: "Plan a list · Logistics legal" }), "thinking")], { open: ["plan:who"] }),
  S("plan-market", F2, "Step 2: market size and mode (Focused)", [ob("About 4,100 companies. That's Focused: segments of 1–5k, about 1,000 a day.", flow("plan", 1, undefined, { name: "Plan a list · Logistics legal" }))], { open: ["plan:market"] }),
  S("plan", F2, "Step 3: D1 Approve the plan (sources priced)", [you("Plan a list of mid-size US logistics companies with in-house legal"), ...FLOW_START.plan!], { open: ["plan"] }),
  S("plan-x", F2, "Large: the plan as one document", [], { open: ["plan"], x: true }),
  S("plan-pull", F2, "Step 4: Pull 10 pages per source", [ob(undefined, flow("plan", 3, undefined, { name: "Plan a list · Logistics legal" })), ob("Page 1 of the TIA member directory has 48 companies. Pull 10 pages?", d({ title: "Pull 10 pages", price: "$0.10", primary: "Pull 10 pages", third: "Skip it", result: "Pulled 480 companies" }))], { open: ["plan:pull"] }),
  S("plan-websites", F2, "Find 140 websites", [ob("612 companies, 140 without a website.", d({ title: "Find 140 websites", price: "$1.40", primary: "Find 140 websites", third: "Not now", result: "Found 131" }))], { open: ["plan:pull"] }),
  S("plan-fit", F2, "Step 5: fit rules → sample → score the rest", [ob(undefined, flow("plan", 4, undefined, { name: "Plan a list · Logistics legal" })), ob("Here's what fits, in plain words. Sample: Keep 24 · Unsure 9 · Drop 7.", d({ title: "Score the rest · 572 rows", price: "$0.29", primary: "Score the rest · 572 rows", secondary: "Edit the fit rules", open: "plan:fit", result: "Scored · 438 keep" }))], { open: ["plan:fit"] }),
  S("plan-facts", F2, "Step 6: D15 facts worth adding", [ob("Facts worth adding:", { k: "pick", title: "Add facts", multi: true, options: [{ label: "Has a GC (yes/no)", meta: "$0.003 each", on: true }, { label: "Fleet size band", meta: "$0.003 each", on: true }, { label: "Hiring legal", meta: "$0.04 a company" }], primary: "Add 2 facts", price: "$3.67" })], { open: ["plan:fit"] }),
  S("plan-segments", F2, "Segments: 3 with counts", [ob("3 segments: Mid-size carriers (210) · 3PLs (140) · Brokers (88).", flow("plan", 5, undefined, { name: "Plan a list · Logistics legal" }))], { open: ["plan:segments"] }),
  S("plan-people", F2, "Step 7: D11 Find people and emails · $22", [ob(undefined, d({ title: "Find people and emails for 438 companies", line: "2 per company · email waterfall · verified.", price: "$22", primary: "Find people and emails for 438 companies", third: "Not now", result: "Running in the background" }))], { open: ["plan:people"] }),
  S("plan-done", F2, "Done: list score 78 + next", [ob("List score 78 (fit 85, niche 80, emails 70). Next: write the campaign.", d({ title: "Write a campaign", line: "Mid-size carriers · 210 people.", price: "Free · your AI writes", primary: "Write a campaign", third: "Not now" }), "done")], { open: ["plan:done"] }),
  S("plan-empty", F2, "Empty: tell me who you sell to", [you("Plan a list"), ob("Tell me who you sell to in a sentence. I'll find where they're listed.")]),
  S("plan-ai", F2, "AI not connected: step 1 needs your AI", [you("Plan a list of logistics companies"), ob("Plan a list needs your AI for step 1.", aiCard("Connect Claude or ChatGPT. No fallback writer."))]),
  S("plan-ai-silent", F2, "AI silent (F-AI)", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "Plan a list · step 1", reason: "Your AI didn't answer in 10 minutes (Claude). Nothing was charged.", fix: "Send again", fixPrice: "" } }, "stopped")]),
  S("plan-broad", F2, "Too broad: pick one industry or region", [ob("This is very broad (about 210,000). Pick one industry or a region.", { k: "chips", ids: ["Logistics only", "Healthcare only", "Texas only"] })], { open: ["plan:broad"] }),
  S("plan-few", F2, "Few (<3k): wait for a signal", [ob("About 900 companies. That's Few: we'll wait for a signal before emailing (hiring, funding).", { k: "chips", ids: ["Use a hiring signal"] })], { open: ["plan:market"] }),
  S("plan-dir", F2, "Directory unreadable: skip it", [ob("TIA member directory didn't list companies on page 1.", { k: "chips", ids: ["Skip it", "Try another page"] }, "stopped")], { open: ["plan"] }),
  S("plan-drop", F2, "Sample all Drop: rules too strict", [ob("All 40 dropped. The fit rules may be too strict.", d({ title: "Loosen the rules", primary: "Edit the fit rules", secondary: "Keep anyway", open: "plan:fit" }), "stopped")], { open: ["plan:fit"] }),
  S("plan-wallet", F2, "Wallet at a pull: earlier steps kept", [ob(undefined, wallet("$12.00", "$3.20", "Pull 200 rows for $4.80"), "stopped")], { open: ["plan:pull"] }),
  S("plan-teammate", F2, "Teammate: ask Jordan to check the fit rules", [ob(undefined, team("Jordan", "Fit rules for Logistics legal"), "waiting")]),
  S("plan-huge", F2, "Huge (Wide 214,000): caps per click", [ob("About 214,000 · Wide: segments of 2–10k, 10,000 a day; no signals. Our company index pulls at most 1,000 per click.", flow("plan", 1, undefined, { name: "Plan a list · US freight" }))], { open: ["plan:market"] }),
  S("plan-local", F2, "Local plan: info@ with no greeting", [ob("No greeting: we'll email info@ addresses for 31 companies with no named person.")], { open: ["plan:segments"] }),

  // ---------------------------------------------------------------- F3 Import
  S("import", F3, "Check the columns (guessed mapping)", [you("webinar-leads.csv"), ...FLOW_START.import!], { open: ["import"] }),
  S("import-empty", F3, "Empty: drop a file, paste, or pick a tool", [you("Import a list"), ob("Drop a CSV or Excel file, paste rows, or pick a tool.", { k: "chips", ids: ["Upload", "Paste", "HubSpot", "LinkedIn tool"] })], { open: ["import:empty"] }),
  S("import-reading", F3, "Loading: Reading webinar-leads.csv…", [you("webinar-leads.csv"), ob(undefined, flow("import", 0, "Reading webinar-leads.csv…"), "thinking")]),
  S("import-done", F3, "Done: imported + Find emails for 410", [ob("Imported 1,240 · 37 duplicates merged · 12 on never contact skipped. 410 have no email.", d({ title: "Find emails for 410", line: "You pay only for emails found.", price: "up to $12.30", primary: "Find emails for 410", third: "Not now" }), "done")], { open: ["list:huge"] }),
  S("import-big", F3, "Too big for chat: background import", [you("leads-2026.csv"), ob("That file has 22,000 rows. I'll import it in the background.", flow("import", 1, "Importing 8,000 of 22,000 · keeps going if you leave…", { run: [8000, 22000], stop: true }), "thinking")], { open: ["work"] }),
  S("import-over", F3, "Over 50,000 rows", [you("all-contacts.csv"), ob("Over 50,000 rows. Split the file or ask our team.", { k: "chips", ids: ["Ask our team"] }, "stopped")]),
  S("import-bad", F3, "Bad file (PDF)", [you("leads.pdf"), ob("I couldn't read that file (it's a PDF). Use CSV or Excel.", undefined, "stopped")]),
  S("import-nomap", F3, "No name/email/domain column", [ob("None of these columns look like a company or person. Which one is the company?")], { open: ["import:nomap"] }),
  S("import-crm", F3, "CRM import: coming soon", [you("Import my HubSpot list"), ob("Importing from HubSpot is coming soon. Export the list as CSV from HubSpot and drop it here.", d({ title: "Upload CSV", primary: "Upload CSV", result: "Waiting for the file" }))]),
  S("import-linkedin", F3, "LinkedIn tool: own key (HeyReach)", [you("Bring in my HeyReach lists"), ob(undefined, { k: "frame", c: { k: "connect", from: "outbound", tool: "HeyReach", line: "Paste your HeyReach API key to bring in your lists. Read-only; sending waits with the rest.", key: true, signin: false } })]),
  S("import-webhook", F3, "Webhook: send rows to this list", [you("Send form leads to Legal ops Q1"), ob("Anything posted to this address becomes a row.", d({ title: "Copy the address", primary: "Copy the address", open: "import:webhook", result: "Copied" }))], { open: ["import:webhook"] }),

  // ---------------------------------------------------------------- F4 Leads from a source
  S("source", F4, "Post engagers: source form + D11 Pull", [you("People who engaged with this post: linkedin.com/posts/fernway_redlines"), ...FLOW_START.source!]),
  S("source-repeat", F4, "D12 check this post every day for a week", [ob("164 new people (16 work at the poster's company, left out).", d({ title: "Check this post every day for a week", price: "$0.05 a day · $0.35 total", primary: "Turn on", third: "Not now", result: "On · next check tomorrow 8:00" }))], { open: ["list"] }),
  S("source-empty", F4, "Empty: which source?", [you("Leads from a source"), ob("Which source? A post link, roles hiring, a business type and area, an event link…", { k: "chips", ids: ["A LinkedIn post", "Companies hiring", "Local businesses", "Event guests", "Google results", "Companies running ads"] })]),
  S("source-hiring", F4, "Companies hiring: which roles?", [you("Companies hiring legal ops"), ob("Which roles?", { k: "pick", title: "Roles", multi: true, options: [{ label: "Legal Operations Manager", on: true }, { label: "Contract Manager", on: true }, { label: "General Counsel" }], primary: "Find companies hiring", price: "$0.04 a company" })]),
  S("source-badlink", F4, "Bad link", [you("linkedin.com/company/fernway"), ob("That link isn't a LinkedIn post.", { k: "chips", ids: ["Paste another"] })]),
  S("source-none", F4, "No public reactions yet", [ob("No public reactions on this post yet.", { k: "chips", ids: ["Check again tomorrow", "Paste another"] })]),
  S("source-key", F4, "Own key missing (Luma)", [you("Guests of our Luma event"), ob(undefined, { k: "frame", c: { k: "connect", from: "outbound", tool: "Luma", line: "Paste your Luma API key to read event guests. Free.", key: true, signin: false } })]),
  S("source-keywrong", F4, "Key wrong (401)", [ob(undefined, { k: "frame", c: { k: "connect", from: "outbound", tool: "Luma", line: "Luma said the key is wrong (401). Check it in Luma › Settings › API.", error: "Luma: 401 unauthorized", key: true, signin: false } }, "stopped")]),
  S("source-cap", F4, "Daily cap reached (hear)", [ob(undefined, hear("Today's cap (50) reached; the rest come tomorrow."))], { open: ["work"] }),
  S("source-wallet", F4, "Scheduled run skipped: wallet empty", [ob(undefined, d({ title: "Today's check didn't run: wallet empty", line: "LinkedIn post engagers. The wallet is empty.", primary: "Add $25", secondary: "Skip today", tone: "stop", result: "Added $25 · running now" }), "stopped")]),
  S("source-done", F4, "Done: next check tomorrow", [ob("164 new people · next check tomorrow 8:00.", undefined, "done")], { open: ["list"] }),

  // ---------------------------------------------------------------- F5 Enrich + Table workspace
  S("table", F5, "Table workspace (large): every column, sheets, bulk", [], { open: ["list"], x: true }),
  S("list", F5, "List panel: key columns, views, Open full table", [you("Open Legal ops Q1")], { open: ["list"] }),
  S("enrich", F5, "Column panel + D11 Run 10 first / Run on 412", [you("Add their tech stack"), ...FLOW_START.enrich!], { open: ["column:tech"] }),
  S("enrich-test", F5, "10 done: run the other 402?", [ob("10 done: 9 found, 1 no result. Run the other 402?", d({ title: "Run on 402", price: "$16.08", primary: "Run on 402", third: "Not now", result: "Running · 402" }))], { open: ["list"] }),
  S("enrich-done", F5, "Done + D15 next steps", [ob("Done: 371 found, 31 no result · $14.84.", { k: "pick", title: "Next step", options: [{ label: "Find work emails", meta: "$9.03", on: true }, { label: "Add a first line", meta: "Your AI" }, { label: "Score fit", meta: "$0.21" }], primary: "Add these", multi: true }, "done")], { open: ["list"] }),
  S("enrich-empty", F5, "Empty list: add rows first", [you("Add their tech stack"), ob("This list is empty. Add rows first.", { k: "chips", ids: ["Find leads", "Import"] })], { open: ["list:empty"] }),
  S("enrich-notrun", F5, "Column draft: Not run yet", [ob("Added Tech stack without running. 1 column not run yet.")], { open: ["list:notrun"] }),
  S("enrich-running", F5, "Running: fill bars per column, chat quiet", [ob(undefined, flow("enrich", 2, "Running 212 cells · $3.10 so far…", { run: [212, 412], stop: true, name: "Enrich · Tech stack" }), "thinking")], { open: ["list:running"] }),
  S("enrich-stopped", F5, "Stopped by you", [ob("Stopped. 212 done, 190 not run. Nothing charged for those.")], { open: ["list"] }),
  S("enrich-errors", F5, "Partial errors: D21 Retry 12 errors", [ob(undefined, d({ title: "Retry 12 errors", line: "BuiltWith timed out on 12 rows. Details: timeout after 30 s.", price: "$0.48", primary: "Retry 12 errors", secondary: "Details", open: "column:failed", tone: "stop", result: "Retrying 12" }), "stopped")], { open: ["list:errors"] }),
  S("enrich-low", F5, "No result high: only 22% found", [ob("Only 22% found. Try another source?", { k: "chips", ids: ["Edit providers", "Find another way"] })], { open: ["list"] }),
  S("enrich-ai", F5, "AI column without AI: cells wait", [you("Write a first line for each"), ob(undefined, aiCard("Connect your AI to write 412 first lines. Data columns keep running; only the writing waits."))], { open: ["column:ai-off"] }),
  S("enrich-held", F5, "Wallet: cells on hold, resume after top-up", [ob(undefined, wallet("$8.48", "$0.12", "Run 50 for $2.00"), "stopped")], { open: ["list:held"] }),
  S("enrich-depends", F5, "Delete blocked: another column uses it", [you("Delete the tech stack column"), ob("First line uses this column. Delete First line first, or keep both.", { k: "chips", ids: ["Keep both", "Delete First line too"] })]),
  S("enrich-icp", F5, "ICP changed: D18 use the new version?", [ob(undefined, d({ title: "Use the new Legal ops ICP for this list?", line: "Legal ops ICP changed (added ‘General Counsel’).", primary: "Use new version", secondary: "Keep the old", result: "Using the new version" }), "needs")]),
  S("enrich-auto", F5, "D12 run new rows automatically", [ob(undefined, d({ title: "Run new rows automatically", line: "Tech stack on every new row of Legal ops Q1.", price: "$0.04 a row · usually $2 a week", primary: "Turn on", third: "Not now", result: "On · new rows run by themselves" }))]),
  S("enrich-schedule", F5, "D12 re-run every 30 days", [ob(undefined, d({ title: "Re-run tech stack every 30 days", line: "Shows in Work › Scheduled with Run now, Skip next, Pause.", price: "$16 a run · $16 a month", primary: "Turn on", third: "Not now", result: "Scheduled · next Jan 5" }))], { open: ["work"] }),
  S("enrich-comment", F5, "Teammate comment (@Sarah)", [ob(undefined, hear("Jordan commented on Brightwell Health: “is this the right GC? @Sarah” · Sarah got an email.")), ob(undefined, d({ title: "Answer Jordan's comment", line: "Brightwell Health · General Counsel row.", primary: "Open the row", open: "record:account" }))]),
  S("enrich-huge", F5, "Huge (12,400 rows): Run 10 first offered first", [ob(undefined, d({ title: "Run on all 12,400", line: "Runs in the background (about 40 min).", price: "$496", big: "$496", primary: "Run 10 first", secondary: "Run on all 12,400", result: "10 done" }))], { open: ["list:huge"] }),
  S("table-catalog", F5, "Table: Add column catalog (8 kinds, search, Describe a column)", [], { open: ["table:catalog"], x: true }),
  S("table-setup-email", F5, "Table: waterfall setup (order, on/off, verify, region, when it runs, test row)", [], { open: ["table:setup.work-email"], x: true }),
  S("table-setup-research", F5, "Table: web research column (sources and confidence)", [], { open: ["table:setup.research"], x: true }),
  S("table-setup-formula", F5, "Table: formula from words", [], { open: ["table:setup.formula"], x: true }),
  S("table-setup-lookup", F5, "Table: look up in another table", [], { open: ["table:setup.lookup"], x: true }),
  S("table-setup-send", F5, "Table: send column (Instantly on your key)", [], { open: ["table:setup.send-instantly"], x: true }),
  S("table-setup-crm", F5, "Table: send column (HubSpot, coming soon: rows wait)", [], { open: ["table:setup.send-hubspot"], x: true }),
  S("table-setup-typed", F5, "Table: typed column you fill (pick-list)", [], { open: ["table:setup.typed-pick-list"], x: true }),
  S("table-cell", F5, "Table: cell panel (value, found by, cost, fields → Add as column, Re-run, Lock)", [], { open: ["table:cell.p1.tech"], x: true }),
  S("table-cell-history", F5, "Table: cell history (earlier values)", [], { open: ["table:cell.p1.email"], x: true }),
  S("table-cell-comment", F5, "Table: cell comments (@mention)", [], { open: ["table:cell.p3.line"], x: true }),
  S("table-coverage", F5, "Table: coverage per tool (click to filter)", [], { open: ["table:coverage.email"], x: true }),
  S("table-filter", F5, "Table: filter builder (and / or)", [], { open: ["table:filter"], x: true }),
  S("table-sort", F5, "Table: multi-sort", [], { open: ["table:sort"], x: true }),
  S("table-columns", F5, "Table: columns (show/hide, order, frozen, row height)", [], { open: ["table:columns"], x: true }),
  S("table-runs", F5, "Table: run history", [], { open: ["table:runs"], x: true }),
  S("table-settings", F5, "Table: settings (name, folder, duplicate rule, auto-run, schedule)", [], { open: ["table:settings"], x: true }),
  S("table-dedupe", F5, "Table: remove duplicates with preview", [], { open: ["table:dedupe"], x: true }),
  S("table-copy", F5, "Table: try on a copy (apply / discard)", [], { open: ["table:copy"], x: true }),
  S("table-rowsin", F5, "Table: rows in (webhook + scheduled sources)", [], { open: ["table:rowsin"], x: true }),
  S("table-keys", F5, "Table: keyboard shortcuts", [], { open: ["table:keys"], x: true }),
  S("table-import", F5, "Table: big import with progress (8,000 of 22,000)", [], { open: ["table:huge"], x: true }),
  S("table-huge", F5, "Table workspace with 12,400 rows", [], { open: ["list:huge"], x: true }),
  S("table-held", F5, "Table workspace: cells on hold", [], { open: ["list:held"], x: true }),
  S("enrich-undo", F5, "Undo the last change", [you("undo that"), ob(undefined, hear("Restored the Tech stack column (values kept in history)."))], { open: ["list"] }),

  // ---------------------------------------------------------------- F6 Find people & emails
  S("emails", F6, "D11 Find people at 120 companies", [you("Find decision makers at Mid-size carriers"), ...FLOW_START.emails!], { open: ["list:carriers"] }),
  S("emails-find", F6, "D11 Find work emails + waterfall order", [ob("204 people found.", d({ title: "Find work emails for 204", line: "Blitz first, then Kitt, Findymail, Prospeo… until one finds it; MillionVerifier checks each.", price: "up to $6.12", primary: "Find work emails for 204", secondary: "Change the order", open: "column:email", result: "Done · $4.02" }))], { open: ["column:email"] }),
  S("emails-done", F6, "Done: 151 verified · D15 find 35 another way", [ob("Done: 151 verified, 18 risky (catch-all), 35 not found · $4.02.", { k: "pick", title: "Find the 35 another way", options: [{ label: "Personal email", meta: "$0.05 a found" }, { label: "LinkedIn profile", meta: "$0.01 each", on: true }], primary: "Find the 35", price: "up to $0.35", multi: true }, "done")], { open: ["list:carriers"] }),
  S("emails-order", F6, "Provider failed: partial (next tool found 8)", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "work emails for Mid-size carriers", reason: "Findymail didn't answer; the next tool found 8. Details: Findymail 503 at 10:42.", fix: "Try the 12 again", fixPrice: "$0.36" } }, "stopped")], { open: ["column:order"] }),
  S("emails-catchall", F6, "Catch-all second check (BounceBan)", [ob("18 are on catch-all domains.", d({ title: "Check them again with BounceBan", line: "Kept and left out of sends by default until checked.", price: "$0.07", primary: "Check 18 again", third: "Not now", result: "11 now verified, 7 still risky" }))]),
  S("emails-timeout", F6, "Timeouts are not charged", [ob(undefined, hear("6 lookups timed out · Not charged."))], { open: ["column:email"] }),
  S("emails-never", F6, "Never contact hit: skipped, no charge", [ob(undefined, hear("6 people are on never contact; skipped (no charge)."))]),
  S("emails-already", F6, "Already emailed in the last 90 days", [ob(undefined, hear("11 were emailed in the last 90 days by another list; kept but marked."))]),

  // ---------------------------------------------------------------- F7 Segments
  S("seg", F7, "D15 Use these 3 segments", [you("Split this list"), ...FLOW_START.segments!], { open: ["list:carriers"] }),
  S("seg-score", F7, "List score 64 · Find 40 more emails", [ob("List score 64 · emails are the weak part.", d({ title: "Find 40 more emails", price: "$1.20", primary: "Find 40 more emails", third: "Not now" }))]),
  S("seg-ai", F7, "AI not connected", [you("Split this list"), ob(undefined, aiCard("Connect your AI to propose segments."))]),
  S("seg-few", F7, "Too few rows", [you("Split this list"), ob("Segments need at least 50 rows; this list has 31.")]),
  S("seg-nosplit", F7, "No split worth making", [you("Split this list"), ob("No split worth making: every slice is under 5 rows or over 80%.")]),
  S("seg-done", F7, "Done: saved as views", [ob("3 segments saved as views.", undefined, "done")], { open: ["list:carriers"] }),

  // ---------------------------------------------------------------- F8 Run a play
  S("plays", F8, "Plays: your plays + ready plays", [you("Show my plays")], { open: ["plays"] }),
  S("plays-x", F8, "All 16 ready plays (large)", [], { open: ["plays"], x: true }),
  S("plays-empty", F8, "Empty: no plays yet", [you("Show my plays"), ob("No plays yet. Pick one or tell me what should happen every week.", { k: "pics" })], { open: ["plays:empty"] }),
  S("play", F8, "Questions one at a time (chips)", [you("Every Monday, find US companies hiring legal ops and write to the head of legal"), ...FLOW_START.play!], { open: ["play:draft"] }),
  S("play-test", F8, "D11 Test on 10 · nothing is sent", [ob(undefined, flow("play", 1, undefined, { name: "Run a play · Hiring-signal outbound" })), ob(undefined, d({ title: "Test on 10", line: "Nothing is sent.", price: "up to $0.62", primary: "Test on 10", third: "Not now", result: "Tested · $0.58" }))], { open: ["play:draft"] }),
  S("play-testing", F8, "Test running: 6 of 10", [ob(undefined, flow("play", 1, "Testing on 10 · 6 of 10…", { run: [6, 10], name: "Run a play · Hiring-signal outbound" }), "thinking")]),
  S("play-tested", F8, "Tested: rows + why · D12 Turn on", [ob("10 tested: 7 fit, 6 emails found, first lines written. Results go to your Review.", d({ title: "Turn on Hiring-signal outbound", line: "Mondays 8:00. Results go to your Review.", price: "$1.10 a run", primary: "Turn on Hiring-signal outbound", secondary: "See the test", third: "Not now", open: "play:test", result: "Live (v1) · next run Monday 8:00" }))], { open: ["play:test"] }),
  S("play-live", F8, "Done: live v1, next run Monday", [ob("Hiring-signal outbound is live (v1). Next run Monday 8:00.", flow("play", 4, undefined, { name: "Hiring-signal outbound" }), "done")], { open: ["play:new"] }),
  S("play-run", F8, "Each Monday: found N · D3 approve 6", [ob(undefined, hear("Hiring-signal outbound found 9 new · 6 drafts ready.")), ob(undefined, d({ title: "Approve 6 emails", line: "Hiring-signal outbound · Mon Dec 8.", sample, primary: "Approve 6 emails", secondary: "Open drafts", open: "drafts", result: "Approved 6" }), "needs")]),
  S("play-zero", F8, "Test found nothing", [ob("The test found 0 that fit. The roles may be too narrow.", d({ title: "Test again", price: "$0.62", primary: "Test again", secondary: "Add roles", result: "Testing" }), "stopped")]),
  S("play-cl", F8, "Destination coming soon (Slack): turn on anyway", [ob(undefined, d({ title: "Turn on Funding and news outbound", line: "Slack posts are coming soon; hot accounts will wait in this chat until then.", price: "$0.90 a run", primary: "Turn on", third: "Not now", result: "Live · 12 rows waiting for Slack" }))], { open: ["play:cl"] }),
  S("play-webhook", F8, "Webhook trigger: waiting for the first lead", [ob("Inbound lead is ready. Send leads to its address.", d({ title: "Copy the address", primary: "Copy the address", result: "Copied · waiting for the first lead" }))], { open: ["play:webhook"] }),
  S("play-icp", F8, "ICP changed: use the new one?", [ob(undefined, d({ title: "Use the new Legal ops ICP in Hiring-signal outbound?", primary: "Use it", secondary: "Keep v3", result: "Using it · v4 draft" }), "needs")]),
  S("play-filter", F8, "Input change by asking → Publish v4", [you("Skip banks in the hiring play"), ob("Done as a draft: v4 skips banks and credit unions.", d({ title: "Publish v4", line: "Tested on the last run's rows: 1 fewer.", primary: "Publish v4", secondary: "See versions", open: "play:versions", result: "v4 live" }))], { open: ["play:versions"] }),
  S("play-change", F8, "Step change → our team", [you("Add a G2 check to the hiring play"), ob("Steps are built by our team. Send this change to them?", d({ title: "Send to our team", primary: "Send to our team", third: "Not now", result: "Sent · they reply here" }))]),
  S("play-failed", F8, "Run failed: D21 Run now", [ob(undefined, d({ title: "Hiring-signal outbound didn't run Monday", line: "The hiring data tool timed out. Nothing charged.", price: "$1.10", primary: "Run now", third: "Dismiss", tone: "stop", result: "Running now" }), "stopped")]),
  S("play-wallet", F8, "Scheduled run didn't start: wallet empty", [ob(undefined, d({ title: "Monday's run didn't start: wallet empty", line: "The wallet is empty.", primary: "Add $25", secondary: "Skip this week", tone: "stop", result: "Added $25 · running now" }), "stopped")]),
  S("play-paused", F8, "Paused: limit reached", [ob(undefined, hear("Paused Hiring-signal outbound: limit reached ($100 this month)."))], { open: ["play:paused"] }),
  S("play-delete", F8, "D19 delete (lists and records stay)", [you("Delete the hiring play"), ob(undefined, d({ title: "Delete Hiring-signal outbound?", line: "Its 4 lists and records stay.", primary: "Delete", secondary: "Cancel", result: "Deleted" }))]),
  S("play-why", F8, "Trace: why each row is here", [], { open: ["play:why"] }),
  S("play-teammate", F8, "Ask Jordan to approve turning it on", [ob(undefined, team("Jordan", "Turn on Hiring-signal outbound"), "waiting")]),
  S("play-huge", F8, "Huge: cap per run shown", [ob(undefined, d({ title: "Turn on Hiring-signal outbound", line: "Up to 5,000 rows a run; change the cap in Limits.", price: "$1.10 a run", primary: "Turn on", third: "Not now" }))], { open: ["play"] }),
  S("play-canvas", F8, "Canvas (large): Start editable, steps read-only", [], { open: ["play"], x: true }),

  // ---------------------------------------------------------------- F9 Ask for a play
  S("askplay", F9, "Send to our team", [you("Can you build a play that finds people who reviewed Ironclad on G2?"), ...FLOW_START["ask-play"]!]),
  S("askplay-waiting", F9, "Waiting on our team (usually 2 working days)", [ob(undefined, hear("Waiting for the GTM Engineers team since Dec 6 · usually 2 working days"))], { open: ["work"] }),
  S("askplay-built", F9, "Built: test it?", [ob("Built: G2 reviewers to accounts. Test it?", d({ title: "Test on 10", price: "up to $0.70", primary: "Test on 10", third: "Not now" }), "done")]),
  S("askplay-dup", F9, "Duplicate of a ready play", [you("A play for companies that just raised money"), ob("Funding and news outbound already does this. Use it?", { k: "chips", ids: ["Use it", "Send to our team anyway"] })]),
  S("askplay-declined", F9, "Declined: needs your own key", [ob("We can't build this one: G2 needs your own G2 key. Add it?", { k: "frame", c: { k: "connect", from: "outbound", tool: "G2", line: "Paste your G2 API key.", key: true, signin: false } })]),

  // ---------------------------------------------------------------- F10 Write a campaign
  S("camp", F10, "Campaign plan doc + D1 Approve the plan", [you("Write a campaign for Mid-size carriers"), ...FLOW_START.campaign!], { open: ["campaign"] }),
  S("camp-x", F10, "Campaign plan (large document)", [], { open: ["campaign"], x: true }),
  S("camp-samples", F10, "5 samples ready: write the rest?", [ob("5 samples ready. Write the other 205?", d({ title: "Write the rest", primary: "Write the rest", secondary: "Open drafts", open: "drafts:samples" }))], { open: ["drafts:samples"] }),
  S("camp-written", F10, "205 written · 7 need a fix → D3", [ob("205 written · 7 need a fix (2 blanks, 5 too similar).", d({ title: "Approve 198 emails", sample, primary: "Approve 198 emails", secondary: "Open drafts", open: "drafts" }), "needs")]),
  S("camp-ai", F10, "AI not connected", [you("Write a campaign for Mid-size carriers"), ob(undefined, aiCard("Connect your AI to write 210 emails."))]),
  S("camp-ai-silent", F10, "AI silent", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "samples for Carriers Q1", reason: "Your AI didn't answer in 10 minutes. The plan is kept.", fix: "Send again", fixPrice: "" } }, "stopped")]),
  S("camp-proof", F10, "Framework needs proof", [ob("This framework needs a customer result. Add one?", { k: "chips", ids: ["Add proof", "Pick another framework"] })], { open: ["campaign:proof"] }),
  S("camp-nooffer", F10, "No offer yet", [you("Write a campaign"), ob("Add your offer first (one line).", d({ title: "Add your offer", primary: "Open offers", open: "offers" }))]),
  S("camp-v2", F10, "Plan edited by asking → v2", [you("Make it shorter, drop the ROI line"), ob("New plan version v2: shorter, ROI line dropped.")], { open: ["campaign:v2"] }),
  S("camp-competitor", F10, "D13 name a competitor?", [ob(undefined, d({ title: "Name Ironclad?", line: "Variant C mentions Ironclad. Naming a competitor needs your yes.", primary: "Yes, name them", secondary: "Rewrite without", result: "OK to name Ironclad in this campaign" }), "needs")], { open: ["campaign:competitor"] }),
  S("camp-teammate", F10, "Ask Jordan to review the plan", [ob(undefined, team("Jordan", "Campaign plan · Carriers Q1"), "waiting")]),

  // ---------------------------------------------------------------- F11 Review & send
  S("review", F11, "D3 Approve 198 emails (first email shown)", [...FLOW_START.review!]),
  S("drafts", F11, "Drafts panel: one at a time, checks, queue", [ob("198 emails for Mid-size carriers are ready.")], { open: ["drafts"] }),
  S("drafts-red", F11, "Red checks: Approve off, reason shown", [ob(undefined, d({ title: "Approve 198 emails", line: "Fix the red checks in the draft first: 1 blank ([NEED: result]).", primary: "Approve 198 emails", state: "disabled", reason: "Fix the red checks first.", secondary: "Open drafts", open: "drafts:red" }), "needs")], { open: ["drafts:red"] }),
  S("drafts-x", F11, "Sequence view (large): bulk Approve clean", [], { open: ["drafts"], x: true }),
  S("review-risky", F11, "Approved: leave out 18 risky?", [ob("Approved 198. Include 18 risky (catch-all) emails?", d({ title: "Leave out 18 risky emails", primary: "Leave them out", secondary: "Include them", result: "Left out 18" }))]),
  S("review-cl", F11, "CL: Download CSV · Use my Instantly key", [ob(undefined, { k: "cl", title: "Send 198 emails · Smartlead", line: "Sending to Smartlead is coming soon. Your 198 approved emails wait here. Instantly users can paste their own key now.", count: 198, instantly: true })], { open: ["work"] }),
  S("review-later", F11, "Later phase: Start campaign in Smartlead (not reachable from the default demo)", [ob(undefined, d({ title: "Start campaign", line: "198 people · Smartlead “Carriers Q1” · from Mon 8:00 · 30 a day.", primary: "Start campaign", third: "Not now", result: "Campaign started · first 30 sent" }))]),
  S("review-empty", F11, "All caught up", [you("Review drafts"), ob("All caught up.", undefined, "done")], { open: ["drafts:empty"] }),
  S("review-writing", F11, "Writing…", [ob(undefined, flow("campaign", 3, "Writing 205 · 80 of 205…", { run: [80, 205], name: "Write a campaign · Mid-size carriers" }), "thinking")], { open: ["drafts:writing"] }),
  S("review-ai", F11, "Waiting for your AI (counts once)", [ob(undefined, aiCard("Connect your AI to write 198 drafts."))], { open: ["drafts:ai"] }),
  S("review-plan-first", F11, "Approve the plan first", [ob(undefined, d({ title: "Approve 198 emails", line: "Approve the plan first.", state: "disabled", reason: "Approve the plan first.", primary: "Approve 198 emails", secondary: "Open the plan", open: "campaign" }))]),
  S("review-score", F11, "List score < 50: check the emails first", [ob(undefined, d({ title: "Approve 198 emails", warn: "List score 42 · most emails are unchecked.", primary: "Check the emails first", price: "$1.20", secondary: "Send anyway", result: "Checking 198 emails" }))]),
  S("review-held", F11, "Held from a paused play", [ob(undefined, d({ title: "12 held from a paused play", line: "Champion job changes is paused.", primary: "Resume the play", secondary: "Skip these", result: "Resumed · 12 back in review" }))]),
  S("review-7days", F11, "One email per person per 7 days", [ob(undefined, hear("3 people got an email from another list this week; held until Dec 11."))]),
  S("review-excluded", F11, "Excluded: live reply thread, never contact", [ob(undefined, hear("Left out: 2 in a live reply thread · 4 on never contact · 1 opted out."))]),
  S("review-skip", F11, "Skip + undo", [ob(undefined, hear("Skipped Dana Ruiz", true))], { open: ["drafts"] }),
  S("review-linkedin", F11, "LinkedIn task (manual): Open LinkedIn · Mark done", [ob(undefined, d({ title: "Connect with Anika Rao on LinkedIn", line: "Step 2 of Carriers Q1 · note drafted by your AI.", primary: "Open LinkedIn", secondary: "Mark done", result: "Marked done" }))]),
  S("review-teammate", F11, "Jordan (sales lead) approves drafts from his mailbox, on the phone", [ob(undefined, team("Jordan", "40 drafts that send from jordan@")), ob(undefined, hear("Jordan approved 40 · skipped 2"))]),
  S("review-huge", F11, "Huge: 2,000 drafts, 41 held", [ob(undefined, d({ title: "Approve 2,000 emails", line: "41 held for fixes · approve clean ones in bulk.", primary: "Open drafts", open: "drafts", expand: true }))]),
  S("review-done", F11, "Done (now): approved + downloaded", [ob("198 approved · downloaded Dec 6 10:40.", undefined, "done")], { open: ["drafts:done"] }),

  // ---------------------------------------------------------------- F12 Replies
  S("replies-cl", F12, "CL: replies arrive once sending is connected", [you("Show replies")], { open: ["replies:cl"] }),
  S("replies", F12, "D7 Answer Anika Rao + thread", [...FLOW_START.replies!], { open: ["replies"] }),
  S("replies-list", F12, "Replies list: intent, age clock (red at 5 min)", [you("Show replies")], { open: ["replies:list"] }),
  S("replies-sent", F12, "Sent from sarah@fernway-mail.com", [ob("Sent to Anika from sarah@fernway-mail.com.", undefined, "done")]),
  S("replies-empty", F12, "No replies to answer", [you("Show replies"), ob("No replies waiting.", undefined, "done")], { open: ["replies:empty"] }),
  S("replies-wrong", F12, "Wrong person: To Dana, cc Anika", [ob(undefined, d({ title: "Answer Victor Hale · wrong person", line: "Suggests Ana Gomez, Head of Legal Ops.", primary: "Answer Victor", open: "replies:wrong" }))], { open: ["replies:wrong"] }),
  S("replies-mined", F12, "Mined contact: D18 add to the list?", [ob(undefined, d({ title: "Add Dana Ruiz (Head of Legal Ops) to the list?", line: "From Tom Alvarez's out-of-office reply.", primary: "Add Dana Ruiz", third: "Not now", result: "Added to Legal ops Q1" }))]),
  S("replies-intent", F12, "Intent corrected → snoozed", [ob(undefined, hear("Changed to Not now · snoozed to Mar 2", true))], { open: ["replies:intent"] }),
  S("replies-ai", F12, "AI not connected: write your own", [ob("Write your own answer, or connect your AI to draft.")], { open: ["replies:ai"] }),
  S("replies-fail", F12, "Later phase: send failed, Smartlead mailbox paused", [ob(undefined, { k: "frame", c: { k: "stop", from: "outbound", job: "answer to Anika Rao", reason: "Smartlead didn't send: mailbox paused.", fix: "Resume mailbox", fixPrice: "" } }, "stopped")], { open: ["replies:fail"] }),
  S("replies-teammate", F12, "Reply owned by Jordan", [ob(undefined, d({ title: "Jordan's reply · Victor Hale", line: "Jordan owns this thread.", primary: "Ask Jordan", third: "Not now" }))]),
  S("replies-huge", F12, "Huge: 200 replies, oldest first", [], { open: ["replies:huge"] }),

  // ---------------------------------------------------------------- F13 Meetings
  S("meet", F13, "Meetings: show rate, upcoming, past", [ob("Anika Rao booked Thu Dec 11, 2:00 PM (Calendly).")], { open: ["meetings"] }),
  S("meet-show", F13, "After the slot: Did Anika show?", [ob(undefined, d({ title: "Did Anika show?", line: "Thu Dec 11, 2:00 PM · Brightwell Health.", primary: "Showed", secondary: "No-show", result: "Showed · show rate 64%" }), "needs")]),
  S("meet-noconn", F13, "Calendar not connected: copy the webhook", [ob(undefined, d({ title: "Connect your calendar to count meetings", line: "Paste the webhook in Calendly or Cal.com.", primary: "Copy the Calendly webhook", result: "Copied" }))], { open: ["meetings:noconn"] }),
  S("meet-hand", F13, "Added by hand (reminders wait for sending)", [you("I booked Anika Thu 2pm"), ob("Added. Reminders go from your mailbox (when sending is connected).")], { open: ["meetings"] }),
  S("meet-noshow", F13, "No-show: send a rebook note?", [ob("Owen Price didn't show. Send a rebook note?", d({ title: "Approve 1 email", line: "Rebook note to Owen Price, drafted by your AI.", primary: "Approve 1 email", secondary: "Edit", result: "Approved · waits for sending" }))]),
  S("meet-low", F13, "Show rate low", [ob("Show rate 48% · aim for 70–80%.")], { open: ["meetings:low"] }),
  S("meet-empty", F13, "No meetings yet", [you("Show meetings"), ob("No meetings yet.")], { open: ["meetings:empty"] }),

  // ---------------------------------------------------------------- F14 Results & rules
  S("results", F14, "Monday line + Results panel (one thing to fix)", [...FLOW_START.results!], { open: ["results"] }),
  S("results-x", F14, "Results breakdowns (large)", [], { open: ["results"], x: true }),
  S("results-pause", F14, "Protective auto-pause with Undo", [ob(undefined, hear("Paused Brokers: 11% bounced (keep under 10%).", true))]),
  S("results-more", F14, "Find 200 more like a winning segment", [ob("Mid-size carriers books a meeting per 180 people. Find more like them?", d({ title: "Find 200 more like Mid-size carriers", line: "You can undo until anything is sent.", price: "$4.80", primary: "Find 200 more", third: "Not now", result: "Finding 200" }))]),
  S("results-early", F14, "Too early to tell", [you("How is outbound doing?"), ob("Too early to tell · 140 emailed so far; judged after 500.")], { open: ["results:early"] }),
  S("results-good", F14, "Nothing broken: scale it", [you("How is outbound doing?"), ob("Nothing broken · 1 lead per 127 people: scale it.")], { open: ["results:good"] }),
  S("results-cl", F14, "No data while sending is coming soon", [you("How is outbound doing?"), ob("Results start when sending is connected (coming soon). Until then: 6 lists, 1,182 emails found, 198 drafts approved.")], { open: ["results:cl"] }),
  S("results-nothing", F14, "Find more found nothing new", [ob("Nothing new found · 140 already on your list · 12 on never contact.")]),

  // ---------------------------------------------------------------- F15 Sending health
  S("sending-planner", F15, "Planner: mailboxes for 300 a day (Free)", [you("How many mailboxes for 300 a day?"), ...FLOW_START.sending!], { open: ["sending:planner"] }),
  S("sending-dmarc", F15, "Domain check failed: D21 copy the record", [ob(undefined, d({ title: "fernway-mail.com has no DMARC record", line: "Add this record at your DNS host.", primary: "Copy the record", secondary: "Check again", open: "sending:domains", tone: "stop", result: "Copied" }), "stopped")], { open: ["sending:domains"] }),
  S("sending-pass", F15, "Domain passes every check (hear)", [ob(undefined, hear("fernway-mail.com passes every check · 05:30."))]),
  S("sending-cl", F15, "Mailboxes: coming soon", [you("How are my mailboxes?")], { open: ["sending:cl"] }),
  S("sending", F15, "Later phase: Sending health with Smartlead connected (not reachable from the default demo)", [], { open: ["sending:later"] }),
  S("sending-paused", F15, "Later phase: mailbox paused by Smartlead", [ob(undefined, hear("Mailbox jordan@ paused by Smartlead: 3 bounces in a row."))], { open: ["sending:later"] }),
  S("sending-empty", F15, "No sending domains yet", [you("Sending health")], { open: ["sending:empty"] }),

  // ---------------------------------------------------------------- F16 Accounts & People
  S("records", F16, "Accounts & People filtered (replied)", [you("Show accounts from Legal ops that replied"), ...FLOW_START.records!], { open: ["records:replied"] }),
  S("records-all", F16, "Accounts & People (all, shared with ABM)", [], { open: ["records"] }),
  S("records-empty", F16, "Empty", [], { open: ["records:empty"] }),
  S("record-account", F16, "Record: account with timeline", [], { open: ["record:account"] }),
  S("record-person", F16, "Record: person", [], { open: ["record:person"] }),
  S("records-customer", F16, "Mark as a customer (D18)", [ob(undefined, d({ title: "Mark Brightwell Health as a customer?", line: "They'll never be emailed by Outbound.", primary: "Mark as a customer", secondary: "Cancel", result: "Marked · never emailed" }))], { open: ["record:account"] }),
  S("records-abm", F16, "Add to ABM: proposed for ABM's plan", [you("Add these 3 to ABM"), ob("Sent 3 to ABM's plan for your yes. ABM shows them in its next list review.", undefined, "done")]),
  S("records-x", F16, "Huge: 48,000 people, filter first (large)", [], { open: ["records:huge"], x: true }),

  // ---------------------------------------------------------------- F17 Saved AI columns
  S("saved", F17, "Saved AI columns + recipes", [you("Show saved columns")], { open: ["saved"] }),
  S("saved-publish", F17, "Publish → re-run 3 lists?", [...FLOW_START.saved!], { open: ["saved:editor"] }),
  S("saved-x", F17, "Editor (large)", [], { open: ["saved"], x: true }),
  S("saved-used", F17, "Delete while used", [you("Delete the first-line column"), ob("Used in 3 lists; remove it there first or keep.")], { open: ["saved:used"] }),
  S("saved-fail", F17, "Test fails", [], { open: ["saved:fail"] }),

  // ---------------------------------------------------------------- F18 Manage lists
  S("lists", F18, "Lists panel", [...FLOW_START.lists!], { open: ["lists"] }),
  S("lists-x", F18, "Lists browser with folders (large)", [], { open: ["lists"], x: true }),
  S("lists-empty", F18, "No lists yet", [you("Show my lists")], { open: ["lists:empty"] }),
  S("lists-renamed", F18, "Rename (hear)", [you("Rename Legal ops Q1 to Legal ops Dec"), ob(undefined, hear("Renamed to Legal ops Dec", true))]),
  S("lists-export", F18, "Export as Excel", [you("Export it as Excel"), ob(undefined, hear("legal-ops-q1.xlsx downloaded · 412 rows"))]),
  S("lists-share", F18, "Share a read-only link", [you("Share a read-only link")], { open: ["lists:share"] }),
  S("lists-trash", F18, "Delete → Trash (kept 30 days)", [you("Delete it"), ob(undefined, hear("Moved to Trash · kept 30 days", true))], { open: ["lists:trash"] }),
  S("lists-forever", F18, "D19 delete forever", [ob(undefined, d({ title: "Delete Test list Nov forever?", line: "22 rows. This can't be undone.", primary: "Delete forever", secondary: "Cancel", result: "Deleted forever" }))], { open: ["lists:trash"] }),
  S("lists-locked", F18, "Locked list: ask Jordan to unlock", [you("Add a column to Procurement heads"), ob("Locked by Jordan.", d({ title: "Ask Jordan to unlock", primary: "Ask Jordan", third: "Not now" }))]),
  S("lists-template", F18, "Saved as template", [ob(undefined, hear("Saved as template ‘Legal ops starter’"))]),

  // ---------------------------------------------------------------- F19 Ask anything
  S("ask", F19, "Data question answered without AI (Q46)", [you("How many people have verified emails?"), ...FLOW_START.ask!]),
  S("ask-ai", F19, "Writing question without AI: connect + 3 closest", [you("Why is our reply rate low?"), ob("Connect your AI to ask free questions. These are closest:", { k: "closest", ids: ["results", "campaign", "segments"] })]),
  S("ask-tool", F19, "One-off paid tool: D11", [you("Look up the tech stack of acme.com"), ob(undefined, d({ title: "Look up acme.com's tech stack", line: "BuiltWith · one company.", price: "$0.04", primary: "Look it up", third: "Not now", result: "Salesforce, DocuSign, Slack" }))]),
  S("ask-silent", F19, "AI silent 90 s: Try again", [you("Summarize this week's replies"), ob("Your AI didn't answer in 90 seconds.", d({ title: "Try again", primary: "Try again", result: "Asked again" }), "stopped")]),

  // ---------------------------------------------------------------- F20 Operators
  S("ops", F20, "Admin (our team): clients, requests, build key", [], { open: ["ops"] }),
  S("ops-key", F20, "Key shown once", [], { open: ["ops:key"] }),
  S("ops-404", F20, "Non-staff opens Admin", [], { open: ["ops:404"] }),

  // ---------------------------------------------------------------- F21 What Outbound may do
  S("autonomy", F21, "Profile: autonomy per action, rules, connections", [], { profile: true }),
  S("autonomy-saved", F21, "Change saved: spend up to $20 a week", [ob(undefined, hear("Outbound now spends up to $20 a week without asking.", true))], { open: ["profile:saved"] }),
  S("autonomy-pause", F21, "D18 Pause Outbound?", [you("Pause Outbound"), ob(undefined, d({ title: "Pause Outbound?", line: "2 plays and 1 schedule stop; drafts stay.", primary: "Pause", secondary: "Cancel", result: "Paused since Dec 6" }))]),
  S("autonomy-paused", F21, "Paused (profile)", [ob(undefined, { k: "banner", text: "Outbound is paused since Dec 6", action: "Resume" }, "off")], { open: ["profile:paused"] }),
  S("autonomy-teammate", F21, "Teammate: only admins change autonomy", [], { open: ["profile:teammate"], role: "rep" }),
];

export const obSceneById = (id?: string | null) => OB_SCENES.find((s) => s.id === id);

export function obSceneHref(s: ObScene): string {
  const p = new URLSearchParams();
  p.set("state", s.id);
  if (s.open?.length) p.set("open", s.open.join(","));
  if (s.x) p.set("x", "1");
  if (s.profile) p.set("profile", "1");
  return `/agent/outbound?${p.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}`;
}

/* ------------------------------------------------------------------ a real company (live) */

// Flows that need ICPs or lists first; a new company gets "set up first" instead of the demo's Fernway numbers.
const NEEDS_SETUP = new Set(["find", "plan", "emails", "enrich", "segments", "records", "lists", "campaign", "review", "play", "replies", "meetings", "results", "ask"]);
/** A flow's first messages: live uses the signed-in company and says what's missing (never the demo's Fernway); the
 *  demo keeps FLOW_START. */
export function startMsgs(id: string): Msg[] {
  const co = liveCompany();
  if (!co) return FLOW_START[id] ?? [];
  const icps = peekView("outbound.icps")?.rows ?? [];
  const named = icps.map((i) => i.name).filter(Boolean).join(", ");
  if (id === "setup" && icps.length) return [
    ob(undefined, flow("setup", 1, undefined, { open: "offers" })),
    ob(`Your ICPs are saved: ${named}. Next, what a first email offers.`, d({ title: "Add your offer", line: "One line and a link, plus proof. Then who you must never contact, and where emails send from.", primary: "Edit offers", open: "offers" })),
  ];
  if (icps.length && (id === "find" || id === "plan")) {
    const i = icps[0]!;
    return [ob(`Finding people for ${i.name}: ${[i.titles, i.size, i.industry, i.where].filter(Boolean).join(" · ")}.`, d({ title: `Find people for ${i.name}`, line: `From your saved ICP${icps.length > 1 ? `s (${named})` : ""}. Find leads searches for the people it describes; save the ones you want to a new list.`, primary: "Open Find leads", open: "run:outbound.find" }))];
  }
  if (id === "setup") return [
    ob(undefined, flow("setup", 0, undefined, { open: "icps" })),
    ob(`${co.name} has no ICPs yet. Working out who you sell to from your site needs your AI connected (Settings › Your AI); until then, add your first ICP yourself and I'll count how many companies fit.`, d({ title: "Add your first ICP", line: "Job titles, company size and industry. Nothing costs money until you find people.", primary: "Edit ICPs", open: "icps" })),
  ];
  if (NEEDS_SETUP.has(id)) return [ob(`Nothing to work from yet: ${co.name} has no ICPs or lists.`, d({ title: "Set up Outbound first", line: "Your ICPs, your offer and who never to contact · about 3 minutes.", primary: "Set up Outbound", then: startMsgs("setup") }))];
  return FLOW_START[id] ?? [];
}
