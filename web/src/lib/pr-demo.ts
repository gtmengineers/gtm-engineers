// PR & Media demo data for Fernway, the made-up contract software company. Every journalist, outlet, show,
// award and email here is invented: names are fictional and addresses use the reserved ".example" domain, so nothing
// points at a real person. Dates are relative to today so the demo always looks current.
import type { Angle, Award, BestOf, Coverage, Journalist, Pitch, Podcast, PrList, PrRequest, PrState } from "./pr";

const ago = (days: number, hours = 0) => new Date(Date.now() - days * 864e5 - hours * 36e5).toISOString();
const ahead = (days: number, hours = 0) => new Date(Date.now() + days * 864e5 + hours * 36e5).toISOString();

type J = [id: string, name: string, outlet: string, beat: string, email: string, topics: string[], articles: [string, number][], lastPitched: number | null, reply: number, notes: string];
const JOURNALISTS: J[] = [
  ["j1", "Mara Lindqvist", "The Ops Brief", "Operations and back-office software", "mara@opsbrief.example", ["contract management", "renewals", "small business operations"],
    [["Why renewal season keeps catching finance teams out", 3], ["The quiet cost of contracts nobody owns", 12], ["Five ops tools small teams actually keep", 26]], null, 34, "Likes numbers from real customers. Hates attachments."],
  ["j2", "Tobias Achebe", "Clause & Counsel", "Legal ops and legal tech", "tobias@clausecounsel.example", ["legal ops", "AI in legal", "contract management"],
    [["AI contract review: what in-house teams really use", 2], ["Legal ops headcount is flat. Workload isn't.", 9], ["The clause library comeback", 21]], 41, 28, "Prefers an expert he can quote by name. Writes Thursdays."],
  ["j3", "Paula Vance", "Midmarket Memo", "Mid-size companies and their tools", "paula@midmarketmemo.example", ["SaaS spend", "procurement", "renewals"],
    [["SaaS auto-renewals cost mid-size firms more than they think", 5], ["Procurement teams of one", 14], ["What CFOs cut first in 2027 budgets", 30]], 12, 40, "Replied fast last time. Wants exclusives."],
  ["j4", "Jonah Ferreira", "Back Office Weekly", "Finance and ops workflows", "jonah@backofficeweekly.example", ["small business operations", "procurement"],
    [["Spreadsheets are still the most popular ops tool", 4], ["How a 60-person firm closed its books in 3 days", 16], ["Approval chains that don't stall", 28]], null, 22, ""],
  ["j5", "Elena Sato", "SaaS Dispatch", "B2B software and startups", "elena@saasdispatch.example", ["SaaS spend", "AI in legal", "contract management"],
    [["The contract software market splits in two", 6], ["Seed rounds for legal tech slow down", 19], ["Who buys ops software at small companies", 33]], null, 18, "Covers launches; send a week ahead under embargo."],
  ["j6", "Callum Reyes", "CFO Notebook", "Finance leadership", "callum@cfonotebook.example", ["SaaS spend", "renewals", "procurement"],
    [["The renewal calendar every CFO should keep", 1], ["Vendor consolidation, one year on", 15], ["Notice periods: the clause CFOs forget", 24]], 52, 31, ""],
  ["j7", "Nadia Brook", "Back Office Weekly", "Small business", "nadia@backofficeweekly.example", ["small business operations"],
    [["Running ops without an ops team", 8], ["The tools a 20-person company needs", 22], ["Hiring your first ops lead", 40]], null, 9, "Asked us not to pitch again (Sep)."],
  ["j8", "Owen Halloway", "The Founder Ledger", "Founders and early-stage companies", "owen@founderledger.example", ["small business operations", "SaaS spend"],
    [["Founders on the admin work that eats their week", 7], ["What we'd automate first", 18], ["Cheap tools that save expensive mistakes", 29]], null, 25, ""],
  ["j9", "Ruth Adeyemi", "Procurement Pulse", "Procurement and sourcing", "ruth@procurementpulse.example", ["procurement", "contract management", "renewals"],
    [["Missed renewals: the survey numbers", 2], ["Contract data is procurement's blind spot", 11], ["Supplier risk for small buyers", 27]], null, 37, "Runs a quarterly survey; open to adding questions."],
  ["j10", "Felix Marchetti", "Clause & Counsel", "Contracts and in-house legal", "felix@clausecounsel.example", ["contract management", "legal ops"],
    [["E-signature isn't contract management", 10], ["In-house teams want fewer tools", 20], ["Templates that lawyers trust", 35]], 20, 27, ""],
];

export function demoJournalists(): Journalist[] {
  return JOURNALISTS.map(([id, name, outlet, beat, email, topics, articles, last, reply, notes]) => ({
    id, name, outlet, beat, email, topics, replyRate: reply, notes,
    articles: articles.map(([title, d]) => ({ title, date: ago(d), url: `https://${email.split("@")[1]}/${title.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 48)}` })),
    lastPitched: last === null ? undefined : ago(last),
    dontPitch: id === "j7",
  }));
}

export function demoLists(): PrList[] {
  return [
    { id: "l1", name: "Contracts and legal ops", ids: ["j1", "j2", "j9", "j10"], notes: "Lead with customer numbers. Tobias wants a named expert." },
    { id: "l2", name: "Finance and SaaS spend", ids: ["j3", "j5", "j6", "j8"], notes: "Renewal costs and notice periods land best. Paula likes exclusives." },
  ];
}

export function demoAngles(): Angle[] {
  return [
    { id: "a1", topic: "renewals", kind: "data", match: "topic", fresh: ago(0, 5), news: { title: "Missed renewals: the survey numbers", outlet: "Procurement Pulse", by: "Ruth Adeyemi" },
      angle: "Your own number: how many renewals your customers caught in the last 12 months that they would have missed", journalists: ["j9", "j6", "j3"] },
    { id: "a2", topic: "AI in legal", kind: "expert", match: "topic", fresh: ago(1, 3), news: { title: "AI contract review: what in-house teams really use", outlet: "Clause & Counsel", by: "Tobias Achebe" },
      angle: "Your CEO on what AI review gets right for small teams, and where a person still has to read", journalists: ["j2", "j10", "j5"] },
    { id: "a3", topic: "SaaS spend", kind: "react", match: "topic", fresh: ago(0, 20), news: { title: "SaaS auto-renewals cost mid-size firms more than they think", outlet: "Midmarket Memo", by: "Paula Vance" },
      angle: "Three notice-period mistakes and the reminder schedule that stops them (90, 60, 30 days)", journalists: ["j3", "j6", "j8"] },
    { id: "a4", topic: "contract management", kind: "react", match: "competitor", competitor: "ironclad.com", fresh: ago(2, 2), news: { title: "The contract software market splits in two", outlet: "SaaS Dispatch", by: "Elena Sato" },
      angle: "The case for small-team contract tools: what a 40-person company needs and doesn't", journalists: ["j5", "j1", "j8"] },
    { id: "a5", topic: "contract management", kind: "launch", match: "topic", fresh: ago(3), news: { title: "Your launch: renewal calendar with owner reminders", outlet: "Your product updates", by: "" },
      angle: "Launch under embargo: the renewal calendar, with one customer quote and the numbers behind it", journalists: ["j5", "j1", "j9"] },
    { id: "a6", topic: "small business operations", kind: "expert", match: "topic", fresh: ago(4), news: { title: "Spreadsheets are still the most popular ops tool", outlet: "Back Office Weekly", by: "Jonah Ferreira" },
      angle: "When a spreadsheet stops working for contracts: the third person who joins the process", journalists: ["j4", "j8", "j1"] },
  ];
}

/** One sent campaign with results, one waiting for approval. Openings tie to each journalist's latest article. */
export function demoPitches(js: Journalist[]): Pitch[] {
  const j = (id: string) => js.find((x) => x.id === id)!;
  const sent = ago(9);
  return [
    {
      id: "p1", title: "Renewal season: the missed-renewal number", angleId: undefined, listId: "l1", kind: "data", exclusive: "none", state: "sent", createdAt: ago(10),
      subject: "Data: an 80-person team went from 11 missed renewals a year to 0",
      body: "Brightline (80 people) went from 11 missed renewals a year to 0 in the first 12 months, once every contract had one owner and reminders 90, 60 and 30 days out.\n\nHappy to walk you through how they did it, or put you in touch with Brightline's COO.",
      msgs: [
        { jid: "j1", opening: `Your piece on "${j("j1").articles[1]!.title}" matched what we see: contracts slip when nobody owns them.`, state: "replied", sentAt: sent, openedAt: ago(8), repliedAt: ago(7), reply: "Interesting. Can you send the anonymised numbers and a line from Brightline? Working on a renewals piece for next week.", handled: true },
        { jid: "j9", opening: `After "${j("j9").articles[1]!.title}", I thought you'd want a number from the buyer side.`, state: "opened", sentAt: sent, openedAt: ago(8) },
        { jid: "j2", opening: `Following your piece on the legal ops workload, here's what renewals add to it.`, state: "opened", sentAt: sent, openedAt: ago(6), followUp: { text: "Quick follow-up in case this got buried: Brightline's COO is happy to talk if useful. No worries if not.", state: "sent", at: ago(4) } },
        { jid: "j10", opening: `Your piece "${j("j10").articles[0]!.title}" made the point we hear from customers every week.`, state: "sent", sentAt: sent },
      ],
      log: [{ at: ago(10), text: "Openings written by your Claude" }, { at: ago(9), text: "Approved 4 pitches" }, { at: ago(9), text: "Sent 4 from Gmail" }],
    },
    {
      id: "p2", title: "AI contract review: what small teams should ask", angleId: "a2", listId: undefined, kind: "expert", exclusive: "none", state: "review", createdAt: ago(0, 2),
      subject: "Expert comment: where AI contract review stops for small teams",
      body: "Ana Ruiz, Fernway's co-founder, can speak to what AI review gets right for teams without in-house counsel, and where a person still has to read. Unlike Ironclad-size tools, small teams need the reminder and the owner more than the redline.\n\n{proof}\n\nAna is free for a 15-minute call this week.",
      msgs: [
        { jid: "j5", opening: `Your piece "${j("j5").articles[0]!.title}" asked where small teams fit. We hear that question from customers every week.`, state: "draft" },
        { jid: "j8", opening: `After "${j("j8").articles[0]!.title}", a view on the contract admin part of that week.`, state: "draft" },
        { jid: "j1", opening: "", state: "draft", skipped: `Pitched 9 days ago · cool-down until ${new Date(Date.now() + 21 * 864e5).toLocaleDateString("en-US", { day: "numeric", month: "short" })}` },
      ],
      log: [{ at: ago(0, 2), text: "Openings written by your Claude" }],
    },
  ];
}

export function demoRequests(): PrRequest[] {
  return [
    { id: "r1", source: "Help a B2B Writer", outlet: "A finance trade publication", by: "Freelance writer", query: "Looking for ops or finance leaders at companies under 200 people: how do you keep track of contract renewals? Specific numbers welcome.", deadline: ahead(0, 5), fit: 92, why: "Renewals, small companies, wants numbers", state: "drafted",
      answer: "When renewal dates live in inboxes, small teams miss them. What works: one place for every contract, one named owner each, and reminders 90, 60 and 30 days before the notice date. Brightline (80 people) went from 11 missed renewals a year to 0 in 12 months.\n\nAna Ruiz, co-founder, Fernway" },
    { id: "r2", source: "Source of Sources", outlet: "A national business site", by: "Staff reporter", query: "Experts on AI in contract review for small businesses. What should owners watch out for?", deadline: ahead(1, 2), fit: 84, why: "AI in legal, small business, expert comment", state: "drafted",
      answer: "AI review is good at finding the clauses you'd miss at 6pm: auto-renewal, notice periods, liability caps. It's not a lawyer. For a small business the bigger risk is the contract nobody reads again after signing, so start with dates and owners, then add review.\n\nAna Ruiz, co-founder, Fernway" },
    { id: "r3", source: "HARO", outlet: "Anonymous · Tech blog", by: "", query: "Seeking founders who bootstrapped a SaaS company past $1M ARR. Share your top growth tactic.", deadline: ahead(2), fit: 38, why: "Off-topic for your angles; no proof to back it", state: "new" },
    { id: "r4", source: "Help a B2B Writer", outlet: "A procurement newsletter", by: "Editor", query: "What's one procurement process small companies should formalise first?", deadline: ahead(3), fit: 71, why: "Procurement, small companies", state: "new" },
    { id: "r5", source: "HARO", outlet: "Anonymous · Small business magazine", by: "", query: "Tools small business owners can't live without in 2027.", deadline: ago(0, 3), fit: 55, why: "Roundup; product mention possible", state: "new" },
  ];
}

export function demoPodcasts(): Podcast[] {
  return [
    { id: "pod1", name: "Back Office Hours", host: "Gemma Thorne", about: "Ops and finance leaders on the work behind the work", listeners: "≈ 4k a show", lastEpisode: ago(3), every: "Weekly", fit: 90, why: "Guests are ops leads at 50–500 person companies; 3 recent shows on renewals and vendors", state: "idea" },
    { id: "pod2", name: "The Contract Room", host: "Isaac Merrow", about: "In-house lawyers and legal ops on tools and process", listeners: "≈ 2k a show", lastEpisode: ago(6), every: "Every 2 weeks", fit: 82, why: "Legal ops audience; had a contract software founder on 4 months ago", state: "pitched", pitchedAt: ago(5) },
    { id: "pod3", name: "Small Team, Big Ops", host: "Lena Okafor", about: "Running a company with no ops team", listeners: "≈ 6k a show", lastEpisode: ago(2), every: "Weekly", fit: 78, why: "Founder guests; asks for practical systems", state: "idea" },
    { id: "pod4", name: "CFO After Hours", host: "Marcus Bellweather", about: "Finance leaders on spend, tools and teams", listeners: "≈ 8k a show", lastEpisode: ago(9), every: "Weekly", fit: 66, why: "Spend and renewals come up; guests are mostly CFOs", state: "idea" },
    { id: "pod5", name: "SaaS Founders Unfiltered", host: "Tara Quill", about: "Founders on building B2B software", listeners: "≈ 12k a show", lastEpisode: ago(1), every: "Twice a week", fit: 48, why: "Big audience, broad topics; harder to stand out", state: "idea" },
  ];
}

export function demoBestOf(): BestOf[] {
  return [
    { id: "b1", title: "Best contract management software for small business (2026)", site: "Tidewater Business Journal", author: "Hollis Grant", email: "hollis@tidewaterbiz.example", position: 2, aiCited: 5, listed: ["ironclad.com", "pandadoc.com", "juro.com"], updated: ago(40), state: "idea" },
    { id: "b2", title: "11 contract tools small teams love", site: "The Founder Ledger", author: "Owen Halloway", email: "owen@founderledger.example", position: 4, aiCited: 3, listed: ["pandadoc.com", "contractworks.com"], updated: ago(75), state: "idea" },
    { id: "b3", title: "Contract renewal tracking software compared", site: "Midmarket Memo", author: "Paula Vance", email: "paula@midmarketmemo.example", position: 3, aiCited: 4, listed: ["ironclad.com", "spotdraft.com"], updated: ago(120), state: "pitched", pitchedAt: ago(6) },
    { id: "b4", title: "The best CLM tools under $100 a month", site: "Ledgerline Reviews", author: "Bea Corwin", email: "bea@ledgerline.example", position: 6, aiCited: 2, listed: ["juro.com", "pandadoc.com"], updated: ago(200), state: "idea" },
  ];
}

export function demoAwards(): Award[] {
  return [
    { id: "aw1", name: "Midmarket Software Awards", category: "Best operations tool", deadline: ahead(12), fee: "Free", fit: 85, state: "idea" },
    { id: "aw2", name: "Back Office Innovators", category: "Contract management", deadline: ahead(26), fee: "$150", fit: 74, state: "idea" },
    { id: "aw3", name: "Founder Ledger 50", category: "Bootstrapped B2B", deadline: ahead(44), fee: "Free", fit: 60, state: "idea" },
    { id: "aw4", name: "Procurement Pulse Awards", category: "Supplier tools", deadline: ago(5), fee: "$95", fit: 70, state: "entered" },
  ];
}

export function demoCoverage(): Coverage[] {
  return [
    { id: "c1", title: "Why renewal season keeps catching finance teams out", outlet: "The Ops Brief", by: "Mara Lindqvist", date: ago(3), url: "https://opsbrief.example/renewal-season", kind: "article", pitchId: "p1", link: "followed", aiCited: 2 },
    { id: "c2", title: "Five ops tools small teams actually keep", outlet: "The Ops Brief", by: "Mara Lindqvist", date: ago(26), url: "https://opsbrief.example/five-ops-tools", kind: "listing", link: "followed", aiCited: 4 },
    { id: "c3", title: "Notice periods: the clause CFOs forget", outlet: "CFO Notebook", by: "Callum Reyes", date: ago(24), url: "https://cfonotebook.example/notice-periods", kind: "quote", requestId: "r0", link: "nofollow", aiCited: 1 },
    { id: "c4", title: "Episode 112: Contracts nobody owns", outlet: "The Contract Room", by: "Isaac Merrow", date: ago(48), url: "https://contractroom.example/112", kind: "podcast", link: "followed", aiCited: 0 },
  ];
}

export function demoPr(): Omit<PrState, "jobs" | "toast"> {
  const journalists = demoJournalists();
  return {
    journalists, lists: demoLists(), angles: demoAngles(), pitches: demoPitches(journalists), requests: demoRequests(), podcasts: demoPodcasts(),
    listings: {
      reviews: [{ site: "G2", count: 7, rating: 4.6 }, { site: "Capterra", count: 3, rating: 4.8 }],
      ask: { state: "idea", to: ["dana@corvo.example", "sam@brightline.example", "lee@harbourfreight.example", "ops@quillandco.example"] },
      bestOf: demoBestOf(), ph: { done: ["tagline", "gallery"] }, awards: demoAwards(),
    },
    coverage: demoCoverage(), sentToday: 0, sentDay: new Date().toISOString().slice(0, 10),
    settings: {
      topics: ["contract management", "renewals", "legal ops", "procurement", "SaaS spend", "AI in legal", "small business operations"],
      spokespeople: [{ name: "Ana Ruiz", title: "Co-founder and CEO", about: "Ran ops at two 100-person companies before Fernway. Talks renewals, notice periods and small-team process." }],
      dailyCap: 20, followUpDays: 4, dontPitch: ["nadia@backofficeweekly.example"], sources: { "HARO": true, "Source of Sources": true, "Help a B2B Writer": true },
    },
  };
}
