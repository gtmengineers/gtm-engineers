// @demo-data — read only by lib/data/demo/pr.ts.
import type { MediaWorkRow } from "@/contracts/linkedin";
// PR & Media demo data (Fernway, made up). Today is Sun Dec 6, 2026. Spokespeople: Sarah Kim (Head of Marketing, funding and company
// news) and Marcus Reed (sales rep, customer stories). Pitches go from the spokesperson's own mailbox (sarah@fernway.io, Gmail), 20 a day,
// one follow-up after 4 working days, 30-day cool-down per journalist. Outlets are real publication names; every
// journalist, article and podcast host here is fictional.

export const SPOKES = [
  { id: "sarah", name: "Sarah Kim", title: "Head of Marketing", for: "Funding, company news, legal ops", photo: "/lp-photos/p-sarah-chen-600.webp", email: "sarah@fernway.io" },
  { id: "raj", name: "Marcus Reed", title: "Sales rep", for: "Customer stories, renewals", photo: "/lp-photos/p-marcus-reed-600.webp", email: "marcus@fernway.io" },
] as const;

export type Idea = { id: string; headline: string; why: string; angle: string; fresh: string; source: string; outlet: string };
export const IDEAS: Idea[] = [
  { id: "i1", headline: "EU AI Act hits procurement", why: "Vendor questionnaires now ask how AI tools use contract data. Fernway answers this for 400 customers.", angle: "What small legal teams must ask AI vendors before renewal season", fresh: "2 h ago", source: "reuters.com", outlet: "Reuters" },
  { id: "i2", headline: "Survey: 1 in 3 companies missed a contract renewal in 2026", why: "You have Brightwell Legal's zero-misses story and data on notice windows.", angle: "The notice window, not the price, is what costs teams money", fresh: "5 h ago", source: "law.com", outlet: "Law.com" },
  { id: "i3", headline: "Ironclad cuts prices for mid-market", why: "Pricing pressure in CLM; a chance to explain the cost of switching tools.", angle: "What a CLM switch really costs a 100-person company", fresh: "9 h ago", source: "artificiallawyer.com", outlet: "Artificial Lawyer" },
  { id: "i4", headline: "SOC 2 audits shift to continuous evidence", why: "You passed SOC 2 Type II in a day of team time last month.", angle: "Contracts are the evidence auditors read most closely", fresh: "1 day ago", source: "techcrunch.com", outlet: "TechCrunch" },
];

export type Journalist = { id: string; name: string; outlet: string; beat: string; latest: string; latestDate: string; email: "found" | "none" | "not looked"; cool?: string; photo: string; lists: string[]; dont?: boolean };
export const JOURNALISTS: Journalist[] = [
  { id: "j1", name: "Daniel Reyes", outlet: "Legaltech News", beat: "Legal tech, CLM", latest: "Why CLM rollouts stall in year two", latestDate: "Dec 2", email: "found", photo: "/lp-photos/p-dan-brooks-600.webp", lists: ["Legal tech press"] },
  { id: "j2", name: "Maya Okafor", outlet: "Artificial Lawyer", beat: "AI in law firms and in-house", latest: "In-house teams test AI redlining", latestDate: "Nov 30", email: "found", photo: "/lp-photos/p-emily-carter-600.webp", lists: ["Legal tech press"] },
  { id: "j3", name: "Ethan Brooks", outlet: "TechCrunch", beat: "Enterprise SaaS, funding", latest: "Legal ops startups raise at a record pace", latestDate: "Dec 4", email: "found", photo: "/lp-photos/p-michael-grant-600.webp", lists: ["Funding press"] },
  { id: "j4", name: "Hannah Liu", outlet: "Law.com", beat: "Corporate legal departments", latest: "GCs name renewals as a top-3 risk", latestDate: "Dec 1", email: "found", photo: "/lp-photos/p-rachel-foster-600.webp", lists: ["Legal tech press"] },
  { id: "j5", name: "Ben Carter", outlet: "Procurement Magazine", beat: "Procurement, vendor risk", latest: "The EU AI Act lands on procurement desks", latestDate: "Dec 5", email: "found", photo: "/lp-photos/p-chris-taylor-600.webp", lists: ["Legal tech press"] },
  { id: "j6", name: "Leah Okonkwo", outlet: "Above the Law", beat: "In-house careers, legal ops", latest: "Legal ops leads get a seat at the table", latestDate: "Nov 26", email: "none", photo: "/lp-photos/p-lauren-price-600.webp", lists: [] },
  { id: "j7", name: "Tom Nguyen", outlet: "Forbes", beat: "Startups, B2B software", latest: "10 B2B startups to watch in 2027", latestDate: "Nov 28", email: "found", cool: "Dec 20", photo: "/lp-photos/p-david-morales-600.webp", lists: ["Funding press"] },
  { id: "j8", name: "Grace Kim", outlet: "Bloomberg Law", beat: "Legal industry", latest: "Contract AI moves from pilots to budgets", latestDate: "Dec 3", email: "not looked", photo: "/lp-photos/p-rachel-kim-600.webp", lists: [] },
];

export type Opening = { jid: string; text: string; words: number; usesLatest: boolean; approved: boolean; flag?: string };
export const PITCH = {
  subject: "EU AI Act: what small legal teams should ask vendors now",
  body: "Fernway's Head of Marketing, Sarah Kim, has seen 400 customers face the same new questions from procurement this quarter: how does your AI tool use our contract data, and where is it stored? She can share the five questions teams now ask before any AI vendor renews, with anonymised numbers from Fernway's customers. Happy to send the list or set up 15 minutes this week.",
  openings: [
    { jid: "j1", text: "Your Dec 2 piece on CLM rollouts stalling in year two matched what we see at renewal time.", words: 18, usesLatest: true, approved: true },
    { jid: "j2", text: "Your piece on in-house teams testing AI redlining raised the vendor-data question we hear weekly.", words: 16, usesLatest: true, approved: true },
    { jid: "j4", text: "GCs naming renewals a top-3 risk (your Dec 1 story) is exactly where the AI Act lands next.", words: 18, usesLatest: true, approved: true },
    { jid: "j5", text: "You wrote that the EU AI Act is landing on procurement desks; here's what legal teams send back.", words: 18, usesLatest: true, approved: true },
    { jid: "j3", text: "Legal ops startups are raising fast, and unlike Ironclad, Fernway grew without outside money.", words: 15, usesLatest: true, approved: false, flag: "Names Ironclad: needs your yes" },
    { jid: "j8", text: "I'd love to tell you about Fernway, the contract platform for small legal teams.", words: 14, usesLatest: false, approved: false, flag: "Doesn't mention Grace's latest article" },
  ] as Opening[],
};

export const PITCHES = [
  { id: "pc1", title: "EU AI Act hits procurement", list: "Legal tech press", sent: "Not sent", n: 6, opened: 0, replied: 0, next: "4 approved, 2 to check" },
  { id: "pc2", title: "Brightwell Legal: zero missed renewals", list: "Legal tech press", sent: "Dec 3", n: 6, opened: 4, replied: 1, next: "Follow-up due Dec 9" },
  { id: "pc3", title: "Fernway passes SOC 2 Type II", list: "Funding press", sent: "Nov 24", n: 5, opened: 3, replied: 2, next: "1 mention (TechCrunch)" },
  { id: "pc4", title: "Podcast: renewals without surprises", list: "Podcasts", sent: "Nov 20", n: 3, opened: 2, replied: 1, next: "Booked · Jan 14" },
];

export const PODCASTS = [
  { id: "pd1", show: "Legal Ops Leaders", host: "Nina Alvarez", eps: 142, fit: "High", note: "Weekly · in-house ops leads · 2 guests from CLM vendors this year", email: "found" },
  { id: "pd2", show: "The Contract Room", host: "Marc Dubois", eps: 88, fit: "High", note: "Every 2 weeks · contracts and negotiation", email: "not looked" },
  { id: "pd3", show: "In-House Insights", host: "Alicia Grant", eps: 210, fit: "Medium", note: "Weekly · GCs at mid-size companies", email: "found" },
  { id: "pd4", show: "SaaS Founders Unfiltered", host: "Kyle Mendes", eps: 64, fit: "Medium", note: "Founder stories · bootstrapped companies", email: "none" },
  { id: "pd5", show: "Procurement Talks", host: "Rita Osei", eps: 51, fit: "Low", note: "Mostly large-enterprise buyers", email: "not looked" },
];

export const LISTS = [
  { t: "Best contract management software for small teams (2026)", site: "g2.com/articles", author: "Leah Morgan", missing: true },
  { t: "12 CLM tools legal ops teams actually use", site: "zapier.com/blog", author: "Sam Fowler", missing: true },
  { t: "Top legal tech startups to watch", site: "builtin.com", author: "Dana Cruz", missing: false },
];

export const GUEST = [
  { id: "g1", site: "g2.com/blog", da: 91, editor: "Leah Morgan", status: "Pick a topic", topics: ["How to run a contract renewal review in 20 minutes", "What auditors read in your contracts", "The real cost of switching CLM tools"] },
  { id: "g2", site: "legaltechnews.com", da: 78, editor: "Daniel Reyes", status: "Pitched · Dec 1", topics: [] },
  { id: "g3", site: "contractnerds.com", da: 54, editor: "Sofia Ruiz", status: "Said yes · writing", topics: [] },
  { id: "g4", site: "legalopsblog.com", da: 47, editor: "Chris Hale", status: "Live · link checked Dec 6", topics: [] },
  { id: "g5", site: "procurementpro.com", da: 61, editor: "Not named yet", status: "Found", topics: [] },
];

export const COVERAGE = [
  { t: "Fernway raises a seed round to fix contract renewals", outlet: "TechCrunch", date: "Dec 4", pitch: "Fernway passes SOC 2 Type II · Nov 24 (Ethan Brooks)", kind: "Article" },
  { t: "Five CLM tools for legal teams under 50 people", outlet: "Legaltech News", date: "Nov 18", pitch: "Brightwell Legal story · Nov 10 (Daniel Reyes)", kind: "Article" },
  { t: "Renewals without surprises (episode 131)", outlet: "Legal Ops Leaders podcast", date: "Nov 12", pitch: "Podcast pitch · Oct 28", kind: "Podcast" },
];

const P = ["p-chris-taylor", "p-dan-brooks", "p-david-morales", "p-emily-carter", "p-jennifer-walsh", "p-jordan-kim", "p-lauren-price", "p-lena-ortiz", "p-mark-delaney", "p-michael-grant", "p-rachel-foster", "p-rachel-kim"];
const MORE: [string, string, string, string][] = [
  ["Olivia Grant", "Legal Dive", "In-house legal, regulation", "Legal teams brace for AI vendor audits"],
  ["Lucas Meyer", "VentureBeat", "Enterprise AI", "Contract AI tools move into procurement"],
  ["Sofia Alvarez", "Corporate Counsel", "General counsel", "What GCs want from legal ops in 2027"],
  ["Daniel Park", "The Information", "B2B software", "The CLM market's quiet consolidation"],
  ["Emma Wright", "Legal Dive", "Legal ops", "Renewal season exposes contract gaps"],
  ["Ryan Cole", "SiliconANGLE", "SaaS and security", "SOC 2 goes continuous at startups"],
  ["Isabel Moreno", "Above the Law", "Legal tech", "AI redlining, six months in"],
  ["Owen Bell", "Fast Company", "Work and startups", "The rise of the one-person legal team"],
  ["Chloe Adams", "Supply Chain Dive", "Procurement", "Vendor questionnaires triple under the AI Act"],
  ["Nathan Shaw", "Protocol Legal", "Legal tech funding", "Seed rounds return for legal ops tools"],
  ["Ava Thompson", "Law360", "Corporate legal", "Contract renewals named a top risk"],
  ["Leo Martins", "Artificial Lawyer", "Legal AI", "In-house teams build their own clause libraries"],
  ["Mia Robinson", "ZDNet", "Business software", "Five tools small legal teams actually use"],
  ["Jack Turner", "Inc.", "Startups", "Bootstrapped and growing: legal tech edition"],
  ["Zoe Campbell", "Bloomberg Law", "Contracts", "Auto-renewal clauses draw new scrutiny"],
  ["Owen Hughes", "Legaltech News", "Legal tech", "Why small teams skip enterprise CLM"],
];
export const MORE_JOURNALISTS: Journalist[] = MORE.map(([name, outlet, beat, latest], i) => ({ id: `m${i}`, name, outlet, beat, latest, latestDate: `Nov ${29 - i}`, email: i % 4 === 3 ? "not looked" : "found", photo: `/lp-photos/${P[i % P.length]}-600.webp`, lists: [] }));

/** What the agent is doing (Work panel, Waiting on you, needs-you count): served as `pr.home`. */
export const WORK: MediaWorkRow[] = [
  { id: "n1", group: "needs", title: "Pitch 6 journalists: EU AI Act hits procurement", sub: "4 approved, 2 to check · from sarah@fernway.io", primary: { label: "Review pitches", open: "pitch" } },
  { id: "n2", group: "needs", title: "OK to name Ironclad in a pitch?", sub: "Competitor named in Ethan Brooks's opening (TechCrunch)", primary: { label: "Review pitch", open: "pitch" } },
  { id: "r1", group: "running", title: "Finding emails for Legal tech press", sub: "5 of 8 · $0.01 each, refunded when none is found", progress: [5, 8] },
  { id: "w1", group: "waiting", who: "journalists", title: "Brightwell Legal: zero missed renewals", sub: "Sent Dec 3 to 6 · 1 replied · follow-up due Dec 9", primary: { label: "Open", open: "pitches" } },
  { id: "w2", group: "waiting", who: "the editor", title: "Guest post: legaltechnews.com", sub: "Waiting for the editor since Dec 1", primary: { label: "Open", open: "guest" } },
  { id: "s1", group: "scheduled", title: "Today's story ideas", sub: "Every morning 6:40 AM · $0.01", primary: { label: "Run now", price: "$0.01" } },
  { id: "s2", group: "scheduled", title: "Coverage check", sub: "Mondays 8:00 AM · $0.02", primary: { label: "Run now", price: "$0.02" } },
  { id: "s3", group: "scheduled", title: "Guest-post link check", sub: "Weekly · $0.003 a link" },
  { id: "d1", group: "done", title: "Mention: TechCrunch, Dec 4", sub: "From your Nov 24 pitch to Ethan Brooks" },
  { id: "d2", group: "done", title: "Sent 6 pitches: Brightwell Legal", sub: "Dec 3 from sarah@fernway.io" },
];
