// LinkedIn, Newsletter and Creatives helpers that are real logic, not demo data: live uses them too,
// so they never sit in lib/gtm-demo.ts, which only demo mode downloads (lib/demo-lazy.ts).
import type { Creative, Post } from "./gtm";
import { isLive } from "./mode";
import { BUYER_TOPICS, demoAnalytics, watchPostsDemo } from "./demo-lazy";
import { uid } from "./uid";

/** Topics to pick for Viral posts: from the site, Search's keywords, Social's topics and the best past posts. */
export function suggestTopics(site: string[], search: string[], pillars: string[], best: string[]): { topic: string; from: string }[] {
  const out: { topic: string; from: string }[] = []; const seen = new Set<string>();
  const add = (t: string, from: string) => { const k = t.toLowerCase(); if (t && !seen.has(k)) { seen.add(k); out.push({ topic: t, from }); } };
  pillars.forEach((t) => add(t, "Your topics")); site.forEach((t) => add(t, "Your site")); search.forEach((t) => add(t, "Search"));
  best.forEach((t) => add(t, "Your best posts")); (isLive() ? [] : BUYER_TOPICS).forEach((t) => add(t, "Your buyers"));
  return out.slice(0, 14);
}

/** Live: post ideas are the things they sell, from their own site; their AI turns one into a post. No made-up
 * topics or "viral" sources. */
export function liveIdeas(offerings: string[]): { angle: string; title: string; from: string; kind: Post["kind"]; pillar: string }[] {
  return offerings.filter((o) => o.trim()).slice(0, 6).map((o) => ({ angle: o.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40), title: o.trim(), from: "Your site", kind: "text" as Post["kind"], pillar: o.trim() }));
}

// Engage › Profiles to watch: people the customer picks; we check each for new posts daily or every 2 days and their
// Claude drafts a comment. The customer comments on LinkedIn themselves; we never post comments.
export type Watched = { id: string; name: string; role: string; url: string };
/** The newest posts from a watched profile since the last check. Live: they come from the daily check, never made up here. */
export function watchPosts(w: Watched): { id: string; profileId: string; ago: string; text: string; draft: string; url: string }[] {
  return isLive() ? [] : watchPostsDemo(w);
}

/** LinkedIn analytics (followers, impressions, profile views per week). Live: empty until LinkedIn is connected and synced. */
export const linkedinAnalytics = (): { followers: number[]; impressions: number[]; profileViews: number[] } =>
  isLive() ? { followers: [], impressions: [], profileViews: [] } : demoAnalytics();

// ---- newsletter ------------------------------------------------------------------------------------------------
/** What can go in an issue (Newsletter settings › What goes in). */
export const NL_SECTIONS = ["One lead piece", "2 short items", "Product news", "Customer story", "Event or webinar", "One call to action"];

export const NL_TOOLS: { name: string; how: "sign-in" | "API key"; support: "full" | "partly" | "copy"; note?: string }[] = [
  { name: "Mailchimp", how: "sign-in", support: "full", note: "Scheduling needs a paid plan" },
  { name: "Kit", how: "sign-in", support: "full" },
  { name: "beehiiv", how: "sign-in", support: "full", note: "Pro or Enterprise plan to create issues; stats on every plan" },
  { name: "Brevo", how: "API key", support: "full" },
  { name: "Campaign Monitor", how: "API key", support: "full" },
  { name: "MailerLite", how: "API key", support: "partly", note: "Advanced plan for our design; no clicks per link" },
  { name: "HubSpot", how: "sign-in", support: "partly", note: "Below Enterprise you press send in HubSpot" },
  { name: "Substack", how: "sign-in", support: "copy", note: "No connection: we give you the issue to paste" },
];

/** A new creative with the usual defaults (a draft, one size, the first pictures). */
export const newCreative = (c: Partial<Creative> & { title: string; headline: string; sub: string; cta: string }): Creative => ({
  id: uid(), picture: 1, pictures: [1, 2, 3, 4], layout: "left", sizes: ["meta-4x5"], state: "draft", versions: [{ at: "now", headline: c.headline }], ...c,
});
