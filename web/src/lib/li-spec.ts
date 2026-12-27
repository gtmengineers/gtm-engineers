// What LinkedIn Campaign Manager asks for, so a campaign set up here has every detail LinkedIn would need: the
// objectives, which ad formats each allows, each format's fields and limits, bidding, and the go-live checks.
// Limits are LinkedIn's published ad specs (character counts are where text gets cut off or the hard cap).
// Job applicants and Talent leads are hiring objectives, left out of ABM.

export type Objective = "awareness" | "visits" | "engagement" | "video" | "leads" | "conversions";
export type Format = "image" | "carousel" | "video" | "document" | "thought" | "event" | "text" | "spotlight" | "follower" | "conversation" | "message";
export type FieldKind = "text" | "long" | "url" | "file" | "select" | "cards" | "replies" | "questions";
export type Fld = { key: string; label: string; kind: FieldKind; max?: number; need?: boolean; accept?: string; hint?: string; opts?: string[]; min?: number; maxItems?: number };

export const CTAS = ["Learn more", "Download", "Request demo", "Register", "Sign up", "Subscribe", "Join", "Attend", "View quote", "Apply", "See more"];

export const OBJECTIVES: { key: Objective; label: string; hint: string; formats: Format[]; optimise: string[] }[] = [
  { key: "awareness", label: "Brand awareness", hint: "Be seen by the list; paid per 1,000 views", formats: ["image", "carousel", "video", "document", "thought", "event", "text", "spotlight", "follower"], optimise: ["Reach", "Impressions"] },
  { key: "visits", label: "Website visits", hint: "Clicks to your page", formats: ["image", "carousel", "video", "thought", "event", "text", "spotlight", "conversation", "message"], optimise: ["Landing page clicks", "Reach"] },
  { key: "engagement", label: "Engagement", hint: "Likes, comments, shares, follows", formats: ["image", "carousel", "video", "document", "thought", "event", "spotlight", "follower", "conversation"], optimise: ["Engagement clicks", "Reach"] },
  { key: "video", label: "Video views", hint: "People watch your video", formats: ["video", "thought"], optimise: ["Video views"] },
  { key: "leads", label: "Lead generation", hint: "A LinkedIn form, filled in from their profile", formats: ["image", "carousel", "video", "document", "thought", "event", "conversation", "message"], optimise: ["Leads", "Reach"] },
  { key: "conversions", label: "Website conversions", hint: "Actions on your site, counted by the website tag", formats: ["image", "carousel", "video", "thought", "event", "text", "spotlight", "conversation", "message"], optimise: ["Conversions", "Landing page clicks"] },
];

const intro: Fld = { key: "intro", label: "Intro text", kind: "long", max: 600, need: true, hint: "Cut off after about 150 characters on phones" };
const headline = (max = 70, need = true): Fld => ({ key: "headline", label: "Headline", kind: "text", max, need });
const url: Fld = { key: "url", label: "Landing page", kind: "url", need: true, hint: "Tracking is added to the link" };
const cta: Fld = { key: "cta", label: "Button", kind: "select", opts: CTAS };

export const FORMATS: Record<Format, { label: string; hint: string; fields: Fld[]; network?: boolean }> = {
  image: { label: "Single image", hint: "One picture in the feed", network: true, fields: [intro, { key: "image", label: "Image", kind: "file", accept: "image/png,image/jpeg,image/gif", need: true, hint: "1200 × 627 (or 1080 × 1080), up to 5 MB" }, headline(), { key: "description", label: "Description", kind: "text", max: 100, hint: "Shows on LinkedIn Audience Network only" }, url, cta] },
  carousel: { label: "Carousel", hint: "2 to 10 swipeable cards", network: true, fields: [{ ...intro, max: 255 }, { key: "cards", label: "Cards", kind: "cards", min: 2, maxItems: 10, need: true, hint: "Each card: a 1080 × 1080 image, a headline (45) and a page" }] },
  video: { label: "Video", hint: "A video in the feed", network: true, fields: [intro, { key: "video", label: "Video", kind: "file", accept: "video/mp4", need: true, hint: "MP4, 3 seconds to 30 minutes, up to 200 MB" }, { key: "thumbnail", label: "Thumbnail", kind: "file", accept: "image/png,image/jpeg", hint: "Optional · same size as the video" }, headline(70, false), url, cta] },
  document: { label: "Document", hint: "A PDF people page through; can ask for details to download", fields: [intro, { key: "document", label: "Document", kind: "file", accept: "application/pdf", need: true, hint: "PDF, up to 300 pages and 100 MB" }, headline(70, true), { key: "gate", label: "To download", kind: "select", opts: ["Open to all", "Ask for details first (lead form)"] }] },
  thought: { label: "Thought leader", hint: "Boost a post by someone at your company", fields: [{ key: "post", label: "Post link", kind: "url", need: true, hint: "From the post's … › Copy link to post. The author must allow it in their LinkedIn settings" }, { key: "author", label: "Author", kind: "text", max: 80, need: true, hint: "Who wrote it, e.g. your founder" }] },
  event: { label: "Event", hint: "Promote a LinkedIn event", fields: [{ key: "event", label: "LinkedIn event link", kind: "url", need: true, hint: "The event must be on your company page" }, { ...intro, need: false }] },
  text: { label: "Text ad", hint: "Small ad on the right side, desktop only", fields: [{ key: "image", label: "Image", kind: "file", accept: "image/png,image/jpeg", hint: "100 × 100, optional" }, headline(25), { key: "description", label: "Description", kind: "text", max: 75, need: true }, url] },
  spotlight: { label: "Spotlight", hint: "Personalized with the viewer's photo and name, desktop only", fields: [{ key: "description", label: "Description", kind: "text", max: 70, need: true }, headline(50), { key: "company", label: "Company name", kind: "text", max: 25, need: true }, { key: "image", label: "Logo", kind: "file", accept: "image/png,image/jpeg", need: true, hint: "100 × 100" }, { key: "button", label: "Button text", kind: "text", max: 18, need: true }, url, { key: "background", label: "Background", kind: "file", accept: "image/png,image/jpeg", hint: "300 × 250, optional" }] },
  follower: { label: "Follower ad", hint: "Asks people to follow your company page, desktop only", fields: [headline(50), { key: "description", label: "Description", kind: "text", max: 70, need: true }, { key: "company", label: "Company name", kind: "text", max: 25, need: true }, { key: "image", label: "Logo", kind: "file", accept: "image/png,image/jpeg", need: true, hint: "100 × 100" }] },
  conversation: { label: "Conversation ad", hint: "A LinkedIn message with reply buttons that branch", fields: [{ key: "sender", label: "Sender", kind: "text", max: 80, need: true, hint: "A person at your company; they must allow it" }, { key: "message", label: "First message", kind: "long", max: 500, need: true }, { key: "replies", label: "Reply buttons", kind: "replies", min: 1, maxItems: 5, need: true, hint: "Up to 5, 25 characters each; each opens a page or a next message" }, { key: "banner", label: "Banner", kind: "file", accept: "image/png,image/jpeg", hint: "300 × 250, desktop only, optional" }] },
  message: { label: "Message ad", hint: "One LinkedIn message with one button", fields: [{ key: "sender", label: "Sender", kind: "text", max: 80, need: true, hint: "A person at your company; they must allow it" }, { key: "subject", label: "Subject", kind: "text", max: 60, need: true }, { key: "message", label: "Message", kind: "long", max: 1500, need: true, hint: "Use %FIRSTNAME% for their first name" }, { key: "button", label: "Button text", kind: "text", max: 20, need: true }, url, { key: "banner", label: "Banner", kind: "file", accept: "image/png,image/jpeg", hint: "300 × 250, desktop only, optional" }] },
};

export { LI_SENIORITY as SENIORITY, LI_FUNCTIONS as FUNCTIONS } from "./li-options";
export const LEAD_QUESTIONS = ["First name", "Last name", "Email", "Company name", "Job title", "Phone", "Company size", "Country"];

export type LiFile = { name: string; size: number; preview?: string };
export type LiSetup = {
  objective: Objective; optimise?: string; format: Format;
  ad: Record<string, string | LiFile | { image?: LiFile; headline?: string; url?: string }[] | { text: string; url?: string }[] | undefined>;
  form?: { name: string; questions: string[]; privacy: string; thanks: string };
  audience: { titles: string[]; functions: string[]; seniority: string[]; locations: string[]; language: string; expansion: boolean; network: boolean };
  budget: { kind: "daily" | "total"; daily: number; total?: number; start: string; end?: string };
  bid: { kind: "max" | "cap" | "manual"; amount?: number };
  conversion?: string; freqCap?: number; notPolitical: boolean;
};
export const MIN_DAILY = 10, MIN_AUDIENCE = 300;
export const POLITICAL_NOTICE = "This isn’t political advertising under the law of the countries it targets, including EU law for ads shown in the EU.";

/** Whether an ad field has what LinkedIn needs. */
export function filled(f: Fld, v: unknown): boolean {
  if (f.kind === "cards") return Array.isArray(v) && v.length >= (f.min ?? 1) && v.every((c: any) => c?.image && c?.headline && c?.url);
  if (f.kind === "replies") return Array.isArray(v) && v.length >= (f.min ?? 1) && v.every((c: any) => String(c?.text ?? "").trim());
  if (f.kind === "file") return !!(v as LiFile | undefined)?.name;
  if (f.kind === "url") return /^https:\/\/\S+\.\S+/.test(String(v ?? ""));
  return String(v ?? "").trim().length > 0 && (!f.max || String(v).length <= f.max);
}

/** What can't go to LinkedIn from here yet: said before launch, not half-way. Brand awareness, Website visits and
 * Engagement, with Single image or Thought leader, go straight to the customer's ad account. */
export function notYet(li: Pick<LiSetup, "objective" | "format" | "ad">): string[] {
  const out: string[] = [];
  if (!["awareness", "visits", "engagement"].includes(li.objective)) out.push(`${OBJECTIVES.find((o) => o.key === li.objective)?.label ?? "This objective"} · set it up in Campaign Manager for now, or pick Brand awareness, Website visits or Engagement`);
  if (!["image", "thought"].includes(li.format)) out.push(`${FORMATS[li.format]?.label ?? "This format"} · Single image or Thought leader go from here; set others up in Campaign Manager`);
  if (li.format === "thought" && !/urn:li:(share|ugcPost):\d{6,}/.test(decodeURIComponent(String(li.ad.post ?? "")))) out.push("Thought leader post: on LinkedIn use the post's … › Embed this post, and paste the code");
  return out;
}
