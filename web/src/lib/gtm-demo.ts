// Demo data for the Social agent, the Newsletter agent and Creatives, all for Fernway.
// Only demo mode loads this file in the browser (lib/demo-lazy.ts); the real helpers live in lib/gtm-kit.ts.
import type { Brand, Issue, Person, Post, Product, Viral } from "./gtm";
import type { Watched } from "./gtm-kit";
import { isLive } from "./mode";
import { uid } from "./uid";

export const demoBrand = (site: string): Brand => ({
  site, logoText: "Fernway", colors: ["#1F3A5F", "#F2B134", "#F7F4EE", "#2E7D5B"], fonts: { head: "Inter", body: "Inter" },
  tone: "Plain, practical, a little dry. Short sentences. No legal jargon unless it's explained.",
  values: ["Clear over clever", "Save people time", "Never pretend to be a lawyer"],
  style: "Calm, bright offices; paper and screens; navy and warm yellow; lots of space",
  dos: ["Show real work (contracts, calendars, sign-offs)", "Navy or off-white backgrounds", "One idea per image"],
  donts: ["Gavels, scales of justice, courtrooms", "Stock handshakes", "Red as a main color"],
  images: [1, 2, 3, 4], confirmed: false,
});

/** The demo workspace's names in the LinkedIn, Newsletter and Creatives store: the founder's profile, the company
 * page, the newsletter sender and list, a link the demo writer uses. */
export const GTM_NAMES = { founder: "Ana Ruiz", company: "Fernway", fromName: "Ana at Fernway", fromEmail: "ana@fernway.io", newsletter: "Fernway newsletter", renewalCheck: "fernway.io/blog/renewal-check" };
/** What the demo's LinkedIn read finds as the founder's voice. */
export const demoVoice = (company?: string, buyers?: string) => ({ about: `Ana runs operations at ${company ?? "Fernway"}. Posts about contracts, renewals and running a small team without a legal department.`, audience: buyers ?? "Ops and legal leads at small companies", tone: "Plain, practical, a little dry. Short lines. Numbers up front. No hashtags.", pillars: ["Renewals", "Contract basics", "Templates", "E-signature", "Customer stories"] });

export const demoProducts = (): Product[] => [
  { id: "p1", name: "Contract repository", line: "Every contract in one searchable place", url: "/product/repository", photo: 5 },
  { id: "p2", name: "Renewal reminders", line: "Reminders 90, 60 and 30 days before a contract renews", url: "/product/renewals", photo: 2 },
  { id: "p3", name: "E-signature", line: "Send, sign and store without leaving Fernway", url: "/product/e-signature", photo: 3 },
  { id: "p4", name: "Clause library", line: "40 templates and approved clauses", url: "/product/clauses", photo: 1 },
];

// Viral posts. Live, these come from a weekly search of LinkedIn posts on the customer's topics (a
// "linkedin.search.posts" call per topic, ranked by reactions per 1k followers).
const V = (id: string, author: string, role: string, followers: number, days: number, reactions: number, comments: number, reposts: number, kind: Post["kind"], tags: string[], text: string, why: string): Viral =>
  ({ id, author, role, followers, days, ago: days < 7 ? `${days}d` : `${Math.round(days / 7)}w`, reactions, comments, reposts, kind, tags, text, why, url: `https://www.linkedin.com/feed/update/urn:li:activity:${7390000000000000000 + id.charCodeAt(1) * 7919}` });
export const demoViral = (): Viral[] => [
  V("v1", "Maya Lindqvist", "Head of Legal Ops", 48000, 2, 4210, 388, 152, "text", ["Renewals", "Legal ops"],
    "We found 212 contracts that auto-renewed last year.\n\nNobody decided to renew them. Nobody decided not to.\n\nThat's the real cost of contracts living in inboxes: decisions that never get made.\n\nWhat we changed:\n→ one folder, one owner per contract\n→ a reminder 90 days out\n→ a 10-minute review every Monday\n\nSaved: $340k in year one.",
    "A hard number in line 1, then a list people can copy"),
  V("v2", "Daniel Okafor", "COO at a 60-person SaaS", 21000, 4, 2875, 241, 90, "image", ["Operations"],
    "Our ops 'stack' before: 14 spreadsheets.\nAfter: 3 tools and a rule.\n\nThe rule: if it renews, it has an owner and a date.\n\nThat's it. That's the post.",
    "Before/after in 2 lines; short enough to skip 'see more'"),
  V("v3", "Paige Rollins", "Founder", 92000, 8, 6340, 512, 301, "carousel", ["Contract basics", "Founders"],
    "7 clauses I check before signing any vendor contract (save this):",
    "A saveable checklist; saves are what LinkedIn rewards"),
  V("v4", "Tom Becker", "General Counsel", 15000, 3, 1904, 176, 44, "text", ["Contract basics", "Legal"],
    "Unpopular opinion: most small companies don't need a lawyer for most contracts.\n\nThey need:\n1. a template they trust\n2. someone who reads the renewal clause\n3. a calendar reminder\n\nCall the lawyer for the 10% that matter.",
    "Contrarian first line that's still useful"),
  V("v5", "Sara Klein", "Head of Finance", 30000, 5, 2210, 198, 61, "poll", ["Renewals", "SaaS spend"],
    "How do you find out a SaaS contract renewed?\n\n◯ A reminder I set\n◯ The invoice\n◯ The bank statement\n◯ We don't",
    "A poll where most people pick the embarrassing answer"),
  V("v6", "Leo Varga", "Ops at a 40-person agency", 6200, 6, 1480, 133, 27, "text", ["E-signature", "Operations"],
    "We timed it. From 'looks good to me' to a signed contract: 4.2 days.\n\nThe signing took 3 minutes. The rest was waiting for someone to find the PDF.",
    "Small account, big ratio: one measured number people recognize"),
  V("v7", "Hannah Cole", "Procurement lead", 11000, 12, 1960, 220, 58, "carousel", ["Templates", "Contract basics"],
    "Our 5 contract templates, and the one line we changed in each after a bad year.",
    "Concrete, reusable files; the 'one line we changed' adds a story"),
  V("v8", "Marcus Hale", "CEO, 25 people", 9400, 20, 1210, 96, 31, "image", ["Customer stories", "Founders"],
    "A customer emailed: 'we almost missed a $90k renewal, your reminder caught it.'\n\nI printed it. It's on the wall now.",
    "A real customer quote and a human detail"),
  V("v9", "Ines Moreau", "Legal counsel", 26000, 45, 2980, 301, 77, "text", ["E-signature", "Legal"],
    "E-signature isn't the hard part.\n\nKnowing which version got signed is.",
    "Two lines, one tension, lots of 'so true' comments"),
  V("v10", "Rick Patton", "RevOps lead", 13000, 70, 1650, 142, 40, "poll", ["Templates"],
    "Where do your contract templates live?\n\n◯ A shared drive\n◯ Someone's inbox\n◯ A CLM tool\n◯ 'Ask Sarah'",
    "The funny last option drives the comments"),
];

/** The demo's buyer topics, added to the Viral posts topics (lib/gtm-kit.ts suggestTopics). */
export const BUYER_TOPICS = ["Operations", "Legal ops", "SaaS spend", "Founders"];

// Engage › Replies: comments on the customer's own posts, each with a reply their Claude suggests.
export const COMMENTS = isLive() ? [] : [
  { id: "c1", who: "Jordan Pike", role: "Ops lead at Kestrel", post: "The 4 days between 'looks good' and signed", text: "We lose a week on this every quarter. Does it work with DocuSign templates?", reply: "It does: you can upload your existing templates and send them from Fernway. Happy to show you, Jordan." },
  { id: "c2", who: "Lena Hart", role: "Finance manager", post: "19 of 50 find out from the invoice", text: "Guilty. It's the bank statement for us.", reply: "You're in good company, Lena. A 90-day reminder fixes most of it." },
  { id: "c3", who: "Sam Ortiz", role: "Founder", post: "6 clauses small teams miss", text: "Number 4 bit us last year. Wish I'd seen this earlier.", reply: "Ouch. Glad it's useful now, Sam. The full checklist is in the first comment." },
];

// Engage › Profiles to watch (the Watched type is in lib/gtm-kit.ts).
export const SUGGESTED_PROFILES: Watched[] = isLive() ? [] : [
  { id: "w1", name: "Maya Lindqvist", role: "Head of Legal Ops · 48k followers", url: "https://www.linkedin.com/in/maya-lindqvist" },
  { id: "w2", name: "Daniel Okafor", role: "COO at a 60-person SaaS · 21k", url: "https://www.linkedin.com/in/daniel-okafor" },
  { id: "w3", name: "Paige Rollins", role: "Founder · 92k", url: "https://www.linkedin.com/in/paige-rollins" },
  { id: "w4", name: "Tom Becker", role: "General Counsel · 15k", url: "https://www.linkedin.com/in/tom-becker" },
  { id: "w5", name: "Sara Klein", role: "Head of Finance · 30k", url: "https://www.linkedin.com/in/sara-klein" },
  { id: "w6", name: "Hannah Cole", role: "Procurement lead · 11k", url: "https://www.linkedin.com/in/hannah-cole" },
  { id: "w7", name: "Ines Moreau", role: "Legal counsel · 26k", url: "https://www.linkedin.com/in/ines-moreau" },
  { id: "w8", name: "Rick Patton", role: "RevOps lead · 13k", url: "https://www.linkedin.com/in/rick-patton" },
];
const WATCH_BANK = [
  ["Renewal season is here. My rule: anything over $10k gets a human review 60 days out, no exceptions.", "60 days is the sweet spot. We added a reminder at 90 too, so the review is never a scramble."],
  ["Hot take: the best contract tool is the one your sales team actually opens.", "Agreed. Adoption beats features. The tools that win are the ones that live where the team already works."],
  ["We cut contract turnaround from 9 days to 2. The trick wasn't software, it was one owner per deal.", "One owner per deal is underrated. Curious: did the owner also own the renewal date?"],
  ["Asked 30 founders what their worst contract mistake was. Top answer: not reading the auto-renew clause.", "Same answer we hear every week. A calendar reminder 90 days out would have saved most of them."],
  ["Our finance team found 11 tools nobody used. All on auto-renew. Total: $48k a year.", "The auto-renew part is the real story. Who owned the cancel date for those 11?"],
  ["Procurement tip: ask for the renewal terms before you ask for the discount.", "This is the order more teams should use. The discount means little if the price jumps at renewal."],
  ["E-signature took our close time from 6 days to 1. The bottleneck was never the signature, it was finding the latest version.", "Version control is the quiet killer. Did you settle on one place for the final copy?"],
  ["Legal ops in a 50-person company is mostly one spreadsheet and a lot of hope. Change my mind.", "The spreadsheet is fine until someone leaves. The hope part is what needs a system."],
];
const hash = (s: string) => [...s].reduce((n, c) => n + c.charCodeAt(0), 0);
/** The newest posts from a watched profile since the last check (demo: 0–2 per profile, stable per profile). */
export function watchPosts(w: Watched): { id: string; profileId: string; ago: string; text: string; draft: string; url: string }[] {
  if (isLive()) return [];  // live: new posts come from the daily check, not made up here
  const k = /^w\d+$/.test(w.id) ? Number(w.id.slice(1)) : hash(w.name); const n = k % 3 === 0 ? 2 : 1; const out = [];
  for (let i = 0; i < n; i++) { const [text, draft] = WATCH_BANK[(k * 3 + i * 5) % WATCH_BANK.length]!; out.push({ id: `${w.id}-${i}`, profileId: w.id, ago: `${i * 9 + 3}h`, text, draft, url: `https://www.linkedin.com/feed/update/urn:li:activity:${7391000000000000000 + hash(w.name) * 31 + i}` }); }
  return out;
}

/** What the customer's Claude writes for a post, from an idea (demo text in Fernway's voice). */
export function demoPostText(angle: string, kind: Post["kind"]): string {
  const bank: Record<string, string> = {
    renewals: "Last quarter one of our customers found 31 contracts that renewed without anyone deciding.\n\nNot because people were careless. Because the renewal date lived in a PDF nobody opened.\n\nThe fix was boring:\n→ every contract in one place\n→ an owner for each one\n→ a reminder 90, 60 and 30 days before it renews\n\nBoring works.",
    checklist: "5 things to check before you sign a vendor contract:\n\n1. When does it renew, and how much notice do you need to give?\n2. Can the price go up at renewal? By how much?\n3. Who owns the data when you leave?\n4. What happens if they miss the SLA?\n5. Who on your side owns this contract?\n\nSave this for the next one.",
    templates: "We looked at the contracts small teams send most.\n\n80% were one of 6 types: NDA, MSA, order form, SOW, DPA, contractor agreement.\n\nIf you have a template you trust for those six, you've covered most of your week.\n\nOur clause library has all six, written in plain English.",
    signature: "The slowest part of most contracts isn't the negotiation.\n\nIt's the 4 days between 'looks good' and the signature.\n\nPrinting. Scanning. 'Which version is final?'\n\nSend it, sign it, store it in one place. That's 4 days back.",
    story: "A customer told us: 'We didn't need a lawyer. We needed to know what we'd already signed.'\n\nThey had 400 contracts across email, Drive and a filing cabinet.\n\nTwo weeks later: one place, every renewal date known, nothing auto-renewing by surprise.\n\nNot magic. Just one place.",
  };
  const t = bank[angle] ?? bank.renewals!;
  return kind === "poll" ? "How does your team find out a contract renewed?\n\n◯ A reminder we set\n◯ The invoice\n◯ The bank statement\n◯ We don't" : t;
}

export const IDEAS: { angle: string; title: string; from: string; kind: Post["kind"]; pillar: string }[] = [
  { angle: "renewals", title: "The contracts that renewed without anyone deciding", from: "Viral: Maya Lindqvist's post (4.2k reactions)", kind: "image", pillar: "Renewals" },
  { angle: "checklist", title: "5 things to check before you sign a vendor contract", from: "Your page: vendor contract checklist", kind: "carousel", pillar: "Contract basics" },
  { angle: "templates", title: "The 6 contracts small teams send most", from: "Proof: clause library usage", kind: "text", pillar: "Templates" },
  { angle: "signature", title: "The 4 days between 'looks good' and signed", from: "Your top post last month", kind: "image", pillar: "E-signature" },
  { angle: "story", title: "'We needed to know what we'd already signed'", from: "Proof: customer story", kind: "text", pillar: "Customer stories" },
  { angle: "poll", title: "How do you find out a contract renewed?", from: "Viral: Sara Klein's poll", kind: "poll", pillar: "Renewals" },
];

/** Words for a creative (the customer's Claude writes these too). */
export const demoCopy = (product?: Product, angle?: string): { headline: string; sub: string; cta: string } => {
  if (angle === "renewals" || product?.id === "p2") return { headline: "No more surprise renewals", sub: "Fernway reminds you 90, 60 and 30 days before any contract renews.", cta: "See how it works" };
  if (angle === "signature" || product?.id === "p3") return { headline: "Signed in minutes, not days", sub: "Send, sign and store every contract in one place.", cta: "Try e-signature" };
  if (angle === "checklist" || product?.id === "p4") return { headline: "40 templates your team can trust", sub: "Approved clauses in plain English. No legal jargon.", cta: "Browse templates" };
  return { headline: "Every contract, one place", sub: "Search any clause, any date, any vendor in seconds.", cta: "Get a demo" };
};

export const IDEA_CARDS = isLive() ? [] : [
  { id: "k1", title: "No more surprise renewals", why: "Renewals is your most-clicked page and Maya's renewal post went viral this week", productId: "p2" },
  { id: "k2", title: "Signed in minutes", why: "E-signature pages convert 2× better than the rest of your site", productId: "p3" },
  { id: "k3", title: "Templates you can trust", why: "'contract templates' is your biggest search opportunity in Search", productId: "p4" },
];

export const demoAnalytics = (): { followers: number[]; impressions: number[]; profileViews: number[] } => isLive() ? { followers: [], impressions: [], profileViews: [] } : ({
  followers: [1180, 1204, 1236, 1251, 1290, 1322, 1360, 1395, 1441, 1478, 1520, 1563],
  impressions: [8200, 9100, 7600, 11800, 12500, 10400, 14200, 13900, 16100, 15400, 18800, 21300],
  profileViews: [210, 236, 198, 260, 301, 288, 312, 344, 330, 371, 402, 455],
});

/** The people who post for Fernway. "profile" is the founder, whose days are the posting slots; teammates each
 * have their own days. Two aren't connected yet. */
export const demoTeam = (): Person[] => [
  { id: "profile", name: "Ana Ruiz", role: "Head of Operations", connected: false, days: [], time: "08:30", voice: "Plain, practical, a little dry", since: "2026-08-17" },
  { id: "marco", name: "Marco Bell", role: "CEO", connected: true, days: [2], time: "09:00", voice: "Big-picture, short stories from customers", since: "2026-08-17" },
  { id: "priya", name: "Paige Shaw", role: "Customer success lead", connected: true, days: [4], time: "12:00", voice: "Warm, specific, uses customer quotes", since: "2026-08-24" },
  { id: "jess", name: "Jess Park", role: "Head of Product", connected: true, days: [3], time: "11:00", voice: "Shows the work: screenshots, changelogs", since: "2026-09-07" },
  { id: "tom", name: "Tom Lee", role: "Sales lead", connected: false, invited: true, days: [1], time: "08:00", voice: "Direct, numbers first" },
  { id: "omar", name: "Omar Haddad", role: "Legal counsel", connected: false, days: [], time: "10:00", voice: "Careful, explains clauses in plain words" },
];

export const pastPosts = (): Post[] => [
  { id: "pp1", text: "The slowest part of most contracts isn't the negotiation. It's the 4 days between 'looks good' and the signature.", kind: "image", account: "profile", state: "posted", angle: "signature", title: "The 4 days between 'looks good' and signed", from: "", pillar: "E-signature", flags: [], log: [], postedAt: "2026-10-14", stats: { impressions: 9840, reactions: 212, comments: 31, reposts: 9, clicks: 140 } },
  { id: "pp2", text: "We asked 50 ops leads how they track renewals. 19 said 'the invoice'.", kind: "text", account: "profile", state: "posted", angle: "renewals", title: "19 of 50 find out from the invoice", from: "", pillar: "Renewals", flags: [], log: [], postedAt: "2026-10-07", stats: { impressions: 7320, reactions: 164, comments: 42, reposts: 5, clicks: 61 } },
  { id: "pp3", text: "New: approval workflows. A contract now goes to the right person, in the right order, without a single 'can you look at this?' email.", kind: "image", account: "page", state: "posted", angle: "templates", title: "New: approval workflows", from: "", pillar: "Product news", flags: [], log: [], postedAt: "2026-10-09", stats: { impressions: 3110, reactions: 58, comments: 6, reposts: 4, clicks: 88 } },
  { id: "pp4", text: "6 clauses we see small teams miss most often (thread).", kind: "carousel", account: "profile", state: "posted", angle: "checklist", title: "6 clauses small teams miss", from: "", pillar: "Contract basics", flags: [], log: [], postedAt: "2026-09-30", stats: { impressions: 12650, reactions: 301, comments: 47, reposts: 22, clicks: 96 } },
];

// ---- newsletter ------------------------------------------------------------------------------------------------
export const pastIssues = (): Issue[] => [
  sentIssue("i1", 7, "Stop paying for contracts you forgot", "The 3-minute renewal check we do every Monday", "2026-10-15", { delivered: 2384, opens: 1012, clicks: 211, unsubs: 4 }),
  sentIssue("i2", 6, "The 6 contracts you send most", "And a template for each", "2026-10-01", { delivered: 2341, opens: 958, clicks: 174, unsubs: 6 }),
  sentIssue("i3", 5, "What a renewal clause actually says", "Read this before your next vendor renews", "2026-09-17", { delivered: 2290, opens: 1003, clicks: 233, unsubs: 3 }),
];
function sentIssue(id: string, no: number, subject: string, preview: string, sendAt: string, st: { delivered: number; opens: number; clicks: number; unsubs: number }): Issue {
  return { id, no, subject, preview, subjectOptions: [], to: { segment: "All subscribers", count: st.delivered }, from: { name: "Ana at Fernway", email: "ana@fernway.io" }, sendAt, state: "sent", plan: { lead: subject, items: [], cta: "Book a demo" }, blocks: [], flags: [], log: [],
    stats: { ...st, links: [{ url: "fernway.io/blog/renewal-check", clicks: Math.round(st.clicks * 0.46) }, { url: "fernway.io/templates", clicks: Math.round(st.clicks * 0.31) }, { url: "fernway.io/demo", clicks: Math.round(st.clicks * 0.23) }], first24: [0.42, 0.18, 0.09, 0.06, 0.05, 0.04, 0.03, 0.03] } };
}

export const NL_IDEAS = isLive() ? [] : [
  { id: "n1", text: "Lead: 'The renewal check that takes 3 minutes' (your new page, ranking #6)", from: "Search" },
  { id: "n2", text: "'5 things to check before you sign' (your best LinkedIn post this month)", from: "LinkedIn" },
  { id: "n3", text: "Customer story: 400 contracts in one place in two weeks", from: "Case studies" },
  { id: "n4", text: "Product: approval workflows are live", from: "You" },
  { id: "n5", text: "Template of the month: the mutual NDA", from: "Search" },
];

export const nlBlocks = (lead: string, items: string[], cta: string, creativeId?: string): Issue["blocks"] => [
  { id: uid(), kind: "image", text: "Header", creativeId },
  { id: uid(), kind: "heading", text: lead.replace(/^Lead: /, "").replace(/ \(.*\)$/, "").replace(/'/g, "") },
  { id: uid(), kind: "text", text: "Most teams find out a contract renewed when the invoice arrives. By then the notice period is gone and the price went up 7%.\n\nHere's the 3-minute check we do every Monday: open the list of contracts renewing in the next 90 days, check each one has an owner, and decide: renew, renegotiate or cancel. That's it. The hard part is having one list." },
  { id: uid(), kind: "button", text: "Read the full check", href: "fernway.io/blog/renewal-check" },
  { id: uid(), kind: "divider", text: "" },
  ...items.map((t) => ({ id: uid(), kind: "text" as const, text: `**${t.replace(/ \(.*\)$/, "").replace(/'/g, "")}**\n${t.includes("Customer") ? "Two weeks, 400 contracts, every renewal date known. How one ops lead did it without a lawyer." : t.includes("Product") ? "Contracts now go to the right person, in the right order. No more 'can you look at this?' emails." : "The short version, in plain English, with a template you can copy."}` })),
  { id: uid(), kind: "button", text: cta, href: "fernway.io/demo" },
];

export const SUBJECTS = [
  { subject: "The 3-minute renewal check", preview: "Do it every Monday. Never get surprised again." },
  { subject: "Your contracts renewed. Did you decide?", preview: "A 3-minute habit that saves real money" },
  { subject: "Stop finding out from the invoice", preview: "The renewal check, plus 5 things to check before you sign" },
];

export const growth = () => [
  { month: "May", subs: 1810, unsubs: 9 }, { month: "Jun", subs: 1902, unsubs: 11 }, { month: "Jul", subs: 1988, unsubs: 8 },
  { month: "Aug", subs: 2105, unsubs: 14 }, { month: "Sep", subs: 2290, unsubs: 12 }, { month: "Oct", subs: 2391, unsubs: 13 },
];
