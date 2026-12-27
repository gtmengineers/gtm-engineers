"use client";
import { AbmSamplePill } from "@/components/abm-flow/sample-pill";
import { everyVisible, sharedJson } from "@/lib/poll";
import { PRESS_DESK_ON } from "@/lib/pr-rules";
import { turnCounts, useYourTurn, type TurnItem } from "@/lib/your-turn";
import { AGENT_NAME } from "./turn-list";
import type { WaitAgent } from "@/lib/waiting";
import { Icon } from "./icons";
import { isLive } from "@/lib/mode";
import { newAppTarget, newSearchOn } from "@/lib/new-search";
import { askedFor, mustFix as mustFixCount, needsMeaning, outlineWaits } from "@/lib/page-review";
// The app frame: a list → a record → tabs. Every thing lives in one place.
import Link from "next/link";
import { logoSrc } from "@/components/brand-logo";
import { createPortal } from "react-dom";
import { usePathname, useRouter } from "next/navigation";
import { AbmTour, restartTour } from "./abm-flow/tour";
import { abmLoaded, useAbmFlow } from "@/lib/abm-flow-store";
import { AbmGate, useAbmGate } from "@/components/abm-flow/next-step";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import { act, NOT_RELEVANT, useLoaded, useStore } from "@/lib/store";
import { contentIdeas } from "@/lib/keyword-groups";
import { gtm, useGtm, type Gtm } from "@/lib/gtm";
import { agentOf, gtmAgentLabel } from "./gtm-nav";
import { useOutboundReview, useOutboundInbox, useOutboundWaiting } from "@/lib/waiting";
import { usePr } from "@/lib/pr";
import { useAbm } from "@/lib/abm";
import { AlertsButton } from "@/components/alerts";
import { RunningButton } from "@/components/running";
import { Mark } from "./tool-logo";
import { Empty } from "./ui";
import { AGENT_KEYS, AgentMark } from "./agent-mark";
import { agentMarkSvg, type AgentKey } from "./agent-glyphs";
import { can, level, me } from "@/lib/access";
import { Locked, OutOfCredits, useCredits, useLocked } from "./credits";
import type { AgentId } from "@/lib/types";
import type { Candidate, Page, State } from "@/lib/types";
import { AIBanner, AIGate } from "./ai-connect";
import { demoDisconnect } from "@/lib/ai-connections";
import { applyTheme } from "./account";
import { forget } from "@/lib/analytics";
import { CompanySwitcher } from "./company-switcher";
import { usePrWatchAll } from "@/lib/pr-watch";
import { AFTER_MERGE_TRIES } from "@/lib/store/actions-publish";
import { useMyName } from "./first-name";
import { SETTINGS_NAV } from "@/lib/settings-nav";
import { fmtWeekday } from "@/lib/dates";

// ---- content stages (the only stages a person sees) --------------------------------------------------------------
export const STAGES = ["Planned", "Brief", "Writing", "In review", "Approved", "Published"] as const;
export type Stage = (typeof STAGES)[number] | "Suggested";
export function stageOf(p: Page): Stage | null {
  switch (p.state) {
    case "proposed": return "Suggested";
    case "queued": case "paused": return "Planned";
    case "researching": return "Brief";
    case "writing": case "changes": case "waiting_claude": return "Writing";
    case "review": return "In review";
    case "approved": case "pr": return "Approved";
    case "published": return "Published";
    default: return null;
  }
}

/** The record page's steps: a page that goes out as a GitHub pull request waits to be merged between
 *  Approved and Published. Lists keep the six stages (a page waiting to merge counts as Approved there). */
export const PR_STAGE = "Waiting to merge";
export function stepsFor(s: State, p: Page): string[] {
  const gh = p.state === "pr" || p.publish?.kind === "github" || (!p.publish && s.connections.publish?.kind === "github" && p.state !== "published");
  return gh ? [...STAGES.slice(0, 5), PR_STAGE, "Published"] : [...STAGES];
}
/** Where the page is on stepsFor: merged and being checked counts as on Published. */
export function stepAt(s: State, p: Page): number {
  const steps = stepsFor(s, p);
  if (p.state === "pr") return steps.indexOf(PR_STAGE);
  if (p.state === "approved" && p.publish?.merged) return steps.indexOf("Published");
  return steps.indexOf(stageOf(p) ?? "");
}
const prNo = (p: Page) => p.publish?.prNumber ?? (Number(/\/pull\/(\d+)/.exec(p.publish?.prUrl ?? "")?.[1]) || undefined);
const prRepoName = (s: State, p: Page) => (p.publish?.prRepo ?? /github\.com\/[^/]+\/([^/]+)\/pull\//.exec(p.publish?.prUrl ?? "")?.[1] ?? s.connections.publish?.repo ?? "").split("/").pop() || "your repository";

/** The label shown in lists: the stage, unless the page is held up. */
/** " · 3 min so far" for a step that started at `t` (ms); empty when unknown. */
export const soFar = (t?: number) => { if (!t) return ""; const m = Math.floor((Date.now() - t) / 60_000); return m < 1 ? " · just started" : ` · ${m} min so far`; };
/** One set of stage names everywhere; what's holding a page up is shown in its next step, not as a new stage. */
export function stageLabel(_s: State, p: Page): string { return p.state === "waiting_claude" ? "Writing: on hold" : stageOf(p) ?? ""; }
export const stageCls = (label: string) => (/Waiting|Paused/.test(label) ? "warn" : label === "In review" ? "acc" : label === "Published" ? "good" : "mute");

/** Every record answers one question: what happens next, and is it on me? */
export type Next = { you: boolean; hold?: boolean; text: string; button?: string; tab?: "brief" | "draft" | "performance" };
export function nextStep(s: State, p: Page, me?: string): Next {
  // A teammate was asked to approve this step: it's their turn, not the asker's.
  const asked = askedFor(p, p.state === "review" ? "draft" : "outline"); const mine = !!asked && asked === (me ?? "").toLowerCase();
  if (asked && (p.state === "review" || (p.state === "researching" && outlineWaits(s, p)))) {
    const what = p.state === "review" ? "draft" : "outline";
    return mine ? { you: true, text: `${p.ask?.by ? `${p.ask.by} asked you` : "You were asked"} to approve the ${what}. Approve it, or say what to change.`, button: what === "draft" ? "Review draft" : "Approve outline", tab: what === "draft" ? "draft" : "brief" }
      : { you: false, text: `Waiting for ${asked} to approve the ${what}.`, tab: what === "draft" ? "draft" : "brief" };
  }
  // Same count as the editor's "N to fix" and the chat's Checks to fix: open red checks plus leftover blanks.
  const mustFix = mustFixCount(p, s.competitors.map((c) => c.domain)).total;
  switch (p.state) {
    case "proposed": return { you: true, text: `Suggested, not in your plan yet. ${p.why ?? ""}`, button: "Review the suggestion", tab: "brief" };
    case "queued": return s.mode !== "auto"
      ? { you: false, text: p.go ? "Starting: research begins as soon as a slot is free." : p.startOn ? `Starts on ${fmtDate(p.startOn)}. Start it now, change the day, or move it back to ideas.` : "Planned, not started. Nothing happens until you start it.", button: p.go ? undefined : "Write brief", tab: "brief" }
      : { you: false, text: `Waiting its turn. We start the brief on ${fmtDate(p.due)}; until then you can start it now, change the keyword or remove it.`, tab: "brief" };
    case "paused": return { you: true, text: "Paused. Nothing happens until you resume it.", button: "Resume", tab: "brief" };
    case "researching": if (needsMeaning(p)) { const m = p.research!.meaning!; return { you: true, text: `Which ${m.term} do you mean? The top results are about ${m.top}. Nothing is written until you pick.`, button: "Pick the meaning", tab: "brief" }; }
      if (outlineWaits(s, p)) return { you: true, text: "The outline is ready. Approve it, change it, or ask a teammate.", button: "Approve outline", tab: "brief" };
      return { you: false, text: `We're reading the top 10 results and building the brief${soFar(p.t)}. Usually about 2 minutes.`, tab: "brief" };
    // : the time so far, not only an estimate; after 10 minutes it stops and says so.
    case "writing": return { you: false, text: `Your AI is writing the draft from the brief${soFar(p.t)}. Usually about 6 minutes. You'll get it for review.`, tab: "draft" };
    case "changes": return { you: false, text: `Your AI is working through your comments${soFar(p.t)}. Usually about 4 minutes.`, tab: "draft" };
    case "waiting_claude": return { you: true, text: "The research is done and the page is ready to be written. It's written by your own Claude or ChatGPT, which isn't connected yet.", button: "Connect your AI to write it", tab: "brief" };
    case "review": return { you: true, text: mustFix ? `The draft is ready. Resolve ${mustFix} required check${mustFix > 1 ? "s" : ""}, comment on anything else, then approve.` : "The draft is ready. Comment on anything you want changed, or approve it.", button: "Review draft", tab: "draft" };
    case "approved": return p.publish?.kind === "export"
      ? (p.publish.checking ? { you: false, text: "Checking the page is live at the link you gave us…", tab: "draft" } : (p.publish.chose ? { you: true, text: "Approved. Publish it on your site with the steps below, then paste its link below.", button: "Publish it on your site", tab: "draft" }
        : s.connections.publish?.kind === "github" ? { you: true, text: "Approved. Create the pull request below; it goes live when it's merged.", button: "Create the pull request", tab: "draft" }
        : s.connections.publish?.kind === "webflow" ? { you: true, text: "Approved. Publish it live to Webflow below.", button: "Publish to Webflow", tab: "draft" }
        : s.connections.publish?.kind === "wordpress" ? { you: true, text: "Approved. Save it as a draft in WordPress below; you publish it there.", button: "Save the draft", tab: "draft" }
        : { you: true, text: "Approved. Pick where it goes: a pull request, a draft in your site's editor, or a download.", button: "Pick where it goes", tab: "draft" }))
      : p.publish?.prClosed ? { you: true, text: "The pull request was closed without merging. Open a new one, or download the page instead.", button: "Open a new pull request", tab: "draft" }
      : p.publish?.merged ? (p.publish.checking ? { you: false, text: "Merged · checking it's live…", tab: "draft" }
        : !p.publish.liveGuess ? { you: true, text: "Merged. Paste the page's address on your site to check it's live.", button: "Check it's live", tab: "draft" }
        : p.publish.checkError ? ((p.publish.afterMergeChecks ?? 0) < AFTER_MERGE_TRIES ? { you: false, text: `Merged. Not live yet (${p.publish.checkError.replace(/\.$/, "")}). We check again in a few minutes; your site may still be building.`, tab: "draft" }
          : { you: true, text: `Merged, but we can't see it live: ${p.publish.checkError}`, button: "Check it's live", tab: "draft" })
        : { you: false, text: "Merged · checking it's live…", tab: "draft" })
      : p.publish?.checkError ? { you: true, text: `Approved, but publishing didn't go through: ${p.publish.checkError}`, button: "Try again", tab: "draft" }
      : p.publish?.itemId && p.publish.kind === "wordpress" ? { you: true, text: "Saved as a draft in WordPress. Publish it there, then check it's live.", button: "Check it's live", tab: "draft" }
      : p.publish?.itemId ? { you: true, text: "Published to Webflow. Check it's live on your site.", button: "Check it's live", tab: "draft" }
      : { you: false, text: "Approved. Publishing now.", tab: "draft" };
    case "pr": { const m = s.connections.publish?.merger; const n = prNo(p);
      const line = `Pull request${n ? ` #${n}` : ""} is open in ${p.publish?.prRepo ?? s.connections.publish?.repo ?? prRepoName(s, p)}. It goes live when it's merged.`;
      return m ? { you: false, text: `${line} We asked ${m} to merge it.`, tab: "draft" } : { you: true, text: line, button: "Open pull request", tab: "draft" }; }
    case "published": { const w = p.results?.weeks.at(-1); const base = p.action === "improve" ? p.position : undefined;
      if (w?.position && base && w.position > base) return { you: false, text: `#${w.position} this week, down from #${base} before the rewrite. That's normal for the first 2–4 weeks after a big change; if it hasn't recovered by week 4 we'll suggest a fix.`, tab: "performance" };
      return { you: false, text: w?.position ? `#${w.position} this week${base ? `, up from #${base} before the rewrite` : ""}. We check every Monday and suggest a refresh if it slips.` : "First ranking check on Monday.", tab: "performance" }; }
    default: return { you: false, text: "Removed." };
  }
}

/** Your tasks: everything only you can do, oldest first. */
export type Task = { text: string; href: string; button: string; minutes?: number };
export function tasks(s: State): Task[] {
  const out: Task[] = [];
  const recommended = contentIdeas(s.candidates, () => false, NOT_RELEVANT).length;
  if (s.discovery === "done" && recommended && s.pages.length === 0) out.push({ text: `Pick what to write first: ${recommended} content ideas are ranked in Recommendations`, href: "/recommendations", button: "Open Recommendations", minutes: 5 });
  const waiting = s.pages.filter((p) => p.state === "waiting_claude");
  if (waiting.length) out.push({ text: `Connect Claude so it can write ${waiting.length > 1 ? `your ${waiting.length} pages` : `“${waiting[0]!.keyword}”`}${s.pages.some((p) => p.state === "queued") ? " and the rest of your plan" : ""}. It's a one-time sign-in; pages wait until then`, href: `/content/${waiting[0]!.id}`, button: "Connect Claude", minutes: 1 });
  for (const p of byOrder(s.pages)) {
    const n = nextStep(s, p);
    if (p.state === "waiting_claude" || p.state === "queued") continue;
    if (p.state === "proposed") { out.push({ text: `Add “${p.keyword}” to your content plan? ${p.why ?? ""}`, href: "/content?stage=Suggested", button: "Review the suggestion", minutes: 1 }); continue; }
    if (n.you && p.state !== "paused") { const t = taskLine(s, p); out.push({ text: `${t.what} · ${t.why}`, href: `/content/${p.id}`, button: n.button!, minutes: p.state === "review" ? 10 : 1 }); }
  }

  return out;
}

export const kdWord = (kd: number) => `difficulty ${kd} · ${KD_WORD(kd)}`;
export const pageLabel = (url?: string) => (url === "/" ? "your home page" : url ?? "");
/** A waiting-on-you item for a page in the person's words: the verb and what (“Merge or close the pull request for
 *  …”), then why it waits on them (“it isn't live until then”). . */
export function taskLine(s: State, p: Page, k = p.keyword): { what: string; why: string } {
  const pub = p.publish;
  switch (p.state) {
    case "review": return { what: `Read and approve the draft for “${k}”`, why: "nothing is published without your OK" };
    case "researching": return needsMeaning(p) ? { what: p.research!.meaning!.term === k ? `What does “${k}” mean here?` : `What does “${p.research!.meaning!.term}” mean in “${k}”?`, why: "nothing is written until you pick" } : { what: `Approve the outline for “${k}”`, why: "your AI writes only after you approve it" };
    case "waiting_claude": return { what: `Connect Claude so it can write “${k}”`, why: "pages wait until it's connected" };
    case "pr": return { what: `Merge or close the pull request for “${k}”`, why: "it isn't live until then" };
    case "approved":
      if (pub?.prClosed) return { what: `Open a new pull request for “${k}”, or download it`, why: "the last one was closed without merging" };
      if (pub?.merged) return { what: `Check “${k}” is live`, why: "it was merged but we can't see it on your site yet" };
      if (pub?.checkError && pub.kind !== "export") return { what: `Publish “${k}” again`, why: "the last try didn't go through" };
      if (pub?.itemId) return { what: `Check “${k}” is live`, why: "we start tracking it once it is" };
      return { what: `Publish “${k}” on your site and paste its link`, why: "we start tracking it once it's live" };
    case "paused": return { what: `Resume “${k}”`, why: "nothing happens while it's paused" };
    default: return { what: nextStep(s, p).button ? `${nextStep(s, p).button}: “${k}”` : `Open “${k}”`, why: nextStep(s, p).text.split(".")[0]!.toLowerCase() };
  }
}

/** The whole journey, A to Z, for the getting-started checklist. */
export function journey(s: State): { label: string; done: boolean; href: string }[] {
  const anyApproved = s.pages.some((p) => !["proposed", "stopped"].includes(p.state));
  const anyDraft = s.pages.some((p) => p.versions.length > 0);
  const anyOk = s.pages.some((p) => ["approved", "pr", "published"].includes(p.state));
  const anyLive = s.pages.some((p) => p.state === "published");
  const anyResult = s.pages.some((p) => (p.results?.weeks.length ?? 0) > 0);
  const firstReview = s.pages.find((p) => p.state === "review");
  const firstLive = s.pages.find((p) => p.state === "published");
  return [
    { label: "Set up your workspace", done: s.setup === "done", href: "/settings" },
    { label: "Pick what to write from Recommendations", done: anyApproved, href: "/recommendations" },
    { label: "We research and Claude writes the first draft", done: anyDraft, href: "/content" },
    { label: "Review and approve your first draft", done: anyOk, href: firstReview ? `/content/${firstReview.id}` : "/content" },
    { label: "Publish it on your site", done: anyLive, href: "/content" },
    { label: "See how it ranks on Google and in AI answers", done: anyResult, href: firstLive ? `/content/${firstLive.id}` : "/rankings" },
  ];
}

export const byOrder = (ps: Page[]) => [...ps].sort((a, b) => a.order - b.order);

// ---- frame -------------------------------------------------------------------------------------------------------
/** How many recommendations are waiting (the Recommendations badge). */
export function recCount(s: State): number {
  if (s.discovery !== "done") return 0;
  const inPlan = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => p.keyword));
  return contentIdeas(s.candidates, (k) => inPlan.has(k), NOT_RELEVANT).length;
}

// Pages that need the full screen (a table, Find people / companies) shrink the sidebar to an icon rail.
const RAIL = /^\/outbound\/(t\/|find\/(people|companies)$|accounts$|people$|agents\/[^/]+$)/;
export function Shell({ children, demo }: { children: ReactNode; demo?: ReactNode }) {
  const s = useStore();
  useLiveConnectionFlags(!!s.connections?.searchConsole);
  usePrWatchAll();
  const path = usePathname();
  const router = useRouter();
  const loaded = useLoaded();
  const cr = useCredits();
  const staff = !!cr?.staff;
  // The Chrome Web Store reviewer sees Swipe files only, never onboarding (proxy.ts enforces it on the server too).
  const review = !!cr?.review;
  // Connecting your AI comes before onboarding: Settings › Your AI and For developers open without it.
  const preSetup = path === "/start" || path === "/settings/your-ai" || path === "/settings/developers";
  // Inside the new look's panel (an old screen shown whole, app/agent/creatives/_ui/live.tsx OldScreen): only the page,
  // no sidebar, and never sent on to the new app or onboarding (that would open the new app inside its own panel).
  const [framed, setFramed] = useState(false);
  useEffect(() => { try { setFramed(window.self !== window.top); } catch { setFramed(true); } }, []);
  const inFrame = () => { try { return window.self !== window.top; } catch { return true; } };
  useEffect(() => { if (loaded && !review && s.setup !== "done" && !preSetup && !inFrame()) router.replace(newSearchOn(s) ? "/agent" : "/start"); }, [loaded, review, s.setup, s.newSearch, preSetup, router]);   // eslint-disable-line react-hooks/exhaustive-deps
  // New look on: every old-app address (an email, a notification, an old link) opens its home in the new app. ?full=1 still keeps the old Search screens the new Search names.
  // Inside a new-look panel, a link to the landing-page list or gallery asks the panel's frame to open its own panel
  // (the editor's "‹ Landing pages" used to load the old list inside the panel).
  useEffect(() => { if (!inFrame() || !/^\/pages(\/new)?\/?$/.test(path)) return; window.parent.postMessage({ gtm: "open", id: path.endsWith("new") || path.endsWith("new/") ? "landing:new" : "landing" }, window.location.origin); }, [path]);
  useEffect(() => { if (!loaded || !newSearchOn(s) || s.setup !== "done" || inFrame()) return; const to = newAppTarget(path, window.location.search, review); if (to) window.location.replace(to); }, [loaded, path, s.newSearch, s.setup, review]); // eslint-disable-line react-hooks/exhaustive-deps
  // Icon rail: each icon names itself on hover.
  useEffect(() => { if (!RAIL.test(path)) return; const t = setTimeout(() => document.querySelectorAll<HTMLAnchorElement>(".sxside a").forEach((el) => { if (!el.dataset.tip) el.dataset.tip = el.textContent?.replace(/\d+$/, "").trim() ?? ""; }), 300); return () => clearTimeout(t); });
  const locked = useLocked();   // modules this company hasn't unlocked; GTM Engineers staff see an Admin link but still land on Home
  // Hooks stay above the early return (React needs the same hooks every render).
  const g = useGtm(); const myName = useMyName();
  const outbound = path.startsWith("/outbound");
  useOutboundCounts(outbound);
  const obSetup = useOutboundSetup(true);   // greys Outbound in the workspace sidebar until it's set up
  const abm = useAbmFlow();                // and ABM, until its setup is done
  const abmGate = useAbmGate(path);        // ABM's pages before setup say what fills them
  const obReview = useOutboundReview(); useOutboundWaiting();
  const obInbox = useOutboundInbox();
  usePr();
  // One "needs you" count: Home's title, the Board's Your turn and every badge count the same items (lib/your-turn).
  // In the workspace the agent badges add up to Home's; inside an agent, Overview's badge is its home's.
  const turn = useYourTurn();
  const turnHere = useYourTurn((agentHere(path, g.lastAgent) ?? undefined) as WaitAgent | undefined);
  useAbm();
  // Phone: the sidebar is a drawer behind the menu button; it closes when you go somewhere.
  const [menu, setMenu] = useState(false);
  useEffect(() => setMenu(false), [path]);
  // Tab title: "<page heading> · GTM Engineers".
  // Each agent runs in its own tab: its own colored tab icon, and a title that starts with the page.
  const hereId = agentHere(path, g.lastAgent);
  useEffect(() => { const t = setTimeout(() => { const h = document.querySelector(".sxpanel h1")?.textContent?.trim(); const a = hereId ? TAB_LOOK[hereId] : null; document.title = [h, a?.[0] ?? "GTM Engineers"].filter((x, i, l) => x && l.indexOf(x) === i).join(" · "); }, 300); return () => clearTimeout(t); });
  useEffect(() => {
    // The tab icon is the agent's own mark, so each agent's tab is recognisable.
    const href = hereId && (AGENT_KEYS as string[]).includes(hereId) ? `data:image/svg+xml,${encodeURIComponent(agentMarkSvg(hereId as AgentKey))}` : "/icon.svg";
    // Change the existing icon links in place: they're React's (Next's metadata), and removing them makes React crash with
    // "removeChild of null" when it later hides the old route. Only add a link when there is none.
    const links = document.querySelectorAll<HTMLLinkElement>("link[rel~='icon']");
    if (!links.length) { const l = document.createElement("link"); l.rel = "icon"; l.type = "image/svg+xml"; l.href = href; document.head.appendChild(l); }
    links.forEach((l) => { l.dataset.orig ??= l.getAttribute("href") ?? ""; l.type = "image/svg+xml"; l.href = href === "/icon.svg" ? l.dataset.orig || href : href; });
  }, [hereId]);
  // Edit-only access: approve buttons are off for this person. Pages render their own buttons, so we switch
  // them off where they appear rather than threading the rule through every page.
  const lvl = hereId ? level(s, hereId as AgentId) : "approve";
  useEffect(() => {
    const panel = document.querySelector(".sxpanel"); if (!panel || lvl !== "edit") return;
    const off = () => panel.querySelectorAll("button").forEach((b) => { if (/^(Approve|Publish|Looks right)/.test(b.textContent?.trim() ?? "") && !b.disabled) { b.disabled = true; b.title = "You can edit here but not approve. Ask an owner or admin."; } });
    off(); const o = new MutationObserver(off); o.observe(panel, { childList: true, subtree: true }); return () => o.disconnect();
  });
  // Framed (above): the page alone.
  if (framed) return loaded ? <div style={{ minHeight: "100vh", background: "var(--n50)" }}><main className="sxmain" id="main" style={{ padding: 8 }}><div className="sxpanel"><div key={path} className="pagein">{children}</div></div></main><Toast /></div> : null;
  // Not loaded, or about to go to onboarding: draw nothing rather than flash the app.
  if (!loaded || (!review && s.setup !== "done" && !preSetup)) return null;
  // About to open this address in the new app (the effect above): draw nothing, so the old page never starts loading
  // its data only to have the redirect cancel it (WebKit then reported "TypeError: Load failed" on 7 Outbound routes).
  if (newSearchOn(s) && s.setup === "done" && newAppTarget(path, typeof window === "undefined" ? "" : window.location.search, review)) return null;
  // Every badge reads the one waiting rule (lib/waiting.ts), so the sidebar, Home, the bar and the Board agree.
  const seen = turn.filter((x) => can(s, x.agent as AgentId, "view"));
  const wait = turnCounts(seen).by as Record<string, number>;
  const t = seen.length;
  const ov = turnHere.length;   // the Overview badge inside an agent = the count in its home's title
  const inReview = s.pages.filter((p) => p.state === "review").length;
  const recs = recCount(s);
  // LinkedIn and the Newsletter do nothing until set up: their other items wait, greyed, with "After setup".
  const notSetUp: Record<string, boolean> = { social: g.social.setup !== "done", newsletter: g.newsletter.setup !== "done", abm: abmLoaded() && !abm.setup?.done && !abm.sample, outbound: obSetup === false };
  // In the workspace sidebar, agents not set up yet are greyed (Outbound and ABM read their own setup; Creatives and PR
  // have no setup gate: they work from the site on day one).
  const notReady: Record<string, boolean> = { ...notSetUp, outbound: obSetup === false, abm: !abm.setup?.done };
  // One sidebar for the whole workspace: Home and Board, then every agent as its own section. The agent you're in opens;
  // the rest stay one line.
  const here = agentHere(path, g.lastAgent);
  // Every agent's sidebar has the same shape: Overview first, Connections and Settings last, no one-item groups, the same
  // name for the same thing. Pages that moved inside another item light that item up (NAV_ALSO).
  const agents: NavAgent[] = [
    { id: "search", name: "Search & AI", icon: "agent-search", tint: "var(--ag-search)", href: newSearchOn(s) ? "/agent/search" : "/search", badge: wait.search ?? 0, settings: "/search/settings", conn: "/search/connections", items: [
      ["/search", "Overview", "home", ov],
      ["/recommendations", "Recommendations", "flame", recs, "Plan"], ["/tools/keywords", "Research", "key", 0, "Plan"], ["/competitors", "Competitors", "users", 0, "Plan"], ["/competitors/research", "Ad research", "radar", 0, "Plan"],
      ["/content", "Content", "pen", inReview, "Make"], ["/repurpose", "Repurpose", "layers", 0, "Make"],
      ["/rankings", "Performance", "bars", 0, "Track"], ["/ai/overview", "AI visibility", "sparkles", 0, "Track"]] },
    { id: "social", name: "LinkedIn", icon: "agent-social", tint: "var(--ag-social)", href: "/social", badge: wait.social ?? 0, settings: "/social/settings", conn: "/social/connections", items: [
      ["/social", "Overview", "home", ov],
      ["/social/posts", "Posts", "list", 0, "Make"], ["/social/people", "People who post", "users", 0, "Make"], ["/social/viral", "Viral posts", "flame", 0, "Make"], ["/social/tools", "More tools", "puzzle", 0, "Make"],
      ["/social/engage", "Engage", "chat", 0, "Grow and track"], ["/social/analytics", "Analytics", "bars", 0, "Grow and track"]] },
    { id: "newsletter", name: "Newsletter", icon: "agent-newsletter", tint: "var(--ag-newsletter)", href: "/newsletter", badge: wait.newsletter ?? 0, settings: "/newsletter/settings", conn: "/newsletter/connections", items: [
      ["/newsletter", "Overview", "home", ov], ["/newsletter/issues", "Issues", "mail"], ["/newsletter/reports", "Reports", "bars"], ["/newsletter/audience", "Audience", "users"]] },
    // Outbound: its daily work (Review, Replies) in the sidebar; Agents + Recipes are "Saved columns"; AI context and
    // Trash are reached inside Settings.
    { id: "outbound", name: "Outbound", icon: "agent-outbound", tint: "var(--ag-outbound)", href: "/outbound", badge: wait.outbound ?? 0, settings: "/outbound/settings", conn: "/outbound/connections", items: [
      ["/outbound", "Overview", "home", ov],
      ["/outbound/review", "Review", "inbox", obReview, "Daily"], ["/outbound/inbox", "Replies", "mail", obInbox, "Daily"],
      ["/outbound/find/people", "Find", "search", 0, "Build lists"], ["/outbound/people", "People", "users", 0, "Build lists"], ["/outbound/accounts", "Accounts", "building", 0, "Build lists"],
      ["/outbound/plays", "Plays", "zap", 0, "Run"], ["/outbound/tools", "More tools", "puzzle", 0, "Run"]] },
    // ABM: 9 items. Setup shows on Overview until done; Weekly review is an Overview card; Pages and Creatives open inside
    // Campaigns; Command Center and Stage changes inside Results.
    { id: "abm", name: "ABM", icon: "agent-abm", tint: "var(--ag-abm)", href: "/abm", badge: wait.abm ?? 0, settings: "/abm/settings", conn: "/abm/connections", items: [
      ["/abm", "Overview", "home", ov],
      ["/abm/accounts", "Accounts", "building", 0, "Accounts"], ["/abm/people", "People", "users", 0, "Accounts"],
      ["/abm/ads", "Campaigns", "megaphone", 0, "Campaigns"], ["/abm/plays", "Plays", "zap", 0, "Campaigns"],
      ["/abm/handoffs", "Hand-offs", "send", 0, "Sales and results"], ["/abm/results", "Results", "trending", 0, "Sales and results"]] },
    { id: "creatives", name: "Creatives", icon: "agent-creatives", tint: "var(--ag-creatives)", href: "/creatives", badge: wait.creatives ?? 0, settings: "/creatives/connections#who-pays", conn: "/creatives/connections", items: [
      ["/creatives", "Overview", "home", ov],
      ["/creatives/make", "Make", "wand", 0, "Make"], ["/creatives/library", "Approved", "inbox", 0, "Make"], ["/creatives/tools", "More tools", "puzzle", 0, "Make"],
      ["/creatives/ad-library", "Ad library", "grid", 0, "Inspiration"], ["/swipe", "Swipe files", "bookmark", 0, "Inspiration"]] },
    // PR & Media: Inspiration lives in Swipe files (its route still works).
    { id: "pr", name: "PR & Media", icon: "agent-pr", tint: "var(--ag-pr)", href: "/pr", badge: wait.pr ?? 0, settings: "/pr/settings", conn: "/pr/connections", items: [
      ["/pr", "Overview", "home", ov],
      ["/pr/story-ideas", "Story ideas", "flame", 0, "Find"], ["/pr/journalists", "Journalists", "users", 0, "Find"], ["/pr/podcasts", "Places to pitch", "agent-pr", 0, "Find"], ["/pr/tools", "More tools", "puzzle", 0, "Find"],
      ["/pr/pitches", "Pitches", "send", 0, "Pitch"], ["/pr/coverage", "Coverage", "bars", 0, "Pitch"]] },
    // Ads: Google Ads first. Campaigns read live from the connected account; the keyword plan builds new ones.
    { id: "ads", name: "Ads", icon: "agent-ads", tint: "var(--ag-ads)", href: "/ads", conn: "/connections#google-ads", items: [
      ["/ads", "Google Ads", "home"], ["/ads/keywords", "Keyword plan", "key"]] },
  ];
  // A creative made for a post or an issue isn't part of a set: highlight Creative sets only for set creatives.
  const crHere = path.startsWith("/creatives/c/") ? g.creatives.items.find((x) => x.id === path.split("/")[3]) : undefined;
  const isOn = (href: string) => path === href || (href === "/creatives/make" && !!crHere && !crHere.forKind) || !!NAV_ALSO[href]?.test(path) || (href === "/ai/overview" && path.startsWith("/ai/")) || (!["/outbound", "/social", "/newsletter", "/creatives", "/pr", "/abm", "/audit", "/search"].includes(href) && path.startsWith(href + "/") && !(href === "/competitors" && path.startsWith("/competitors/research")));
  const cur = agents.find((a) => a.id === here);
  return (
    <div className={`sx ${menu ? "open" : ""} ${RAIL.test(path) ? "sxrail" : ""}`}>
      {/* Keyboard users skip the sidebar */}
      <a className="skiplink" href="#main">Skip to content</a>
      <div className="sxscrim" onClick={() => setMenu(false)} />
      <aside className="sxside">
        {review ? <>
          <span className="sxbrand"><Mark size={26} /><span className="grow">GTM Engineers</span></span>
          <nav className="sxnav"><Link href="/swipe" className="on"><Icon name="bookmark" /><span className="grow">Swipe files</span></Link></nav>
          <a href="/signout" className="sxfoot" onClick={() => forget()}><Icon name="back" /><span>Sign out</span></a>
        </> : path.startsWith("/settings") || path === "/activity" ? <>
          {/* Inside Settings the sidebar is Settings' menu (one menu, not two side by side). */}
          <Link href="/home" className="sxback"><Icon name="back" size={14} />Back</Link>
          <div className="sxagenthead sxsettingshead"><span className="sxsetic"><Icon name="gear" size={16} /></span><span className="grow" style={{ minWidth: 0 }}>Settings<span className="sub2">{s.context?.company}</span></span></div>
          {SETTINGS_NAV.map((grp) => <nav key={grp.group} className="sxnav">
            <div className="sxhead">{grp.group}</div>
            {grp.items.map(([k, label, icon]) => <Link key={k} href={`/settings/${k}`} className={path === `/settings/${k}` ? "on" : ""}><Icon name={icon as any} /><span className="grow">{label}</span></Link>)}
          </nav>)}
          <nav className="sxnav"><div className="sxhead">Usage</div><Link href="/activity" className={path === "/activity" ? "on" : ""} title="Everything your agents ran, and what it cost"><Icon name="history" /><span className="grow">Activity</span></Link></nav>
          <Link href="/settings/developers" className={`sxfoot sxfoot1 ${path === "/settings/developers" ? "on" : ""}`}><Icon name="terminal" /><span>For developers</span></Link>
        </> : cur ? <>
          <Link href="/home" className="sxback"><Icon name="back" size={14} />All agents</Link>
          <Link href={cur.href} className="sxagenthead"><AgentMark agent={cur.id} size={30} /><span className="grow" style={{ minWidth: 0 }}>{cur.name}<span className="sub2">{s.context?.company}</span></span></Link>
          <nav className="sxnav">
            {cur.items.map(([href, label, icon, badge, group], i) => <Fragment key={href}>
              {group && group !== cur.items[i - 1]?.[4] && <div className="sxhead">{group}</div>}
              {notSetUp[cur.id] && i > 0
                ? <span className="sxoff" title="After setup" aria-disabled><Icon name={icon} /><span className="grow">{label}</span></span>
                : <Link href={href} className={isOn(href) ? "on" : ""}><Icon name={icon} /><span className="grow">{label}</span>{badge ? <span className="sxbadge">{badge}</span> : null}</Link>}
            </Fragment>)}
          </nav>
          {cur.conn && <Link href={cur.conn} className={`sxfoot sxfoot1 ${path === cur.conn ? "on" : ""}`}><Icon name="plug" /><span>Connections</span></Link>}
          {cur.settings && <Link href={cur.settings} className={`sxfoot ${cur.conn ? "" : "sxfoot1"} ${isOn(cur.settings) ? "on" : ""}`}><Icon name="gear" /><span>Settings</span></Link>}
        </> : <>
          <CompanySwitcher name={s.context?.company ?? "Workspace"} logo={g.creatives?.brand ? logoSrc(g.creatives.brand) : null} />
          <nav className="sxnav">
            <Link href="/home" className={path === "/home" ? "on" : ""}><Icon name="home" /><span className="grow">Home</span>{t ? <span className="sxbadge">{t}</span> : null}</Link>
            <Link href="/results" className={path === "/results" ? "on" : ""} title="Pipeline, won deals, spend, website and search in one place"><Icon name="trending" /><span className="grow">Results</span></Link>
            <Link href="/cmo" className={path === "/cmo" ? "on" : ""} title="Every agent together: what's working, where to put effort"><Icon name="sparkles" /><span className="grow">Ask AI CMO</span></Link>
            <Link href="/board" className={path === "/board" ? "on" : ""}><Icon name="kanban" /><span className="grow">Board</span>{t ? <span className="sxbadge" title="Your turn">{t}</span> : null}</Link>
            <div className="sxhead">Agents</div>
            {/* Only the agents picked in setup; the rest are one click away on All agents. */}
            {agents.filter((a) => !a.hidden && can(s, a.id as AgentId, "view") && (!s.onboard?.agents?.length || a.soon || s.onboard.agents.includes(a.id as AgentId))).map((a) => a.soon
              // Not built yet: no link and no open-in-new-tab arrow, so it doesn't look like it works.
              ? <span key={a.id} className="sxagentrow soon" title={`${a.name} · coming soon`}><AgentMark agent={a.id} size={20} muted /><span className="grow">{a.name}</span><span className="sxsoon">Soon</span></span>
              : locked.has(a.id)
              // Locked: a lock instead of the new-tab arrow; opens the "Request access" screen here.
              ? <Link key={a.id} href={a.href} className="sxagentrow locked" title={`${a.name} · Locked · Ask your GTM Engineers contact`}><AgentMark agent={a.id} size={20} /><span className="grow">{a.name}</span><span className="sxout" style={{ opacity: 1 }}><Icon name="lock" size={13} /></span></Link>
              // Agents open in the same tab; "All agents" at the top of each sidebar comes back here.
              // Not set up yet: greyed, still there so people know the agent is theirs to use; opens its setup.
              : notReady[a.id] ? <Link key={a.id} href={a.href} className="sxagentrow off" title={`${a.name} · not set up yet · open to set it up`}>
              <AgentMark agent={a.id} size={20} muted /><span className="grow">{a.name}</span><span className="sxsoon">Set up</span></Link>
              : <Link key={a.id} href={a.href} className="sxagentrow" title={`Open ${a.name}`}>
              <AgentMark agent={a.id} size={20} /><span className="grow">{a.name}</span>
              {a.badge ? <span className="sxbadge">{a.badge}</span> : null}
            </Link>)}
            {(() => {
              const pick = s.onboard?.agents ?? [];
              const more = pick.length ? agents.filter((a) => !a.hidden && !a.soon && can(s, a.id as AgentId, "view") && !pick.includes(a.id as AgentId)) : [];
              return more.length > 0 && <details className="sxmore"><summary className="sxagentrow off">More agents</summary>
                {more.map((a) => <Link key={a.id} href={a.href} className="sxagentrow off" title={`Add ${a.name} to your agents`} onClick={() => act.setOnboard({ agents: [...pick, a.id as AgentId] })}><AgentMark agent={a.id} size={20} muted /><span className="grow">{a.name}</span><span className="sxsoon">Add</span></Link>)}</details>;
            })()}
            {/* Shared by every agent: one line, its parts as tabs; and every screen and tool in one place. */}
            <div className="sxhead">Shared</div>
            <Link href="/swipe" className={/^\/(swipe|watch|pages)(\/|$)/.test(path) ? "on" : ""} title="Swipe files, competitors and landing pages: used by every agent"><Icon name="bookmark" /><span className="grow">Library</span></Link>
            <Link href="/all" className={path === "/all" ? "on" : ""} title="Every screen and tool, in one place"><Icon name="grid" /><span className="grow">All tools</span></Link>
          </nav>
          {/* Company: Brand, Knowledge and Ideal customer in one item that every agent reads. Its tabs show under it while you're there. */}
          <nav className="sxnav sxquiet">
            <Link href="/company/brand" className={path.startsWith("/company") && !COMPANY_TABS.some(([h]) => path === h) ? "on" : ""} title="Brand, knowledge and ICP: used by every agent"><Icon name="building" /><span className="grow">Company</span></Link>
            {path.startsWith("/company") && <div className="sxsub">{COMPANY_TABS.map(([h, l]) => <Link key={h} href={h} className={path === h ? "on" : ""}>{l}</Link>)}</div>}
            <Link href="/connections" className={path.startsWith("/connections") ? "on" : ""} title="Every tool the agents use: data, publishing, sales, AI"><Icon name="plug" /><span className="grow">Connections</span></Link>
          </nav>
          {staff && <Link href="/admin" className="sxfoot" title="Requests, companies, wallets, prices, ledger (GTM Engineers staff only)"><Icon name="key" /><span>Admin</span></Link>}
          <Link href="/settings" className={`sxfoot ${path.startsWith("/settings") ? "on" : ""}`}><Icon name="gear" /><span>Settings</span></Link>
        </>}
      </aside>
      <header className="apptop"><button className="sxmenu" aria-label="Menu" onClick={() => setMenu(true)}><Icon name="menu" size={20} /></button>{!review && <Search />}<span className="sxright">{path.startsWith("/abm") && <AbmSamplePill />}{isLive() ? null : demo ?? (!gtmAgentLabel(path, g.lastAgent) && !/^\/pages\/[^/]+(\/compare)?$/.test(path) && <DemoBar />)}{!review && <><RunningButton /><WaitingMenu items={seen} /><AlertsButton /><ThemeToggle /><HelpMenu /><AvatarMenu name={myName} company={s.context?.company} /></>}</span></header>
      <main className="sxmain" id="main" tabIndex={-1}><div className={`sxpanel ${lvl === "view" ? "ro" : ""}`}>
        {s.viewAs && <div className="viewas"><span>Viewing as <b>{me(s).email}</b> · {me(s).role}{cur && me(s).role === "Member" ? ` · ${cur.name}: ${{ none: "no access", view: "view only", edit: "edit, no approving", approve: "can approve" }[lvl]}` : ""}</span><button className="btn small" onClick={() => act.setViewAs()}>Back to you</button></div>}
        {!review && !path.startsWith("/settings") && !path.startsWith("/start") && <AIBanner />}
        {!review && <AIGate />}
        <div key={path} className="pagein"><SectionTabs path={path} />{cur && locked.has(cur.id) ? <Locked module={cur.id} name={cur.name} staff={staff} /> : cur && lvl === "none" ? <Empty icon="info" title={`No access to ${cur.name}`} text="Ask an owner or admin to add you." /> : abmGate ? <AbmGate {...abmGate} /> : children}</div>
      </div></main>
      <Toast />
      {path.startsWith("/abm") && <AbmTour />}
      <OutOfCredits />
    </div>
  );
}

/** Company's tabs. Other areas link to /company/icp (or /company?tab=icp) for the one ideal customer. */
export const COMPANY_TABS: [string, string][] = [["/company/brand", "Brand"], ["/company/brain", "Knowledge"], ["/company/icp", "ICP"]];
/** Pages that moved inside another sidebar item light that item up; their routes keep working. */
const NAV_ALSO: Record<string, RegExp> = {
  "/rankings": /^\/(tools\/rank-tracker|audit)/, "/ai/overview": /^\/tools\/ai-readiness/, "/search": /^\/search\/ask/,
  "/tools/keywords": /^\/(tools\/serp|topical-map|tools\/more)/,
  "/social/posts": /^\/social\/(drafts|schedule|write|infographics)/, 
  "/newsletter/issues": /^\/newsletter\/(i\/|new)/,
  "/outbound/find/people": /^\/outbound\/find\/companies/, "/outbound/settings": /^\/outbound\/(icps|trash|sending|agents|recipes)/, "/outbound": /^\/outbound\/chat/,
  "/abm": /^\/abm\/(setup|weekly)/, "/abm/ads": /^\/abm\/(pages|creatives)/, "/abm/results": /^\/abm\/(command|changes)/,
  "/creatives/make": /^\/creatives\/(sets|ads|video|webinars|photoshoot|presenter)/, "/pr/story-ideas": /^\/pr\/(angles|requests)/, "/pr/podcasts": /^\/pr\/(guest-posts|reviews-lists|listings)/, "/swipe": /^\/pr\/inspiration/,
};
/** Sidebar items that hold several screens show them as tabs at the top of each: one home per screen. */
const SECTION_TABS: { match: RegExp; tabs: [string, string, string][] }[] = [
  // Find › People / Companies: the switch sits in the filter column's header (LeadSearch), not over the page.
  { match: /^\/(tools\/keywords|tools\/serp|topical-map|tools\/more)$/, tabs: [["Keywords", "/tools/keywords", "key"], ["SERP analyzer", "/tools/serp", "serp"], ["Topical map", "/topical-map", "hex"], ["More tools", "/tools/more", "puzzle"]] },
  { match: /^\/(rankings|audit)$/, tabs: [["Rankings", "/rankings", "bars"], ["Content audit", "/audit", "audit"]] },
  { match: /^\/social\/(posts|infographics)$/, tabs: [["Posts", "/social/posts", "list"], ["Infographics", "/social/infographics", "grid"]] },
  // Journalist requests are hidden while the press desk is off: no tab row for one tab.
  ...(PRESS_DESK_ON ? [{ match: /^\/pr\/(story-ideas|angles|requests)$/, tabs: [["Ideas", "/pr/story-ideas", "flame"], ["Journalist requests", "/pr/requests", "inbox"]] as [string, string, string][] }] : []),
  { match: /^\/(swipe|watch|pages)$/, tabs: [["Swipe files", "/swipe", "bookmark"], ["Competitors", "/competitors", "radar"], ["Landing pages", "/pages", "globe"]] },
  { match: /^\/pr\/(podcasts|guest-posts|reviews-lists|listings)$/, tabs: [["Podcasts", "/pr/podcasts", "mic"], ["Guest posts", "/pr/guest-posts", "pen"], ["Reviews & lists", "/pr/reviews-lists", "list"]] },
];
function SectionTabs({ path }: { path: string }) {
  const g = SECTION_TABS.find((x) => x.match.test(path)); if (!g) return null;
  const here = (h: string) => path === h || (h === "/pr/story-ideas" && path === "/pr/angles") || (h === "/pr/reviews-lists" && path === "/pr/listings");
  return <div className="chips apchips sectabs" role="tablist" aria-label="In this section">{g.tabs.map(([l, h, i]) => <Link key={h} role="tab" aria-selected={here(h)} className={here(h) ? "on" : ""} href={h}><Icon name={i} size={13} />{l}</Link>)}</div>;
}
const TAB_LOOK: Record<string, [string]> = { search: ["Search"], social: ["LinkedIn"], newsletter: ["Newsletter"], outbound: ["Outbound"], creatives: ["Creatives"], pr: ["PR & Media"], abm: ["ABM"], ads: ["Ads"] };
type NavItem = [string, string, string, (number | string | null)?, string?];
type NavAgent = { id: string; name: string; icon: string; tint: string; href: string; soon?: boolean; hidden?: boolean; badge?: number; settings?: string; conn?: string; items: NavItem[] };
/** Which agent a page belongs to (for opening its section in the sidebar). */
function agentHere(path: string, _last: "social" | "newsletter"): string | null {
  if (path.startsWith("/outbound")) return "outbound";
  if (path === "/abm" || path.startsWith("/abm/")) return "abm";
  if (path === "/pr" || path.startsWith("/pr/")) return "pr";
  if (path === "/ads" || path.startsWith("/ads/")) return "ads";
  if (path.startsWith("/agents/")) return path.split("/")[2] ?? null;
  const g = agentOf(path);
  if (g) return g;
  if (["/home", "/results", "/cmo", "/board", "/activity", "/settings", "/start", "/all"].includes(path) || path.startsWith("/watch") || path.startsWith("/company") || path.startsWith("/swipe") || path.startsWith("/connections") || path === "/pages" || path.startsWith("/pages/")) return null;
  return "search";
}

/** Creatives waiting for you: the brand to check once, and each draft in a creative set (post and issue images are
 *  reviewed with their post or issue). */
export function creativesToReview(g: Gtm): number {
  return (g.creatives.brand && !g.creatives.brand.confirmed ? 1 : 0) + g.creatives.items.filter((c) => c.state === "draft" && c.campaignId).length;
}

/** Outbound's menu badges: messages waiting for review, and other things that need the customer. */
/** Whether Outbound's setup is done (null until known). */
function useOutboundSetup(on: boolean) {
  const [done, setDone] = useState<boolean | null>(null);
  useEffect(() => { if (!on) return; sharedJson("/api/outbound/summary", 120_000).then((j: any) => setDone(j?.offline ? null : !!j?.setup?.done)).catch(() => {}); }, [on]);
  return done;
}

function useOutboundCounts(on: boolean) {
  const [c, setC] = useState({ review: 0, needs: 0 });
  useEffect(() => {
    if (!on) return;
    const load = () => sharedJson("/api/outbound/summary").then((j: any) => setC({ review: j.review ?? 0, needs: Math.max(0, (j.needs?.length ?? 0) - (j.review ? 1 : 0)) })).catch(() => {});
    load(); return everyVisible(load, 60_000);
  }, [on]);
  return c;
}

function Toast() {
  const s = useStore();
  // A toast is for the moment it happened: one saved with the workspace isn't shown again on every page.
  const stale = !!s.toast && Date.now() - s.toast.at > 20_000;
  useEffect(() => { if (!s.toast) return; if (stale) { act.clearToast(); return; } const t = setTimeout(() => act.clearToast(), 6000); return () => clearTimeout(t); }, [s.toast, stale]);
  if (!s.toast || stale) return null;
  return <div className="toastx"><span className="small">{s.toast.text}</span>{s.toast.href && <Link className="btn small" href={s.toast.href} onClick={() => act.clearToast()}>Open</Link>}<button className="btn ghost small" onClick={() => act.clearToast()}>✕</button></div>;
}

/** The search in the top bar: jump to any page or piece of content. */
/** Other words people type for a page (live check: "invite", "billing", "api key" found nothing). */
const SEARCH_ALIAS: Record<string, string> = {
  "/settings/team": "invite teammate members people add user join link roles access",
  "/settings/plan": "billing wallet money pay payment invoice credits budget top up add money",
  "/settings/profile": "account password sign in email name theme dark mode light mode appearance sign out log out",
  "/settings/developers": "api key keys zapier webhook developer",
  "/settings/your-ai": "claude chatgpt codex ai account connect ai skills",
  "/connections": "integrations connect tools search console google analytics hubspot zoho mailchimp kit smartlead instantly linkedin ads google ads slack",
  "/activity": "history log usage what ran spend costs",
  "/settings/organization": "company name domain logo",
  "/company/icp": "ideal customer persona audience who we sell to target",
  "/company/brain": "knowledge facts rules context",
};
const TOOL_HREF: Record<string, string> = { outbound: "/outbound/tools", search: "/tools/more", creatives: "/creatives/tools", social: "/social/tools", pr: "/pr/tools" };
function Search() {
  const s = useStore(); const router = useRouter();
  const [q, setQ] = useState("");
  const items: [string, string][] = [["Home", "/home"], ["Results", "/results"], ["Ask AI CMO", "/cmo"], ["Board", "/board"], ["Activity", "/activity"], ["Swipe files", "/swipe"], ["Connections", "/connections"], ["Add to Chrome", "/swipe?tab=extension"], ["Search & AI", "/search"], ["Recommendations", "/recommendations"], ["Content editor", "/content"], ["Repurpose", "/repurpose"], ["Performance", "/rankings"], ["Content audit", "/audit"], ["Topical map", "/topical-map"], ["Competitors", "/competitors"], ["AI visibility", "/ai/overview"], ["Keyword research", "/tools/keywords"], ["SERP analyzer", "/tools/serp"], ["Rank tracker", "/tools/rank-tracker"], ["AI readiness", "/tools/ai-readiness"], ["Settings", "/settings"], ["Outbound", "/outbound"], ["Tables", "/outbound/tables"], ["Find people", "/outbound/search?kind=people"], ["Find companies", "/outbound/search?kind=companies"], ["Plan a list", "/outbound/plan"], ["Review messages", "/outbound/review"], ["Plays", "/outbound/plays"], ["Accounts", "/outbound/accounts"], ["People", "/outbound/people"], ["Outbound results", "/outbound#results"], ["LinkedIn", "/social"], ["Write a post", "/social/write"], ["Infographics", "/social/infographics"], ["Viral posts", "/social/viral"], ["Engage", "/social/engage"], ["LinkedIn analytics", "/social/analytics"], ["Newsletter", "/newsletter"], ["Creatives", "/creatives"], ["Make", "/creatives/make"], ["Creative sets", "/creatives/sets"], ["Make an ad", "/creatives/ads"], ["Ad library", "/creatives/ad-library"], ["Approved creatives", "/creatives/library"], ["PR & Media", "/pr"], ["Story ideas", "/pr/story-ideas"], ["Journalists", "/pr/journalists"], ["Pitches", "/pr/pitches"], ...(PRESS_DESK_ON ? [["Journalist requests", "/pr/requests"] as [string, string]] : []), ["Podcasts", "/pr/podcasts"], ["Guest posts", "/pr/guest-posts"], ["Reviews & lists", "/pr/reviews-lists"], ["Coverage", "/pr/coverage"], ["Swipe files › PR examples", "/swipe?tab=pr"], ["ABM", "/abm"], ["ABM accounts", "/abm/accounts"], ["ABM plan", "/abm/plan"], ["ABM weekly review", "/abm/weekly"], ["Landing pages", "/pages"], ["New landing page", "/pages/new"], ["Pages on your site", "/abm/pages"], ["LinkedIn ads", "/abm/ads"], ["Website tag and visitors", "/connections/website"], ["Company", "/company/brand"], ["Brand", "/company/brand"], ["Knowledge", "/company/brain"], ["ICP", "/company/icp"], ["Products", "/company/brand#products"], ["Team", "/settings/team"], ["Plan & usage", "/settings/plan"], ["Profile", "/settings/profile"], ["Your AI", "/settings/your-ai"], ["Organization", "/settings/organization"], ["Newsletter issues", "/newsletter/issues"], ["Replies", "/outbound/inbox"], ["Search & AI connections", "/search/connections"], ["Brand colors and fonts", "/company/brand"], ["Who we sell to (ICP)", "/company/icp"], ...s.pages.filter((p) => p.state !== "stopped").map((p) => [p.outline?.title ?? p.keyword, `/content/${p.id}`] as [string, string])];
  // Every agent's tools by job: typing "tech stack" or "SERP" finds the tool and opens it in its agent.
  const [tools, setTools] = useState<[string, string][]>([]);
  const loadTools = () => { if (tools.length) return; sharedJson<{ tools?: { id: string; agent: string; name: string; job?: { hide?: boolean } | null }[] }>("/api/tools", 600_000).then((j) => setTools((j.tools ?? []).filter((t) => !t.job?.hide).map((t) => [t.name, `${TOOL_HREF[t.agent] ?? "/tools/more"}?tool=${t.id}`]))).catch(() => {}); };
  items.push(...tools);
  const ql = q.trim().toLowerCase();
  const hits = ql ? items.filter(([l, h]) => l.toLowerCase().includes(ql) || h.toLowerCase().replace(/[-/#?=]/g, " ").includes(ql) || (SEARCH_ALIAS[h] ?? "").includes(ql)).filter(([, h], i, a) => a.findIndex((x) => x[1] === h) === i).slice(0, 8) : [];
  // ⌘K (Ctrl+K) puts the cursor in the search box.
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => { const k = (e: KeyboardEvent) => { if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") { e.preventDefault(); box.current?.focus(); box.current?.select(); } }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, []);
  // Grouped like the sidebar, each with its agent's icon; an empty row when nothing matches.
  const groupOf = (h: string): [string, string] => h.startsWith("/content/") ? ["Content", "pen"] : h.startsWith("/outbound") ? ["Outbound", "send"] : h.startsWith("/abm") ? ["ABM", "target"] : h.startsWith("/social") ? ["LinkedIn", "at"] : h.startsWith("/newsletter") ? ["Newsletter", "mail"] : h.startsWith("/creatives") ? ["Creatives", "image"] : h.startsWith("/pr") ? ["PR & Media", "agent-pr"] : h.startsWith("/settings") || h === "/activity" ? ["Settings", "gear"] : ["/home", "/results", "/cmo", "/board", "/watch", "/swipe", "/connections", "/company", "/pages"].some((p) => h.startsWith(p)) || h.startsWith("/swipe") ? ["Workspace", "home"] : ["Search & AI", "search"];
  const groups = [...new Set(hits.map(([, h]) => groupOf(h)[0]))];
  return (
    <div className="sxsearch"><Icon name="search" /><input ref={box} placeholder="Search" aria-label="Search pages and tools" value={q} onFocus={loadTools} onChange={(e) => { setQ(e.target.value); loadTools(); }} onKeyDown={(e) => { if (e.key === "Enter" && hits[0]) { router.push(hits[0][1]); setQ(""); } if (e.key === "Escape") setQ(""); }} /><span className="sxkbd">⌘K</span>
      {q.trim() && <div className="sxhits">{hits.length === 0 ? <span className="sxnohit small dim">No pages or tools match “{q.trim()}”</span>
        : groups.map((gr) => <div key={gr} className="sxhitgrp"><span className="tiny dim sxhithead">{gr}</span>{hits.filter(([, h]) => groupOf(h)[0] === gr).map(([l, h]) => <button key={h} onClick={() => { router.push(h); setQ(""); }}><Icon name={groupOf(h)[1]} size={14} />{l}</button>)}</div>)}</div>}
    </div>
  );
}

function DemoBar() {
  const s = useStore(); const router = useRouter(); const path = usePathname();
  const [open, setOpen] = useState(false); const [sure, setSure] = useState(false);
  const pr = s.pages.find((p) => p.state === "pr");
  // Home only: preview Home with nothing, some, or everything connected.
  const preview = s.home?.preview ?? "full";
  return (
    <div className="demo">
      <button className="demobtn" title="Demo controls (not in the product)" onClick={() => setOpen(!open)}>Demo</button>
      {open && (
        <div className="demomenu" onMouseLeave={() => setOpen(false)}>
          <div className="label" title="Not in the product">Demo controls</div>
          {path === "/home" && <div className="col" style={{ gap: 8 }}>
            <span className="tiny dim">Preview Home with</span>
            <div className="chips">{(["none", "partial", "full"] as const).map((v) => <button key={v} className={preview === v ? "on" : ""} onClick={() => act.setHome({ preview: v === "full" ? undefined : v })}>{{ none: "None", partial: "As connected", full: "All" }[v]}</button>)}</div>
          </div>}
          <button className="btn small" onClick={() => act.advanceWeek()}>Jump a week ahead</button>
          <button className="btn small" title="Show every agent's first-visit screen again" onClick={() => { act.replayIntro(); gtm.replayIntro(); setOpen(false); }}>Replay first visit</button>
          <button className="btn small" title="Pretend your Claude signed out, to see drafts wait and Reconnect" onClick={() => { demoDisconnect(); setOpen(false); }}>Sign out my AI</button>
          {pr && <button className="btn small" onClick={() => act.prMerged(pr.id)}>Merge the open pull request</button>}
          {/* Confirm inside the menu, not a browser pop-up */}
          <button className="btn small danger" onClick={() => { if (!sure) { setSure(true); return; } act.reset(); gtm.reset(); router.replace("/start"); }}>{sure ? "Click again to start over" : "Start again"}</button>
        </div>
      )}
    </div>
  );
}

/** Help: what the question mark promises, not a link to Members. */
/** Dark mode in one click: flips light and dark; Settings › Account keeps "Match my computer". */
function ThemeToggle() {
  const [dark, setDark] = useState(false);
  useEffect(() => {
    const t = document.documentElement.getAttribute("data-theme");
    setDark(t === "dark" || (t === "system" && matchMedia("(prefers-color-scheme: dark)").matches));
  }, []);
  const flip = () => { const next = !dark; setDark(next); applyTheme(next ? "dark" : "light"); };
  return (
    <button className="helpbtn" aria-label={dark ? "Light mode" : "Dark mode"} title={dark ? "Light mode" : "Dark mode"} onClick={flip}>
      {dark
        ? <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>
        : <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" /></svg>}
    </button>
  );
}

/** "Waiting on you" in the top bar on every page: the same items and count as Home, the Board and the badges; opens
 *  the top ones grouped by agent, each with its one button, and Open board. */
function WaitingMenu({ items }: { items: TurnItem[] }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLSpanElement>(null); const path = usePathname();
  useEffect(() => setOpen(false), [path]);
  useEffect(() => { if (!open) return; const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", away); return () => document.removeEventListener("mousedown", away); }, [open]);
  const n = items.length;
  if (!n) return <span className="wpill quiet" title="Nothing needs you right now"><Icon name="check2" size={14} /><span className="tblabel">All caught up</span></span>;
  const top = items.slice(0, 8);
  const groups = [...new Set(top.map((x) => x.agent))];
  return (
    <span ref={ref} className="helpm">
      <button className="wpill" aria-expanded={open} aria-haspopup="menu" title={`${n} waiting on you`} aria-label={`${n} waiting on you`} onClick={() => setOpen(!open)}><span className="tbicon"><Icon name="inbox" size={14} /></span><b>{n}</b><span className="tblabel"> waiting on you</span></button>
      {open && <span className="wmenu" role="menu">
        {groups.map((a) => <span key={a} className="wgroup">
          <span className="wghead"><AgentMark agent={a} size={16} />{AGENT_NAME[a]}</span>
          {top.filter((x) => x.agent === a).map((x) => <span key={x.id} className="witem"><Link href={x.href} className={`wtitle ${x.urgent ? "hot" : ""}`} title={x.title}>{x.title}</Link><Link role="menuitem" href={x.href} className="btn small">{x.verb}</Link></span>)}
        </span>)}
        <span className="wfoot">{n > top.length ? <span className="small dim">{n - top.length} more on the board</span> : <span />}<Link href="/board?col=you" className="btn small primary">Open board</Link></span>
      </span>}
    </span>
  );
}

/** The avatar opens a small menu: who you are, Profile, Settings, Sign out. */
function AvatarMenu({ name, company }: { name?: string; company?: string }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", away); return () => document.removeEventListener("mousedown", away); }, [open]);
  return (
    <span ref={ref} className="helpm">
      <button className="sxavatar" aria-label="Your account" aria-expanded={open} title={name || "Your account"} onClick={() => setOpen(!open)}>{name ? name[0]!.toUpperCase() : <Icon name="user" size={16} />}</button>
      {open && <span className="helpmenu" role="menu">
        <span className="small"><b>{name || "Your account"}</b>{company ? <span className="dim"> · {company}</span> : null}</span>
        <Link role="menuitem" className="btn small ghost" href="/settings/profile" onClick={() => setOpen(false)}>Profile</Link>
        <Link role="menuitem" className="btn small ghost" href="/settings/team" onClick={() => setOpen(false)}>Settings</Link>
        <a role="menuitem" className="btn small ghost" href="/signout" onClick={() => forget()}>Sign out</a>
      </span>}
    </span>
  );
}

function HelpMenu() {
  const path = usePathname();
  const [open, setOpen] = useState(false); const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", away); return () => document.removeEventListener("mousedown", away); }, [open]);
  return (
    <span ref={ref} className="helpm">
      <button className="helpbtn" aria-label="Help" aria-expanded={open} title="Help" onClick={() => setOpen(!open)}><Icon name="help" size={18} /></button>
      {open && <span className="helpmenu" role="menu">
        <span className="small"><b>Find a page</b><span className="dim"> · type in Search, or press ⌘K</span></span>
        {path.startsWith("/abm") && <button role="menuitem" className="btn small ghost" onClick={() => { restartTour(); setOpen(false); }}>Take the ABM tour</button>}
        <button role="menuitem" className="btn small ghost" onClick={() => { act.replayIntro(); gtm.replayIntro(); setOpen(false); }}>Show first-visit tips again</button>
        <Link role="menuitem" className="btn small ghost" href="/connections" onClick={() => setOpen(false)}>Check your connections</Link>
        <Link role="menuitem" className="btn small ghost" href="/settings/team" onClick={() => setOpen(false)}>Team and access</Link>
        {process.env.NEXT_PUBLIC_SUPPORT_EMAIL && <a role="menuitem" className="btn small ghost" href={`mailto:${process.env.NEXT_PUBLIC_SUPPORT_EMAIL}?subject=Help`}>Contact us</a>}
      </span>}
    </span>
  );
}

/** A small AI suggestion: what to do, why, and what happens if you don't. */
export function Nudge({ children }: { children: ReactNode }) {
  return <div className="nudge"><span className="ai">✦</span><div>{children}</div></div>;
}

export function Tip({ text, children }: { text: string; children: ReactNode }) {
  return <span className="hint" title={text}>{children}</span>;
}
export function Drawer({ onClose, children }: { onClose: () => void; children: ReactNode }) {
  useEffect(() => { const k = (e: KeyboardEvent) => e.key === "Escape" && onClose(); addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [onClose]);
  return <Overlay><div className="scrim" onClick={onClose} /><aside className="drawer">{children}</aside></Overlay>;
}
export function Modal({ onClose, children, wide }: { onClose: () => void; children: ReactNode; wide?: boolean }) {
  useEffect(() => { const k = (e: KeyboardEvent) => e.key === "Escape" && onClose(); addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [onClose]);
  return <Overlay><div className="scrim" onClick={onClose} /><div className={`modal${wide ? " wide" : ""}`}>{children}</div></Overlay>;
}
// Drawers and dialogs render on <body>, so the dimmed backdrop covers the whole window (sidebar and top bar included),
// whatever the page's layout does.
// Inside the new agent frame they render in the frame, styled like the rest of it (QA2: the Approve and Upload
// dialogs kept the old indigo); everywhere else on <body> as before.
function Overlay({ children }: { children: ReactNode }) {
  const [el, setEl] = useState<HTMLElement | null>(null);
  const [inFrame, setInFrame] = useState(false);
  useEffect(() => { const root = document.querySelector<HTMLElement>(".agent-root"); setEl(root ?? document.body); setInFrame(!!root); }, []);
  return el ? createPortal(inFrame ? <div className="legacy legacy-overlay">{children}</div> : children, el) : null;
}

/** A 0–100 score ring (red under 50, amber under 70, green 70+), as used for the Content Score. */
export function Ring({ score, size = 40 }: { score: number; size?: number }) {
  const c = score >= 70 ? "var(--good)" : score >= 50 ? "var(--warn)" : "var(--bad)";
  return <span className="ring" style={{ width: size, height: size, background: `conic-gradient(${c} ${score * 3.6}deg, var(--oat200) 0)` }}><i style={{ fontSize: size > 50 ? 20 : 12 }}>{score}</i></span>;
}

export const fmt = (n: number) => n.toLocaleString("en-US");
/** The content pace in people's words (cadence is pages a month). */
export const PACE: [number, string][] = [[21, "Every weekday"], [30, "Every day"], [9, "Twice a week"], [4, "Once a week"], [2, "Twice a month"]];
export const paceLabel = (n: number) => (PACE.find((p) => p[0] === n)?.[1] ?? `${n} a month`).toLowerCase();
export const fmtDate = (d: string) => fmtWeekday(d);
export const FIT = ["Low fit: barely relates to what you sell", "Some fit: you can mention your product", "Good fit: your product helps a lot here", "Best fit: your product is the answer"];
export const FIT_SHORT = ["Low fit", "Some fit", "Good fit", "Best fit"];
export const KD_WORD = (kd: number) => (kd < 30 ? "easy" : kd < 50 ? "medium" : kd < 70 ? "hard" : "very hard");
export const DIFF = (kd: number) => `${kd} · ${KD_WORD(kd)}`;
export const today = (s: State) => { const d = new Date(); d.setDate(d.getDate() + (s.dayOffset ?? 0)); return d; };
export const TWO_APPROVALS = "You approve two things: which pages we write, and each draft before it goes out. Everything else runs on its own, and we tell you what's happening.";
/** Whose move it is, as a small dot before the next step (blue: yours, amber: on hold, gray: we're on it). */
export const Who = ({ you, done, hold }: { you: boolean; done?: boolean; hold?: boolean }) => (done ? null : <span className={`who ${hold ? "hold" : you ? "you" : "us"}`} title={hold ? "On hold" : you ? "Your turn" : "We're on it"} />);
export const INTENT = (c: Candidate) => (/software|tool|alternative| vs |best (?!practice)|pricing|cost|platform|app\b/.test(c.keyword) ? "Commercial" : /jobs|login|certification/.test(c.keyword) ? "Navigational" : "Informational");

/** On live, the "Search Console connected" flag many Search screens read follows the server's real connection. */
export function useLiveConnectionFlags(flag: boolean) {
  const [server, setServer] = useState<boolean | null>(null);
  useEffect(() => {
    if (!isLive()) return; let on = true;
    sharedJson("/api/connections", 60_000).then((j: any) => { if (on) setServer((j?.connections ?? []).some((c: any) => c.key === "search-console" && c.status === "active")); }).catch(() => {});
    return () => { on = false; };
  }, []);
  useEffect(() => { if (server !== null && server !== flag) act.syncConnected("searchConsole", server); }, [server, flag]);
}
