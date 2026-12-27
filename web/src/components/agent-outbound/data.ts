// @demo-data — Outbound demo data (Phase A): made-up Fernway lists, people, plays, drafts, replies, meetings and results. Names and
// numbers follow phase-a/outbound/flows.md so every screen tells the same story. Phase B reads these from the store.

import type { Draft, EmailState, Lead, ListRow, MyPlay, ObFlow, ObWork, Reply, Template } from "@/contracts/outbound";
export type { Draft, EmailState, Fit, Lead, ListRow, MyPlay, ObFlow, ObFlowGroup, ObWork, Reply, Template } from "@/contracts/outbound";

export const OB = { company: "Fernway", site: "fernway.io", me: "Sarah", rep: "Jordan Lee", repFirst: "Jordan", admin: "Sarah" };

/* ------------------------------------------------------------------ flows (22, flows.md §4) */


export const OB_FLOWS: ObFlow[] = [
  { id: "find", group: "Find", name: "Find leads", line: "People or companies from your ICP, counted before you pay", price: "$0.01 a person", ask: "Find heads of legal ops", pic: "ob-leads", steps: [{ name: "Check the filters" }, { name: "See 25 matches" }, { name: "Save to a list", price: "$0.01 each" }] },
  { id: "plan", group: "Find", name: "Plan a list", line: "Your AI finds where they're listed, then fit, facts, people", price: "$3 to pull", ask: "Plan a list", pic: "ob-ai-list", steps: [{ name: "Who" }, { name: "Market size" }, { name: "You approve the plan" }, { name: "Pull sources", price: "$3.10" }, { name: "Fit rules + score", price: "$0.31" }, { name: "Facts and segments" }, { name: "People and emails", price: "$22" }] },
  { id: "import", group: "Find", name: "Import a list", line: "CSV, Excel, paste or a LinkedIn tool", ask: "Import a list", pic: "ob-import", steps: [{ name: "Check the columns" }, { name: "Create the list" }] },
  { id: "source", group: "Find", name: "Leads from a source", line: "Post engagers, hiring, local businesses, events, ads", price: "From $0.002", ask: "Leads from a LinkedIn post", pic: "ob-post", steps: [{ name: "Pick a source" }, { name: "Pull now", price: "$0.36" }, { name: "Repeat it?" }] },
  { id: "emails", group: "Find", name: "Find people & emails", line: "Decision makers, then a waterfall of email tools", price: "$0.03 a found email", ask: "Find work emails", pic: "ob-accounts", steps: [{ name: "Find decision makers", price: "$0.02 each" }, { name: "Find work emails", price: "Up to $6.12" }, { name: "Find the rest another way" }] },
  { id: "enrich", group: "Work the list", name: "Enrich a list", line: "Add a column, test on a row, run on the list", price: "From $0.003 a row", ask: "Add their tech stack", steps: [{ name: "Check the column" }, { name: "Run 10 first", price: "$0.40" }, { name: "Run the rest", price: "$16.08" }] },
  { id: "segments", group: "Work the list", name: "Segments & list score", line: "Split a list by angle, see what's weak", price: "Free (your AI)", ask: "Split this list", steps: [{ name: "Your AI proposes segments" }, { name: "Pick segments" }, { name: "Fix the weakest" }] },
  { id: "records", group: "Work the list", name: "Accounts & People", line: "Everyone you kept, with their timeline", ask: "Show accounts that replied", steps: [{ name: "Filter" }, { name: "Send to a play or ABM" }] },
  { id: "lists", group: "Work the list", name: "Manage lists", line: "Rename, share, export, trash, templates", ask: "Show my lists", steps: [{ name: "Open your lists" }] },
  { id: "saved", group: "Work the list", name: "Saved AI columns", line: "Columns and recipes you reuse across lists", ask: "Save this first-line column", steps: [{ name: "Edit" }, { name: "Test on 3 rows" }, { name: "Publish" }] },
  { id: "campaign", group: "Write & send", name: "Write a campaign", line: "The plan first; your AI writes after you approve", price: "Free (your AI)", ask: "Write a campaign for Mid-size carriers", steps: [{ name: "The plan" }, { name: "You approve the plan" }, { name: "Your AI writes 5 samples" }, { name: "Writes the rest" }] },
  { id: "review", group: "Write & send", name: "Review & send", line: "Each email checked; approve, edit or skip", ask: "Review drafts", steps: [{ name: "Checks" }, { name: "You approve the emails" }, { name: "Send" }] },
  { id: "play", group: "Write & send", name: "Run a play", line: "16 ready plays: hiring, funding, job changes, engagers…", price: "Test from $0.62", ask: "Run a play", pic: "ob-plays", steps: [{ name: "Answer 3 questions" }, { name: "Test on 10", price: "Up to $0.62" }, { name: "You turn it on", price: "$1.10 a run" }, { name: "Runs weekly" }] },
  { id: "ask-play", group: "Write & send", name: "Ask for a play", line: "Our team builds the ones that don't exist yet", ask: "Can you build a play that finds G2 reviewers?", steps: [{ name: "Describe it" }, { name: "Our team builds it" }, { name: "Test it" }] },
  { id: "replies", group: "Answer", name: "Replies", line: "Sorted by intent, answers drafted by your AI", ask: "Show replies", steps: [{ name: "Sorted" }, { name: "You answer" }] },
  { id: "meetings", group: "Answer", name: "Meetings", line: "Bookings, reminders, show rate", ask: "Show meetings", steps: [{ name: "Booked" }, { name: "Reminders" }, { name: "Did they show?" }] },
  { id: "results", group: "Track", name: "Results & rules", line: "The one thing to fix, then numbers", ask: "How is outbound doing?", steps: [{ name: "Read the week" }, { name: "One thing to fix" }] },
  { id: "sending", group: "Track", name: "Sending health", line: "Mailbox planner, domain checks, warm-up", ask: "How many mailboxes for 300 a day?", steps: [{ name: "Planner" }, { name: "Domain checks" }] },
  { id: "setup", group: "Set up", name: "Set up Outbound", line: "ICPs, offer, never contact, first list", ask: "Set up Outbound", steps: [{ name: "Check your ICPs" }, { name: "Your offer" }, { name: "Never contact" }, { name: "First list", price: "$0.60" }] },
  { id: "autonomy", group: "Set up", name: "What Outbound may do", line: "What it does by itself, what it asks", ask: "What can Outbound do by itself?", steps: [{ name: "Open the profile" }] },
  { id: "ask", group: "Set up", name: "Ask anything", line: "Free questions about your lists and outbound", ask: "How many people have verified emails?", steps: [{ name: "Ask" }] },
  { id: "operators", group: "Set up", name: "Operators (our team)", line: "Clients, play requests, build from Claude Code", price: "Staff only", ask: "Open Admin", admin: true, steps: [{ name: "Admin" }] },
];
export const obFlow = (id: string) => OB_FLOWS.find((f) => f.id === id);

export const START_CARDS: { id: string; pic: string; title: string; line: string }[] = [
  { id: "find", pic: "ob-leads", title: "Get leads", line: "From your ICP · $0.01 a person" },
  { id: "plan", pic: "ob-ai-list", title: "Build a lead list with AI", line: "Your AI plans it · $3" },
  { id: "play", pic: "ob-plays", title: "Launch an outbound play", line: "16 ready plays · test from $0.62" },
  { id: "import", pic: "ob-import", title: "Import leads", line: "CSV, Excel or paste" },
];
export const MORE_START: { pic: string; title: string; line: string; flow: string }[] = [
  { pic: "ob-post", title: "LinkedIn post engagers", line: "$0.002 a person", flow: "source" },
  { pic: "ob-hiring", title: "Companies hiring", line: "$0.04 a company", flow: "source" },
  { pic: "ob-local", title: "Local businesses", line: "$0.002 a city search", flow: "source" },
  { pic: "ob-event", title: "Event guests (Luma)", line: "Your own key", flow: "source" },
  { pic: "ob-google", title: "Google results", line: "$0.002 a search", flow: "source" },
  { pic: "ob-ads", title: "Companies running ads", line: "Per result shown", flow: "source" },
  { pic: "ob-heyreach", title: "LinkedIn tool import", line: "Your own key", flow: "import" },
  { pic: "ob-accounts", title: "Find people & emails", line: "$0.03 a found email", flow: "emails" },
  { pic: "ob-template", title: "Start from a template", line: "Saved lists", flow: "lists" },
  { pic: "ob-blank", title: "Blank list", line: "Add rows yourself", flow: "import" },
  { pic: "ob-instagram", title: "Instagram (local and SMB only)", line: "Per result shown", flow: "source" },
];

/* ------------------------------------------------------------------ ICPs */

export const ICPS = [
  { id: "legal", name: "Legal ops", titles: "Head of Legal Operations · General Counsel", industry: "Healthcare, logistics, software", size: "200–2,000 employees", where: "United States", count: "About 14,200 companies" },
  { id: "proc", name: "Procurement", titles: "VP / Head of Procurement", industry: "Manufacturing, logistics", size: "500–5,000 employees", where: "United States", count: "About 6,900 companies" },
];

/* ------------------------------------------------------------------ list rows */


const PEOPLE: [string, string, string, string, number, string, string][] = [
  ["Anika Rao", "Head of Legal Operations", "Brightwell Health", "brightwellhealth.com", 1240, "Boston, MA", "Mid-size carriers"],
  ["Dana Ruiz", "General Counsel", "Kestrel Logistics", "kestrellogistics.com", 860, "Memphis, TN", "Mid-size carriers"],
  ["Victor Hale", "Legal Operations Director", "Ardent Capital", "ardentcap.com", 410, "New York, NY", "3PLs"],
  ["Elena Park", "Head of Legal Ops", "Northwind Freight", "northwindfreight.com", 1980, "Chicago, IL", "Mid-size carriers"],
  ["Tom Alvarez", "Associate General Counsel", "Halcyon Bio", "halcyonbio.com", 640, "San Diego, CA", "3PLs"],
  ["Grace Liu", "Director, Legal Operations", "Summit Rail Partners", "summitrail.com", 1520, "Denver, CO", "Mid-size carriers"],
  ["Ben Okafor", "Contracts Manager", "Bluefin Logistics", "bluefinlogistics.com", 330, "Savannah, GA", "Brokers"],
  ["Hannah Weiss", "General Counsel", "Pinecrest Medical", "pinecrestmed.com", 920, "Raleigh, NC", "3PLs"],
  ["Luis Moreno", "Head of Legal", "Crossroads Freight", "crossroadsfreight.com", 270, "Dallas, TX", "Brokers"],
  ["Aisha Khan", "Legal Ops Manager", "Meridian Carriers", "meridiancarriers.com", 1110, "Columbus, OH", "Mid-size carriers"],
  ["Ryan Cole", "VP, Legal", "Ironwood Supply", "ironwoodsupply.com", 1730, "Atlanta, GA", "3PLs"],
  ["Mia Jensen", "Legal Operations Lead", "Harborview Health", "harborviewhealth.org", 1450, "Seattle, WA", "3PLs"],
  ["Owen Price", "General Counsel", "Redline Haulage", "redlinehaulage.com", 520, "Phoenix, AZ", "Brokers"],
  ["Sofia Rossi", "Director of Contracts", "Cobalt Freightways", "cobaltfreight.com", 780, "Louisville, KY", "Mid-size carriers"],
  ["Jamal Reed", "Head of Legal Operations", "Granite Peak Logistics", "granitepeak.com", 1340, "Salt Lake City, UT", "Mid-size carriers"],
  ["Chloe Martin", "Senior Counsel", "Lakeshore Pharma", "lakeshorepharma.com", 690, "Milwaukee, WI", "3PLs"],
  ["Nate Fischer", "Legal Ops Director", "Prairie Line Transport", "prairieline.com", 450, "Omaha, NE", "Brokers"],
  ["Isabel Cruz", "General Counsel", "Tidewater Shipping", "tidewatership.com", 1890, "Norfolk, VA", "Mid-size carriers"],
  ["Kevin Tran", "Contracts Lead", "Evergreen Freight", "evergreenfreight.com", 240, "Portland, OR", "Brokers"],
  ["Laura Dunn", "Head of Legal", "Copperline Health", "copperlinehealth.com", 1020, "Nashville, TN", "3PLs"],
  ["Nina Patel", "VP Legal Operations", "Atlas Intermodal", "atlasintermodal.com", 1660, "Kansas City, MO", "Mid-size carriers"],
  ["Rachel Green", "General Counsel", "Silverline Couriers", "silverlinecouriers.com", 380, "Charlotte, NC", "Brokers"],
  ["Diego Santos", "Legal Operations Manager", "Bayside Medical", "baysidemedical.com", 870, "Tampa, FL", "3PLs"],
  ["Emma Novak", "Director, Legal Ops", "Frontier Haul", "frontierhaul.com", 1270, "Indianapolis, IN", "Mid-size carriers"],
];
const TECH = ["Salesforce, Ironclad, Slack", "HubSpot, DocuSign", "Salesforce, Conga", "Microsoft 365, DocuSign", "Workday, Ironclad", "Google Workspace, PandaDoc", "SAP Ariba, DocuSign", "Salesforce, LinkSquares"];
const LINES = [
  "Saw Brightwell opened two new clinics in Q3; that's a lot of vendor paper for a lean legal team.",
  "Kestrel's carrier network doubled this year; carrier contracts renew every quarter.",
  "Noticed Ardent is hiring a Contracts Manager; usually means redlines are piling up.",
  "Northwind's new Chicago hub means a fresh stack of carrier agreements.",
  "Halcyon's Series C usually brings a wave of vendor and CRO contracts.",
  "Summit Rail's expansion into Texas brings new partner agreements.",
];

export const LEADS: Lead[] = PEOPLE.map(([name, title, company, domain, employees, city, segment], i) => {
  const emailState: EmailState = i === 6 || i === 15 ? "risky" : i === 8 || i === 18 ? "none" : "verified";
  const first = name.split(" ")[0]!.toLowerCase();
  return {
    id: `p${i + 1}`, name, title, company, domain, employees, city, segment,
    email: emailState === "none" ? "" : `${first}@${domain}`,
    emailState, emailFrom: emailState === "verified" ? (["Blitz", "Findymail", "Prospeo", "Kitt"] as const)[i % 4] : emailState === "risky" ? "Catch-all domain" : undefined,
    fit: i === 4 || i === 12 ? "Unsure" : i === 18 ? "Drop" : "Keep",
    fitWhy: i === 4 ? "Biotech, not logistics; legal team of 3" : i === 12 ? "Haulage broker, 520 people; unclear in-house legal" : i === 18 ? "240 people, no in-house legal" : `${employees.toLocaleString("en-US")} people · in-house legal · ${segment.toLowerCase()}`,
    tech: i === 9 ? "" : TECH[i % TECH.length]!, techState: i === 9 ? "none" : "found",
    firstLine: LINES[i % LINES.length]!, lineState: "done",
    hiring: i % 3 === 0 ? "Contract Manager" : i % 5 === 0 ? "Legal Ops Analyst" : "—",
    linkedin: true,
  };
});

export const LISTS: ListRow[] = [
  { id: "legal-q1", name: "Legal ops Q1", rows: 412, cols: 9, lastRun: "Dec 5", spent: "$14.20", icp: "Legal ops", schedule: "Re-runs tech stack every 30 days", owner: "Sarah", folder: "Legal ops" },
  { id: "carriers", name: "Mid-size carriers", rows: 210, cols: 11, lastRun: "Dec 4", spent: "$9.80", icp: "Legal ops", owner: "Sarah", folder: "Legal ops" },
  { id: "hiring-dec", name: "Hiring-signal outbound", rows: 38, cols: 8, lastRun: "Mon 8:00", spent: "$4.40", icp: "Legal ops", from: "Play · weekly", owner: "Sarah" },
  { id: "webinar", name: "Webinar leads Nov", rows: 1240, cols: 6, lastRun: "Nov 28", spent: "$0.00", owner: "Jordan", folder: "Inbound" },
  { id: "proc", name: "Procurement heads", rows: 96, cols: 7, lastRun: "Nov 21", spent: "$3.10", icp: "Procurement", owner: "Jordan", locked: true },
  { id: "engagers", name: "Post engagers · contract redlines", rows: 164, cols: 5, lastRun: "Today 8:00", spent: "$0.36", from: "Daily source", owner: "Sarah" },
];

/* ------------------------------------------------------------------ columns (Table workspace) */

export type ColKind = "text" | "person" | "email" | "fit" | "data" | "ai" | "number" | "formula" | "signal";
export type ObColumn = { id: string; label: string; kind: ColKind; fill: number; price?: string; from?: string; draft?: boolean; width?: number };
export const COLUMNS: ObColumn[] = [
  { id: "company", label: "Company", kind: "text", fill: 412, width: 190 },
  { id: "person", label: "Person", kind: "person", fill: 398, width: 200 },
  { id: "title", label: "Title", kind: "text", fill: 398, width: 210 },
  { id: "email", label: "Work email", kind: "email", fill: 301, price: "$0.03 a found email", from: "Waterfall · 6 tools", width: 240 },
  { id: "fit", label: "Fit", kind: "fit", fill: 412, price: "$0.0005 a row", from: "Judge", width: 120 },
  { id: "employees", label: "Employees", kind: "number", fill: 412, width: 110 },
  { id: "tech", label: "Tech stack", kind: "data", fill: 371, price: "$0.04 a row", from: "BuiltWith", width: 220 },
  { id: "hiring", label: "Hiring legal", kind: "signal", fill: 412, price: "$0.04 a company", from: "Job boards", width: 150 },
  { id: "line", label: "First line", kind: "ai", fill: 412, price: "Your AI", from: "Your AI", width: 340 },
];

/* ------------------------------------------------------------------ email waterfall */

export const WATERFALL = [
  { tool: "Blitz", price: "$0.0005", hit: 38, found: 57 },
  { tool: "Kitt", price: "$0.005", hit: 22, found: 33 },
  { tool: "Findymail", price: "$0.02", hit: 18, found: 27 },
  { tool: "Prospeo", price: "$0.025", hit: 12, found: 18 },
  { tool: "LeadMagic", price: "$0.03", hit: 7, found: 10 },
  { tool: "Icypeas", price: "$0.03", hit: 4, found: 6 },
];

/* ------------------------------------------------------------------ plays (16 templates, flows.md F8) */

export const TEMPLATES: Template[] = [
  { id: "tam", name: "Find ICP accounts and contacts", asks: "Industry, size, countries, personas, where to send", trigger: "Manual", needs: "—", price: "$0.09 a contact", group: "Find accounts", pic: "ob-accounts" },
  { id: "researched", name: "Researched list", asks: "Same, plus a research angle", trigger: "Manual", needs: "Your AI", price: "+ $0.005 a row", group: "Find accounts", pic: "ob-ai-list" },
  { id: "websites", name: "Decision makers from a list of websites", asks: "Personas, where to send", trigger: "CSV upload", needs: "—", price: "$0.05 a company", group: "Find accounts", pic: "ob-import" },
  { id: "lookalikes", name: "Lookalikes of your best customers", asks: "2–3 best customers, size, countries", trigger: "Manual", needs: "—", price: "$0.01 a company + people", group: "Find accounts", pic: "ob-template" },
  { id: "hiring", name: "Hiring-signal outbound", asks: "Roles that signal it, personas, send", trigger: "Weekly", needs: "Slack optional (later)", price: "$1.10 a run", group: "Signals", pic: "ob-hiring" },
  { id: "funding_news", name: "Funding and news outbound", asks: "Segment, personas, send", trigger: "Weekly", needs: "Slack optional (later)", price: "$0.90 a run", group: "Signals", pic: "ob-google" },
  { id: "champions", name: "Champion job changes", asks: "Whose moves, send", trigger: "Monthly", needs: "—", price: "$0.075 a person", group: "Signals", pic: "ob-accounts" },
  { id: "linkedin_engagers", name: "LinkedIn engagers", asks: "Post or profile to watch, caps", trigger: "Daily", needs: "—", price: "$0.05 a day", group: "Engagers", pic: "ob-post" },
  { id: "x_engagers", name: "X engagers", asks: "Account to watch, caps", trigger: "Daily", needs: "—", price: "$0.05 a day", group: "Engagers", pic: "ob-post" },
  { id: "inbound", name: "Inbound lead: enrich, score, route", asks: "Industry, size, where hot leads go", trigger: "Webhook", needs: "Slack / CRM (later)", price: "$0.06 a lead", group: "Inbound & CRM", pic: "ob-import" },
  { id: "precall", name: "Pre-call research", asks: "Where the brief goes", trigger: "Webhook", needs: "Slack (later)", price: "$0.04 a meeting", group: "Inbound & CRM", pic: "ob-ai-list" },
  { id: "personalised", name: "Personalized outbound to an account list", asks: "Segment, personas, send", trigger: "Segment", needs: "Your AI", price: "$0.07 an account", group: "Find accounts", pic: "ob-plays" },
  { id: "crm_jobs", name: "Keep CRM contacts current", asks: "Which contacts, which CRM", trigger: "Monthly", needs: "CRM (later) or Audiences", price: "$0.075 a person", group: "Inbound & CRM", pic: "ob-template" },
  { id: "scoring", name: "Account scoring and routing", asks: "Segment, industry, size", trigger: "Weekly", needs: "Slack optional (later)", price: "$0.002 an account", group: "Signals", pic: "ob-leads" },
  { id: "visitors", name: "Website visitors to accounts", asks: "Your visitor tool or our tag (company level)", trigger: "Webhook", needs: "Your visitor tool", price: "Per identified company, capped", group: "Signals", pic: "ob-local" },
  { id: "custom", name: "Custom play", asks: "Built by our team", trigger: "Any", needs: "—", price: "Quoted by our team", group: "Custom", pic: "ob-blank" },
];

export const MY_PLAYS: MyPlay[] = [
  { id: "hiring", name: "Hiring-signal outbound", when: "Mondays 8:00", last: "Mon · 9 found", found: 9, review: 6, status: "Live", version: "v3", icp: "Legal ops", tpl: "hiring" },
  { id: "funding", name: "Funding and news outbound", when: "Wednesdays 7:00", last: "Wed · 4 found", found: 4, review: 0, status: "Needs a tool", version: "v1", icp: "Procurement", tpl: "funding_news" },
  { id: "champions", name: "Champion job changes", when: "1st of the month", last: "Dec 1 · 2 moved", found: 2, review: 2, status: "Paused", version: "v2", icp: "Legal ops", tpl: "champions" },
  { id: "engagers", name: "LinkedIn engagers · redlines post", when: "Daily 8:00", last: "Today · 12 new", found: 12, review: 0, status: "Live", version: "v1", tpl: "linkedin_engagers" },
];

/* ------------------------------------------------------------------ drafts, replies, meetings */

export const DRAFTS: Draft[] = LEADS.slice(0, 14).map((l, i) => ({
  id: `d${i + 1}`, to: l.name, company: l.company,
  subject: ["Carrier redlines", "Quarterly carrier renewals", "Contract review at " + l.company.split(" ")[0], "Redlines by email"][i % 4]!,
  first: l.firstLine,
  body: `Hi ${l.name.split(" ")[0]},\n\n${l.firstLine}\n\nMost legal teams we work with chase carrier redlines over email. Fernway keeps every version, clause and approval in one place, so a renewal takes a day instead of a week. Kestrel cut review time by 41% in their first quarter.\n\nWorth a 15-minute look?\n\nSarah`, // calm-ok: an email body, not a greeting
  checks: i === 3 ? ["1 blank: [NEED: customer result]"] : i === 7 ? ["Too similar to Anika Rao's (88%)"] : [],
  state: i === 3 || i === 7 ? "red" : "ready",
}));

export const REPLIES: Reply[] = [
  { id: "r1", name: "Anika Rao", company: "Brightwell Health", intent: "Interested", age: "7 min", late: true, text: "Sure, this is timely. We're renewing 40 carrier contracts in January. Thursday works?", draft: "Hi Anika,\n\nThursday works. Would 11:00 or 2:00 ET suit you? I'll bring a renewal example from a carrier network your size.\n\nSarah" },
  { id: "r2", name: "Dana Ruiz", company: "Kestrel Logistics", intent: "More info", age: "2 h", text: "Can you send pricing? We have 6 people in legal.", draft: "Hi Dana,\n\nFor a team of 6 it's $480 a month, all clauses and approvals included. Happy to show it on a 15-minute call.\n\nSarah" },
  { id: "r3", name: "Victor Hale", company: "Ardent Capital", intent: "Wrong person", age: "5 h", text: "I'm not the right person; try Ana Gomez, our Head of Legal Ops.", draft: "Thanks Victor. Ana, I'll keep it short…", owner: "Jordan" },
  { id: "r4", name: "Elena Park", company: "Northwind Freight", intent: "Not now", age: "1 d", text: "Not this quarter. Ping me in March.", draft: "" },
  { id: "r5", name: "Tom Alvarez", company: "Halcyon Bio", intent: "Out of office", age: "1 d", text: "I'm out until Dec 15. For urgent matters contact Grace Liu.", draft: "" },
];

export const MEETINGS = {
  rate: "62%",
  upcoming: [
    { id: "m1", who: "Anika Rao", company: "Brightwell Health", when: "Thu Dec 11, 2:00 PM", via: "Calendly", reminders: "Confirmed · 24 h sent", owner: "Sarah" },
    { id: "m2", who: "Grace Liu", company: "Summit Rail Partners", when: "Fri Dec 12, 10:30 AM", via: "Cal.com", reminders: "Confirmed", owner: "Jordan" },
    { id: "m3", who: "Ryan Cole", company: "Ironwood Supply", when: "Tue Dec 16, 3:00 PM", via: "Added by hand", reminders: "Waits for sending (coming soon)", owner: "Sarah" },
  ],
  past: [
    { id: "m4", who: "Sofia Rossi", company: "Cobalt Freightways", when: "Dec 3", result: "Showed" },
    { id: "m5", who: "Owen Price", company: "Redline Haulage", when: "Dec 2", result: "No-show" },
    { id: "m6", who: "Laura Dunn", company: "Copperline Health", when: "Nov 28", result: "Showed" },
    { id: "m7", who: "Kevin Tran", company: "Evergreen Freight", when: "Nov 26", result: "Cancelled" },
  ],
};

/* ------------------------------------------------------------------ results, sending health */

export const RESULTS = {
  fix: { title: "The offer", line: "3.1% reply, but only 30% of replies are positive (1 lead per 107 people).", action: "Rework your offer" },
  rows: [["Emailed", "640"], ["Reply rate", "3.1%"], ["Positive replies", "6"], ["Bounce rate", "1.2%"], ["People per lead", "107"], ["Meetings", "2"]] as [string, string][],
  byWeek: [{ w: "Nov 10", sent: 120, rep: 2 }, { w: "Nov 17", sent: 180, rep: 5 }, { w: "Nov 24", sent: 128, rep: 4 }, { w: "Dec 1", sent: 212, rep: 9 }],
  bySegment: [
    { name: "Mid-size carriers", sent: 280, reply: "4.3%", pos: 4, ppl: 70, meet: 2 },
    { name: "3PLs", sent: 220, reply: "2.7%", pos: 2, ppl: 110, meet: 0 },
    { name: "Brokers", sent: 140, reply: "1.4%", pos: 0, ppl: 0, meet: 0, paused: "Paused: 11% bounced" },
  ],
  byOffer: [
    { name: "A · Contract review in a day, not a week", sent: 320, reply: "3.8%", pos: 4 },
    { name: "B · Every clause and approval in one place", sent: 320, reply: "2.5%", pos: 2 },
  ],
  byCampaign: [
    { name: "Carriers Q1 · A (Problem → proof → soft ask)", sent: 320, reply: "3.8%", pos: 4 },
    { name: "Carriers Q1 · B (Question first)", sent: 320, reply: "2.5%", pos: 2 },
  ],
};

export const MAILBOXES = [
  { id: "mb1", who: "sarah@fernway-mail.com", status: "Sending", warm: "Warm", cap: "30 a day", ramp: "Day 21 · 30" },
  { id: "mb2", who: "jordan@fernway-mail.com", status: "Paused by Smartlead", warm: "Warm", cap: "30 a day", ramp: "3 bounces in a row" },
  { id: "mb3", who: "sarah.kim@fernway-mail.com", status: "Warming up", warm: "Day 9 of 15", cap: "12 a day", ramp: "Day 9 · 12" },
];
export const DOMAINS = [
  { d: "fernway-mail.com", mx: true, spf: true, dkim: true, dmarc: false, redirect: true },
];

/* ------------------------------------------------------------------ accounts & people, saved columns */

export const ACCOUNTS = LEADS.slice(0, 12).map((l, i) => ({
  id: `a${i + 1}`, company: l.company, domain: l.domain, icp: i === 4 ? "Procurement" : "Legal ops", people: 1 + (i % 3), stage: i === 0 ? "Meeting booked" : i < 3 ? "Replied" : i < 7 ? "Emailed" : "In a list", fit: l.fit, last: i === 0 ? "Replied 7 min ago" : i < 3 ? "Replied Dec 5" : i < 7 ? "Emailed Dec 2" : "Not emailed yet", customer: i === 11,
}));

export const SAVED = [
  { id: "s1", name: "First line from recent news", used: "3 lists", updated: "Dec 2", state: "Live" as const, cost: "Your AI" },
  { id: "s2", name: "Has an in-house GC (yes/no)", used: "2 lists", updated: "Nov 28", state: "Live" as const, cost: "$0.003 a row" },
  { id: "s3", name: "Fleet size band", used: "1 list", updated: "Nov 20", state: "Draft" as const, cost: "$0.003 a row" },
];
export const RECIPES = [
  { id: "rc1", name: "Carrier research pack", used: "2 lists", state: "Live" as const, cost: "$0.06 a run" },
  { id: "rc2", name: "Champion moved: new company check", used: "1 play", state: "Draft" as const, cost: "$0.08 a run" },
];

/* ------------------------------------------------------------------ Work (Outbound only) */

export const OB_WORK: ObWork[] = [
  { id: "w1", group: "needs", title: "Approve 38 emails · Legal ops Q1", meta: "2 held for fixes", action: "Review 38 emails", open: "drafts" },
  { id: "w2", group: "needs", title: "Answer Anika Rao · interested", meta: "Waiting 7 min", action: "Answer Anika", open: "replies" },
  { id: "w3", group: "needs", title: "Turn on Hiring-signal outbound", meta: "Mondays 8:00 · $4.80 a month", price: "$1.10 a run", action: "Turn on", open: "play" },
  { id: "w3b", group: "needs", title: "Add a DMARC record for fernway-mail.com", meta: "Domain check failed at 05:30", action: "Open domain checks", open: "sending:domains" },
  { id: "w3c", group: "needs", title: "Use the new Legal ops ICP in Legal ops Q1", meta: "General Counsel was added", action: "Use it" },
  { id: "w4", group: "running", title: "Finding emails · Mid-size carriers", meta: "212 of 412 · $3.10 so far", open: "list:running" },
  { id: "w5", group: "running", title: "Importing Webinar leads Nov", meta: "8,000 of 22,000 · keeps going if you leave", open: "list:huge" },
  { id: "w6", group: "waiting", title: "198 approved emails · waiting for sending", meta: "Sending to Smartlead is coming soon · Download CSV any time", open: "drafts:done" },
  { id: "w7", group: "waiting", title: "Plan for Legal ops Q1 · sent to Jordan", meta: "Waiting for Jordan since 10:12 · reminded 15:00" },
  { id: "w8", group: "waiting", title: "G2 reviewers to accounts · our team", meta: "Waiting for the GTM Engineers team since Dec 6 · usually 2 working days" },
  { id: "w9", group: "scheduled", title: "Hiring-signal outbound", meta: "Mondays 8:00 · $1.10 a run", controls: true },
  { id: "w10", group: "scheduled", title: "LinkedIn post engagers · redlines", meta: "Daily 8:00 · $0.05 a run", controls: true },
  { id: "w11", group: "scheduled", title: "Re-run tech stack · Legal ops Q1", meta: "Monthly on the 5th 8:00 · $16 a run", controls: true },
  { id: "w12", group: "done", title: "Found emails · Legal ops heads", meta: "151 verified, 18 risky, 35 not found · $4.02" },
  { id: "w13", group: "done", title: "Imported Webinar leads Nov", meta: "1,240 rows · 37 duplicates merged" },
];

export const OPS = {
  clients: [
    { name: "Fernway", wallet: "$412 this month", plays: 3, hold: 0, failing: 0 },
    { name: "Kestrel Logistics", wallet: "$188 this month", plays: 2, hold: 1, failing: 1 },
    { name: "Summit Rail", wallet: "$64 this month", plays: 1, hold: 0, failing: 0 },
  ],
  requests: [
    { name: "G2 reviewers to accounts", who: "Fernway", state: "Building", since: "Dec 6" },
    { name: "Trade-show exhibitors (TIA)", who: "Kestrel Logistics", state: "Open", since: "Dec 5" },
    { name: "Podcast guests → accounts", who: "Summit Rail", state: "Done", since: "Nov 30" },
  ],
};
