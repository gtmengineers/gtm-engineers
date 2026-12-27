import { t, msg, tn } from "@/lib/i18n";
// Search's view-model over its store (lib/store): work items, stop buttons, labels. No demo records live here; the
// numbers it works out move to the data side when the Search store does.
// What the Search agent's chat, Work and Flows read: plain functions over the one Search store, using the
// same rules as the current screens (nextStep, taskLine, searchWorking), so both UIs always agree.
import { byOrder, nextStep, stageOf, taskLine } from "./page-model";
import { keywordTitle } from "@/lib/keyword-title";
import { mergedChecking, needsMeaning, outlineWaits, waitingOnOther, askedFor, searchWorking } from "@/lib/page-review";
import { costLine } from "@/lib/search-costs";
import { walletOn } from "@/lib/mode";
import type { Page, State, Stop } from "@/lib/types";
import { openStops, stopReason, stopTitle } from "@/lib/store/stops";

export const BRIEF_PRICE = costLine("brief").text.replace(/^About /, "");   // "$0.04" (Q48: no "about"; the range is in the hover)
export const BRIEF_HOVER = costLine("brief").hover;

export const titleOf = (p: Page) => p.outline?.title ?? p.planTitle ?? keywordTitle(p.keyword);
export const plural = (n: number, w: string) => `${n.toLocaleString("en-US")} ${w}${n === 1 ? "" : "s"}`;
export const num = (n: number) => n.toLocaleString("en-US");
/** "keyword · 1,500 SV · KD 29", leaving out numbers we don't have yet (live pages before research). */
export const kwLine = (p: { keyword: string; volume?: number; kd?: number }) => [p.keyword, p.volume ? `${num(p.volume)} SV` : "", p.kd ? `KD ${p.kd}` : ""].filter(Boolean).join(" · ");

/** What a stopped job offers next: Add money (and Try again), Connect your AI, Connect Search
 *  Console, or Try again with its price. The same buttons in the chat's stop card and in Work. */
export type StopActs = {
  addMoney: () => void; findKeywordIdeas: () => void; startPage: (id: string) => void; sendNotes: (id: string) => void;
  connect: (what: "claude", on: boolean) => void; readCompetitorsLive: (domains: string[]) => unknown;
};
export function stopButtons(s: State, st: Stop, a: StopActs, live: boolean, prices: { plan?: string; competitors?: string } = {}): { primary: NonNullable<WorkItem["primary"]>; secondary?: WorkItem["secondary"]; open?: string; href?: string } {
  const p = s.pages.find((x) => x.id === st.ref);
  const open = p ? `page:${p.id}` : st.kind === "plan" || st.kind === "audit" || st.kind === "outreach" ? "ideas" : st.kind === "competitors" ? "competitors" : st.kind === "page_check" ? "import" : undefined;
  const href = undefined as string | undefined;
  const retry: WorkItem["primary"] | undefined =
    st.kind === "plan" ? { label: t("Try again"), price: prices.plan, run: a.findKeywordIdeas }
    : st.kind === "competitors" ? { label: t("Try again"), price: prices.competitors, run: () => void a.readCompetitorsLive(s.competitors.filter((c) => c.on).map((c) => c.domain)) }
    : p && st.kind === "revise" ? { label: t("Send your comments again"), run: () => a.sendNotes(p.id) }
    : p && p.state === "queued" && ["research", "outline", "draft"].includes(st.kind) ? { label: t("Try again"), price: BRIEF_PRICE, run: () => a.startPage(p.id) }
    : undefined;
  if (st.next === "money" && walletOn()) return { primary: { label: t("Add money"), run: a.addMoney }, secondary: retry, open, href };
  if (st.next === "ai") return { primary: live ? { label: t("Connect your AI"), run: () => window.location.assign("/agent/search?open=ai-connect") } : { label: t("Connect your AI"), run: () => a.connect("claude", true) }, secondary: retry, open, href };
  if (st.next === "gsc") return { primary: { label: t("Connect Search Console"), run: () => window.location.assign("/agent?open=connections") }, secondary: retry, open, href };
  return { primary: retry ?? { label: t("Open") }, open, href };
}

export type WorkGroup = "needs" | "running" | "waiting" | "scheduled" | "done";
export type WorkItem = {
  id: string;
  group: WorkGroup;
  /** Verb + object for needs-you items ("Approve the outline for …"); the thing's name otherwise. */
  title: string;
  sub?: string;
  /** "Writing on your Claude", "Starts Thu 12 Dec". */
  status?: string;
  /** The artifact it opens ("page:<id>", "plan", "ideas"…). */
  open?: string;
  /** An old screen when the new one doesn't cover it yet (a plain link, full page load). */
  href?: string;
  /** The one primary: label + what it costs. `run` does it in place; otherwise it opens `open`. */
  primary?: { label: string; price?: string; run?: () => void; href?: string };
  secondary?: { label: string; price?: string; run?: () => void; href?: string };
  kind: "brief" | "draft" | "publish" | "pr" | "plan" | "connect" | "money" | "page" | "check" | "keywords" | "competitor" | "ai" | "suggest";
};

/** Needs you · running · waiting · scheduled · done, for Search. `act` is passed in so this file stays pure. */
export function searchWork(s: State, me: string, a: {
  approveProposed: (id: string) => void; rejectProposed: (id: string) => void; pausePage: (id: string) => void; startPage: (id: string) => void;
  findKeywordIdeas: () => void; connect: (what: "claude", on: boolean) => void; prMerged: (id: string) => void;
  dismissStop: (id: string) => void;
} & StopActs, live: boolean, planPrice = "$0.20", compPrice?: string): WorkItem[] {
  const out: WorkItem[] = [];
  const connectAi = () => a.connect("claude", true);
  const pages = byOrder(s.pages.filter((p) => p.state !== "stopped"));

  // Your AI is asked only when a page is about to be written (its own "waiting_claude" item, and on the approve card).

  // Live, nothing planned yet: the first keyword plan is asked for with its price, never started by itself.
  if (live && !s.planError && s.discovery === "idle" && !s.candidates.length && !pages.length) {
    out.push({ id: "plan-first", group: "needs", kind: "keywords", title: t("Run your first keyword plan"), sub: t("Reads your site, market and competitors and ranks what to write by traffic you can win."),
      primary: { label: t("Run the keyword plan"), price: planPrice, run: a.findKeywordIdeas }, open: "ideas" });
  }
  if (s.planError && s.discovery !== "running") {
    const money = walletOn() && /fund|wallet|money|credit|balance|402|not enough/i.test(s.planError);
    // The plan never needs Search Console (it plans from your site, market and competitors; Search Console only adds
    // Optimize ideas). An old run labelled a data outage "Connect Search Console first": say what's true instead.
    const why = /search console/i.test(s.planError) ? t("The last run stopped. Search Console isn't needed for it.") : s.planError;
    out.push({ id: "plan-stopped", group: "needs", kind: money ? "money" : "keywords", title: money ? t("Add money to finish the keyword plan") : t("Run the keyword plan again"), sub: stopReason(why),
      primary: money ? { label: t("Add money"), run: a.addMoney } : { label: t("Run the keyword plan"), price: planPrice, run: a.findKeywordIdeas },
      secondary: money ? { label: t("Try again"), price: planPrice, run: a.findKeywordIdeas } : undefined, open: "ideas" });
  }

  for (const p of pages) {
    const n = nextStep(s, p, me);
    const k = keywordTitle(p.keyword);
    const open = `page:${p.id}`;
    const working = searchWorking(s, p, me);
    if (p.state === "proposed") {
      out.push({ id: p.id, group: "needs", kind: "suggest", title: t("Add “{k}” to your plan", { k }), sub: p.why, open,
        primary: { label: t("Add to plan"), run: () => a.approveProposed(p.id) }, secondary: { label: t("Skip"), run: () => a.rejectProposed(p.id) } });
      continue;
    }
    if (p.state === "published") {
      const w = p.results?.weeks.at(-1);
      out.push({ id: p.id, group: "done", kind: "page", title: titleOf(p), sub: p.keyword, status: w?.position ? t("#{value1} this week", { value1: w.position }) : msg("Live · first check Monday"), open });
      continue;
    }
    if (waitingOnOther(p, me)) {
      const who = askedFor(p, p.state === "review" ? "draft" : "outline");
      out.push({ id: p.id, group: "waiting", kind: p.state === "review" ? "draft" : "brief", title: titleOf(p), sub: p.keyword, status: t("Waiting for {who} to approve the {value2}", { who, value2: p.state === "review" ? "draft" : "outline" }), open });
      continue;
    }
    if (p.state === "pr" && s.connections.publish?.merger) {
      out.push({ id: p.id, group: "waiting", kind: "pr", title: titleOf(p), sub: p.keyword, status: t("Waiting for {value1} to merge the pull request", { value1: s.connections.publish.merger }), open });
      continue;
    }
    // A brief that stopped (a provider failure or an empty wallet) stays in Needs you with its reason and next step
    //; other planned pages live in the plan, not in Work.
    if (p.state === "queued" && p.startError && !p.go) {
      const st = openStops(s).find((x) => x.ref === p.id) ?? { id: "", at: 0, kind: "research", ref: p.id, text: p.startError, next: /wallet|credit|not enough|add money|402/i.test(p.startError) ? "money" as const : "retry" as const };
      const b = stopButtons(s, st, a, live);
      out.push({ id: p.id, group: "needs", kind: st.next === "money" ? "money" : "brief", title: t("Stopped: the brief for “{value1}”", { value1: titleOf(p) }), sub: stopReason(p.startError), open, primary: b.primary, secondary: b.secondary });
      continue;
    }
    if (p.state === "queued") continue;
    if (working) {
      const status = p.state === "researching" ? t("Researching the top 10") : p.state === "writing" ? t("Writing on your AI") : p.state === "changes" ? t("Working through your comments") : mergedChecking(p) || p.publish?.checking ? t("Checking it's live") : n.text.split(".")[0]!;
      out.push({ id: p.id, group: "running", kind: p.state === "researching" ? "brief" : "draft", title: titleOf(p), sub: p.keyword, status, open });
      continue;
    }
    if (n.you) {
      const textValue = taskLine(s, p, k);
      const kind: WorkItem["kind"] = p.state === "review" ? "draft" : p.state === "pr" ? "pr" : p.state === "approved" ? "publish" : p.state === "waiting_claude" ? "connect" : p.state === "paused" ? "page" : "brief";
      const primary: WorkItem["primary"] =
        p.state === "review" ? { label: t("Review draft") }
        : p.state === "researching" ? { label: needsMeaning(p) ? t("Pick the meaning") : outlineWaits(s, p) ? t("Approve the outline") : t("Open") }
        : p.state === "pr" ? (live ? (p.publish?.prUrl ? { label: t("Open pull request"), href: p.publish.prUrl } : { label: t("Open") }) : { label: t("Merge it (demo)"), run: () => a.prMerged(p.id) })
        : p.state === "waiting_claude" ? (live ? { label: t("Connect your AI"), run: () => window.location.assign("/agent/search?open=ai-connect") } : { label: t("Connect your AI"), run: connectAi })
        : p.state === "paused" ? { label: t("Resume"), run: () => a.pausePage(p.id) }
        : { label: n.button ?? t("Open") };
      // A revision that stopped says why on its own item, not a second item for the same page.
      const stopped = p.state === "review" ? openStops(s).find((x) => x.kind === "revise" && x.ref === p.id) : undefined;
      // "your AI" everywhere, never one vendor's name (m4).
      const what = p.state === "waiting_claude" ? t("Connect your AI so it can write “{k}”", { k }) : textValue.what;
      out.push({ id: p.id, group: "needs", kind, title: what, sub: stopped ? `Stopped: ${stopReason(stopped.text)}` : textValue.why.charAt(0).toUpperCase() + textValue.why.slice(1), open, primary,
        secondary: stopped && p.notes.some((x) => x.status === "draft") ? { label: t("Send your comments again"), run: () => a.sendNotes(p.id) } : undefined });
      continue;
    }
    // Approved and going out on its own, or anything else in motion.
    out.push({ id: p.id, group: "running", kind: "publish", title: titleOf(p), sub: p.keyword, status: n.text.split(".")[0]!, open });
  }

  for (const o of (s.outreach ?? []).filter((o) => o.state !== "sent"))
    out.push({ id: `so:${o.domain}`, group: o.state === "writing" ? "running" : "needs", kind: "ai", title: o.state === "writing" ? t("Pitch to {value1}", { value1: o.domain }) : t("Send the pitch to {value1}", { value1: o.domain }), sub: t("AI answers cite this site; your pitch asks to be mentioned"), status: o.state === "writing" ? msg("Your AI is drafting it") : undefined, open: "outreach" });

  // Other stopped jobs (page check, content audit, live check, outreach, competitors): each with its next step and
  // Dismiss. The plan, briefs and revisions are on their own items above.
  for (const st of openStops(s).filter((x) => !["plan", "research", "outline", "draft", "revise"].includes(x.kind))) {
    const b = stopButtons(s, st, a, live, { plan: planPrice, competitors: compPrice });
    out.push({ id: `stop:${st.id}`, group: "needs", kind: st.next === "money" ? "money" : "check", title: stopTitle(s, st), sub: stopReason(st.text), open: b.open, href: b.href,
      primary: b.primary, secondary: b.secondary ?? { label: t("Dismiss"), run: () => a.dismissStop(st.id) } });
  }

  if (s.discovery === "running")
    out.push({ id: "discovery", group: "running", kind: "keywords", title: t("Keyword plan"), sub: s.context?.site, status: t("Finding keyword ideas{value1}", { value1: s.candidates.length ? t(" · {value1} so far", { value1: num(s.candidates.length) }) : "" }), open: "ideas" });
  if (s.audit?.state === "running")
    out.push({ id: "audit", group: "running", kind: "check", title: t("Content audit"), sub: s.context?.site, status: t("Scoring your pages against the top results"), open: "ideas" });
  if (live && s.compRead?.state === "running")
    out.push({ id: "comp-read", group: "running", kind: "competitor", title: t("Reading your competitors"), sub: tn(s.compRead.domains.length, "{count} site", "{count} sites"), status: t("Reading"), open: "competitors" });
  for (const c of s.competitors.filter((c) => c.reading))
    out.push({ id: `comp:${c.domain}`, group: "running", kind: "competitor", title: t("Reading {value1}", { value1: c.domain }), sub: t("Keywords, top pages and links"), status: t("Reading"), open: "competitors" });

  return out;
}

/** The numbers line for the greeting: what changed this week. */
export type Changed = { clicks?: { now: number; before: number; label: string }; position?: { now: number; before: number }; moves: { keyword: string; pos: number; delta: number }[]; aiMissing: { question: string; engine: string; brands: string[] }[] };

export const stageText = (p: Page) => stageOf(p) ?? "";

/** The plan's count and its breakdown, every page in exactly one part. */
export function planBreakdown(pages: Page[]): { total: number; rows: [string, number][] } {
  const plan = pages.filter((p) => p.state !== "stopped");
  const n = (st: string[]) => plan.filter((p) => st.includes(p.state)).length;
  return { total: plan.length, rows: [[t("Suggested"), n(["proposed"])], [t("Planned"), n(["queued", "paused"])], [t("Brief"), n(["researching"])], [t("Writing"), n(["writing", "changes", "waiting_claude"])], [t("In review"), n(["review"])], [t("Approved"), n(["approved", "pr"])], [t("Published"), n(["published"])]] };
}

/** The chat line when a page lands in review (M1): a new version, the first draft, or comments that came
 *  back with nothing changed (never "the draft is ready" for those). */
export function reviewLine(textValue: string, versions: number, grew: boolean, fromChanges: boolean): string {
  if (fromChanges && !grew) return t("Nothing in “{t}” changed this time. Your comments are kept: change them or send them again.", { t: textValue });
  if (versions > 1) return t("Version {versions} of “{t}” is ready: your comments are worked through.", { versions, t: textValue });
  return t("The draft of “{t}” is ready for your review.", { t: textValue });
}

/** The chat line when a page waits for their AI: a revision isn't "the brief is approved". */
export function aiWaitLine(textValue: string, revising: boolean): string {
  return revising ? t("Your comments on “{textValue}” are waiting for your AI. Connect it and it works through them; nothing is lost.", { textValue }) : t("The brief for “{textValue}” is approved. Connect your AI and it writes the draft.", { textValue });
}
