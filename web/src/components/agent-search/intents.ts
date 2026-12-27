import { t } from "@/lib/i18n";
import type { ChiefAsk } from "@/contracts/frame";
// Plain words → the card that answers them. Pure, so it's checked on its own (intents.check.ts).
export type FlowId = "setup" | "keywords" | "article" | "import" | "refresh" | "rankings" | "ai" | "competitors" | "repurpose" | "grow";

export type Card =
  | { kind: "needs" } | { kind: "ideas" } | { kind: "write"; keyword?: string } | { kind: "rankings"; q?: string } | { kind: "ai"; q?: string }
  | { kind: "plan" } | { kind: "page"; id: string } | { kind: "setup" } | { kind: "competitors" } | { kind: "repurpose" }
  | { kind: "import" } | { kind: "refresh" } | { kind: "keywords" } | { kind: "help"; for?: string } | { kind: "spend" } | { kind: "pause"; on: boolean; done?: boolean } | { kind: "pace"; n: number; done?: boolean } | { kind: "upload" } | { kind: "flow"; flow: FlowId; pageId?: string; keyword?: string }
  | { kind: "gaps"; done?: number }
  | { kind: "closest"; ids: string[] }
  | { kind: "stop"; id: string }
  | { kind: "ask"; pending?: boolean; text?: string; error?: string; actions?: AskAction[]; /** The chief.ask job answering it. */ msg?: string; /** Sent once (kept on the message, so a reload never sends it again). */ sent?: number; noAi?: boolean; q?: string; /** The server chat it was asked in. */ chat?: string; /** Its send id (a retry sends the same one). */ key?: string; /** What the server kept of it (an older answer's Approve or Continue), for a chat opened from the server. */ saved?: ChiefAsk };
export type AskAction = { id: string; kind: string; label: string; args: Record<string, unknown>; status?: string };

/** Plain words → the card that answers them. Anything else goes to Ask AI (the customer's own AI) on live. */
export function route(text: string): { card: Card; say: string } | null {
  const textValue = text.toLowerCase().trim();
  const about = (re: RegExp) => re.test(textValue);
  const kw = textValue.match(/(?:article|blog|post|page|brief|guide)\s+(?:on|about|for)\s+["“]?(.+?)["”]?\s*[.?!]?$/)?.[1] ?? textValue.match(/^write\s+(?:about\s+)?["“](.+)["”]$/)?.[1];
  if (about(/^(help|what can you do|\?)$/)) return { card: { kind: "help" }, say: t("Here's what I do. Pick one, or just ask.") };
  if (about(/\b(set ?up|setup|connect\w*|search console|wordpress|webflow|github|publishing|where pages go|pace)\b/)) return { card: { kind: "setup" }, say: t("Here's how Search is set up. Anything not done yet has its step.") };
  if (about(/\b(upload|spreadsheet|csv|google sheet)\b/) || about(/\bimport\b.*\b(plan|keywords?)\b/)) return { card: { kind: "upload" }, say: t("Upload your plan: a spreadsheet, CSV or Google Sheet. You check the rows before anything is added.") };
  if (about(/\b(bring in|already have|paste (my|an) article)\b/) || about(/\bimport\b.*\b(article|post|page|blog|guide)\b/)) return { card: { kind: "import" }, say: t("Paste it, upload a file or give me the link. It opens in the editor with the Content Score.") };
  if (about(/\b(refresh\w*|update an? (old|existing)|losing|lost clicks|declin\w*|old pages?)\b/)) return { card: { kind: "refresh" }, say: t("These pages slipped. A refresh reads the top 10 again and rewrites only the changes you keep.") };
  if (about(/\b(repurpose\w*|linkedin|carousel\w*|newsletter section|x thread)\b/)) return { card: { kind: "repurpose" }, say: t("Pick an approved page; your AI turns it into posts and a newsletter section.") };
  if (about(/\b(competitor\w*|rivals?)\b/)) return { card: { kind: "competitors" }, say: t("Your competitors, and what they rank for that you don't.") };
  if (about(/\b(ai answers?|chatgpt|perplexity|gemini|ai overviews?|cited|citations?|mentions?|visibility|llms?)\b/)) return { card: { kind: "ai", q: textValue }, say: "" };
  if (about(/\b(rank\w*|traffic|clicks?|impressions?|positions?|ctr|drop\w*|performance|how did|how are we)\b/)) return { card: { kind: "rankings", q: textValue }, say: "" };
  if (about(/\b(what (should|to|do) (i |we )?write|write next|next (article|page|post)|keyword plan|keyword research|keywords?|ideas?|topics?)\b/)) return { card: { kind: "ideas" }, say: "" };
  if (kw || about(/\b(write|draft|new article|blog post)\b/)) return { card: { kind: "write", keyword: kw?.trim() }, say: kw ? "" : t("Pick the keyword. I'll read the top 10 and build the brief; you approve it before your AI writes.") };
  if (about(/\b(plan|calendar|board|schedule\w*|queue|pipeline)\b/)) return { card: { kind: "plan" }, say: "" };
  if (about(/\b(needs? me|needs? you|review\w*|approv\w*|waiting|to ?do|my turn)\b/)) return { card: { kind: "needs" }, say: "" };
  return null;
}


/** "8 a month", "set the pace to 8", "write 8 pages a month", "2 articles per week" → pages a month; null otherwise. */
export function paceFrom(text: string): number | null {
  const t = text.toLowerCase();
  const m = t.match(/\b(\d{1,2})\s*(?:new\s+)?(?:pages?|articles?|posts?|pieces?)?\s*(?:a|per|each|every)\s*(month|week)\b/) ?? t.match(/\bpace\b.*?\b(\d{1,2})\b(?:.*\b(month|week))?/);
  if (!m) return null;
  const n = Number(m[1]); if (!n) return null;
  return m[2] === "week" ? Math.round(n * 4.3) : n;
}
