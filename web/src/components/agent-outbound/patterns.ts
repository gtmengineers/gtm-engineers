import { msg, t, tx } from "@/lib/i18n";
// Outbound with the shared patterns: its Library items (lists, people, saved AI
// columns), its data tools in Flows › Tools (results in the shared table) and every capability as a typed ask. Loaded
// by the frame (agent-frame/patterns-seed.ts) so the Library and "Did you mean" see Outbound from any page.
import { addHowTo, addIntents, addLibraryItems, addTools, type LibraryItem } from "@/components/agent-ui/kit";
import "./views";

const go = (artifact: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact }));
/** Starts an Outbound flow in the Outbound chat (or opens Outbound with ?run= from another page). */
const flow = (id: string) => () => {
  if (window.location.pathname.startsWith("/agent/outbound")) window.dispatchEvent(new CustomEvent("agent-outbound:flow", { detail: id }));
  else window.location.assign(`/agent/outbound?run=${id}`);
};
/** Opens an Outbound panel (on another page, goes to Outbound with the panel open). */
const panel = (id: string, x = false) => () => {
  if (window.location.pathname.startsWith("/agent/outbound")) window.dispatchEvent(new CustomEvent("agent-outbound:open", { detail: { id, x } }));
  else window.location.assign(`/agent/outbound?open=${id}${x ? "&x=1" : ""}`);
};

/* ------------------------------------------------------------------ 1 · Library */

// The Library index for Outbound (registry: what exists, by name). Each item's rows come from its table endpoint
// (outbound.list, outbound.accountsTable, outbound.people, outbound.savedColumn, outbound.recipe).
const LIBRARY: LibraryItem[] = [ // data-ok: registry index (ids, names, sizes); Phase B serves it from the Library endpoint
  ...([["legal-q1", "Legal ops Q1", 412, "Dec 5"], ["carriers", "Mid-size carriers", 210, "Dec 4"], ["hiring-dec", "Hiring-signal outbound", 38, "Mon 8:00"], ["webinar", "Webinar leads Nov", 1240, "Nov 28"], ["proc", "Procurement heads", 96, "Nov 21"], ["engagers", "Post engagers · contract redlines", 164, "Today 8:00"]] as const).map(([id, name, rows, updated]) => ({
    id: `ob-list-${id}`, kind: "Lists" as const, name, by: "Outbound", rows, updated, list: "outbound.list" as const, params: { id },
    decorate: (spec) => ({ ...spec, addMany: { noun: ["person", "people"], column: "email", price: "$0.03 a found email" } }),
  } satisfies LibraryItem)),
  { id: "ob-accounts", kind: "Accounts", name: "Outbound accounts", by: "Outbound", rows: 420, updated: "Today", list: "outbound.accountsTable" },
  { id: "ob-people", kind: "People", name: "Outbound people", by: "Outbound", rows: 1182, updated: "Today", list: "outbound.people" },
  ...([["s1", "First line from recent news", "Dec 2"], ["s2", "Has an in-house GC (yes/no)", "Nov 28"], ["s3", "Fleet size band", "Nov 20"]] as const).map(([id, name, updated]) => ({ id: `ob-saved-${id}`, kind: "AI columns", name, by: "Outbound", rows: 3, updated, list: "outbound.savedColumn" as const, params: { id } })),
  ...([["rc1", "Carrier research pack"], ["rc2", "Champion moved: new company check"]] as const).map(([id, name]) => ({ id: `ob-recipe-${id}`, kind: "AI columns", name, by: "Outbound", rows: 1, updated: "Dec 2", list: "outbound.recipe" as const, params: { id } })),
];
addLibraryItems(LIBRARY);

/* ------------------------------------------------------------------ 2 · Tools (Flows › Tools; results in the shared table) */

addTools([
  { id: "outbound.people", agent: "outbound", name: msg("Find people at a company"), line: msg("Names, titles and work emails for a role"), price: "$0.03 a found email", inputs: [{ id: "domain", label: msg("Company website"), initial: "brightwellhealth.org" }, { id: "role", label: msg("Role"), initial: "Head of Legal Ops" }], action: "outbound.tool.people" },
  { id: "outbound.email", agent: "outbound", name: msg("Find a work email"), line: msg("Six tools in order until one finds it; verified"), price: "$0.03 a found email", inputs: [{ id: "name", label: msg("Person"), initial: "Dana Ruiz" }, { id: "domain", label: msg("Company website"), initial: "kestrellogistics.com" }], action: "outbound.tool.email" },
  { id: "outbound.company", agent: "outbound", name: msg("Company details"), line: msg("Size, industry, location, funding"), price: "$0.002 a company", inputs: [{ id: "domain", label: msg("Company website"), initial: "northwindfreight.com" }], action: "outbound.tool.company" },
  { id: "outbound.tech", agent: "outbound", name: msg("Tech stack"), line: msg("Tools a company runs, from its website"), price: "$0.04 a company", inputs: [{ id: "domain", label: msg("Company website"), initial: "acme.com" }], action: "outbound.tool.tech" },
  { id: "outbound.hiring", agent: "outbound", name: msg("Companies hiring"), line: msg("Open jobs that match a role, by company"), price: "$0.04 a company", inputs: [{ id: "role", label: msg("Role"), initial: "Legal Operations Manager" }, { id: "where", label: msg("Country"), options: ["United States", "Canada", "United Kingdom"] }], action: "outbound.tool.hiring" },
  { id: "outbound.research", agent: "outbound", name: msg("Web research"), line: msg("One answer with sources and confidence"), price: "$0.006 a question", inputs: [{ id: "q", label: msg("Question"), initial: "Does Halcyon Bio have an in-house lawyer?" }], action: "outbound.tool.research" },
  { id: "outbound.engagers", agent: "outbound", name: msg("LinkedIn post engagers"), line: msg("People who reacted or commented on a post"), price: "$0.002 a person", inputs: [{ id: "post", label: msg("Post link"), initial: "linkedin.com/posts/fernway_redlines" }], action: "outbound.tool.engagers" },
  { id: "outbound.maps", agent: "outbound", name: msg("Local businesses (Google Maps)"), line: msg("A business type in the cities you name"), price: "$0.002 a city", inputs: [{ id: "what", label: msg("Business type"), initial: "freight broker" }, { id: "cities", label: msg("Cities"), initial: "Dallas, Memphis, Chicago" }], action: "outbound.tool.maps" },
  { id: "outbound.lookalikes", agent: "outbound", name: msg("Lookalike companies"), line: msg("Companies like your best customers"), price: "$0.01 a company", inputs: [{ id: "seed", label: msg("Best customers"), initial: "Kestrel Logistics, Pellam Insurance" }], action: "outbound.tool.lookalikes" },
]);

/* ------------------------------------------------------------------ 8 · Typed asks (every Outbound capability) */

// Each Outbound flow as a typed ask: id, name, its example ask (the intent registry; the flows endpoint has the rest).
const FLOW_ASKS: [string, string, string][] = [ // data-ok: intent registry
  ["find", msg("Find leads"), msg("Find heads of legal ops")], ["plan", msg("Plan a list"), msg("Plan a list")], ["import", msg("Import a list"), msg("Import a list")], ["source", msg("Leads from a source"), msg("Leads from a LinkedIn post")],
  ["emails", msg("Find people & emails"), msg("Find work emails")], ["enrich", msg("Enrich a list"), msg("Add their tech stack")], ["segments", msg("Segments & list score"), msg("Split this list")], ["records", msg("Accounts & People"), msg("Show accounts that replied")],
  ["lists", msg("Manage lists"), msg("Show my lists")], ["saved", msg("Saved AI columns"), msg("Save this first-line column")], ["campaign", msg("Write a campaign"), msg("Write a campaign for Mid-size carriers")], ["review", msg("Review & send"), msg("Review drafts")],
  ["play", msg("Run a play"), msg("Run a play")], ["ask-play", msg("Ask for a play"), msg("Can you build a play that finds G2 reviewers?")], ["replies", msg("Replies"), msg("Show replies")], ["meetings", msg("Meetings"), msg("Show meetings")],
  ["results", msg("Results & rules"), msg("How is outbound doing?")], ["sending", msg("Sending health"), msg("How many mailboxes for 300 a day?")], ["setup", msg("Set up Outbound"), msg("Set up Outbound")], ["autonomy", msg("What Outbound may do"), msg("What can Outbound do by itself?")],
  ["ask", msg("Ask anything"), msg("How many people have verified emails?")],
];
const PHRASES: Record<string, string[]> = {
  find: ["find leads", "find people", "heads of legal ops", "find companies", "prospects", "build a list"],
  plan: ["plan a list", "ai list", "where are they listed", "niche list", "segments of the market"],
  import: ["import", "upload csv", "import a list", "paste rows"],
  source: ["post engagers", "event guests", "google maps", "hiring companies", "ad library", "leads from a source"],
  emails: ["find emails", "work emails", "waterfall", "phone numbers", "decision makers"],
  enrich: ["enrich", "add a column", "tech stack", "first line", "ai column", "formula"],
  segments: ["segments", "split the list", "list score"],
  records: ["accounts", "people records", "who replied", "account timeline"],
  lists: ["my lists", "rename a list", "trash", "share a list", "export a list"],
  saved: ["saved columns", "saved ai columns", "recipes", "saved steps"],
  campaign: ["write a campaign", "sequence", "email copy"],
  review: ["review drafts", "approve emails", "send emails", "drafts"],
  play: ["run a play", "hiring signal", "funding news", "champion job changes", "turn on a play"],
  "ask-play": ["new play", "build a play", "custom play", "ask our team"],
  replies: ["replies", "answer a reply", "hot reply", "inbox"],
  meetings: ["meetings", "booked", "show rate", "calendly"],
  results: ["results", "reply rate", "how is outbound doing", "results by offer"],
  sending: ["sending health", "mailboxes", "domains", "dmarc", "warm up", "deliverability"],
  setup: ["set up outbound", "icp", "offer", "never contact"],
  autonomy: ["what can outbound do", "autonomy", "spend without asking", "pause outbound"],
  ask: ["how many have emails", "how many verified", "question about my list"],
};
addIntents([
  ...FLOW_ASKS.map(([id, name, ask]) => ({ id: `ob:${id}`, label: id === "replies" ? msg("Answer replies") : name, agent: "outbound", sub: "Outbound", phrases: [name, ask, ...(PHRASES[id] ?? [])], go: flow(id) })),
  { id: "ob:table", label: "Open the Legal ops Q1 table", agent: "outbound", sub: msg("Outbound · table"), phrases: ["open table", "the table", "clay table", "all columns"], go: panel("list", true) },
  { id: "ob:drafts", label: msg("Drafts"), agent: "outbound", sub: msg("Outbound · panel"), phrases: ["drafts to approve", "open drafts"], go: panel("drafts") },
  { id: "ob:replies", label: msg("Reply panel"), agent: "outbound", sub: msg("Outbound · panel"), phrases: ["open replies", "reply clock"], go: panel("replies:list") },
  // "Tell me about hot replies": the hot-reply rule in the profile's alerts, not the Replies inbox.
  { id: "ob:hot-reply-alert", label: msg("Hot-reply alert"), agent: "outbound", sub: msg("Outbound's profile › Tell me when"), phrases: ["tell me about hot replies", "hot reply alert", "alert me on hot replies", "hot replies alert"], go: () => { panel("profile")(); window.setTimeout(() => document.querySelector('[data-alert-rule="hot"]')?.scrollIntoView({ block: "center" }), 400); /* ui-timer: scroll once the profile has drawn */ } },
  { id: "ob:profile", label: msg("Outbound's profile"), agent: "outbound", sub: msg("Alerts, schedules, what it does"), phrases: ["tell me when", "alerts", "schedules"], go: panel("profile") },
  { id: "ob:recipe", label: msg("Edit the Carriers Q1 campaign"), agent: "outbound", sub: msg("Campaign editor"), phrases: ["edit campaign", "a/b test", "spintax", "offer split", "variants"], go: panel("campaign", true) },
  ...["people", "email", "company", "tech", "hiring", "research", "engagers", "maps", "lookalikes"].map((id) => ({ id: `ob:tool:${id}`, label: id === "people" ? msg("Find people at a company") : id === "email" ? msg("Find a work email") : id === "company" ? msg("Company details") : id === "tech" ? msg("Tech stack lookup") : id === "hiring" ? msg("Companies hiring") : id === "research" ? msg("Web research") : id === "engagers" ? msg("LinkedIn post engagers") : id === "maps" ? msg("Local businesses") : msg("Lookalike companies"), agent: "outbound", sub: msg("Tool"), phrases: [id, `${id} tool`, `look up ${id}`], go: go(`flows:tool:outbound.${id}`) })),
  { id: "ob:lib-lists", label: msg("Lists in the Library"), agent: "outbound", sub: msg("Library › Lists"), phrases: ["my lists", "saved lists", "library lists"], go: go("library:Lists") },
  { id: "ob:lib-ai", label: msg("Saved AI columns"), agent: "outbound", sub: msg("Library › AI columns"), phrases: ["saved ai columns", "ai columns", "recipes"], go: go("library:AI columns") },
]);

// The Help chat's steps for Outbound's places and tools, naming the real buttons. Flows get theirs from
// the frame (Flows › Outbound › the flow, or typing its ask).
const toolSteps = (name: string, what: string) => [t("Open Flows (the store button) › Tools › {name}.", { name: tx(name) }), t("Fill in {what} and press Run (the price shows inside Run).", { what: tx(what) }), t("The result lands in a table you can save to a list.")];
addHowTo({
  "ob:table": [msg("Open Outbound, then Lists › Legal ops Q1 (or Library › Lists)."), msg("Press Expand at the top right for the full table."), msg("Add column adds a data column; Run fills it, priced first.")],
  "ob:drafts": [msg("Open Outbound and press Open drafts on the Needs you card (or Work › Approve emails)."), msg("Read each email; edit any line in place."), msg("Press Approve to queue them; nothing sends before that.")],
  "ob:replies": [msg("Open Outbound and press Replies in its panel (or Work › Answer)."), msg("Interested replies come first, with how long they've waited."), msg("Answer in place or hand one to Jordan.")],
  "ob:profile": [msg("Open Outbound and press its name at the top of the chat."), msg("Scroll to Tell me when… and press Add an alert, or change a schedule there.")],
  "ob:recipe": [msg("Open Outbound, then Campaigns › Carriers Q1 › Edit."), msg("Pick a step on the left; set offers A/B or spintax on the right."), msg("Press Test on 5 rows, then Save as a new version.")],
  "ob:lib-lists": [msg("Press Library in the sidebar › Lists."), msg("Open a list to see it as a table; ⋯ › Export CSV downloads it.")],
  "ob:lib-ai": [msg("Press Library in the sidebar › More › AI columns."), msg("Open one to see its prompt; add it to any table with Add column.")],
  "ob:tool:people": toolSteps(msg("Find people at a company"), msg("the company website and the role")),
  "ob:tool:email": toolSteps(msg("Find a work email"), msg("the person's name and company")),
  "ob:tool:company": toolSteps(msg("Company details"), msg("the company website")),
  "ob:tool:tech": toolSteps(msg("Tech stack lookup"), msg("the company website")),
  "ob:tool:hiring": toolSteps(msg("Companies hiring"), msg("the role and the region")),
  "ob:tool:research": toolSteps(msg("Web research"), msg("the question and the companies")),
  "ob:tool:engagers": toolSteps(msg("LinkedIn post engagers"), msg("the post link")),
  "ob:tool:maps": toolSteps(msg("Local businesses"), msg("the business type and the cities")),
  "ob:tool:lookalikes": toolSteps(msg("Lookalike companies"), msg("a few of your best customers")),
});
