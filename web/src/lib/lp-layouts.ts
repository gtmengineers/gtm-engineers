// Section layouts: each section kind has a few named layouts, drawn by lib/lp-render.ts as kind + layout. The first
// layout of a kind is its default, so pages saved before layouts existed render unchanged. A layout is a page-level
// (Base) choice: versions and company pages keep it. Fields all live in section.f; a layout shows only the fields it
// uses and keeps the rest. Pure, safe on the server and in the browser.
import type { Kind } from "./lp";

export type LayoutDef = {
  key: string; name: string; hint: string;
  /** The fields this layout shows (the right panel lists only these; the rest are kept). */
  uses: string[];
  /** Reference pages it comes from (public/lp-examples/…). */
  from?: string[];
};

const HERO_WORDS = ["eyebrow", "headline", "accent", "sub", "button", "link", "button2", "link2", "note"];
const SHOT = ["shot_title", "kpis", "rows", "image"];

export const LAYOUTS: Partial<Record<Kind, LayoutDef[]>> = {
  nav: [
    { key: "pills", name: "Section links", hint: "Logo, links as pills, button", uses: ["links", "button", "link"] },
    { key: "simple", name: "Logo + button", hint: "Nothing to click away to", uses: ["button", "link"], from: ["ads/demo/mixpanel", "exa/report/fastspring"] },
    { key: "links", name: "Plain links", hint: "Logo, text links, button", uses: ["links", "button", "link"], from: ["ads/campaign/ironclad"] },
    { key: "notice", name: "With announcement bar", hint: "A strip on top for the offer", uses: ["notice", "links", "button", "link"], from: ["ads/campaign/6sense", "ads/campaign/qualified"] },
  ],
  hero: [
    { key: "split", name: "Split · product shot", hint: "Words left, product right", uses: [...HERO_WORDS, "illo", ...SHOT] },
    { key: "center", name: "Centered · shot below", hint: "Big headline, product underneath", uses: [...HERO_WORDS, ...SHOT], from: ["ads/campaign/mixpanel", "ads/campaign/monday-com", "ads/campaign/semrush"] },
    { key: "form", name: "Form in the hero", hint: "Demo request without scrolling", uses: ["eyebrow", "headline", "accent", "sub", "points", "form_title", "fields", "button", "note"], from: ["ads/campaign/drata", "ads/campaign/loopio", "ads/campaign/bill", "ads/demo/chili-piper"] },
    { key: "logos", name: "Headline + logo wall", hint: "Proof right under the promise", uses: [...HERO_WORDS, "logos"], from: ["ads/campaign/salesloft", "ads/campaign/wiz"] },
    { key: "dark", name: "Dark gradient", hint: "Dark, glowing, product right", uses: [...HERO_WORDS, ...SHOT], from: ["ads/campaign/datadog", "ads/campaign/qualified", "ads/campaign/tipalti"] },
    { key: "picture", name: "Picture on the right", hint: "A photo or illustration", uses: [...HERO_WORDS, "illo", "image", "kpis"], from: ["one/hinge-health-google", "exa/story/unveild"] },
    { key: "video", name: "Video", hint: "Headline over a video", uses: [...HERO_WORDS, "video", "image", "shot_title", "kpis", "rows"], from: ["one/vanta-y-combinator", "ads/campaign/lattice"] },
    { key: "cobrand", name: "Co-branded (1:1)", hint: "Your logo × theirs", uses: ["partner", ...HERO_WORDS, "shot_title", "kpis", "rows"], from: ["one/notion-y-combinator", "one/vanta-y-combinator", "one/hinge-health-salesforce"] },
    { key: "stats", name: "Stats band", hint: "Headline, then the numbers", uses: [...HERO_WORDS, "stats"], from: ["ads/campaign/spotdraft", "exa/story/1mind", "exa/roi/workjam"] },
    { key: "ebook", name: "Report cover", hint: "A report or ebook, cover right", uses: [...HERO_WORDS, "meta"], from: ["ads/report/crowdstrike", "exa/report/endeavoredge", "exa/report/salesperson"] },
  ],
  logos: [
    { key: "strip", name: "Strip", hint: "One quiet row", uses: ["title", "names"] },
    { key: "grid", name: "Logo grid", hint: "Logos on tiles", uses: ["title", "names"], from: ["ads/campaign/salesloft", "exa/roi/workjam"] },
    { key: "marquee", name: "Two rows, large", hint: "A bigger, staggered wall", uses: ["title", "names"], from: ["ads/campaign/wiz", "ads/campaign/ironclad"] },
    { key: "quote", name: "Logos + quote", hint: "A customer line beside the logos", uses: ["title", "names", "quote", "who"], from: ["ads/campaign/zendesk", "ads/campaign/notion"] },
  ],
  case: [
    { key: "panel", name: "Story + numbers", hint: "Quote left, 4 numbers right", uses: ["label", "title", "body", "quote", "who", "stats", "metric"] },
    { key: "stats", name: "Numbers first", hint: "Big numbers, then the story", uses: ["label", "title", "body", "quote", "who", "stats"], from: ["exa/story/unveild", "exa/story/1mind", "ads/campaign/6sense"] },
    { key: "quote", name: "Big quote", hint: "Their words, one big number", uses: ["label", "title", "quote", "who", "stats"], from: ["exa/story/sundayapp", "ads/demo/corasystems"] },
    { key: "beforeafter", name: "Before / after", hint: "The challenge and the outcome", uses: ["label", "title", "before", "after", "stats", "quote", "who"], from: ["ads/campaign/6sense", "exa/roi/joon"] },
    { key: "three", name: "Three mini cases", hint: "Three customers, one number each", uses: ["label", "title", "cases"], from: ["ads/demo/chili-piper", "exa/story/punchb2b"] },
  ],
  benefits: [
    { key: "cards", name: "3 columns", hint: "Icon, title, one line", uses: ["title", "sub", "items"] },
    { key: "rows", name: "Alternating rows", hint: "A picture beside each point", uses: ["title", "sub", "items"], from: ["ads/report/datadog", "ads/campaign/datadog"] },
    { key: "bento", name: "Bento grid", hint: "One big tile, smaller ones", uses: ["title", "sub", "items"], from: ["ads/campaign/brex", "ads/campaign/deel"] },
    { key: "checklist", name: "Checklist", hint: "Title left, ticks right", uses: ["title", "sub", "items"], from: ["ads/campaign/conga", "switch/front-switch"] },
    { key: "icons", name: "Icon grid", hint: "Icon, title, line and sub-points", uses: ["title", "sub", "items"], from: ["framer-alytics", "leadpages-agency-sales-page-services"] },
    { key: "visual", name: "Cards with pictures", hint: "A small product picture on every card", uses: ["title", "sub", "items"], from: ["framer-alytics", "framer-atoks"] },
  ],
  speakers: [
    { key: "cards", name: "Name cards", hint: "Initials, name and role", uses: ["title", "when", "items"] },
    { key: "photos", name: "Photo cards", hint: "A big photo of each speaker", uses: ["title", "when", "items"], from: ["leadpages-webinar-masterclass", "leadpages-event-conference-saas"] },
  ],
  steps: [
    { key: "cards", name: "Numbered cards", hint: "Three numbered cards", uses: ["title", "items"] },
    { key: "line", name: "Connected steps", hint: "Numbers joined by a line", uses: ["title", "items"], from: ["ads/campaign/bill", "exa/webinar/uptiq"] },
    { key: "timeline", name: "Timeline", hint: "Week by week, down the page", uses: ["title", "items"], from: ["one/example-datadog-one", "exa/story/sundayapp"] },
    { key: "panel", name: "On a color panel", hint: "White cards on your color", uses: ["title", "items"], from: ["exa/switch/1password"] },
  ],
  quote: [
    { key: "big", name: "Single big quote", hint: "One quote, centered", uses: ["quote", "who"] },
    { key: "cards", name: "Quote cards", hint: "Three customers side by side", uses: ["title", "items"], from: ["ads/demo/chili-piper", "exa/roi/planswift"] },
    { key: "wall", name: "Wall of quotes", hint: "Many short quotes", uses: ["title", "items"], from: ["ads/campaign/notion", "exa/story/mollie"] },
    { key: "split", name: "Quote + portrait", hint: "Their face, their words", uses: ["quote", "who", "image"], from: ["exa/story/unveild", "ads/demo/conga"] },
  ],
  numbers: [
    { key: "cards", name: "Number cards", hint: "Light cards", uses: ["title", "items"] },
    { key: "band", name: "Dark band", hint: "Big numbers on dark", uses: ["title", "items"], from: ["ads/campaign/spotdraft", "ads/switch/gorgias"] },
    { key: "split", name: "Title + numbers", hint: "Title left, numbers right", uses: ["title", "items"], from: ["exa/roi/workjam"] },
    { key: "accent", name: "On your color", hint: "Numbers on your brand color", uses: ["title", "items"], from: ["exa/story/1mind"] },
  ],
  asset: [
    { key: "panel", name: "Cover, list, form", hint: "All three in one row", uses: ["edition", "title", "items", "meta", "form_title", "fields", "button", "note"] },
    { key: "cover", name: "Big cover left", hint: "The cover, then what’s inside and the form", uses: ["edition", "title", "items", "meta", "form_title", "fields", "button", "note"], from: ["exa/report/endeavoredge", "exa/report/fastspring"] },
    { key: "card", name: "Form card on color", hint: "Your color, a white form card", uses: ["edition", "title", "items", "meta", "form_title", "fields", "button", "note"], from: ["ads/report/crowdstrike", "ads/report/chartbeat"] },
    { key: "inline", name: "Inline strip", hint: "Cover, title and one email box", uses: ["edition", "title", "meta", "fields", "button", "note"], from: ["exa/report/toprankmarketing"] },
  ],
  faq: [
    { key: "list", name: "Accordion", hint: "Questions that open", uses: ["title", "items"] },
    { key: "side", name: "Title on the left", hint: "Title left, questions right", uses: ["title", "items"], from: ["ads/demo/chili-piper"] },
    { key: "grid", name: "Two columns, open", hint: "Every answer showing", uses: ["title", "items"] },
  ],
  compare: [
    { key: "table", name: "Table", hint: "Rows of us vs them", uses: ["title", "them", "rows"] },
    { key: "columns", name: "Old way vs new", hint: "Two cards side by side", uses: ["title", "them", "rows"], from: ["exa/roi/joon", "ads/campaign/6sense"] },
    { key: "highlight", name: "Highlighted column", hint: "Your column lifted out", uses: ["title", "them", "rows"], from: ["exa/switch/gleantap", "exa/switch/magnetic", "ads/switch/amplitude"] },
  ],
  cta: [
    { key: "band", name: "Color band", hint: "Full-width, one button", uses: ["title", "button", "link"] },
    { key: "card", name: "Gradient card", hint: "A card with two buttons", uses: ["title", "sub", "button", "link", "button2", "link2"], from: ["exa/roi/unibound", "exa/webinar/grip"] },
    { key: "form", name: "With email form", hint: "Their email, one click", uses: ["title", "sub", "fields", "button", "note"], from: ["ads/campaign/brex", "ads/campaign/semrush"] },
    { key: "split", name: "Dark split", hint: "Words left, buttons right", uses: ["title", "sub", "button", "link", "button2", "link2"], from: ["ads/campaign/datadog"] },
  ],
  problem: [
    { key: "center", name: "Text", hint: "A title and a paragraph", uses: ["title", "body"] },
    { key: "split", name: "Title on the left", hint: "Title left, words right", uses: ["title", "body"], from: ["exa/story/unveild"] },
    { key: "callout", name: "Callout", hint: "A tinted card with a bar", uses: ["title", "body"], from: ["exa/roi/impexdocs"] },
  ],
  form: [
    { key: "beside", name: "Form", hint: "With what they get beside it", uses: ["title", "fields", "button", "note"] },
    { key: "band", name: "On a color band", hint: "A white card on your color", uses: ["title", "fields", "button", "note"], from: ["ads/campaign/drata", "ads/demo/niagaranetworks"] },
  ],
  pricing: [
    { key: "cards", name: "Plan cards", hint: "Three plans, the middle one lifted", uses: ["title", "sub", "plans", "note"], from: ["leadpages-sales-page-service", "framer-alytics", "framer-atoks"] },
    { key: "dark", name: "Plans on dark", hint: "The same plans on a dark band", uses: ["title", "sub", "plans", "note"], from: ["framer-aligno", "leadpages-sales-page-product"] },
  ],
  footer: [
    { key: "columns", name: "Link columns", hint: "Logo, columns of links, legal line", uses: ["tagline", "links", "legal", "legal_links", "social"], from: ["framer-alytics", "framer-accretion"] },
    { key: "simple", name: "One row", hint: "Logo, a few links, legal", uses: ["links", "legal", "legal_links", "social"], from: ["unbounce-pulse-saas-resource-download", "leadpages-ebook-download"] },
    { key: "cta", name: "Closing line + links", hint: "A last call to act, then the links", uses: ["title", "button", "link", "tagline", "links", "legal", "legal_links", "social"], from: ["framer-atoks", "unbounce-apex-financial-consulting-page"] },
  ],
  video: [
    { key: "wide", name: "Wide video", hint: "Title over a big video", uses: ["title", "sub", "link", "image", "length"], from: ["one/vanta-y-combinator", "exa/webinar/getsalesman"] },
    { key: "split", name: "Text + video", hint: "Words left, video right", uses: ["title", "sub", "link", "image", "length", "button"], from: ["ads/demo/tipalti", "ads/report/chartbeat"] },
  ],
};

// Every hero layout shows the page look and, with a product shot, the product picture kind; most sections show a
// background choice.
for (const l of LAYOUTS.hero!) { l.uses.push("look"); if (l.uses.includes("shot_title")) l.uses.push("mock"); }
for (const k of ["logos", "case", "benefits", "steps", "quote", "faq", "compare", "speakers", "video", "problem"] as Kind[]) for (const l of LAYOUTS[k] ?? []) l.uses.push("bg");

/** The layouts a kind has (one default entry for kinds without a set). */
export const layoutsFor = (k: Kind): LayoutDef[] => LAYOUTS[k] ?? [{ key: "default", name: "Default", hint: "", uses: [] }];
export const defaultLayout = (k: Kind) => layoutsFor(k)[0]!.key;
/** A section's layout key: its own when valid, else the default. */
export const layoutOf = (s: { kind: Kind; layout?: string }) => (s.layout && layoutsFor(s.kind).some((l) => l.key === s.layout) ? s.layout : defaultLayout(s.kind));
export const layoutDef = (s: { kind: Kind; layout?: string }) => layoutsFor(s.kind).find((l) => l.key === layoutOf(s))!;
/** Is `key` a layout of this kind (the server keeps only these)? */
export const isLayout = (k: Kind, key: unknown) => typeof key === "string" && !!LAYOUTS[k]?.some((l) => l.key === key);
/** Does the section's layout show this field? Kinds without layouts show every field. */
export const usesField = (s: { kind: Kind; layout?: string }, key: string) => { const d = layoutDef(s); return !LAYOUTS[s.kind] || d.uses.includes(key); };
export const layoutCount = (k: Kind) => LAYOUTS[k]?.length ?? 1;
