// Personalized pages made here and hosted on the customer's subdomain. Shared by the server (render, write, serve) and
// the editor. A page is a list of sections; every text field of a section is a "part" that can stay the same for
// everyone or change per company: a field ({company}), written by the customer's Claude from research, a rule (by
// industry), or the stage.
import type { Stage } from "./abm-flow";
import { fillTags, migrateText, sizeWord } from "./abm-lp-tags";
import { foldRules, type PageVersion } from "./lp-versions";

export type Kind = "nav" | "hero" | "logos" | "asset" | "problem" | "benefits" | "steps" | "case" | "quote" | "compare" | "numbers" | "speakers" | "takeaways" | "form" | "calendar" | "tour" | "cta" | "faq" | "video" | "pricing" | "footer";
export type Section = { id: string; kind: Kind; f: Record<string, string>;
  /** The section's layout (lib/lp-layouts.ts); none = the kind's default. Page-level: versions and company pages keep it. */
  layout?: string;
  /** Hidden: on a base section, hidden for everyone (the canvas editor's eye on Base); on resolved sections, one a
   *  version hides, when the caller asked to keep them (the editor grays them). */
  hidden?: boolean };
export type How = "same" | "field" | "claude" | "rule" | "stage";
export type PartRule = { how: How; text?: string; instruction?: string; fallback?: string; rules?: { if: string; then: string }[]; byStage?: Partial<Record<Stage, string>>; max?: number };
/** A part marked by clicking on the customer's own page: where it is (a CSS selector), what it said then (so a
 *  redesign that moves it is noticed, never guessed), and what kind of change it takes. */
export type MarkKind = "text" | "image" | "link" | "block";
export type Mark = { id: string; label: string; sel: string; fp: string; kind: MarkKind; missAt?: string };
export const MARK_KIND: Record<MarkKind, string> = { text: "Text", image: "Picture", link: "Link", block: "Section (show or hide)" };
export type LpPage = {
  id: string; name: string; template: string; slug: string; status: "draft" | "live";
  sections: Section[]; parts: Record<string, PartRule>;
  /** Search & sharing: page title + description; `google: false` keeps the page off Google (default: on, once it's on
   *  the customer's own domain); `image`: an uploaded link-preview picture (storage key lp-share/…), else one is made
   *  from the headline and brand on publish. */
  seo: { title: string; description: string; google?: boolean; image?: string };
  /** Earlier addresses of a published page: each forwards (301) to the current slug. */
  oldSlugs?: string[];
  source?: { kind: "template" | "link" | "brief" | "site"; url?: string; brief?: string };
  /** A page on the customer's own site, personalized by the website tag. Parts are keyed `<mark id>.v`. */
  site?: { url: string; path: string; marks: Mark[]; ipMatch?: boolean };
  /** LinkedIn ad pages: recognise a visitor's company `after` seconds in and show their version. Off unless
   *  set; never on Google Ads pages. */
  recognize?: { after: number } | null;
  createdAt: string; updatedAt: string; publishedAt?: string;
  /** Audience versions on top of the page (lib/lp-versions.ts). Array order = priority (first wins). */
  versions?: PageVersion[];
  /** Share of anonymous visitors who match a version but are kept on the base page, to measure the lift. Default 20. */
  holdout?: number;
  /** 2 = versions model (rule/stage parts folded into versions). Set on read by migratePage. */
  model?: number;
  /** The Fernway sample's words revision (lib/lp-demo.ts SAMPLE_REV); only on the sample. */
  sampleRev?: number;
  /** The Fernway sample page (demo): its sample companies count as accounts. */
  sample?: boolean;
  /** The full-page design it was made from (lib/lp-designs.ts), if any. */
  design?: string;
  /** The row's version number, read with the page (never stored in the doc): writes that send it back fail with 409
   *  when someone saved since (the canvas editor's conflict check). */
  rev?: number;
  /** Ads → pages (lib/lp-ads.ts): which version each ad lands on. */
  ads?: import("./lp-ads").PageAd[];
  /** A live page edited since it was published: what visitors still see, until "Publish changes". */
  published?: LiveCopy;
};
/** The parts of a live page visitors see; kept apart while the page has unpublished edits. */
export const LIVE_KEYS = ["name", "slug", "sections", "parts", "seo", "versions", "holdout", "recognize", "oldSlugs", "updatedAt"] as const;
export type LiveCopy = Pick<LpPage, (typeof LIVE_KEYS)[number]>;
export const liveCopy = (p: LpPage): LiveCopy => structuredClone(Object.fromEntries(LIVE_KEYS.filter((k) => p[k] !== undefined).map((k) => [k, p[k]]))) as LiveCopy;
/** The page as visitors see it now: the published copy while there are unpublished edits. */
export const asLive = (p: LpPage): LpPage => { const { published, rev: _rev, ...rest } = p; return published ? { ...rest, ...published } : rest; };
export type LpVersion = {
  pageId: string; accountId: string; status: "writing" | "draft" | "approved" | "waiting" | "failed";
  values: Record<string, string>; why: Record<string, string>; flags: string[]; edited: string[]; at: string; error?: string;
};
/** What a page knows about one company when it fills the parts. */
export type LpAccount = { id: string; name: string; domain: string; /** The account's CRM company id (HubSpot), when ABM found it there: Results matches CRM deals by it first. */ crmId?: string; /** Its Zoho CRM Accounts id, when linked. */ zohoId?: string;
  /** Server only (Results' meeting match): its people's email addresses. Never sent to the browser. */ emails?: string[]; industry?: string; employees?: number; stage?: Stage; angle?: string; facts?: { text: string; source?: string }[];
  /** Values for the personalization tags, keyed like "company.city"; a missing key means no value. */
  tags?: Record<string, string> };

/** Each section's editable fields. `list`: one item per line; "a | b" splits an item into columns. */
export const FIELDS: Record<Kind, { key: string; label: string; long?: boolean; list?: boolean; link?: boolean }[]> = {
  nav: [{ key: "links", label: "Links (Label | #section)", list: true }, { key: "button", label: "Button" }, { key: "link", label: "Button link", link: true }, { key: "notice", label: "Announcement bar" }],
  hero: [{ key: "eyebrow", label: "Small line above" }, { key: "headline", label: "Headline" }, { key: "accent", label: "Colored end of the headline" }, { key: "sub", label: "Line under it", long: true }, { key: "button", label: "Button" }, { key: "link", label: "Button link", link: true }, { key: "button2", label: "Second button" }, { key: "link2", label: "Second button link", link: true }, { key: "note", label: "Under the buttons (Prepared for…)" }, { key: "image", label: "Picture (link to an image)", link: true }, { key: "illo", label: "Illustration (factory, bank, office, none)" },
    { key: "shot_title", label: "Product shot title" }, { key: "kpis", label: "Product shot numbers (1,284 | Contracts read)", list: true }, { key: "rows", label: "Product shot rows (Title | detail | Flag | ok/warn/risk)", list: true },
    // Used by some layouts only (lib/lp-layouts.ts); kept when the layout changes.
    { key: "points", label: "Checklist (one per line)", list: true }, { key: "form_title", label: "Form title" }, { key: "fields", label: "Form fields", list: true },
    { key: "stats", label: "Numbers (80% | Faster reviews)", list: true }, { key: "logos", label: "Logos (names or logo links)", list: true }, { key: "partner", label: "Their name (co-brand)" },
    { key: "video", label: "Video link", link: true }, { key: "meta", label: "Under the cover title (2026 · 32 pages)" },
    { key: "mock", label: "Product picture (dashboard, analytics, pipeline, mobile, report, calendar, map, chat, table)" }, { key: "look", label: "Page style (classic, warm, slate, soft, paper, dark)" },
    { key: "theme", label: "Design colors and type (a design palette)" }, { key: "colors", label: "Colors (design, or brand for yours)" }],
  logos: [{ key: "title", label: "Title" }, { key: "names", label: "Company names or logo links", list: true }, { key: "quote", label: "Quote", long: true }, { key: "who", label: "Who said it (Name · Role, Company)" }, { key: "image", label: "Their photo (link)", link: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  asset: [{ key: "edition", label: "Edition (on the cover)" }, { key: "title", label: "Title" }, { key: "items", label: "What’s inside", list: true }, { key: "meta", label: "Under the cover title" }, { key: "form_title", label: "Form title" }, { key: "fields", label: "Form fields", list: true }, { key: "button", label: "Button" }, { key: "note", label: "Under the button" }],
  problem: [{ key: "title", label: "Title" }, { key: "body", label: "Text", long: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  benefits: [{ key: "title", label: "Title" }, { key: "sub", label: "Line under the title" }, { key: "items", label: "Benefits (Title | text | picture link | point; point)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  steps: [{ key: "title", label: "Title" }, { key: "items", label: "Steps (Title | text)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  case: [{ key: "label", label: "Label" }, { key: "title", label: "Title" }, { key: "body", label: "Story", long: true }, { key: "metric", label: "The number" }, { key: "quote", label: "Quote", long: true }, { key: "who", label: "Who said it (Name · Role)" }, { key: "stats", label: "Numbers (4 days → 9 hrs | per NDA review)", list: true },
    { key: "before", label: "Before", long: true }, { key: "after", label: "After", long: true }, { key: "cases", label: "Mini cases (Company | 3x | what changed | picture link)", list: true }, { key: "image", label: "Their photo (link)", link: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  quote: [{ key: "quote", label: "Quote", long: true }, { key: "who", label: "Who said it" }, { key: "image", label: "Portrait (link to a photo)", link: true },
    { key: "title", label: "Title" }, { key: "items", label: "Quotes (Quote | Name · Role, Company | photo link)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  compare: [{ key: "title", label: "Title" }, { key: "them", label: "The other option" }, { key: "rows", label: "Rows (Thing | Us | Them)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  numbers: [{ key: "title", label: "Title" }, { key: "items", label: "Numbers (40% | what it means)", list: true }],
  speakers: [{ key: "title", label: "Title" }, { key: "when", label: "Date and time" }, { key: "items", label: "Speakers (Name | Role | photo link)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  takeaways: [{ key: "title", label: "Title" }, { key: "items", label: "Takeaways", list: true }],
  form: [{ key: "title", label: "Title" }, { key: "fields", label: "Form fields", list: true }, { key: "button", label: "Button" }, { key: "note", label: "Under the button" }],
  calendar: [{ key: "title", label: "Title" }, { key: "who", label: "Who they meet" }, { key: "link", label: "Booking link", link: true }, { key: "button", label: "Button" }],
  tour: [{ key: "title", label: "Title" }, { key: "link", label: "Tour link", link: true }, { key: "button", label: "Button" }],
  cta: [{ key: "title", label: "Title" }, { key: "button", label: "Button" }, { key: "link", label: "Button link", link: true },
    { key: "sub", label: "Line under the title" }, { key: "button2", label: "Second button" }, { key: "link2", label: "Second button link", link: true }, { key: "fields", label: "Form fields", list: true }, { key: "note", label: "Under the button" }],
  faq: [{ key: "title", label: "Title" }, { key: "items", label: "Questions (Question | answer)", list: true }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
  pricing: [{ key: "title", label: "Title" }, { key: "sub", label: "Line under the title" }, { key: "plans", label: "Plans (Name | $49 | per month | Feature; Feature | Button | featured)", list: true }, { key: "note", label: "Under the plans" }],
  footer: [{ key: "tagline", label: "Line under the logo" }, { key: "links", label: "Links (Column | Label | link)", list: true }, { key: "legal", label: "Legal line (© 2026 Your company, Inc.)" }, { key: "legal_links", label: "Legal links (Privacy | /privacy)", list: true }, { key: "social", label: "Social links (one per line)", list: true },
    { key: "title", label: "Closing line" }, { key: "button", label: "Button" }, { key: "link", label: "Button link", link: true }],
  video: [{ key: "title", label: "Title" }, { key: "sub", label: "Line under the title" }, { key: "link", label: "Video link (YouTube, Vimeo, Loom…)", link: true }, { key: "image", label: "Cover picture (link to an image)", link: true }, { key: "length", label: "Length (2:14)" }, { key: "button", label: "Button" }, { key: "bg", label: "Background (white, soft, tint, dark)" }],
};
export const KIND_LABEL: Record<Kind, string> = { nav: "Top bar", asset: "Ebook and form", hero: "Top of the page", logos: "Logo bar", problem: "The problem", benefits: "Benefits", steps: "How it works", case: "Customer story", quote: "Testimonials", compare: "Comparison", numbers: "Numbers", speakers: "Speakers", takeaways: "What’s inside", form: "Form", calendar: "Book a time", tour: "Product tour", cta: "Closing button", faq: "Questions", video: "Video", pricing: "Pricing", footer: "Footer" };

export const partId = (sectionId: string, key: string) => `${sectionId}.${key}`;
export const lines = (s: string | undefined) => String(s ?? "").split("\n").map((x) => x.trim()).filter(Boolean);
export const cells = (s: string) => s.split("|").map((x) => x.trim());

// ---- templates -------------------------------------------------------------------------------------------------------
/** Words a template starts with, from the customer's own facts (Who you sell to, their site). */
export type Seed = { you: string; offer: string; buyer: string; proofTitle?: string; proofBody?: string; proofMetric?: string; customers?: string[]; competitor?: string };
type Tpl = { key: string; name: string; what: string; stages: Stage[]; cta: string; why: string; examples: { label: string; url: string }[];
  build: (s: Seed) => { sections: Omit<Section, "id">[]; parts: Record<string, PartRule> } };
/** A section; `layout` (lib/lp-layouts.ts) picks how it's drawn (none = the kind's default). */
const S = (kind: Kind, f: Record<string, string>, layout?: string): Omit<Section, "id"> => ({ kind, f, ...(layout ? { layout } : {}) });
const logos = (s: Seed) => (s.customers?.length ? s.customers : ["[Customer 1]", "[Customer 2]", "[Customer 3]", "[Customer 4]"]).slice(0, 6).join("\n");
const proof = (s: Seed, layout?: string) => S("case", { label: "Customer story", title: s.proofTitle || "[Customer] cut [problem] by [result]", body: s.proofBody || "[Two lines: what they had before, what changed, how fast.]", metric: s.proofMetric || "[Result]" }, layout);
// Parts are keyed by section position ("s0.headline") at build time and re-keyed to real section ids when the page is made.
const claude = (instruction: string, max = 90): PartRule => ({ how: "claude", instruction, max });
/** A part whose words carry tags ({{company.name|your team}}); `fallback` replaces the whole line when a tag with no fallback has no value. */
const field = (fallback?: string): PartRule => ({ how: "field", ...(fallback ? { fallback } : {}) });

export const TEMPLATES: Tpl[] = [
  { key: "one", name: "1:1 account page", what: "Made for one company: their name with yours, their initiative, peers from their industry, how you’d work together.", stages: ["sales", "opportunity"], cta: "Book time with your rep", why: "Pattern from 1:1 ABM microsites", examples: [{ label: "B2B page swipe file", url: "https://tojupiter.com/b2b-saas-landing-page-swipe-file/" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: `For {{company.name|your team}} × ${s.you}`, headline: `${s.offer} for {{company.name|your team}}`, sub: `What we’d do for {{company.name|your team}} in the first 90 days.`, button: "Book time with us", link: "#book", note: "Made for {{person.first_name|you}} and the {{company.name|your}} team", partner: "{{company.name|Your team}}" }, "cobrand"),
      S("logos", { title: "Teams like {{company.name|yours}} already use it", names: logos(s) }, "grid"),
      S("benefits", { title: "What we’d do for {{company.name|you}}", items: "Find every contract | One list, with owners and dates\nNever miss a renewal | Reminders before every notice date\nSee what you spend | Contract value by team and vendor" }),
      proof(s, "stats"),
      S("steps", { title: "How we’d work together", items: "Week 1 | We load your contracts\nWeek 2 | Your team sees every renewal\nWeek 4 | First renewal handled on time" }, "timeline"),
      S("calendar", { title: "Talk it through", who: "Your account lead", link: "", button: "Book a time" }),
    ], parts: { "s0.eyebrow": field(`From ${s.you}`), "s0.headline": claude("Name the company and the problem research found, tied to what we sell. Under 12 words.", 80), "s0.sub": claude("One sentence on what changes for them in 90 days, from their research. No numbers we can’t source.", 160), "s3.title": { how: "rule", rules: [] } } }) },
  { key: "demo", name: "Demo request", what: "An outcome headline that names the buyer, what the demo covers in 3 lines, a short form with proof beside it.", stages: ["interested", "sales"], cta: "Book a demo · 3–4 fields", why: "Pattern from leading demo pages", examples: [{ label: "vanta.com/demo", url: "https://www.vanta.com/demo" }, { label: "wiz.io/demo", url: "https://www.wiz.io/demo" }],
    build: (s) => ({ sections: [
      // The form sits in the hero: what the demo covers as ticks beside it.
      S("hero", { eyebrow: "", headline: `${s.offer}, without the busywork`, sub: "A 20-minute demo for {{company.name|your team}}.", button: "Book a demo", link: "#form", note: "We reply within one business day.",
        points: "Where every contract sits, in one list\nHow reminders reach the right owner\nWhat it takes to get started", form_title: "Book your demo", fields: "Work email\nCompany\nTeam size" }, "form"),
      S("logos", { title: "Trusted by", names: logos(s) }),
      S("quote", { quote: "[A short quote from a customer about the result.]", who: "[Name, title, company]" }),
    ], parts: { "s0.headline": claude("An outcome headline that names the company and what they’d get. Under 10 words.", 70), "s0.sub": field(`A 20-minute demo for ${s.buyer || "your team"}.`) } }) },
  { key: "report", name: "Report download", what: "An industry report or guide: cover, 3–5 takeaways, a 2–3 field form, who wrote it.", stages: ["target", "aware"], cta: "Get the report", why: "Pattern from report pages behind LinkedIn ads", examples: [{ label: "Report pages, teardown", url: "https://www.klientboost.com/landing-pages/b2b-landing-pages/" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "For {{company.industry}} teams", headline: "The [year] [topic] report", sub: "What [number] teams told us about [topic], and what the best ones do differently.", button: "Get the report", link: "#form", note: "", meta: "[Year] · [pages] pages" }, "ebook"),
      S("takeaways", { title: "What’s inside", items: "[Takeaway 1]\n[Takeaway 2]\n[Takeaway 3]\n[Takeaway 4]" }),
      S("form", { title: "Get your copy", fields: "Work email\nCompany", button: "Send me the report", note: "" }),
      S("logos", { title: "Read by teams at", names: logos(s) }),
    ], parts: { "s0.headline": { how: "rule", rules: [], fallback: "" }, "s0.eyebrow": field("Free report") } }) },
  { key: "webinar", name: "Webinar or event", what: "Title and date, speakers, what they’ll learn, seats held for their team.", stages: ["aware", "interested"], cta: "Save my seat", why: "Pattern from large B2B webinar pages", examples: [{ label: "Webinar page examples", url: "https://blog.hubspot.com/marketing/webinar-landing-page" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "Seats held for {{company.name}}", headline: "[Session title]", sub: "[Date] · [Time] · 45 minutes", button: "Save my seat", link: "#form", note: "" }, "video"),
      S("speakers", { title: "Speakers", when: "[Date and time]", items: "[Name] | [Role, company]\n[Name] | [Role, company]" }),
      S("takeaways", { title: "You’ll learn", items: "[Point 1]\n[Point 2]\n[Point 3]" }),
      S("form", { title: "Save your seat", fields: "Work email", button: "Save my seat", note: "" }, "band"),
      S("logos", { title: "Who came last time", names: logos(s) }),
    ], parts: { "s0.eyebrow": field("Live session") } }) },
  { key: "switch", name: "Switch from a competitor", what: "What holds them back, a side-by-side table, a switcher’s quote, a 3-step move.", stages: ["interested"], cta: "Book a demo or try it", why: "Pattern from “vs” pages; naming a competitor needs your yes", examples: [{ label: "front.com vs Zendesk", url: "https://front.com/lp/vs-zendesk" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "", headline: `${s.competitor || "[Competitor]"} holding you back?`, sub: `Teams switch to ${s.you} for [reason 1] and [reason 2].`, button: "Book a demo", link: "#form", note: "", logos: logos(s) }, "logos"),
      S("compare", { title: `${s.you} vs ${s.competitor || "[Competitor]"}`, them: s.competitor || "[Competitor]", rows: "[Thing] | ✓ | –\n[Thing] | ✓ | ✓\n[Thing] | ✓ | –" }, "highlight"),
      S("quote", { quote: "[A quote from someone who switched.]", who: "[Name, title, company]" }, "split"),
      S("steps", { title: "Switching takes 3 steps", items: "Export | [What they do]\nImport | [What we do]\nGo live | [How long]" }, "line"),
      S("cta", { title: "See it with your contracts", button: "Book a demo", link: "#form", sub: "", button2: "", link2: "" }, "card"),
    ], parts: {} }) },
  { key: "roi", name: "Business case (ROI)", what: "Inputs filled from what we know about them, the result shown at once, the full case behind an email.", stages: ["interested", "opportunity"], cta: "Get the full business case", why: "Pattern from ROI-calculator pages", examples: [{ label: "ROI page examples", url: "https://www.vezadigital.com/post/best-b2b-landing-page-examples" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "", headline: "What {{company.name|your team}} could save", sub: "Based on [your inputs]. Change them to see your own number.", button: "Get the full business case", link: "#form", note: "" }),
      S("numbers", { title: "Your estimate", items: "[Hours] | hours a month back\n[Amount] | renewals not missed\n[Weeks] | to get started" }, "band"),
      proof(s),
      S("form", { title: "Get the full business case", fields: "Work email", button: "Send it to me", note: "" }, "band"),
    ], parts: { "s0.headline": field() } }) },
  { key: "story", name: "Customer story", what: "How a company like them got a result: 3 numbers, the story, a quote, then “see it for you”.", stages: ["interested", "sales"], cta: "See it for your team", why: "Pattern from industry customer-story pages", examples: [{ label: "Customer story examples", url: "https://www.vezadigital.com/post/best-b2b-landing-page-examples" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "Customer story", headline: s.proofTitle || "How [customer] got [result]", sub: "[One line of context: who they are, what they needed.]", button: "See it for your team", link: "#book", note: "", illo: "office" }, "picture"),
      S("numbers", { title: "", items: `${s.proofMetric || "[Number]"} | [what it means]\n[Number] | [what it means]\n[Number] | [what it means]` }, "band"),
      S("problem", { title: "The challenge", body: s.proofBody || "[What wasn’t working, in their words.]" }, "split"),
      S("quote", { quote: "[Their quote]", who: "[Name, title]" }, "split"),
      S("cta", { title: "See what it would do for {{company.name|you}}", button: "Book a time", link: "#book" }, "card"),
    ], parts: { "s4.title": field() } }) },
  { key: "qualify", name: "Qualifying steps", what: "Asks what they want to fix and how soon, then contact details, then a calendar.", stages: ["aware", "interested"], cta: "Book a time (after 2 questions)", why: "Pattern from multi-step pages on paid social", examples: [{ label: "Multi-step pages, swipe file", url: "https://tojupiter.com/b2b-saas-landing-page-swipe-file/" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "", headline: "[The problem], sorted", sub: "Two quick questions, then pick a time.", button: "Start", link: "#form", note: "" }),
      S("form", { title: "What do you want to fix first?", fields: "What do you want to fix? (Missed renewals / Finding contracts / Spend)\nHow soon? (This month / This quarter / Later)\nWork email", button: "Pick a time", note: "" }, "band"),
      S("logos", { title: "Teams that did it", names: logos(s) }, "grid"),
    ], parts: {} }) },
  { key: "try", name: "Try it now", what: "The product itself, clickable, no form. One button after the tour, “no card needed” beside it.", stages: ["aware", "interested"], cta: "Start free", why: "Pattern from interactive-demo pages", examples: [{ label: "try.ramp.com", url: "https://try.ramp.com" }],
    build: (s) => ({ sections: [
      S("hero", { eyebrow: "", headline: `See ${s.you} in 2 minutes`, sub: "Click through the real product. No form.", button: "Start the tour", link: "#tour", note: "No card needed" }, "center"),
      S("tour", { title: "", link: "", button: "Open the tour" }),
      S("cta", { title: "Ready to try it with your own data?", button: "Start free", link: "" }, "split"),
    ], parts: {} }) },
];

let n = 0;
export const sid = () => `s${Date.now().toString(36)}${(n++).toString(36)}`;
/** A new page from a template: real section ids, parts re-keyed onto them. */
export function fromTemplate(key: string, seed: Seed, now = new Date()): Omit<LpPage, "id" | "slug"> {
  const t = TEMPLATES.find((x) => x.key === key) ?? TEMPLATES[1]!;
  const b = t.build(seed);
  const sections = b.sections.map((x) => ({ ...x, id: sid() }));
  const parts: Record<string, PartRule> = {};
  for (const [k, r] of Object.entries(b.parts)) { const [pos, f] = k.split("."); const sec = sections[Number(pos!.slice(1))]; if (sec && f) parts[partId(sec.id, f)] = r; }
  const iso = now.toISOString();
  return { name: t.name, template: t.key, status: "draft", sections, parts, seo: { title: `${b.sections[0]?.f.headline ?? t.name} · ${seed.you}`, description: b.sections[0]?.f.sub ?? "" }, source: { kind: "template" }, createdAt: iso, updatedAt: iso };
}

// ---- filling the parts for one company -------------------------------------------------------------------------------
/** Tag values for one account: what research and enrichment found (a.tags), with the basics always there. */
export function tagValues(a: LpAccount, you: string): Record<string, string> {
  const base: Record<string, string | undefined> = { "company.name": a.name, "company.website": a.domain, "company.industry": a.industry, "company.size": sizeWord(a.employees), "you.name": you };
  return Object.fromEntries(Object.entries({ ...base, ...(a.tags ?? {}) }).filter((e): e is [string, string] => !!e[1]));
}
/** Tagged words filled for one account; null when a tag with no fallback has no value (so the part's fallback is used). */
export function fillField(text: string, a: LpAccount, you: string): string | null {
  const r = fillTags(migrateText(text), tagValues(a, you));
  return r.missing.length ? null : r.text;
}
/** Values for every non-AI part (tags, rules, stage), with why. AI parts are filled by the writer. */
export function computed(page: LpPage, a: LpAccount, you: string): { values: Record<string, string>; why: Record<string, string> } {
  const values: Record<string, string> = {}, why: Record<string, string> = {};
  const vals = tagValues(a, you);
  const fill = (t: string) => fillTags(migrateText(t), vals);
  for (const [id, r] of Object.entries(page.parts)) {
    if (r.how === "field") {
      const f = fill(r.text ?? original(page, id));
      if (!f.missing.length) { values[id] = f.text; why[id] = f.fallbacks.length ? `Tags · fallback for ${f.fallbacks.join(", ")}` : "Tags"; }
      else if (r.fallback) { values[id] = fill(r.fallback).text; why[id] = `Fallback: no ${f.missing.join(", ")}`; }
      else { values[id] = f.text; why[id] = `Missing: ${f.missing.join(", ")}`; }
    }
    if (r.how === "rule") { const hit = (r.rules ?? []).find((x) => x.if && (a.industry ?? "").toLowerCase().includes(x.if.toLowerCase())); if (hit) { values[id] = fill(hit.then).text; why[id] = `Rule: industry is ${hit.if}`; } }
    if (r.how === "stage" && a.stage && r.byStage?.[a.stage]) { values[id] = fill(r.byStage[a.stage]!).text; why[id] = `Rule: stage ${a.stage}`; }
  }
  return { values, why };
}
/** An old page read the new way (on read, nothing rewritten until saved): "[Company]" and "{company}" become tags; a
 *  part's own tagged text moves into the field itself. */
export function migratePage<T extends Pick<LpPage, "sections" | "parts">>(page: T): T {
  const p = structuredClone(page);
  for (const s of p.sections) for (const k of Object.keys(s.f)) s.f[k] = migrateText(s.f[k] ?? "");
  const seo = (p as { seo?: LpPage["seo"] }).seo; if (seo) { seo.title = migrateText(seo.title ?? ""); seo.description = migrateText(seo.description ?? ""); }
  for (const [id, r] of Object.entries(p.parts)) {
    if (r.how === "field" && r.text) { const [sec, key] = id.split("."); const s = p.sections.find((x) => x.id === sec); if (s && key) { s.f[key] = migrateText(r.text); delete r.text; } }
    if (r.fallback) r.fallback = migrateText(r.fallback);
    for (const x of r.rules ?? []) x.then = migrateText(x.then);
    for (const st of Object.keys(r.byStage ?? {}) as Stage[]) r.byStage![st] = migrateText(r.byStage![st] ?? "");
  }
  // "Rule by industry" and "By funnel stage" parts become audience versions (lib/lp-versions.ts foldRules).
  return foldRules(p as T & { versions?: PageVersion[]; updatedAt?: string });
}
/** The text a part shows: the company's value, else the page's own. */
/** The words a part has before any change: a section field, or what a marked part said when it was marked. */
export const original = (page: LpPage, id: string) => { const [sec, key] = id.split("."); return page.site?.marks.find((m) => m.id === sec)?.fp ?? page.sections.find((s) => s.id === sec)?.f[key!] ?? ""; };
export const shown = (page: LpPage, values: Record<string, string> | null, sectionId: string, key: string) => {
  const v = values?.[partId(sectionId, key)];
  return v !== undefined && v !== "" ? v : page.sections.find((s) => s.id === sectionId)?.f[key] ?? "";
};
/** Checks on a company's version: the name spelled right, no unsourced numbers, length, no brackets left, no competitor. */
export function checkVersion(page: LpPage, a: LpAccount, values: Record<string, string>, competitors: string[] = []): string[] {
  const out: string[] = []; const facts = (a.facts ?? []).map((f) => f.text).join(" ") + " " + (a.angle ?? "");
  for (const [id, v] of Object.entries(values)) {
    const r = page.parts[id]; if (!r) continue;
    const label = partLabel(page, id);
    if (r.max && v.length > r.max) out.push(`${label}: too long (${v.length}/${r.max})`);
    if (/\[[^\]]*\]|\{[a-z]+\}|\{\{/.test(v)) out.push(`${label}: a blank is left`);
    if (r.how === "claude") {
      for (const num of v.match(/\d[\d,.]*%?/g) ?? []) if (!facts.includes(num.replace(/%$/, ""))) { out.push(`${label}: a number with no source (${num})`); break; }
      const named = competitors.find((c) => c && v.toLowerCase().includes(c.toLowerCase().split(".")[0]!)); if (named) out.push(`${label}: names a competitor`);
      if (/\b(Inc|Ltd|LLC)\b/.test(v) === false && a.name && v.toLowerCase().includes(a.name.toLowerCase().slice(0, 4)) && !v.includes(a.name)) out.push(`${label}: company name spelled differently`);
    }
  }
  return out;
}
export function partLabel(page: LpPage, id: string): string {
  const [sec, key] = id.split(".");
  const m = page.site?.marks.find((x) => x.id === sec); if (m) return m.label; const s = page.sections.find((x) => x.id === sec);
  return s ? `${KIND_LABEL[s.kind]} · ${FIELDS[s.kind].find((f) => f.key === key)?.label ?? key}` : id;
}
export const slugify = (s: string) => s.toLowerCase().normalize("NFKD").replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "page";
