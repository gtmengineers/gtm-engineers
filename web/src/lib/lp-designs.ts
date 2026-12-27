// Full-page designs: complete pages per New page gallery type, each a set of sections with layouts, modeled on a
// template from reference/lp-template-study/ or public/lp-examples/ (named in `model`). Each design carries its own
// palette and type on the hero's `theme` (lib/lp-themes.ts) plus its look, product picture or photo, so no two read
// alike at thumbnail size. "Use my brand colors" keeps the design and takes the customer's color (`colors: brand`).
// Each design has a neutral B2B `topic` (lib/lp-samples.ts) for its sample words (made-up US companies and people).
// The customer's own words from the seed (name, offer, buyer, proof, customers) replace the sample wherever the design
// has a slot; proof blocks fill from the proof library per version. Keys never change: pages already made keep their
// sections. Pure; server and browser.
import type { Kind, PartRule, Section, Seed } from "./lp";
import { FIELDS, partId, sid } from "./lp";
import { layoutsFor } from "./lp-layouts";
import { firmsFor, shotFor, topicOf, type Topic } from "./lp-samples";

type S0 = Omit<Section, "id">;
export type Design = { key: string; type: string; name: string; hint: string; model: string; topic: string; build: (s: Seed, t: Topic) => { sections: S0[]; parts?: Record<string, PartRule> } };
const S = (kind: Section["kind"], layout: string, f: Record<string, string>): S0 => ({ kind, f, ...(layout !== "default" ? { layout } : {}) });

// ---- shared sample blocks (words per topic: lib/lp-samples.ts) ----------------------------------------------------------------
const LOGOS = (s: Seed, t: Topic) => (s.customers?.length ? s.customers.slice(0, 8) : firmsFor(t)).join("\n");
const P = (name: string) => `/lp-photos/${name}.webp`;
/** The hero's product picture (lib/lp-looks.ts), in the design's topic. */
const shot = (t: Topic, mock: string, title?: string) => shotFor(t, mock, title);
const nav = (s: Seed, layout = "pills", button = "Book a demo") => S("nav", layout, { links: "Product | #how\nCustomers | #story\nPricing | #pricing\nFAQ | #faq", button, link: "#form", notice: `New: the 2026 ${s.offer.toLowerCase()} benchmark is out` });
const footer = (s: Seed, layout = "columns") => S("footer", layout, { tagline: `${s.you} helps ${s.buyer || "teams"} get more done with less busywork.`,
  links: "Product | Overview | #top\nProduct | Pricing | #pricing\nProduct | Integrations | #how\nCompany | About | /about\nCompany | Careers | /careers\nCompany | Contact | /contact\nResources | Customer stories | #story\nResources | Help center | /help",
  legal: `© 2026 ${s.you}, Inc. All rights reserved.`, legal_links: "Privacy | /privacy\nTerms | /terms", social: "https://www.linkedin.com/company/example\nhttps://x.com/example", title: "Ready when you are.", button: "Book a demo", link: "#form" });
/** Quotes `a`..`b` of the topic's six. */
const qs = (t: Topic, a = 0, b = 6) => t.quotes.split("\n").slice(a, b).join("\n");
/** One quote of the topic's six as { quote, who }. */
const q1 = (t: Topic, i: number) => { const [quote = "", who = ""] = (t.quotes.split("\n")[i] ?? "").split(" | "); return { quote, who }; };
/** Benefits, each with sub-points (Title | text | picture | point; point). Layouts show what fits. */
const benefits = (t: Topic, n = 4) => t.benefits.slice(0, n).join("\n");
const faq = `How long does it take to start? | Most teams are live in a week. We set it up with you.\nDoes it work with our tools? | Yes. It connects to the tools you already use, with two-way sync.\nHow is pricing set? | Per team, billed yearly. Book a demo for a quote.\nIs our data secure? | SOC 2 Type II, SSO and encryption at rest come standard.`;
const plans = "Starter | $49 | per user / month | Up to 10 users; Core reports; Email support | Start free\nGrowth | $99 | per user / month | Unlimited users; Automations and alerts; Two-way sync with your CRM; Priority support | Book a demo | featured\nEnterprise | Custom | billed yearly | SSO and SCIM; Dedicated success manager; Custom terms and SLAs | Talk to sales";
/** The sample customer story; the customer's own proof wins when they have one. */
const caseF = (s: Seed, t: Topic) => { const c = t.story; return { label: "Customer story", title: s.proofTitle || `${c.title} ${c.accent}`, body: s.proofBody || c.body,
  quote: c.quote, who: c.who, stats: c.stats, before: c.before, after: c.after, cases: c.cases }; };
const casesWithPhotos = (t: Topic) => t.story.cases.split("\n").map((x, i) => `${x} | ${P(["s-factory-floor", "s-lobby", "s-office-loft"][i]!)}`).join("\n");
const speakers = (t: Topic, n = 3) => t.people.split("\n").slice(0, n).join("\n");
const demoForm = { form_title: "Book your demo", fields: "Work email\nFirst name\nCompany\nTeam size (1–50 / 51–500 / 500+)", button: "Book my demo" };
const claude = (instruction: string, max = 90): PartRule => ({ how: "claude", instruction, max });
/** The hero with the design's palette (lib/lp-themes.ts) and page look. Dark palettes go with the dark look. */
const hero = (layout: string, theme: string, look: string, f: Record<string, string>) => S("hero", layout, { theme, ...(look ? { look } : {}), ...f });
const shortFaq = (t: string) => S("faq", "list", { title: "Questions", items: t });
const agenda = "9:00 am | Doors open, coffee\n10:00 am | Keynote: the 2026 numbers\n11:30 am | Teardowns from real teams\n2:00 pm | Workshops by role\n5:30 pm | Drinks on the roof";

/** Gallery filter for designs: the page types, with what each is for. */
export const DESIGN_TYPES: { key: string; label: string }[] = [
  { key: "demo", label: "Demo request" }, { key: "webinar", label: "Webinar" }, { key: "report", label: "Ebook" }, { key: "event", label: "Event" },
  { key: "switch", label: "Comparison" }, { key: "pricing", label: "Pricing" }, { key: "one", label: "1:1 account" }, { key: "campaign", label: "Campaign" },
  { key: "trial", label: "Free trial" }, { key: "story", label: "Customer story" }, { key: "roi", label: "Business case" }, { key: "try", label: "Try it now" },
];
export const designTypeLabel = (k: string) => DESIGN_TYPES.find((t) => t.key === k)?.label ?? k;

export const DESIGNS: Design[] = [
  // ---- Demo request ----
  { key: "demo-dark", type: "demo", name: "Night shift", hint: "Dark, product shot", model: "leadpages-sales-page-service", topic: "devtools",
    build: (s, t) => ({ sections: [nav(s, "notice"),
      hero("dark", "night", "dark", { eyebrow: "Done-for-you setup", headline: `${s.offer} that pays`, accent: "for itself", sub: `Teams on ${s.you} ship three times as often and spend their nights off call.`, button: "Book a demo", link: "#form", button2: "See pricing", link2: "#pricing", note: "No credit card · Live in a week", ...shot(t, "pipeline") }),
      S("numbers", "accent", { title: "", items: t.stats }),
      S("benefits", "bento", { title: "Everything in one place", sub: "Built for the way your team already works.", items: benefits(t, 5) }),
      S("quote", "split", q1(t, 0)),
      S("pricing", "dark", { title: "Pick your plan", sub: "Every plan starts with a free trial.", plans, note: "Prices in USD." }),
      S("form", "band", { title: "Book your demo", fields: "Work email\nCompany\nTeam size", button: "Book my demo", note: "We reply within one business day." }), footer(s, "cta")] }) },
  { key: "demo-form", type: "demo", name: "Sandstone", hint: "Form on the right", model: "leadpages-lead-gen-free-consultation", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("form", "sand", "warm", { eyebrow: `For ${s.buyer || "growing teams"}`, headline: `${s.offer} that runs itself,`, accent: "in 20 minutes", sub: `See how ${s.you} takes the busywork off your team, on your own data.`, points: "A walkthrough on your own data\nPricing for your team size\nA plan to go live in 30 days", note: "We reply within one business day.", ...demoForm }),
      S("logos", "marquee", { title: "Trusted by 2,000+ teams at", names: LOGOS(s, t) }),
      S("benefits", "icons", { title: `What changes with ${s.you}`, sub: "Six things customers tell us in the first month.", items: benefits(t, 6) }),
      S("case", "stats", { ...caseF(s, t), bg: "soft" }),
      S("quote", "cards", { title: "Teams that made the switch", items: qs(t) }),
      S("faq", "side", { title: "Common questions", items: faq }), footer(s, "simple")] }) },
  { key: "demo-center", type: "demo", name: "Lilac", hint: "Centered, product", model: "framer-alytics", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s),
      hero("center", "lilac", "soft", { eyebrow: "Trusted by 2,000+ teams", headline: `${s.offer},`, accent: "without the busywork", sub: `${s.you} puts your numbers, owners and alerts in one place, so nothing slips.`, button: "Book a demo", link: "#form", button2: "See how it works", link2: "#how", note: "20 minutes · No slides", ...shot(t, "analytics") }),
      S("logos", "marquee", { title: "Trusted by teams at", names: LOGOS(s, t) }),
      S("benefits", "visual", { title: "Make every team work smarter", sub: "Everything in one place, each with a view built for the job.", items: benefits(t, 6) }),
      S("steps", "line", { title: "Live in three steps", items: "Connect | Bring your data in with a click\nReview | See what needs a look today\nAct | Fix it before it costs you", bg: "tint" }),
      S("case", "stats", caseF(s, t)),
      S("takeaways", "default", { title: "In 20 minutes you’ll see", items: "Your own numbers, in one place\nHow alerts reach the right owner\nWhat it takes to get started" }),
      S("form", "beside", { title: "Book your demo", fields: "Work email\nCompany\nTeam size", button: "Book my demo", note: "We reply within one business day." }), footer(s)] }) },
  { key: "demo-meadow", type: "demo", name: "Meadow", hint: "Split, product shot", model: "ads/demo/mixpanel", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "links"),
      hero("split", "meadow", "", { eyebrow: `For ${s.buyer || "marketing teams"}`, headline: "See every campaign", accent: "in one view", sub: `${s.you} ties every campaign to pipeline, so your team stops guessing and starts scaling what works.`, button: "Get a demo", link: "#form", button2: "See how it works", link2: "#how", note: "20 minutes · On your own data", ...shot(t, "analytics") }),
      S("logos", "strip", { title: "Trusted by 2,000+ teams", names: LOGOS(s, t) }),
      S("benefits", "checklist", { title: "Why teams pick it", sub: "The four things customers mention first.", items: benefits(t), bg: "soft" }),
      S("numbers", "cards", { title: "In the first quarter", items: t.stats }),
      S("quote", "big", q1(t, 1)),
      S("form", "beside", { title: "Get your demo", fields: "Work email\nCompany\nTeam size", button: "Get my demo", note: "We reply within one business day." }), footer(s)] }) },
  { key: "demo-blush", type: "demo", name: "Blush", hint: "Big type, logos", model: "framer-atoks", topic: "hr",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("logos", "blush", "", { eyebrow: "For busy hiring teams", headline: "Hire in half the time.", accent: "Keep the hours.", sub: `${s.you} takes the scheduling, follow-ups and paperwork off your plate.`, button: "Book a demo", link: "#form", button2: "See how", link2: "#how", logos: LOGOS(s, t) }),
      S("video", "split", { title: "See it in 90 seconds", sub: "A quick look at the parts your team will use every day.", length: "1:32", image: P("s-team-huddle") }),
      S("benefits", "icons", { title: "What you get", sub: "", items: benefits(t, 3), bg: "soft" }),
      S("quote", "wall", { title: "Teams say", items: qs(t) }),
      S("form", "band", { title: "Book your demo", fields: "Work email\nCompany", button: "Book my demo", note: "We reply within one business day." }), footer(s, "simple")] }) },
  { key: "demo-quote", type: "demo", name: "Sage", hint: "Quote, portrait", model: "exa/story/sundayapp-story", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("picture", "sage", "paper", { eyebrow: "★★★★★  Customer story", headline: "“We answer customers in minutes,", accent: "not days.”", sub: `Sarah Chen, VP Support at ${t.story.co}, on the first quarter with ${s.you}.`, button: "See their setup", link: "#story", button2: "Book a demo", link2: "#form", image: P("p-sarah-chen"), kpis: "4 min | First reply\n96% | Customer satisfaction" }),
      S("logos", "quote", { title: `Teams like ${t.story.co}`, names: LOGOS(s, t), ...q1(t, 2) }),
      S("case", "beforeafter", caseF(s, t)),
      S("benefits", "rows", { title: "What they use every day", sub: "", items: t.benefits.slice(0, 2).map((x, i) => { const c = x.split(" | "); return [c[0], c[1], P(["s-office-loft", "s-team-table"][i]!), c[3]?.split("; ")[0]].join(" | "); }).join("\n"), bg: "soft" }),
      S("form", "beside", { title: "Book a demo", fields: "Work email\nCompany", button: "Book my demo", note: "We reply within one business day." }), footer(s, "simple")] }) },
  { key: "demo-signal", type: "demo", name: "Signal", hint: "Form, bold", model: "ads/campaign/drata", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("form", "signal", "", { eyebrow: "Book a 20-minute demo", headline: "Close your books", accent: "in three days", sub: `Finance teams on ${s.you} close faster, with every number traced.`, points: "Your numbers, not a sample\nA plan for your team size\nPricing on the call", form_title: "Get your demo", fields: "Work email\nFirst name\nCompany", button: "Book my demo", note: "No slides. No pressure." }),
      S("numbers", "split", { title: "Teams that switched", items: t.stats }),
      S("benefits", "bento", { title: "Built for finance", sub: "", items: benefits(t, 5) }),
      S("quote", "cards", { title: "In their words", items: qs(t, 0, 3), bg: "soft" }),
      S("faq", "grid", { title: "Questions", items: faq }), footer(s, "simple")] }) },

  // ---- Webinar ----
  { key: "webinar-video", type: "webinar", name: "Ember", hint: "Video first, dark", model: "leadpages-webinar-masterclass", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple", "Save my seat"),
      hero("video", "ember", "dark", { eyebrow: "Live · Thursday, Dec 4 · 1 pm ET", headline: `The 2026 ${s.offer.toLowerCase()} playbook,`, accent: "live", sub: "45 minutes with the teams who doubled their pipeline this year. Bring questions.", button: "Save my seat", link: "#form", note: "Free · Recording sent to everyone who registers", image: P("s-stage") }),
      S("speakers", "photos", { title: "Meet your speakers", when: "Thursday, Dec 4 · 1 pm ET", items: speakers(t) }),
      S("takeaways", "default", { title: "You’ll learn", items: t.learn }),
      S("form", "band", { title: "Save your seat", fields: "Work email\nFirst name\nCompany", button: "Save my seat", note: "We’ll send a calendar invite." }),
      S("logos", "marquee", { title: "Who came last time", names: LOGOS(s, t) }), footer(s, "simple")] }) },
  { key: "webinar-form", type: "webinar", name: "Lagoon", hint: "Form on the right", model: "unbounce-talent-webinar-registration-page", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple", "Register"),
      hero("form", "teal", "", { eyebrow: "Free live webinar · Dec 4 · 1 pm ET", headline: "How top teams run", accent: s.offer.toLowerCase(), sub: "45 minutes. Real examples. A plan you can copy on Monday.", points: "The 2026 benchmark numbers\nA live teardown of a real setup\nQ&A with the speakers", form_title: "Register now", fields: "Work email\nFirst name\nCompany", button: "Save my seat", note: "Can’t make it? Register and we’ll send the recording." }),
      S("speakers", "photos", { title: "Your hosts", when: "Thursday, Dec 4 · 1 pm ET", items: speakers(t, 2) }),
      S("steps", "timeline", { title: "Agenda", items: `1:00 pm | Welcome and the 2026 numbers\n1:10 pm | Teardown: how ${t.story.co} set it up\n1:30 pm | What to automate first\n1:40 pm | Your questions`, bg: "soft" }),
      S("quote", "cards", { title: "What people said last time", items: qs(t, 3, 6) }),
      S("logos", "grid", { title: "Teams who joined our last session", names: LOGOS(s, t) }), footer(s, "simple")] }) },
  { key: "webinar-fern", type: "webinar", name: "Fern", hint: "Split, host photo", model: "leadpages-webinar-masterclass", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "simple", "Join live"),
      hero("picture", "forest", "dark", { eyebrow: "Live session · Wed, Dec 10 · 12 pm ET", headline: "Forecasts your CFO", accent: "actually trusts", sub: `A 40-minute working session with Marcus Reed, CFO at ${t.story.co}. Real numbers, real templates.`, button: "Join live", link: "#form", button2: "Get the recording", link2: "#form", image: P("p-marcus-reed"), kpis: "40 min | Working session\n1,800 | Registered" }),
      S("takeaways", "default", { title: "You’ll leave with", items: `A forecast template your board will read\nThe three numbers to check every Monday\nHow ${t.story.co} cut its close by a week` }),
      S("form", "beside", { title: "Save your seat", fields: "Work email\nFirst name\nCompany", button: "Join live", note: "Free. We’ll send the recording too." }),
      S("quote", "big", { quote: "The most useful 40 minutes of my quarter.", who: "Rachel Kim · Controller, Brightwater Bank" }), footer(s, "simple")] }) },
  { key: "webinar-plum", type: "webinar", name: "Plum", hint: "Dates up top", model: "unbounce-talent-webinar-registration-page", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "simple", "Save my seat"),
      hero("stats", "plum", "dark", { eyebrow: "Free webinar series", headline: "Three sessions.", accent: "One cleaner audit.", sub: `The ${s.offer.toLowerCase()} habits of the top 10%, from the people who run them.`, button: "Save my seat", link: "#form", button2: "See the agenda", link2: "#agenda", stats: "Dec 4 | Session 1 · Access reviews\nDec 11 | Session 2 · Vendor risk\nDec 18 | Session 3 · Audit prep" }),
      S("speakers", "cards", { title: "Hosted by", when: "Thursdays · 1 pm ET", items: speakers(t) }),
      S("steps", "cards", { title: "What each session covers", items: "Access reviews | Who can reach what, checked in one afternoon\nVendor risk | Questionnaires sent, tracked and scored\nAudit prep | The evidence auditors ask for first" }),
      S("form", "band", { title: "Save your seat for all three", fields: "Work email\nFirst name", button: "Save my seat", note: "One sign-up, all three sessions." }), footer(s, "simple")] }) },

  // ---- Event ----
  { key: "event-violet", type: "event", name: "Violet", hint: "Big date, speakers", model: "leadpages-webinar-masterclass", topic: "logistics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get a pass"),
      hero("logos", "violet", "", { eyebrow: "Mar 12, 2027 · Austin, TX", headline: "Ops Summit", accent: "2027", sub: "One day with 1,200 operators, 40 sessions and the teams behind the best-run supply chains in the US.", button: "Get a pass", link: "#form", button2: "See the agenda", link2: "#agenda", note: "Early bird $299 until Jan 31", logos: "" }),
      S("speakers", "photos", { title: "Speakers", when: "Mar 12 · Austin, TX", items: speakers(t, 4) }),
      S("steps", "timeline", { title: "Agenda", items: agenda, bg: "soft" }),
      S("pricing", "cards", { title: "Passes", sub: "Group rates for teams of 5+.", plans: "Early bird | $299 | until Jan 31 | Every session; Lunch and drinks; Recordings | Get a pass\nFull pass | $499 | from Feb 1 | Every session; Workshops by role; Lunch and drinks; Recordings | Get a pass | featured\nTeam of 5 | $1,995 | save 20% | Five full passes; Reserved table; Recordings | Book for my team", note: "Prices in USD." }),
      S("logos", "grid", { title: "Sponsored by", names: LOGOS(s, t) }), footer(s, "simple")] }) },
  { key: "event-taxi", type: "event", name: "Taxi", hint: "Big date, bold", model: "framer-accretion", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple", "Register"),
      hero("stats", "taxi", "", { eyebrow: "Field Day · Chicago", headline: "Field Day", accent: "Chicago", sub: `A half-day for ${s.buyer || "marketing teams"}: teardowns, workshops and deep-dish.`, button: "Register free", link: "#form", stats: "Apr 9 | Thursday\n1–6 pm | Fulton Market\n250 | Seats" }),
      S("benefits", "cards", { title: "What’s on", sub: "", items: "Teardowns | Three real campaigns, start to finish\nWorkshops | Attribution, budgets and reporting, hands-on\nMeet peers | 250 marketers from the Midwest" }),
      S("speakers", "photos", { title: "On stage", when: "Apr 9 · Chicago", items: speakers(t) }),
      S("form", "band", { title: "Register free", fields: "Work email\nFirst name\nCompany", button: "Register", note: "Seats are limited. We’ll confirm by email." }), footer(s, "simple")] }) },
  { key: "event-gala", type: "event", name: "Gala", hint: "Venue photo", model: "exa/story/unveild-story", topic: "hr",
    build: (s) => ({ sections: [nav(s, "simple", "Request an invite"),
      hero("picture", "gold", "dark", { eyebrow: "By invitation · New York · Nov 20", headline: "The People Leaders’", accent: "Dinner", sub: "An evening for 40 people and operations leaders. Good food, frank talk, no slides.", button: "Request an invite", link: "#form", image: P("s-lobby"), kpis: "40 | Seats\nNov 20 | 7 pm" }),
      S("quote", "big", { quote: "The best conversation I had all year happened at this table.", who: "Dan Brooks · COO, Ashgrove Partners" }),
      S("steps", "timeline", { title: "The evening", items: "7:00 pm | Welcome drinks\n7:45 pm | Dinner and table talk\n9:30 pm | Nightcap" }),
      S("form", "band", { title: "Request an invite", fields: "Work email\nFirst name\nCompany\nRole", button: "Request my invite", note: "We’ll confirm within two days." }), footer(s, "simple")] }) },

  // ---- Ebook / report ----
  { key: "report-cover", type: "report", name: "Abyss", hint: "Book cover, dark", model: "ads/report/crowdstrike-report", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get the report"),
      hero("ebook", "abyss", "dark", { eyebrow: "2026 benchmark report", headline: `The state of ${s.offer.toLowerCase()}:`, accent: "2026", sub: "What 400 US teams told us, and what the best ones do differently.", button: "Get the report", link: "#form", button2: "See what’s inside", link2: "#inside", meta: "2026 · 32 pages" }),
      S("logos", "marquee", { title: "Read by teams at", names: LOGOS(s, t) }),
      S("benefits", "icons", { title: "What’s inside", sub: "Four chapters, each with numbers you can use.", items: t.guide.chapters }),
      S("form", "band", { title: "Get your free copy", fields: "Work email\nCompany", button: "Send me the report", note: "" }),
      S("quote", "split", { quote: "The most useful 30 pages I read this year. We changed two processes the next week.", who: "Mark Delaney · CISO, Ironbark Systems" }), footer(s, "simple")] }) },
  { key: "report-card", type: "report", name: "Glacier", hint: "Ebook card", model: "unbounce-pulse-saas-resource-download", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get the playbook"),
      hero("center", "glacier", "", { eyebrow: "Free playbook", headline: "Stop losing hours to", accent: "busywork", sub: `A practical playbook for ${s.buyer || "support teams"}: the checklists, numbers and templates the best teams use.`, button: "Get the playbook", link: "#form", note: "Free · 30 pages · Instant download", ...shot(t, "report", t.guide.title) }),
      S("asset", "card", { edition: `${s.you} playbook`, title: t.guide.title, items: "Benchmarks from 400 US teams\nThe 12 habits of the best teams\nA 30-day plan you can copy", meta: "2026 · 30 pages", form_title: "Get the playbook", fields: "Work email\nCompany", button: "Send me the playbook" }),
      S("numbers", "accent", { title: "", items: "400 | teams surveyed\n12 | habits that matter\n30 | days to results" }),
      S("quote", "cards", { title: "What readers say", items: qs(t, 0, 3) }),
      S("faq", "list", { title: "Questions", items: "Is it really free? | Yes. No credit card, no sales call.\nWho is it for? | Teams at US companies of 50 to 5,000 people.\nHow do I get it? | Fill in the form and it arrives in your inbox in a minute.", bg: "soft" }), footer(s, "simple")] }) },
  { key: "report-linen", type: "report", name: "Linen", hint: "Centered, serif", model: "unbounce-pulse-saas-resource-download", topic: "hr",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get the guide"),
      hero("logos", "linen", "", { eyebrow: "The 2026 guide", headline: "Every new hire,", accent: "ready on day one", sub: `How ${s.buyer || "people teams"} at 400 US companies plan the first 30 days, in 28 pages.`, button: "Get the guide", link: "#form", button2: "See how", link2: "#inside", logos: "" }),
      S("asset", "cover", { edition: `${s.you} guide`, title: "Ready on day one", items: "The 30-day onboarding plan\nWho owns each step\nA one-page first-week checklist\nTen questions to ask at day 30", meta: "2026 · 28 pages", form_title: "Get the guide", fields: "Work email\nCompany", button: "Send me the guide" }),
      S("quote", "big", { quote: "We printed the checklist page and pinned it up. Every start date since has gone smoothly.", who: "Emily Carter · People Partner, Cedar & Vale" }),
      S("logos", "strip", { title: "Read by teams at", names: LOGOS(s, t) }), footer(s, "simple")] }) },
  { key: "report-press", type: "report", name: "Press", hint: "Editorial, serif", model: "exa/report/salesperson-report", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple", "Read it free"),
      hero("split", "press", "", { eyebrow: "Field guide · 2026 edition", headline: "The pipeline", accent: "field guide", sub: "Forty pages of what works, from 400 revenue teams. Plain numbers, no fluff.", button: "Read it free", link: "#form", button2: "See how", link2: "#inside", ...shot(t, "report", "The pipeline field guide") }),
      S("numbers", "split", { title: "Inside, by the numbers", items: "400 | teams surveyed\n40 | pages\n12 | templates\n6 | chapters" }),
      S("benefits", "checklist", { title: "Six chapters", sub: "", items: "Where pipeline really comes from | The sources that close, by deal size\nThe first 30 days | What the best teams set up first\nForecasts that hold | Three numbers to check weekly\nHand-offs | From marketing to sales without the gaps", bg: "soft" }),
      S("cta", "form", { title: "Get the field guide", sub: "It lands in your inbox in a minute.", fields: "Work email", button: "Send it to me", note: "" }), footer(s, "simple")] }) },
  { key: "report-terracotta", type: "report", name: "Terracotta", hint: "Book cover", model: "exa/report/endeavoredge-report", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "simple", "Download"),
      hero("ebook", "peach", "", { eyebrow: "Free ebook", headline: "The CFO’s guide to", accent: s.offer.toLowerCase(), sub: "What to ask for, what to measure, and how to make the case in one page.", button: "Download the ebook", link: "#form", meta: "2026 · 24 pages" }),
      S("benefits", "visual", { title: "What you’ll learn", sub: "", items: "Make the case | A one-page business case your board will sign\nMeasure what matters | The three numbers that move\nPick the right tool | A buyer’s checklist with 20 questions" }),
      S("quote", "split", { ...q1(t, 2), quote: "I sent chapter two to my whole team.", bg: "soft" }),
      S("form", "band", { title: "Get the ebook", fields: "Work email\nCompany", button: "Send me the ebook", note: "" }), footer(s, "simple")] }) },

  // ---- Comparison ----
  { key: "switch-highlight", type: "switch", name: "Mint", hint: "Logos, then table", model: "exa/switch/gleantap-switch", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("logos", "mint", "soft", { eyebrow: "Switching is easy", headline: "Outgrown your", accent: "current tool?", sub: `Teams switch to ${s.you} for one set of numbers everyone trusts and alerts that actually work.`, button: "Book a demo", link: "#form", button2: "See the comparison", link2: "#compare", logos: LOGOS(s, t) }),
      S("compare", "highlight", { title: `${s.you} vs the old way`, them: "The old way", rows: t.compare }),
      S("quote", "split", { ...q1(t, 2), quote: "Switching took a week. We should have done it a year earlier.", bg: "tint" }),
      S("steps", "line", { title: "Switching takes 3 steps", items: "Export | Download your data in one click\nImport | We move everything over for you\nGo live | Your team is working in a week" }),
      S("benefits", "visual", { title: "What you get on day one", sub: "", items: benefits(t, 3) }),
      S("cta", "card", { title: "Make the switch this month", sub: "We’ll move your data for free.", button: "Book a demo", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s)] }) },
  { key: "switch-dark", type: "switch", name: "Harbor", hint: "Dark, map shot", model: "switch/front-switch", topic: "logistics",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("dark", "harbor", "dark", { eyebrow: "Time for something better", headline: "Holding your team back?", accent: `Switch to ${s.you}.`, sub: "Faster, simpler and built for how your team works today, at every site.", button: "Book a demo", link: "#form", button2: "Try it free", link2: "#try", ...shot(t, "map", "Sites") }),
      S("compare", "columns", { title: "What changes when you switch", them: "The old way", rows: t.compare.split("\n").slice(0, 4).join("\n") }),
      S("case", "three", { ...caseF(s, t), title: "Teams that switched", cases: casesWithPhotos(t) }),
      S("quote", "cards", { title: "Switchers say", items: qs(t, 1, 4) }),
      S("faq", "side", { title: "Switching questions", items: "How long does switching take? | About a week. We move your data for you.\nWill we lose history? | No. Everything comes over, with dates and owners.\nCan we run both for a while? | Yes. Most teams run both for two weeks." }),
      S("cta", "split", { title: "Make the switch", sub: "Free data move. Live in a week.", button: "Book a demo", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s, "simple")] }) },
  { key: "switch-mono", type: "switch", name: "Monochrome", hint: "Big type, table", model: "switch/front-switch", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "simple", "Compare plans"),
      hero("stats", "mono", "", { eyebrow: "Spreadsheets vs " + s.you, headline: "Switch from", accent: "spreadsheets", sub: "Same data. Owners, dates and alerts on every row. Your team keeps working the way it does today.", button: "Compare plans", link: "#compare", button2: "Book a demo", link2: "#form", stats: "" }),
      S("compare", "table", { title: "Side by side", them: "Spreadsheets", rows: "Owners on every row | ✓ | –\nAlerts before deadlines | ✓ | –\nWho changed what | ✓ | –\nWorks on your phone | ✓ | –\nFree | From $49 | ✓" }),
      S("numbers", "band", { title: "After the switch", items: t.stats }),
      S("quote", "cards", { title: "Ex-spreadsheet teams", items: qs(t, 2, 5) }),
      S("cta", "card", { title: "Bring your spreadsheet", sub: "We import it in minutes.", button: "Book a demo", link: "#form", button2: "Start free", link2: "#try" }), footer(s, "simple")] }) },
  { key: "switch-coral", type: "switch", name: "Coral", hint: "Old way vs new", model: "exa/switch/gleantap-switch", topic: "devtools",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("split", "coral", "", { eyebrow: "Why teams leave the old way", headline: "Why teams leave", accent: "the old way", sub: `${s.you} replaces three tools and a pile of scripts with one board everyone trusts.`, button: "See the list", link: "#compare", button2: "Book a demo", link2: "#form", ...shot(t, "table") }),
      S("compare", "columns", { title: "The old way vs the new way", them: "The old way", rows: `${t.compare.split("\n").slice(0, 3).join("\n")}\nHours lost to manual checks | 0 | 9 a week` }),
      S("case", "three", { ...caseF(s, t), title: "Teams that moved", cases: casesWithPhotos(t), bg: "soft" }),
      S("cta", "split", { title: "Leave the old way behind", sub: "We’ll move your data for free.", button: "Book a demo", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s, "simple")] }) },

  // ---- Pricing ----
  { key: "pricing-cobalt", type: "pricing", name: "Cobalt", hint: "Three plans, bold", model: "framer-atoks", topic: "hr",
    build: (s) => ({ sections: [nav(s, "links", "Start free"),
      hero("stats", "cobalt", "", { eyebrow: "Pricing", headline: "Simple pricing", accent: "that scales", sub: "Start free. Pay per user as you grow. Every plan has alerts and an audit trail.", button: "Start free", link: "#form", button2: "Talk to sales", link2: "#book", stats: "$49 | Starter · per user / month\n$99 | Growth · per user / month\nCustom | Enterprise · billed yearly" }),
      S("pricing", "cards", { title: "Pick your plan", sub: "Billed yearly. Switch any time.", plans, note: "Prices in USD." }),
      S("compare", "table", { title: "Every plan includes", them: "Starter", rows: "Alerts | ✓ | ✓\nAudit trail | ✓ | ✓\nCRM sync | ✓ | –\nSSO | ✓ | –" }),
      S("faq", "grid", { title: "Pricing questions", items: "Is there a free trial? | Yes, 14 days on any plan. No card.\nCan we pay monthly? | Yes, at 15% more than yearly.\nDo you offer discounts? | For nonprofits and schools, 40% off.\nWhat counts as a user? | Anyone who logs in. Viewers are free." }), footer(s)] }) },
  { key: "pricing-graphite", type: "pricing", name: "Graphite", hint: "Three plans, dark", model: "framer-aligno", topic: "devtools",
    build: (s, t) => ({ sections: [nav(s, "simple", "Start free"),
      hero("stats", "graphite", "dark", { eyebrow: "Plans and pricing", headline: "Pay for what", accent: "you use", sub: "Every plan includes unlimited projects, alerts and support from a real person.", button: "Start free", link: "#form", button2: "Talk to sales", link2: "#book", stats: "Free | For 14 days\n$49 | Per user / month\n$0 | For viewers" }),
      S("pricing", "dark", { title: "Plans", sub: "Start free for 14 days.", plans, note: "Prices in USD." }),
      S("numbers", "cards", { title: "Teams on paid plans", items: t.stats }),
      S("faq", "side", { title: "Questions", items: faq }), footer(s, "simple")] }) },
  { key: "pricing-stone", type: "pricing", name: "Stone", hint: "Plans, product shot", model: "framer-atoks", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "links", "Start free"),
      hero("split", "stone", "slate", { eyebrow: "Pricing", headline: "One price per user.", accent: "No surprises.", sub: `See exactly what ${s.you} costs for your team, then try it free for 14 days.`, button: "See plans", link: "#pricing", button2: "Start free", link2: "#form", note: "From $49 per user / month", ...shot(t, "table", "Your plan · 24 users") }),
      S("pricing", "cards", { title: "Plans", sub: "", plans, note: "Prices in USD, billed yearly." }),
      S("quote", "split", { ...q1(t, 3), quote: "Paid for itself before our first audit." }),
      shortFaq("Is there a free trial? | Yes, 14 days. No card.\nCan we change plans later? | Yes, any time. We prorate."), footer(s)] }) },
  { key: "pricing-butter", type: "pricing", name: "Butter", hint: "Plans, phone shot", model: "framer-atoks", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple", "Start free"),
      hero("center", "butter", "soft", { eyebrow: "Free for 14 days", headline: "Pay for what you", accent: "send", sub: "Plans for every team size. Upgrade, downgrade or pause any time.", button: "Start free", link: "#form", button2: "See plans", link2: "#pricing", note: "No credit card", ...shot(t, "mobile", "Your week") }),
      S("pricing", "cards", { title: "Three plans", sub: "", plans, note: "Prices in USD." }),
      S("quote", "cards", { title: "Loved by small teams", items: qs(t, 0, 3), bg: "soft" }),
      shortFaq("Is there a free plan? | The trial is free for 14 days. After that, from $49.\nCan we pay monthly? | Yes."), footer(s, "simple")] }) },

  // ---- 1:1 account page ----
  { key: "one-cobrand", type: "one", name: "Handshake", hint: "Your logo × theirs", model: "one/notion-y-combinator-one", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book time with us"),
      hero("cobrand", "aqua", "slate", { partner: "{{company.name|Your team}}", eyebrow: "Prepared for {{company.name|your team}}", headline: `${s.offer} for {{company.name|your team}}`, sub: "What we’d do for {{company.name|your team}} in the first 90 days.", button: "Book time with us", link: "#book", button2: "See the plan", link2: "#how", note: "Prepared for {{person.first_name|you}} at {{company.name|your company}}", ...shot(t, "report", "{{company.name|Your team}} · 90-day plan") }),
      S("logos", "grid", { title: "Teams like {{company.name|yours}} already use it", names: LOGOS(s, t) }),
      S("benefits", "checklist", { title: "What we’d do for {{company.name|you}}", sub: "From your goals, in plain words.", items: benefits(t), bg: "soft" }),
      S("case", "stats", caseF(s, t)),
      S("steps", "timeline", { title: "How we’d work together", items: "Week 1 | We connect your tools and set up owners\nWeek 2 | Your team works from one place\nWeek 4 | Your first win, measured" }),
      S("cta", "card", { title: "Talk it through with your account lead", sub: "30 minutes, on your goals, with a plan you keep.", button: "Book a time", link: "#book", button2: "Email me the plan", link2: "#form" }), footer(s, "simple")],
      parts: { "1.headline": claude("Name the company and the problem research found, tied to what we sell. Under 12 words.", 80), "1.sub": claude("One sentence on what changes for them in 90 days, from their research. No numbers we can’t source.", 160) } }) },
  { key: "one-brief", type: "one", name: "Dossier", hint: "Their plan, serif", model: "one/example-datadog-one", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book time with us"),
      hero("split", "linen", "", { eyebrow: "For {{company.name|your team}}", headline: "{{company.name|Your team}}’s plan for", accent: s.offer.toLowerCase(), sub: "Built from what we know about {{company.name|your team}}: your teams, your tools, your goals.", button: "Book time with us", link: "#book", note: "Prepared for {{person.first_name|you}}", ...shot(t, "table", "{{company.name|Your team}} · rollout plan") }),
      S("numbers", "split", { title: "What teams like yours get", items: t.stats }),
      S("benefits", "icons", { title: "What we’d set up first", sub: "", items: benefits(t, 3) }),
      S("quote", "split", { ...q1(t, 0), quote: "It felt like they’d already done the homework on us before the first call.", bg: "soft" }),
      S("faq", "grid", { title: "Questions {{company.name|teams}} ask", items: faq }),
      S("cta", "card", { title: "See it on {{company.name|your}} data", sub: "A 30-minute working session with your account lead.", button: "Book time with us", link: "#book", button2: "Email me the plan", link2: "#form" }), footer(s, "simple")],
      parts: { "1.headline": claude("The company’s name and its goal, tied to what we sell. Under 10 words.", 70) } }) },
  { key: "one-deep", type: "one", name: "Deep sea", hint: "Dark, both logos", model: "one/vanta-y-combinator-one", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book time with us"),
      hero("cobrand", "abyss", "dark", { partner: "{{company.name|Your team}}", eyebrow: "A plan for {{company.name|your team}}", headline: "{{company.name|Your team}}, without the", accent: "busywork", sub: "Your numbers, your tools, and what we’d change first.", button: "Book time with us", link: "#book", note: "Prepared for {{person.first_name|you}}", ...shot(t, "analytics", "{{company.name|Your team}} · this quarter") }),
      S("numbers", "band", { title: "Teams your size", items: t.stats }),
      S("case", "beforeafter", caseF(s, t)),
      S("cta", "split", { title: "A 30-minute working session", sub: "On {{company.name|your}} data, with your account lead.", button: "Book time with us", link: "#book", button2: "Email me the plan", link2: "#form" }), footer(s, "simple")],
      parts: { "1.headline": claude("The company’s name and the problem research found. Under 10 words.", 70) } }) },

  // ---- Campaign ----
  { key: "campaign-center", type: "campaign", name: "Tangerine", hint: "Centered, product", model: "framer-accretion", topic: "support",
    build: (s, t) => ({ sections: [nav(s),
      hero("center", "tangerine", "", { eyebrow: "New for 2026", headline: `The fastest way to`, accent: s.offer.toLowerCase(), sub: `${s.you} brings everything your team needs into one place, so you get more done with less.`, button: "Get started", link: "#form", button2: "Book a demo", link2: "#book", note: "Free for 14 days · No credit card", ...shot(t, "chat") }),
      S("logos", "marquee", { title: "Trusted by 2,000+ teams at", names: LOGOS(s, t) }),
      S("benefits", "bento", { title: "All the essentials", sub: "Everything you need, nothing you don’t.", items: benefits(t, 5) }),
      S("quote", "wall", { title: "People can’t stop talking about it", items: qs(t) }),
      S("cta", "card", { title: "Start your free trial today", sub: "Set up in an afternoon. Cancel anytime.", button: "Get started", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s)] }) },
  { key: "campaign-stats", type: "campaign", name: "Berry", hint: "Numbers up top", model: "unbounce-tas-bober-b2b-social-proof-page", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("stats", "berry", "", { eyebrow: "Results, not promises", headline: `${s.offer} that teams`, accent: "actually use", sub: `Our customers see results in the first quarter. Here are the numbers.`, button: "Book a demo", link: "#form", button2: "Read the stories", link2: "#story", stats: t.stats }),
      S("benefits", "rows", { title: "How it works", sub: "", items: t.benefits.slice(0, 3).map((x, i) => { const c = x.split(" | "); return [c[0], c[1], P(["s-team-laptops", "s-whiteboard", "s-desk-work"][i]!), c[3]?.split("; ").slice(0, 2).join("; ")].join(" | "); }).join("\n") }),
      S("case", "three", { ...caseF(s, t), cases: casesWithPhotos(t), bg: "soft" }),
      S("quote", "cards", { title: "In their words", items: qs(t) }),
      S("cta", "form", { title: "See it on your own data", sub: "A 20-minute walkthrough. No slides, no pressure.", fields: "Work email", button: "Book a demo", note: "We reply within one business day." }), footer(s, "simple")] }) },
  { key: "campaign-carbon", type: "campaign", name: "Carbon", hint: "Dark, phone shot", model: "framer-aligno", topic: "finance",
    build: (s, t) => ({ sections: [nav(s, "pills", "Get started"),
      hero("split", "graphite", "dark", { eyebrow: "Now on iPhone and Android", headline: "Approvals in your", accent: "pocket", sub: `Approve, sign and assign from anywhere. ${s.you} pings the right person, then gets out of the way.`, button: "Get started", link: "#form", button2: "Watch the tour", link2: "#tour", note: "Free for 14 days", ...shot(t, "mobile", "Your week") }),
      S("logos", "strip", { title: "Used daily at", names: LOGOS(s, t) }),
      S("benefits", "icons", { title: "Built for the road", sub: "", items: benefits(t, 6) }),
      S("quote", "split", { ...q1(t, 3), quote: "I approved a $90,000 purchase order from an airport line. Took ten seconds." }),
      S("cta", "split", { title: "Get it on your phone today", sub: "Free for 14 days.", button: "Get started", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s)] }) },
  { key: "campaign-video", type: "campaign", name: "Spearmint", hint: "Video first, light", model: "ads/campaign/lattice", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s, "links", "Book a demo"),
      hero("video", "mint", "", { eyebrow: "The 2026 launch", headline: "Meet the new", accent: s.you, sub: "Faster answers, smarter alerts and one home for every number. Two minutes, start to finish.", button: "Book a demo", link: "#form", button2: "Start free", link2: "#try", image: P("s-team-table") }),
      S("numbers", "cards", { title: "What’s new, in numbers", items: "2x | Faster search\n3x | Faster dashboards\n40+ | New integrations\n$0 | Extra cost" }),
      S("benefits", "visual", { title: "What’s new", sub: "", items: benefits(t, 3), bg: "soft" }),
      S("cta", "card", { title: "See what’s new on your data", sub: "20 minutes. No slides.", button: "Book a demo", link: "#form", button2: "Start free", link2: "#try" }), footer(s)] }) },

  // ---- Free trial ----
  { key: "trial-pricing", type: "trial", name: "Poppy", hint: "Bold, product, plans", model: "framer-atoks", topic: "devtools",
    build: (s, t) => ({ sections: [nav(s, "links", "Start free"),
      hero("center", "signal", "", { eyebrow: "14-day free trial", headline: "Try it free.", accent: "Keep the hours.", sub: `${s.you} sets up in minutes. Bring your team, connect your tools, and see results this week.`, button: "Start free", link: "#form", button2: "See pricing", link2: "#pricing", note: "No credit card needed", ...shot(t, "dashboard") }),
      S("logos", "marquee", { title: "Join 2,000+ teams", names: LOGOS(s, t) }),
      S("benefits", "visual", { title: "Powerful from day one", sub: "Everything included in the trial.", items: benefits(t, 3) }),
      S("pricing", "cards", { title: "Simple, transparent pricing", sub: "Start free. Upgrade when you’re ready.", plans, note: "Prices in USD, billed yearly." }),
      S("quote", "cards", { title: "Loved by busy teams", items: qs(t), bg: "tint" }),
      S("faq", "grid", { title: "Questions", items: faq }), footer(s, "cta")] }) },
  { key: "trial-dark", type: "trial", name: "Afterglow", hint: "Dark, phone shot", model: "framer-aligno", topic: "logistics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Start free"),
      hero("dark", "plum", "dark", { eyebrow: "Free for 14 days", headline: "Your team’s new", accent: "favorite tool", sub: `${s.you} handles the busywork so your team can do the work that matters, at the desk or on the road.`, button: "Start free", link: "#form", button2: "Watch the tour", link2: "#tour", note: "No credit card · Cancel anytime", ...shot(t, "mobile", "Your week") }),
      S("benefits", "icons", { title: "Work smarter, not harder", sub: "Everything included, from the first day.", items: benefits(t, 6) }),
      S("steps", "panel", { title: "Up and running in minutes", items: "Sign up | Your workspace is ready in a minute\nConnect | Bring in your data from the tools you use\nInvite | Add your team and start working" }),
      S("quote", "cards", { title: "Loved by busy teams", items: qs(t) }),
      S("pricing", "dark", { title: "Pick your plan", sub: "Every plan starts with a free trial.", plans, note: "Prices in USD." }),
      S("cta", "split", { title: "Start your free trial", sub: "Set up in minutes. No credit card.", button: "Start free", link: "#form", button2: "Talk to sales", link2: "#book" }), footer(s)] }) },
  { key: "trial-orchard", type: "trial", name: "Orchard", hint: "Split, calendar", model: "try/ramp-try", topic: "hr",
    build: (s, t) => ({ sections: [nav(s, "links", "Start free"),
      hero("split", "meadow", "soft", { eyebrow: "Free for 14 days", headline: "Every interview,", accent: "on the calendar", sub: `${s.you} puts every interview, debrief and offer on one shared calendar, with owners.`, button: "Start free", link: "#form", button2: "Book a demo", link2: "#book", note: "No credit card", ...shot(t, "calendar", "Interview week") }),
      S("steps", "line", { title: "Your first week", items: "Day 1 | Import your open roles\nDay 2 | Interviewers on every panel\nDay 5 | Your first offer goes out" }),
      S("benefits", "cards", { title: "In the free trial", sub: "", items: benefits(t, 3), bg: "soft" }),
      S("quote", "big", { quote: "Our first week on the trial filled two panels we would have dropped.", who: "Emily Carter · People Partner, Cedar & Vale" }),
      S("cta", "card", { title: "Start your 14 days", sub: "No credit card.", button: "Start free", link: "#form", button2: "Book a demo", link2: "#book" }), footer(s)] }) },
  { key: "trial-highlight", type: "trial", name: "Highlighter", hint: "Bold, product shot", model: "framer-accretion", topic: "devtools",
    build: (s, t) => ({ sections: [nav(s, "simple", "Try it free"),
      hero("split", "taxi", "", { eyebrow: "Free trial", headline: "Stop chasing.", accent: "Start shipping.", sub: `${s.you} chases the reviews and approvals, so your team doesn’t have to.`, button: "Try it free", link: "#form", button2: "See a demo", link2: "#book", note: "14 days · No card", ...shot(t, "pipeline", "This week’s releases") }),
      S("logos", "marquee", { title: "2,000+ teams", names: LOGOS(s, t) }),
      S("benefits", "bento", { title: "Everything in the trial", sub: "", items: benefits(t, 5) }),
      S("cta", "form", { title: "Start your trial", sub: "Your workspace is ready in a minute.", fields: "Work email", button: "Try it free", note: "" }), footer(s, "simple")] }) },

  // ---- Customer story ----
  { key: "story-picture", type: "story", name: "Workshop", hint: "Photo, numbers", model: "exa/story/unveild-story", topic: "logistics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book a demo"),
      hero("picture", "sand", "warm", { eyebrow: "Customer story", headline: s.proofTitle || t.story.title, accent: s.proofTitle ? "" : t.story.accent, sub: s.proofTitle ? "What changed, how fast, and what they’d tell a team like yours." : `${t.story.co}’s dispatch team of six, 1,200 loads a day, and one quarter to fix it.`, button: "See it for your team", link: "#book", image: P("s-factory-floor"), kpis: "68% | Fewer late loads\n$1.1M | Saved on freight" }),
      S("numbers", "band", { title: "", items: "68% | fewer late loads\n$1.1M | saved on freight\n32% | less dock time\n6 wks | to go live" }),
      S("case", "beforeafter", caseF(s, t)),
      S("quote", "split", { quote: "We know where every truck is before the customer asks. Every delay has an owner an hour ahead.", who: t.story.who, bg: "soft" }),
      S("benefits", "rows", { title: "What they use every day", sub: "", items: benefits(t, 2) }),
      S("cta", "card", { title: "See what it would do for {{company.name|you}}", sub: "A 20-minute walkthrough on your own data.", button: "Book a time", link: "#book", button2: "More stories", link2: "#story" }), footer(s, "simple")] }) },
  { key: "story-quote", type: "story", name: "Broadsheet", hint: "Numbers first", model: "exa/story/sundayapp-story", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book a demo"),
      hero("stats", "press", "", { eyebrow: `Customer story · ${t.story.co}`, headline: "From two weeks to two hours", accent: "per report", sub: "How a four-person data team answered 1,900 requests a year.", button: "Book a demo", link: "#form", stats: "4x | Faster answers\n62% | Fewer data requests\n12 min | To a new dashboard" }),
      S("case", "quote", caseF(s, t)),
      S("benefits", "checklist", { title: "What they use every day", sub: "", items: benefits(t), bg: "soft" }),
      S("case", "three", { ...caseF(s, t), title: "More teams, more results", cases: casesWithPhotos(t) }),
      S("cta", "form", { title: `Get results like ${t.story.co}’s`, sub: "Tell us where to send a walkthrough.", fields: "Work email", button: "Book a demo", note: "" }), footer(s, "simple")] }) },
  { key: "story-evergreen", type: "story", name: "Kelp", hint: "Quote, portrait", model: "exa/story/1mind-story", topic: "security",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book a demo"),
      hero("picture", "harbor", "dark", { eyebrow: `Customer story · ${t.story.co}`, headline: "“Our auditors asked how we", accent: "got so organized.”", sub: `Lena Ortiz, Head of Compliance at ${t.story.co}, on a year with ${s.you}.`, button: "Read the story", link: "#story", button2: "Book a demo", link2: "#form", image: P("p-lena-ortiz"), kpis: "0 | Audit findings\n3 wks | Faster audit prep" }),
      S("case", "stats", caseF(s, t)),
      S("quote", "cards", { title: "More from security teams", items: qs(t, 1, 4) }),
      S("cta", "split", { title: "See it for your team", sub: "A 20-minute walkthrough.", button: "Book a demo", link: "#form", button2: "More stories", link2: "#story" }), footer(s, "simple")] }) },
  { key: "story-sunset", type: "story", name: "Sunset", hint: "Big quote, logos", model: "exa/story/punchb2b-story", topic: "hr",
    build: (s, t) => ({ sections: [nav(s, "simple", "Book a demo"),
      hero("logos", "coral", "", { eyebrow: "★★★★★  4.8 from 600+ reviews", headline: "“Every new hire has a plan now.", accent: "That alone was worth it.”", sub: "Dan Brooks, COO at Ashgrove Partners", button: "Read their story", link: "#story", button2: "Book a demo", link2: "#form", logos: LOGOS(s, t) }),
      S("case", "panel", caseF(s, t)),
      S("quote", "wall", { title: "From the wall", items: qs(t), bg: "soft" }),
      S("cta", "card", { title: "Your story next", sub: "A 20-minute walkthrough on your own data.", button: "Book a demo", link: "#form", button2: "More stories", link2: "#story" }), footer(s, "simple")] }) },

  // ---- Business case (ROI) ----
  { key: "roi-stats", type: "roi", name: "Ledger", hint: "Savings up top", model: "exa/roi/workjam-roi", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get the business case"),
      hero("stats", "stone", "", { eyebrow: "Business case", headline: "What {{company.name|your team}} could", accent: "save this year", sub: "Based on teams your size. Get the full case with your own numbers.", button: "Get the full business case", link: "#form", stats: "$310K | Saved a year\n9 hrs | Back each week\n6 wks | To pay back\n40% | Fewer tickets" }),
      S("numbers", "split", { title: "Where the savings come from", items: "$180K | Tickets the help center answers\n$90K | Hours back for the team\n$40K | Tools you can retire\n6 wks | To pay back" }),
      S("benefits", "visual", { title: "How the savings add up", sub: "Three places teams like yours win back money.", items: "Fewer tickets | Customers find answers before they write in\nHours back for the team | Owners and saved replies replace the busywork\nTools you can retire | One inbox instead of three tools and a spreadsheet", bg: "soft" }),
      S("case", "beforeafter", caseF(s, t)),
      S("form", "band", { title: "Get the full business case", fields: "Work email\nCompany\nTeam size (1–50 / 51–500 / 500+)", button: "Send it to me", note: "A one-page case your CFO can sign off." }), footer(s, "simple")] }) },
  { key: "roi-compare", type: "roi", name: "Rust", hint: "Old way vs new", model: "exa/roi/joon-roi", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s, "simple"),
      hero("dark", "peach", "", { eyebrow: "The hidden cost", headline: "Spreadsheets cost you", accent: "more than you think", sub: "See what manual work costs a team like yours, and what it looks like without it.", button: "Get my estimate", link: "#form", ...shot(t, "analytics", "Cost of manual work") }),
      S("compare", "columns", { title: "The old way vs the new way", them: "The old way", rows: `${t.compare.split("\n").slice(0, 3).join("\n")}\nHours spent pulling numbers | 0 | 9 a week` }),
      S("numbers", "band", { title: "What teams get back", items: t.stats }),
      S("benefits", "icons", { title: "Where the money comes back", sub: "", items: benefits(t, 3) }),
      S("cta", "form", { title: "Get your estimate", sub: "We’ll send a one-page estimate for your team.", fields: "Work email", button: "Get my estimate", note: "" }), footer(s, "simple")] }) },
  { key: "roi-teal", type: "roi", name: "Tidewater", hint: "Savings chart", model: "exa/roi/workjam-roi", topic: "logistics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Get my estimate"),
      hero("split", "teal", "", { eyebrow: "Savings estimate", headline: "Your team’s", accent: "$1.1M a year", sub: "What operations teams your size save in year one, by where the money comes back.", button: "Get my estimate", link: "#form", button2: "See the math", link2: "#how", ...shot(t, "analytics", "Savings · year one") }),
      S("numbers", "accent", { title: "", items: "$620K | detention fees avoided\n$310K | hours back\n$170K | freight renegotiated" }),
      S("steps", "cards", { title: "How we estimate it", items: "Your volume | Loads a day, by site and lane\nYour team | Hours spent on calls and spreadsheets each week\nYour fees | Detention and late charges last year" }),
      S("form", "beside", { title: "Get your estimate", fields: "Work email\nCompany\nTeam size", button: "Send my estimate", note: "One page, in your inbox in a day." }), footer(s, "simple")] }) },

  // ---- Try it now ----
  { key: "try-tour", type: "try", name: "Grape", hint: "Product up top", model: "try/ramp-try", topic: "marketing",
    build: (s, t) => ({ sections: [nav(s, "simple", "Start free"),
      hero("center", "violet", "", { eyebrow: "No form, no sales call", headline: `See ${s.you}`, accent: "in 2 minutes", sub: "Click through the real product, with sample data. No signup.", button: "Start the tour", link: "#tour", button2: "Start free", link2: "#form", note: "No card needed", ...shot(t, "calendar", "Campaign calendar") }),
      S("video", "wide", { title: "Take the 2-minute tour", sub: "The parts your team will use every day, start to finish.", length: "2:14", image: P("s-desk-work"), bg: "soft" }),
      S("benefits", "rows", { title: "What you’ll see", sub: "", items: benefits(t, 3) }),
      S("cta", "split", { title: "Ready to try it with your own data?", sub: "Free for 14 days. No credit card.", button: "Start free", link: "#form", button2: "Book a demo", link2: "#book" }), footer(s, "simple")] }) },
  { key: "try-video", type: "try", name: "Blueprint", hint: "Video tour", model: "one/vanta-y-combinator-one", topic: "support",
    build: (s, t) => ({ sections: [nav(s, "simple", "Start free"),
      hero("video", "cobalt", "", { eyebrow: "2-minute tour", headline: `${s.you},`, accent: "in two minutes", sub: "Watch the product do the work, then try it on your own data.", button: "Start free", link: "#form", note: "No credit card", ...shot(t, "pipeline", "Ticket board") }),
      S("steps", "line", { title: "Three steps to your first win", items: "Sign up | Your workspace is ready in a minute\nConnect | Bring in your data from the tools you use\nSee results | Your first report in under an hour" }),
      S("benefits", "icons", { title: "Everything in the free plan", sub: "", items: benefits(t, 6), bg: "soft" }),
      S("pricing", "cards", { title: "Simple pricing", sub: "Start free. Upgrade when you’re ready.", plans, note: "Prices in USD, billed yearly." }), footer(s, "cta")] }) },
  { key: "try-ink", type: "try", name: "Ink", hint: "Chat shot, mono", model: "try/ramp-try", topic: "analytics",
    build: (s, t) => ({ sections: [nav(s, "simple", "Try it now"),
      hero("split", "mono", "", { eyebrow: "Try it now · no signup", headline: "Ask it", accent: "anything", sub: `“Which accounts grew fastest this quarter?” ${s.you} answers from your data in seconds.`, button: "Try it now", link: "#tour", button2: "Book a demo", link2: "#form", ...shot(t, "chat", "Accounts this quarter") }),
      S("logos", "strip", { title: "Asked daily at", names: LOGOS(s, t) }),
      S("benefits", "checklist", { title: "Questions teams ask most", sub: "", items: "Which accounts grew this quarter? | Ranked, with the why\nWhere do trials drop off? | The step, and how many\nWho owns this metric? | The definition and its owner\nWhat changed since last week? | Every number that moved", bg: "soft" }),
      S("cta", "card", { title: "Ask your own data", sub: "Free for 14 days.", button: "Start free", link: "#form", button2: "Book a demo", link2: "#book" }), footer(s, "simple")] }) },
];

// ---- full pages ----------------------------------------------------------------------------------------------------
// Each design keeps its own hero and sections; the page type's recipe then adds the sections it's missing, in the
// recipe's order, so every design is a full page (11–14 sections). The layout of each added section varies by design
// (a stable pick from the kind's layouts), the words fit the page type and the design's topic, the photos are ours.
// Same block format as every other section, so the editor edits, swaps and removes them like any block. Only new
// pages get them: pages already made keep their sections.
const RECIPES: Record<string, Kind[]> = {
  demo: ["logos", "problem", "benefits", "steps", "video", "numbers", "quote", "compare", "faq", "cta"],
  campaign: ["logos", "problem", "benefits", "video", "steps", "numbers", "case", "quote", "faq", "cta"],
  trial: ["logos", "benefits", "steps", "video", "numbers", "quote", "pricing", "faq", "cta"],
  webinar: ["logos", "speakers", "takeaways", "steps", "video", "quote", "numbers", "faq", "form"],
  event: ["speakers", "steps", "takeaways", "video", "numbers", "pricing", "quote", "faq", "logos", "form"],
  report: ["logos", "benefits", "asset", "problem", "numbers", "speakers", "quote", "faq", "form"],
  switch: ["logos", "problem", "compare", "benefits", "steps", "case", "quote", "numbers", "faq", "cta"],
  pricing: ["logos", "pricing", "compare", "benefits", "steps", "numbers", "quote", "faq", "cta"],
  one: ["logos", "problem", "benefits", "case", "steps", "numbers", "quote", "faq", "cta"],
  story: ["numbers", "case", "problem", "benefits", "video", "quote", "logos", "cta"],
  roi: ["numbers", "problem", "compare", "benefits", "case", "steps", "quote", "faq", "form"],
  try: ["logos", "video", "steps", "benefits", "numbers", "quote", "pricing", "faq", "cta"],
};
const CLOSERS = new Set<Kind>(["cta", "form"]);
const DARK_SKIP: Partial<Record<Kind, string[]>> = { numbers: ["cards", "split"], asset: ["inline"], case: ["panel"] };
const hash = (s: string) => { let h = 7; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h; };
/** The problem section by page type; demo and campaign pages use the topic's own. */
const PROBLEM: Record<string, [string, string]> = {
  switch: ["What holds teams back", "The tool you started with doesn’t scale: no owners, no alerts, no trail. Every workaround adds another spreadsheet."],
  one: ["Where {{company.name|your team}} loses time today", "From what we know about {{company.name|teams like yours}}: work spread across tools, steps done by hand, and problems found too late."],
  roi: ["Doing nothing has a price", "Hours of manual work, mistakes found late and tools nobody uses add up to six figures a year for a team your size."],
};
const STEPS: Record<string, string> = {
  event: "9:00 am | Doors open, coffee\n10:00 am | Keynote: the 2026 numbers\n11:30 am | Teardowns from real teams\n2:00 pm | Workshops by role\n5:30 pm | Drinks on the roof",
  one: "Week 1 | We connect your tools and set up owners\nWeek 2 | Your team works from one place\nWeek 4 | Your first win, measured",
  roi: "Your volume | How much work comes through each month\nYour team | Hours spent on manual steps each week\nYour estimate | One page, ready for your CFO",
  switch: "Export | Download your data in one click\nImport | We move everything over for you\nGo live | Your team is working in a week",
};
const FAQ: Record<string, string> = {
  webinar: "Is it free? | Yes. Register and join from your browser.\nWill there be a recording? | Yes, everyone who registers gets it the next day.\nCan I ask questions? | Yes, the last 15 minutes are live Q&A.\nWho should join? | Team leads and the people who run the work day to day.",
  event: "Where is it? | Downtown, a short walk from the train. Details in your confirmation.\nIs there a group rate? | Yes, 20% off for five or more.\nWill sessions be recorded? | Keynotes yes, workshops no.\nCan I get a refund? | Yes, until 14 days before.",
  report: "Is it really free? | Yes. No credit card, no sales call.\nWho is it for? | Teams at US companies of 50 to 5,000 people.\nHow do I get it? | Fill in the form and it arrives in your inbox in a minute.",
  pricing: "Is there a free trial? | Yes, 14 days on any plan. No card.\nCan we pay monthly? | Yes, at 15% more than yearly.\nWhat counts as a user? | Anyone who logs in. Viewers are free.\nWhat if it doesn’t work out? | Cancel in the first 30 days for a full refund.",
};
const VIDEO: Record<string, [string, string, string]> = {
  webinar: ["Watch a clip from last time", "Ten minutes from our last session, on what to automate first.", "s-stage"],
  event: ["Last year, in two minutes", "1,100 attendees, 36 sessions and one very full rooftop.", "s-lobby"],
  try: ["Take the 2-minute tour", "The parts your team will use every day, start to finish.", "s-desk-work"],
  trial: ["See the first day", "From sign-up to your first win, in two minutes.", "s-team-laptops"],
};

function extra(k: Kind, type: string, s: Seed, t: Topic): Record<string, string> {
  const o = s.offer.toLowerCase();
  switch (k) {
    case "logos": return { title: type === "event" ? "Sponsored by" : type === "webinar" ? "Who came last time" : "Trusted by 2,000+ teams at", names: LOGOS(s, t), ...q1(t, 2) };
    case "problem": {
      if (type === "story") return { title: "Where they started", body: t.story.start };
      if (type === "report") return { title: "From chapter 2: the hidden cost", body: `Across 400 US teams, the median company loses nine hours a week to manual work. The top 10% lose almost none. The difference isn’t headcount, it’s owners and alerts.` };
      const [title, body] = PROBLEM[type] ?? t.problem; return { title, body };
    }
    case "benefits": return type === "report"
      ? { title: "What’s inside", sub: "Four chapters, each with numbers you can use.", items: t.guide.chapters.split("\n").map((x, i) => { const c = x.split(" | "); return [c[0], c[1], P(["s-whiteboard", "s-team-table", "s-desk-work", "s-office-loft"][i]!), c[3]].join(" | "); }).join("\n") }
      : { title: type === "pricing" ? "Every plan includes" : `Why teams pick ${s.you}`, sub: "The things customers mention first.", items: t.benefits.map((x, i) => { const c = x.split(" | "); return [c[0], c[1], P(["s-team-laptops", "s-whiteboard", "s-desk-work", "s-office-loft", "s-team-table", "s-team-huddle"][i]!), c[3]].join(" | "); }).slice(0, 6).join("\n") };
    case "steps": return { title: type === "webinar" || type === "event" ? "Agenda" : type === "roi" ? "How we build your estimate" : type === "one" ? "How we’d work together" : "How it works",
      items: type === "webinar" ? `1:00 pm | Welcome and the 2026 numbers\n1:10 pm | Teardown: how ${t.story.co} set it up\n1:30 pm | What to automate first\n1:40 pm | Your questions, answered live` : STEPS[type] ?? "Connect | Bring your data in with a click\nReview | See what needs a look today\nAct | Fix it before it costs you" };
    case "video": { const [title, sub, img] = type === "story" ? ["Hear it from their team", `${t.story.co}’s team on the first 90 days.`, "s-team-huddle"] : VIDEO[type] ?? ["See it in action", `How ${s.you} handles a busy week, start to finish.`, "s-team-huddle"]; return { title, sub, length: "2:14", image: P(img), button: "Watch the video" }; }
    case "numbers": return { title: type === "story" ? "The results" : type === "pricing" ? "What you get for it" : "By the numbers", items: type === "event" ? "1,200 | Attendees\n40 | Sessions\n12 | Workshops\n1 | Day" : t.stats };
    case "quote": return { title: "What customers say", items: t.quotes, ...q1(t, 0) };
    case "compare": return type === "pricing"
      ? { title: "Compare plans", them: "Starter", rows: "Alerts | ✓ | ✓\nAudit trail | ✓ | ✓\nCRM sync | ✓ | –\nSSO and roles | ✓ | –\nPriority support | ✓ | –" }
      : { title: `${s.you} vs the old way`, them: "Spreadsheets", rows: t.compare };
    case "faq": return { title: "Questions", items: FAQ[type] ?? faq };
    case "speakers": return { title: type === "report" ? "Written by" : type === "event" ? "Speakers" : "Your speakers", when: type === "report" ? "" : type === "event" ? "Mar 12 · Austin, TX" : "Thursday, Dec 4 · 1 pm ET", items: speakers(t, type === "report" ? 2 : type === "event" ? 4 : 3) };
    case "takeaways": return { title: type === "event" ? "You’ll leave with" : "You’ll learn", items: t.learn };
    case "asset": return { edition: `${s.you} guide`, title: `The 2026 ${o} guide`, items: "Benchmarks from 400 US teams\nThe 12 habits of the top 10%\nA 30-day plan you can copy", meta: "2026 · 32 pages", form_title: "Get your copy", fields: "Work email\nCompany", button: "Send me the guide" };
    case "pricing": return type === "event"
      ? { title: "Passes", sub: "Group rates for teams of 5+.", plans: "Early bird | $299 | until Jan 31 | Every session; Lunch and drinks; Recordings | Get a pass\nFull pass | $499 | from Feb 1 | Every session; Workshops by role; Lunch and drinks; Recordings | Get a pass | featured\nTeam of 5 | $1,995 | save 20% | Five full passes; Reserved table; Recordings | Book for my team", note: "Prices in USD." }
      : { title: "Simple pricing", sub: "Start free. Upgrade when you’re ready.", plans, note: "Prices in USD, billed yearly." };
    case "case": return caseF(s, t);
    case "cta": return { title: type === "one" ? "Talk it through with your account lead" : "Ready when you are", sub: "A 20-minute walkthrough on your own data. No slides.", button: type === "trial" || type === "try" ? "Start free" : "Book a demo", link: "#form", button2: "Talk to sales", link2: "#book", fields: "Work email", note: "We reply within one business day." };
    case "form": return { title: type === "webinar" || type === "event" ? "Save your seat" : type === "roi" ? "Get the full business case" : "Get your free copy", fields: "Work email\nFirst name\nCompany", button: type === "webinar" || type === "event" ? "Save my seat" : "Send it to me", note: "" };
    default: return {};
  }
}
/** The design's sections plus the ones its page type needs, so every design is a full page. */
function fullPage(d: Design, secs: S0[], s: Seed): S0[] {
  const t = topicOf(d.topic);
  const R = RECIPES[d.type] ?? RECIPES.demo!; const rank = (k: Kind) => { const i = R.indexOf(k); return i < 0 ? R.length : i; };
  const head = secs.filter((x) => x.kind === "nav" || x.kind === "hero"); const foot = secs.filter((x) => x.kind === "footer");
  const body = secs.filter((x) => x.kind !== "nav" && x.kind !== "hero" && x.kind !== "footer");
  const dark = head.some((x) => x.kind === "hero" && x.f.look === "dark");
  const added = new Set<S0>();
  for (const k of R) {
    if (body.some((x) => x.kind === k) || (CLOSERS.has(k) && body.some((x) => CLOSERS.has(x.kind)))) continue;
    if (k === "numbers" && head.some((x) => x.kind === "hero" && x.layout === "stats" && x.f.stats)) continue;   // the hero already shows them
    // Layouts that read badly on the dark look stay out of dark designs; plans sit on dark only on dark pages.
    const lays = layoutsFor(k).filter((l) => !(k === "cta" && l.key === "form" && d.type === "pricing") && !(dark && DARK_SKIP[k]?.includes(l.key)) && !(k === "pricing" && l.key !== (dark ? "dark" : "cards")));
    const lay = lays[hash(`${d.key}:${k}`) % lays.length]?.key ?? "default";
    const f = Object.fromEntries(Object.entries(extra(k, d.type, s, t)).filter(([key, v]) => v !== "" && FIELDS[k].some((x) => x.key === key)));
    const sec = S(k, lay, f); added.add(sec);
    // After the last section that comes earlier in the recipe; closers go last.
    let at = -1; for (let i = 0; i < body.length; i++) { if (!CLOSERS.has(k) && CLOSERS.has(body[i]!.kind)) break; if (rank(body[i]!.kind) <= rank(k)) at = i; }
    body.splice(at + 1, 0, sec);
  }
  // Light/soft rhythm on the added sections: a soft band when neither neighbour has a background of its own.
  if (!dark) body.forEach((x, i) => { if (!added.has(x) || !FIELDS[x.kind].some((f) => f.key === "bg")) return; const pv = body[i - 1], nx = body[i + 1]; if (i % 2 === 1 && !pv?.f.bg && !nx?.f.bg && !["numbers", "cta", "form"].includes(x.kind)) x.f.bg = "soft"; });
  return [...head, ...body, ...foot];
}

/** A new page from a design: real section ids; parts keyed by section position ("1.headline") re-keyed onto them.
 *  `brandColors`: keep the design's look and type but take the customer's brand color ("Use my brand colors"). */
export function fromDesign(key: string, seed: Seed, now = new Date(), o: { brandColors?: boolean } = {}) {
  const d = DESIGNS.find((x) => x.key === key) ?? DESIGNS[0]!;
  const b = d.build(seed, topicOf(d.topic));
  // Parts are keyed by section position ("1.headline"); added sections go after the hero, so those positions hold.
  const sections: Section[] = fullPage(d, b.sections, seed).map((x) => ({ ...x, f: Object.fromEntries(Object.entries(x.f).filter(([, v]) => v !== "")), id: sid() }));
  const hero = sections.find((x) => x.kind === "hero");
  if (hero && o.brandColors && hero.f.theme) hero.f.colors = "brand";
  const parts: Record<string, PartRule> = {};
  for (const [k, r] of Object.entries(b.parts ?? {})) { const [pos, f] = k.split("."); const sec = sections[Number(pos)]; if (sec && f) parts[partId(sec.id, f)] = r; }
  // Every design personalises: with no parts of its own, the customer's Claude writes the hero's headline and sub
  // for each company, so a company page is never a copy of the base page.
  if (!Object.keys(parts).length) Object.assign(parts, companyParts(sections));
  const iso = now.toISOString();
  return { name: d.name, template: d.type, design: d.key, status: "draft" as const, sections, parts, seo: { title: `${[hero?.f.headline, hero?.f.accent].filter(Boolean).join(" ")} · ${seed.you}`.replace(/\{\{[^}]*\|([^}]*)\}\}/g, "$1").replace(/[“”]/g, ""), description: hero?.f.sub?.replace(/\{\{[^}]*\|([^}]*)\}\}/g, "$1") ?? "" }, source: { kind: "template" as const }, createdAt: iso, updatedAt: iso };
}
/** The parts the customer's Claude writes per company when a page has none: the hero's headline and the line under it. */
export function companyParts(sections: Pick<Section, "id" | "kind" | "f">[]): Record<string, PartRule> {
  const h = sections.find((x) => x.kind === "hero"); if (!h) return {};
  const out: Record<string, PartRule> = {};
  const accent = h.f.accent ? ` It runs on into the colored words “${h.f.accent}”, so it must read on into them.` : "";
  if (h.f.headline !== undefined) out[partId(h.id, "headline")] = claude(`Rewrite the headline for this company: name them or the problem research found, tied to what we sell.${accent} Under 10 words.`, 80);
  if (h.f.sub !== undefined) out[partId(h.id, "sub")] = claude("One sentence on what changes for this company, from their research. No numbers we can’t source.", 160);
  return out;
}
/** Does a company page differ from the base page? Only when the customer's Claude writes parts, or the page has tags. */
export const personalises = (page: { parts: Record<string, PartRule>; sections: Pick<Section, "f">[] }) =>
  Object.values(page.parts).some((r) => r.how === "claude" || r.how === "field") || page.sections.some((s) => Object.values(s.f).some((v) => /\{\{|\{company\}|\[Company\]/.test(v ?? "")));
export const designsFor = (type: string) => DESIGNS.filter((d) => d.type === type);
/** The design's own palette (for the gallery's swatch dots). */
export const designTheme = (d: Design) => (d.build({ you: "You", offer: "Work", buyer: "" }, topicOf(d.topic)).sections.find((x) => x.kind === "hero")?.f.theme ?? "");
