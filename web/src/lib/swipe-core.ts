// Swipe files: the shapes and input rules shared by the browser store (lib/swipe.ts) and the server (extension
// saves). No "use client" here, so server routes can use cleanInput and guessType too.
export type SwipeType = "post" | "ad" | "page" | "image" | "email" | "thread" | "video";
export const TYPES: [SwipeType, string, string][] = [
  ["post", "LinkedIn post", "at"], ["ad", "Ad", "megaphone"], ["page", "Web page", "globe"], ["image", "Image", "image"],
  ["email", "Email", "mail"], ["thread", "Thread", "chat"], ["video", "Video", "play"],
];
export const typeLabel = (t: SwipeType) => TYPES.find((x) => x[0] === t)?.[1] ?? "Saved";
export const typeIcon = (t: SwipeType) => TYPES.find((x) => x[0] === t)?.[2] ?? "bookmark";

/** What the site does with a saved thing: one group per agent it feeds. A folder can pin its group; otherwise the
 * item's kind decides.
 */
export type SwipeGroup = "social" | "ads" | "pages" | "emails" | "outbound";
export const GROUPS: { id: SwipeGroup; label: string; hint: string; icon: string; agent: string }[] = [
  { id: "social", label: "LinkedIn & social", hint: "Post hooks, carousels, threads", icon: "at", agent: "LinkedIn" },
  { id: "ads", label: "Ads & creatives", hint: "Ads, images, videos", icon: "megaphone", agent: "Creatives" },
  { id: "pages", label: "Pages & SEO", hint: "Landing pages, articles, pricing", icon: "globe", agent: "Search & AI" },
  { id: "emails", label: "Newsletters & emails", hint: "Issues, subject lines, welcome emails", icon: "mail", agent: "Newsletter" },
  { id: "outbound", label: "Outbound", hint: "Cold emails, sequences, first lines", icon: "send", agent: "Outbound" },
];
export const BY_TYPE: Record<SwipeType, SwipeGroup> = { post: "social", thread: "social", ad: "ads", image: "ads", video: "ads", page: "pages", email: "emails" };

export type Folder = { id: string; name: string; at: number; group?: SwipeGroup };
export type SwipeItem = {
  id: string; folder: string; type: SwipeType; title: string; url: string; text?: string; image?: string;
  note?: string; tags: string[]; by: string; at: number; source?: "extension" | "app" | "x" | "instagram";
  /** The source's own id (tweet id, Instagram post URL), so a re-import never duplicates. */
  extId?: string;
  /** The picture taken by the extension (or pasted in the app), as a storage key; shown via /api/swipe/file. */
  shot?: string; shotW?: number; shotH?: number;
  /** Other boards it's also in (ids), and the ad's video when the extension saved one (storage key). */
  also?: string[]; video?: string;
  /** The tags were picked automatically (the person can still edit them); `why` is the one-line read built from them. */
  auto?: boolean; why?: string;
};

// ---- Auto-tags ------------------------------------------------------------------------------------------------------
/** Where it's from, decided in code from the address. */
export function platformOf(url: string): string {
  const u = url.toLowerCase();
  if (/linkedin\.com/.test(u)) return "LinkedIn";
  if (/facebook\.com|instagram\.com|fb\.com|meta\.com/.test(u)) return "Meta";
  if (/adstransparency\.google|google\.com/.test(u)) return "Google";
  if (/(^|\/\/|\.)(x|twitter)\.com/.test(u)) return "X";
  if (/youtube\.com|youtu\.be/.test(u)) return "YouTube";
  if (/tiktok\.com/.test(u)) return "TikTok";
  if (/reddit\.com/.test(u)) return "Reddit";
  if (/mail\.google\.com|outlook\.|substack\.com|beehiiv|milled\.com|reallygoodemails/.test(u)) return "Email";
  return "Web";
}
/** The patterns a marketer looks for, in their words. Each is a yes/no judgment over the saved text. */
export const PATTERNS: { tag: string; ask: string }[] = [
  { tag: "Number hook", ask: "The opening line or headline leads with a specific number or figure." },
  { tag: "Contrarian", ask: "It opens with a contrarian or unpopular opinion, or says common advice is wrong." },
  { tag: "List", ask: "It is structured as a numbered list or a list of tips, steps or items." },
  { tag: "Before / after", ask: "It contrasts a before and an after, or a problem and the result." },
  { tag: "Social proof", ask: "It shows proof: customer counts, logos, ratings, results, or a well-known customer." },
  { tag: "Customer story", ask: "It tells a specific customer's story or case study." },
  { tag: "Founder story", ask: "It is a personal or founder story told in the first person." },
  { tag: "How-to", ask: "It teaches how to do something, step by step." },
  { tag: "Data", ask: "It is built around research, a statistic, a survey or a benchmark." },
  { tag: "Offer", ask: "It makes a concrete offer: free trial, discount, demo, no card needed, limited time." },
  { tag: "Question", ask: "It opens or ends with a question to the reader." },
  { tag: "Comparison", ask: "It compares against a competitor, an alternative or the old way." },
  { tag: "Pricing", ask: "It is about pricing or shows a pricing table or plans." },
  { tag: "Free resource", ask: "It offers a template, checklist, guide, tool or other free resource." },
  { tag: "Product demo", ask: "It shows the product working, a feature, or a screenshot of the product." },
  { tag: "Humor", ask: "It uses humor, a meme or a joke." },
  { tag: "Event", ask: "It promotes an event, webinar, launch or live session." },
];
/** One line on why it works, built from the tags in code (our AI never writes). */
export function whyFromTags(tags: string[]): string {
  const say: Record<string, string> = {
    "Number hook": "a specific number up front", Contrarian: "a contrarian hook", List: "a list people save", "Before / after": "a clear before and after",
    "Social proof": "proof early", "Customer story": "a real customer story", "Founder story": "a first-person story", "How-to": "teaches something useful",
    Data: "real data", Offer: "one clear, low-risk offer", Question: "a question that pulls replies", Comparison: "a sharp comparison",
    Pricing: "plain pricing", "Free resource": "a free resource as the hook", "Product demo": "shows the product working", Humor: "humor", Humour: "humor", Event: "a dated reason to act",
  };
  const bits = tags.map((t) => say[t]).filter(Boolean).slice(0, 2) as string[];
  if (!bits.length) return "";
  const s = bits.join(" + ");
  return s[0]!.toUpperCase() + s.slice(1) + ".";
}
export type Imports = { x?: { syncDaily?: boolean; last?: number; count?: number; demo?: boolean; handle?: string }; instagram?: { last?: number; count?: number } };
/** Folder/group analyses: counted per day per workspace; the last result per scope is kept. */
export type Analysis = { scope: string; n: number; line: string; points: string[]; at: number };

export const groupOf = (i: SwipeItem, folders: Folder[]): SwipeGroup => folders.find((f) => f.id === i.folder)?.group ?? BY_TYPE[i.type] ?? "pages";


/** Guess the kind of thing from its address (the extension sends only a URL, a title and maybe an image or text). */
export function guessType(url: string, image?: string, text?: string): SwipeType {
  const u = url.toLowerCase();
  if (/linkedin\.com\/(posts|feed\/update)/.test(u)) return "post";
  if (/(facebook\.com\/ads\/library|adstransparency\.google|linkedin\.com\/ad-library|library\.tiktok\.com)/.test(u)) return "ad";
  if (/(x\.com|twitter\.com)\/.+\/status/.test(u) || /threads\.net/.test(u)) return "thread";
  if (/(youtube\.com\/watch|youtu\.be|vimeo\.com|loom\.com)/.test(u)) return "video";
  if (/mail\.google\.com|really\s*good\s*emails|milled\.com/.test(u)) return "email";
  if (image && !text) return "image";
  return "page";
}
export const domainOf = (url: string) => { try { return new URL(url).hostname.replace(/^www\./, ""); } catch { return url; } };

/** Input rules for anything saved (the extension's hand-off is untrusted: any site could craft a /swipe/save link).
 * http(s) only for links and images, length caps, control characters stripped, secret-looking query params dropped. */
export const LIMITS = { url: 2048, image: 2048, title: 300, text: 5000, note: 1000, folder: 80, tags: 10, tag: 40 };
const SECRET = /^(token|access_token|id_token|key|api_key|apikey|code|session|sessionid|sid|auth|password|pass|secret|signature|sig)$/i;
const clean = (v: unknown, max: number) => String(v ?? "").replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]/g, "").trim().slice(0, max);
/** A safe http(s) address with secret-looking params removed, or "" if it isn't one. */
export function safeUrl(v: unknown, max = LIMITS.url): string {
  const raw = clean(v, 4096); if (!raw) return "";
  let u: URL; try { u = new URL(raw); } catch { return ""; }
  if (u.protocol !== "http:" && u.protocol !== "https:") return "";
  if (u.username || u.password) { u.username = ""; u.password = ""; }
  for (const k of [...u.searchParams.keys()]) if (SECRET.test(k)) u.searchParams.delete(k);
  const out = u.toString(); return out.length > max ? "" : out;
}
export type SwipeInput = { url: string; title: string; type?: SwipeType; image?: string; text?: string; note?: string; tags: string[]; folder: string };
/** Validates and trims a save request. Returns the clean input, or the reason it can't be saved. */
export function cleanInput(raw: Record<string, unknown>): { ok: true; v: SwipeInput } | { ok: false; why: string } {
  const url = safeUrl(raw.url);
  if (!url) return { ok: false, why: "Only web addresses (http or https) can be saved" };
  // The extension caps every field, so anything over a cap came from a crafted link: refuse it rather than trim it.
  for (const k of ["title", "text", "note", "folder"] as const) if (String(raw[k] ?? "").length > LIMITS[k]) return { ok: false, why: `That ${k} is too long to save` };
  if (raw.image && !safeUrl(raw.image, LIMITS.image)) return { ok: false, why: "Only web images (http or https) can be saved" };
  const type = TYPES.some((t) => t[0] === raw.type) ? (raw.type as SwipeType) : undefined;
  const image = safeUrl(raw.image, LIMITS.image) || undefined;
  const tags = (Array.isArray(raw.tags) ? raw.tags : String(raw.tags ?? "").split(",")).map((t) => clean(t, LIMITS.tag)).filter(Boolean).slice(0, LIMITS.tags);
  return { ok: true, v: { url, title: clean(raw.title, LIMITS.title) || domainOf(url), type, image, text: clean(raw.text, LIMITS.text) || undefined, note: clean(raw.note, LIMITS.note) || undefined, tags, folder: clean(raw.folder, LIMITS.folder) || "Unsorted" } };
}
