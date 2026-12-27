import { t, msg, tn } from "@/lib/i18n";
// The page model Search reads (stages, steps, the one next step, the waiting-on-you line), kept inside the agent so no
// import from an old screen's file remains (coordinator, 7 Dec). Same rules as the app's shell helpers they mirror.
import type { Page, State } from "@/lib/types";
import { askedFor, mustFix as mustFixCount, needsMeaning, outlineWaits } from "@/lib/page-review";
import { AFTER_MERGE_TRIES } from "@/lib/store/actions-publish";
import { fmtWeekday } from "@/lib/dates";

export const fmtDate = (d: string) => fmtWeekday(d);
export const PACE: [number, string][] = [[21, msg("Every weekday")], [30, msg("Every day")], [9, msg("Twice a week")], [4, msg("Once a week")], [2, msg("Twice a month")]];
export const paceLabel = (n: number) => (PACE.find((p) => p[0] === n)?.[1] ?? t("{n} a month", { n })).toLowerCase();
/** When the site is connected, an approved page goes there instead of being downloaded. */
export const toSite = (s: { connections: { publish?: { kind?: string; wpSite?: string } | null } }, p: Page) => { const k = s.connections.publish?.kind; return (k === "github" || k === "webflow" || (k === "wordpress" && !!s.connections.publish?.wpSite)) && !p.publish?.chose; };

export const STAGES = [msg("Planned"), msg("Brief"), msg("Writing"), msg("In review"), msg("Approved"), msg("Published")] as const;
export type Stage = (typeof STAGES)[number] | "Suggested";
export function stageOf(p: Page): Stage | null {
  switch (p.state) {
    case "proposed": return msg("Suggested");
    case "queued": case "paused": return msg("Planned");
    case "researching": return msg("Brief");
    case "writing": case "changes": case "waiting_claude": return msg("Writing");
    case "review": return msg("In review");
    case "approved": case "pr": return msg("Approved");
    case "published": return msg("Published");
    default: return null;
  }
}

/** The record page's steps: a page that goes out as a GitHub pull request waits to be merged between
 *  Approved and Published. Lists keep the six stages (a page waiting to merge counts as Approved there). */
export const PR_STAGE = msg("Waiting to merge");
export function stepsFor(s: State, p: Page): string[] {
  const gh = p.state === "pr" || p.publish?.kind === "github" || (!p.publish && s.connections.publish?.kind === "github" && p.state !== "published");
  return gh ? [...STAGES.slice(0, 5), PR_STAGE, t("Published")] : [...STAGES];
}
/** Where the page is on stepsFor: merged and being checked counts as on Published. */
export function stepAt(s: State, p: Page): number {
  const steps = stepsFor(s, p);
  if (p.state === "pr") return steps.indexOf(PR_STAGE);
  if (p.state === "approved" && p.publish?.merged) return steps.indexOf("Published");
  return steps.indexOf(stageOf(p) ?? "");
}
const prNo = (p: Page) => p.publish?.prNumber ?? (Number(/\/pull\/(\d+)/.exec(p.publish?.prUrl ?? "")?.[1]) || undefined);
const prRepoName = (s: State, p: Page) => (p.publish?.prRepo ?? /github\.com\/[^/]+\/([^/]+)\/pull\//.exec(p.publish?.prUrl ?? "")?.[1] ?? s.connections.publish?.repo ?? "").split("/").pop() || msg("your repository");

/** The label shown in lists: the stage, unless the page is held up. */
/** " · 3 min so far" for a step that started at `t` (ms); empty when unknown. */
export const soFar = (textValue?: number) => { if (!textValue) return ""; const m = Math.floor((Date.now() - textValue) / 60_000); return m < 1 ? t(" · just started") : t(" · {m} min so far", { m }); };
/** One set of stage names everywhere; what's holding a page up is shown in its next step, not as a new stage. */
export function stageLabel(_s: State, p: Page): string { return p.state === "waiting_claude" ? t("Writing: on hold") : stageOf(p) ?? ""; }
export const stageCls = (label: string) => (/Waiting|Paused/.test(label) ? "warn" : label === "In review" ? "acc" : label === "Published" ? "good" : "mute");

/** Every record answers one question: what happens next, and is it on me? */
export type Next = { you: boolean; hold?: boolean; text: string; button?: string; tab?: "brief" | "draft" | "performance" };
export function nextStep(s: State, p: Page, me?: string): Next {
  // A teammate was asked to approve this step: it's their turn, not the asker's.
  const asked = askedFor(p, p.state === "review" ? "draft" : "outline"); const mine = !!asked && asked === (me ?? "").toLowerCase();
  if (asked && (p.state === "review" || (p.state === "researching" && outlineWaits(s, p)))) {
    const what = p.state === "review" ? "draft" : "outline";
    return mine ? { you: true, text: t("{value1} to approve the {what}. Approve it, or say what to change.", { value1: p.ask?.by ? t("{value1} asked you", { value1: p.ask.by }) : t("You were asked"), what }), button: what === "draft" ? t("Review draft") : t("Approve outline"), tab: what === "draft" ? "draft" : "brief" }
      : { you: false, text: t("Waiting for {asked} to approve the {what}.", { asked, what }), tab: what === "draft" ? "draft" : "brief" };
  }
  // Same count as the editor's "N to fix" and the chat's Checks to fix: open red checks plus leftover blanks.
  const mustFix = mustFixCount(p, s.competitors.map((c) => c.domain)).total;
  switch (p.state) {
    case "proposed": return { you: true, text: t("Suggested, not in your plan yet. {value1}", { value1: p.why ?? "" }), button: t("Review the suggestion"), tab: "brief" };
    case "queued": return s.mode !== "auto"
      ? { you: false, text: p.go ? t("Starting: research begins as soon as a slot is free.") : p.startOn ? t("Starts on {value1}. Start it now, change the day, or move it back to ideas.", { value1: fmtDate(p.startOn) }) : t("Planned, not started. Nothing happens until you start it."), button: p.go ? undefined : t("Write brief"), tab: "brief" }
      : { you: false, text: t("Waiting its turn. We start the brief on {value1}; until then you can start it now, change the keyword or remove it.", { value1: fmtDate(p.due) }), tab: "brief" };
    case "paused": return { you: true, text: t("Paused. Nothing happens until you resume it."), button: t("Resume"), tab: "brief" };
    case "researching": if (needsMeaning(p)) { const m = p.research!.meaning!; return { you: true, text: t("Which {value1} do you mean? The top results cover {value2}. Nothing is written until you pick.", { value1: m.term, value2: m.top }), button: t("Pick the meaning"), tab: "brief" }; }
      if (outlineWaits(s, p)) return { you: true, text: t("The outline is ready. Approve it, change it, or ask a teammate."), button: t("Approve outline"), tab: "brief" };
      return { you: false, text: t("We're reading the top 10 results and building the brief{value1}. Usually about 2 minutes.", { value1: soFar(p.t) }), tab: "brief" };
    // : the time so far, not only an estimate; after 10 minutes it stops and says so.
    case "writing": return { you: false, text: t("Your AI is writing the draft from the brief{value1}. Usually about 6 minutes. You'll get it for review.", { value1: soFar(p.t) }), tab: "draft" };
    case "changes": return { you: false, text: t("Your AI is working through your comments{value1}. Usually about 4 minutes.", { value1: soFar(p.t) }), tab: "draft" };
    case "waiting_claude": return { you: true, text: t("The research is done and the page is ready to be written. It's written by your own Claude or ChatGPT, which isn't connected yet."), button: t("Connect your AI to write it"), tab: "brief" };
    case "review": return { you: true, text: mustFix ? tn(mustFix, "The draft is ready. Resolve {count} required check, comment on anything else, then approve.", "The draft is ready. Resolve {count} required checks, comment on anything else, then approve.") : t("The draft is ready. Comment on anything you want changed, or approve it."), button: t("Review draft"), tab: "draft" };
    case "approved": return p.publish?.kind === "export"
      ? (p.publish.checking ? { you: false, text: t("Checking the page is live at the link you gave us…"), tab: "draft" } : (p.publish.chose ? { you: true, text: t("Approved. Publish it on your site with the steps below, then paste its link below."), button: t("Publish it on your site"), tab: "draft" }
        : s.connections.publish?.kind === "github" ? { you: true, text: t("Approved. Create the pull request below; it goes live when it's merged."), button: t("Create the pull request"), tab: "draft" }
        : s.connections.publish?.kind === "webflow" ? { you: true, text: t("Approved. Publish it live to Webflow below."), button: t("Publish to Webflow"), tab: "draft" }
        : s.connections.publish?.kind === "wordpress" ? { you: true, text: t("Approved. Save it as a draft in WordPress below; you publish it there."), button: t("Save the draft"), tab: "draft" }
        : { you: true, text: t("Approved. Pick where it goes: a pull request, a draft in your site's editor, or a download."), button: t("Pick where it goes"), tab: "draft" }))
      : p.publish?.prClosed ? { you: true, text: t("The pull request was closed without merging. Open a new one, or download the page instead."), button: t("Open a new pull request"), tab: "draft" }
      : p.publish?.merged ? (p.publish.checking ? { you: false, text: t("Merged · checking it's live…"), tab: "draft" }
        : !p.publish.liveGuess ? { you: true, text: t("Merged. Paste the page's address on your site to check it's live."), button: t("Check it's live"), tab: "draft" }
        : p.publish.checkError ? ((p.publish.afterMergeChecks ?? 0) < AFTER_MERGE_TRIES ? { you: false, text: t("Merged. Not live yet ({value1}). We check again in a few minutes; your site may still be building.", { value1: p.publish.checkError.replace(/\.$/, "") }), tab: "draft" }
          : { you: true, text: t("Merged, but we can't see it live: {value1}", { value1: p.publish.checkError }), button: t("Check it's live"), tab: "draft" })
        : { you: false, text: t("Merged · checking it's live…"), tab: "draft" })
      : p.publish?.checkError ? { you: true, text: t("Approved, but publishing didn't go through: {value1}", { value1: p.publish.checkError }), button: t("Try again"), tab: "draft" }
      : p.publish?.itemId && p.publish.kind === "wordpress" ? { you: true, text: t("Saved as a draft in WordPress. Publish it there, then check it's live."), button: t("Check it's live"), tab: "draft" }
      : p.publish?.itemId ? { you: true, text: t("Published to Webflow. Check it's live on your site."), button: t("Check it's live"), tab: "draft" }
      : { you: false, text: t("Approved. Publishing now."), tab: "draft" };
    case "pr": { const m = s.connections.publish?.merger; const n = prNo(p);
      const line = t("Pull request{value1} is open in {value2}. It goes live when it's merged.", { value1: n ? ` #${n}` : "", value2: p.publish?.prRepo ?? s.connections.publish?.repo ?? prRepoName(s, p) });
      return m ? { you: false, text: t("{line} We asked {m} to merge it.", { line, m }), tab: "draft" } : { you: true, text: line, button: t("Open pull request"), tab: "draft" }; }
    case "published": { const w = p.results?.weeks.at(-1); const base = p.action === "improve" ? p.position : undefined;
      if (w?.position && base && w.position > base) return { you: false, text: t("#{value1} this week, down from #{base} before the rewrite. That's normal for the first 2–4 weeks after a big change; if it hasn't recovered by week 4 we'll suggest a fix.", { value1: w.position, base }), tab: "performance" };
      return { you: false, text: w?.position ? t("#{value1} this week{value2}. We check every Monday and suggest a refresh if it slips.", { value1: w.position, value2: base ? t(", up from #{base} before the rewrite", { base }) : "" }) : t("First ranking check on Monday."), tab: "performance" }; }
    default: return { you: false, text: t("Removed.") };
  }
}

/** A waiting-on-you item for a page in the person's words: the verb and what (“Merge or close the pull request for
 *  …”), then why it waits on them (“it isn't live until then”). . */

export function taskLine(s: State, p: Page, k = p.keyword): { what: string; why: string } {
  const pub = p.publish;
  switch (p.state) {
    case "review": return { what: t("Read and approve the draft for “{k}”", { k }), why: t("nothing is published without your OK") };
    case "researching": return needsMeaning(p) ? { what: p.research!.meaning!.term === k ? t("What does “{k}” mean here?", { k }) : t("What does “{value1}” mean in “{k}”?", { value1: p.research!.meaning!.term, k }), why: t("nothing is written until you pick") } : { what: t("Approve the outline for “{k}”", { k }), why: t("your AI writes only after you approve it") };
    case "waiting_claude": return { what: t("Connect Claude so it can write “{k}”", { k }), why: t("pages wait until it's connected") };
    case "pr": return { what: t("Merge or close the pull request for “{k}”", { k }), why: t("it isn't live until then") };
    case "approved":
      if (pub?.prClosed) return { what: t("Open a new pull request for “{k}”, or download it", { k }), why: t("the last one was closed without merging") };
      if (pub?.merged) return { what: t("Check “{k}” is live", { k }), why: t("it was merged but we can't see it on your site yet") };
      if (pub?.checkError && pub.kind !== "export") return { what: t("Publish “{k}” again", { k }), why: t("the last try didn't go through") };
      if (pub?.itemId) return { what: t("Check “{k}” is live", { k }), why: t("we start tracking it once it is") };
      return { what: t("Publish “{k}” on your site and paste its link", { k }), why: t("we start tracking it once it's live") };
    case "paused": return { what: t("Resume “{k}”", { k }), why: t("nothing happens while it's paused") };
    default: return { what: nextStep(s, p).button ? `${nextStep(s, p).button}: “${k}”` : t("Open “{k}”", { k }), why: nextStep(s, p).text.split(".")[0]!.toLowerCase() };
  }
}

/** The whole journey, A to Z, for the getting-started checklist. */

export const byOrder = (ps: Page[]) => [...ps].sort((a, b) => a.order - b.order);
