// Reviews before writing: one set of rules for the outline checkpoint, "Ask a teammate" and the "which GTM
// do you mean?" question, read by the store, the engine, the page and the waiting-on-you list.
import type { Page, State } from "./types";
import { NO_TEXT, leftovers } from "./article";
import { keywordTitle } from "./keyword-title";

/** Outline approval is on unless someone turned it off on purpose (unset = on, for new and existing workspaces). */
export const outlineCheckOn = (s: Pick<State, "checks">) => s.checks?.outline !== false;

/** The brief found a keyword that can mean two things, and nobody has picked which yet: nothing gets written. */
export const needsMeaning = (p: Pick<Page, "research" | "meaning">) => !!p.research?.meaning && !p.meaning;

/** The outline waits for a yes: approval is on, the outline is in, and nobody approved it yet. */
export const outlineWaits = (s: Pick<State, "checks">, p: Pick<Page, "research" | "outline" | "briefOk" | "meaning">) =>
  outlineCheckOn(s) && !!p.research && !!p.outline && !p.briefOk && !needsMeaning(p);

/** Who a step is waiting on, when a teammate was asked and the email went out. */
export function askedFor(p: Pick<Page, "ask">, what: "outline" | "draft"): string | null {
  return p.ask && p.ask.what === what && !p.ask.error && !p.ask.sending ? p.ask.email : null;
}

/** It's on someone else: a teammate was asked, and the person looking isn't them. */
export const waitingOnOther = (p: Pick<Page, "ask" | "state">, me?: string) => {
  const what = p.state === "researching" ? "outline" : p.state === "review" ? "draft" : null;
  const who = what ? askedFor(p, what) : null;
  return !!who && who.toLowerCase() !== (me ?? "").toLowerCase();
};

/** "2 min ago", "3 h ago", "yesterday". */
export function ago(iso: string, now = Date.now()): string {
  const m = Math.max(0, Math.round((now - new Date(iso).getTime()) / 60_000));
  if (m < 1) return "just now";
  if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60); if (h < 24) return `${h} h ago`;
  const d = Math.round(h / 24); return d === 1 ? "yesterday" : `${d} days ago`;
}
export const REMIND_MS = 60 * 60_000;
export const canRemind = (p: Pick<Page, "ask">, now = Date.now()) => !!p.ask && !p.ask.sending && (!!p.ask.error || now - new Date(p.ask.sentAt).getTime() >= REMIND_MS);

/** The search the brief runs for once a meaning is picked: the keyword with the short form spelled out. */
export function searchFor(keyword: string, term: string, label: string): string {
  const re = new RegExp(`\\b${term.replace(/[^a-z0-9]/gi, "")}\\b`, "i");
  return re.test(keyword) ? keyword.replace(re, label) : `${keyword} ${label}`;
}

/** One line for the writer, so the outline and the draft keep to the meaning picked. */
export const meaningNote = (p: Pick<Page, "meaning">) => {
  const m = p.meaning; if (!m) return "";
  return `"${m.term}" here means ${m.label}${m.not.length ? `, not ${m.not.join(" or ")}. Leave out anything about ${m.not.join(" or ")}` : ""}.`;
};

/** The writer's notes for this page, with the meaning line added. */
export const writerNotes = (p: Pick<Page, "meaning" | "instructions">) => [p.instructions, meaningNote(p)].filter(Boolean).join("\n") || undefined;

/** Search pages that aren't waiting on the person looking: being worked on, out for merging with a named merger, being
 *  checked live, or asked of a teammate. A brief whose outline or meaning waits for a yes is theirs, so it shows. */
export function searchWorking(s: Pick<State, "checks" | "connections">, p: Page, me?: string): boolean {
  if (waitingOnOther(p, me)) return true;
  if (p.state === "researching") return !(needsMeaning(p) || outlineWaits(s, p));
  return ["writing", "changes"].includes(p.state) || (p.state === "pr" && !!s.connections.publish?.merger) || !!p.publish?.checking || mergedChecking(p);
}

/** After a merge we check the page is live up to this many times, a few minutes apart, while their site builds. */
export const AFTER_MERGE_TRIES = 4;
/** Merged and still being checked (not waiting on anyone). */
export const mergedChecking = (p: Page) => p.state === "approved" && !!p.publish?.merged && !!p.publish.liveGuess && (!!p.publish.checking || !p.publish.checkError || (p.publish.afterMergeChecks ?? 0) < AFTER_MERGE_TRIES);

/** Does this text (the person's own words) ask for that name? "Don't mention Stonehelm" doesn't. The server's twin is
 *  `asks_to_name` in crates/areas/src/search/write.rs. */
export const asksToName = (said: string | undefined, name: string) => (said ?? "").split(/(?<=[.!?])\s+|\n+/).some((x) => !/\b(don['’]?t|do not|never|avoid|without|not|no)\b/i.test(x)
  && (new RegExp(`\\b${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\b`, "i").test(x) || /\b(compare|comparison|versus|vs|name|mention|include|list|cover)\b.*\bcompetitors?\b/i.test(x)));

/** What must be fixed before a draft can be approved: open required checks plus blanks, leftover filler and a too-short
 *  draft. One count for the chat, the page summary, Work and the editor's "N to fix" (QA2 regression M5). */
/** Competitors this page names (keyword, title, description, headings, the draft) that the customer hasn't said yes to.
 *  Product rule: naming a competitor in published copy needs the customer's yes. Names come from the tracked
 *  competitors' domains ("ironclad.com" → "Ironclad"). */
export function namedCompetitors(p: Pick<Page, "keyword" | "outline" | "versions" | "competitorsOk"> & Partial<Pick<Page, "instructions" | "notes">>, domains: string[]): string[] {
  const v = p.versions[p.versions.length - 1];
  const text = [p.keyword, p.outline?.title, p.outline?.meta, ...(p.outline?.sections ?? []).map((x) => x.h), ...(v?.blocks ?? []).map((b) => b.text)].filter(Boolean).join("\n").toLowerCase();
  const ok = new Set((p.competitorsOk ?? []).map((x) => x.toLowerCase()));
  const out: string[] = [];
  for (const d of domains) {
    const name = d.replace(/^www\./, "").split(".")[0] ?? ""; if (name.length < 3 || ok.has(name)) continue;
    // Asked for in the page's notes or a review note: that is the yes.
    if ([p.instructions, ...(p.notes ?? []).map((n) => n.text)].some((x) => asksToName(x, name))) continue;
    if (new RegExp(`\\b${name.replace(/[^a-z0-9]/g, "")}\\b`).test(text)) out.push(keywordTitle(name));
  }
  return [...new Set(out)];
}

export function mustFix(p: Pick<Page, "flags" | "versions" | "state"> & Partial<Pick<Page, "keyword" | "outline" | "competitorsOk">>, competitorDomains: string[] = []): { reds: number; left: number; named: string[]; total: number } {
  const open = p.flags.filter((f) => f.level === "red" && f.state === "open");
  const v = p.versions[p.versions.length - 1];
  // A blank that already has its own required check (the customer-result placeholder) is one thing to fix, not two.
  const left = (p.state === "review" || p.state === "changes") && v ? leftovers(v.blocks).filter((l) => l.text === NO_TEXT || !open.some((f) => f.blockId === l.blockId)).length : 0;
  // Naming a competitor waits for the customer's yes: one thing to fix, whatever the number of names.
  const named = competitorDomains.length && p.keyword ? namedCompetitors(p as Page, competitorDomains) : [];
  return { reds: open.length, left, named, total: open.length + left + (named.length ? 1 : 0) };
}
