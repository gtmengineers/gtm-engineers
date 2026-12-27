"use client";
import { msg, t } from "@/lib/i18n";
// Newsletter in the chat-first frame (phase-a/newsletter/flows.md N1–N5 and the shared states): flows, Work, greeting,
// typed-word routing, artifacts, and every state as a scene with its own address (/agent/newsletter?state=<id>).
import { RiBarChartBoxLine, RiFileList3Line, RiGroupLine, RiListCheck2, RiMailLine, RiSettings3Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import type { FrameArtifact } from "@/components/agent-ui/kit";
import { AutoOpen } from "../../linkedin/_shared/auto-open";
import { AiConnect, Ask, Card, ConnectTool, FlowCard, Line, PickOne, Progress, StopCard } from "../../linkedin/_shared/cards";
import type { MediaSpec, MFlow, MMsg, MScene } from "../../linkedin/_shared/types";
import { useView } from "@/components/agent-ui/kit";
import { NewsletterProfile } from "./profile";
import { IssueView, IssuesView, PlanView, ReportView, SetupView, SubscribersView } from "./views";
import { registerNewsletter } from "./patterns";
import { isViewAsk } from "./header-views";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveNewsletterArtifact, liveNlCard } from "./live-resolve";
import { asksLive } from "@/components/agent-frame/ask-reply";

const N = "newsletter" as const;
const nl = (say?: string | string[], node?: ReactNode, face?: "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off"): MMsg => ({ from: N, say, node, face });
const you = (localT: string): MMsg => ({ you: localT });

const ISSUE_STEPS = [{ name: msg("Plan the issue"), price: "$0.015" }, { name: msg("You approve the plan") }, { name: msg("Your AI writes") }, { name: msg("You approve the issue") }, { name: msg("Schedule in Mailchimp") }];
export const FLOWS: MFlow[] = [ // data-ok: the agent's flow catalog is product config (names, steps, list prices), not company data
  { id: "plan", group: msg("Write"), name: msg("Plan the next issue"), line: msg("What you shipped, wrote and got covered → a plan to approve"), price: "$0.015", ask: msg("Plan the next issue"), pic: msg("Issue #8, planned from your news"), steps: ISSUE_STEPS },
  { id: "review", group: msg("Write"), name: msg("Review issue #8"), line: msg("Read it, pick a subject, send a test, schedule"), ask: msg("Show me issue #8"), pic: msg("Read it, test it, schedule it"), steps: ISSUE_STEPS },
  { id: "another", group: msg("Write"), name: msg("Start another newsletter"), line: msg("A second list, cadence and sections"), price: "$0.015", ask: msg("Start a customer newsletter"), pic: msg("A second newsletter, own list"), steps: [{ name: msg("Name, list, cadence") }, { name: msg("Plan issue #1"), price: "$0.015" }, { name: msg("You approve") }] },
  { id: "report", group: msg("Track"), name: msg("How the last issue did"), line: msg("Click rate, best links, click map"), ask: msg("How did the last issue do?"), pic: msg("Clicks first, best links, click map"), steps: [{ name: msg("Read Mailchimp") }] },
  { id: "subscribers", group: msg("Track"), name: msg("Count subscribers"), line: msg("Count today, by month, segments"), ask: msg("How many subscribers do we have?"), steps: [{ name: msg("Read Mailchimp") }] },
  { id: "setup", group: msg("Set up"), name: msg("Set up the newsletter"), line: msg("Your tool, list, rhythm, sections"), ask: msg("Set up the newsletter"), steps: [{ name: msg("Pick your tool") }, { name: msg("Your settings") }, { name: msg("Plan issue #1") }, { name: msg("First issue as a draft") }] },
];
const flow = (id: string) => FLOWS.find((f) => f.id === id)!;


// ------------------------------------------------------------------ cards
function SubjectPick() {
  const issue = useView("newsletter.issue").data?.summary;
  const SUBJECTS = issue?.subjects ?? [], PREVIEW_TEXT = issue?.previewText ?? "";
  const [i, setI] = useState(0);
  return (
    <div role="radiogroup" aria-label={t("Subject")} className="flex flex-col rounded-xl bg-background-secondary-default ps-3">
      <p className="pt-2 text-body-2-regular text-text-tertiary">{t("Subject · preview: “{PREVIEW_TEXT}”", { PREVIEW_TEXT })}</p>
      {SUBJECTS.map((s, j) => (
        <button key={s.s} type="button" role="radio" aria-checked={i === j} onClick={() => setI(j)} className="flex min-h-11 cursor-pointer items-center gap-3 border-b border-separator-border pe-3 text-start last:border-b-0">
          <span className={"flex size-4 shrink-0 items-center justify-center rounded-full ring-1 ring-inset {value1}"}>{i === j && <span className="size-1.5 rounded-full bg-white" />}</span>
          <span className="min-w-0 flex-1 text-body-regular text-text-primary">{s.s}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{s.n}</span>
        </button>
      ))}
    </div>
  );
}
/** Issue #8's plan rows, read from the issue view (a hook: Ask calls it while it draws). */
function usePlanRows(): [string, ReactNode][] {
  return (useView("newsletter.issue").data?.rows ?? []).filter((i) => i.on).map((i, n) => [n === 0 ? "Leads" : `Item ${n + 1}`, <span key={i.id} title={t("From: {value1}", { value1: i.src })}>{i.t}</span>]);
}
const planRows = () => usePlanRows;
const PlanCard = (o: { state?: "open" | "done" | "waiting" | "readonly"; editor?: boolean; result?: string } = {}) => (
  <Ask title={t("Approve issue #8 plan · 5 items")} meta={t("Writing is free (your AI)")} rows={planRows()} state={o.state} result={o.result ?? t("Approved · your AI is writing")}
    primary={{ label: o.editor ? t("Send to Jordan to approve") : t("Approve the plan"), result: o.editor ? t("Waiting for Jordan") : undefined, then: o.editor ? undefined : [nl(undefined, <FlowCard name={t("Issue #8 · The Clause")} steps={ISSUE_STEPS} at={2} line={t("Your AI is writing the issue and 3 subject lines · 1 of 2…")} />, "thinking")] }}
    secondary={{ label: t("Open"), open: "plan" }} third={{ label: t("Not now") }} teammate />
);
const SendCard = (o: { state?: "open" | "done" | "waiting" | "readonly"; disabled?: string; editor?: boolean; draft?: boolean; result?: string } = {}) => (
  <Ask title={t("Send issue #8 · The Clause")} meta={t("4,212 people")} state={o.state} result={o.result ?? (o.draft ? "Saved as a draft in Mailchimp · you send it there" : "Scheduled in Mailchimp for Tue Dec 15, 9:00 AM")}
    rows={[["When", "Tue Dec 15, 9:00 AM New York"], ["From", "Sarah at Fernway"], ["To", "The Clause (4,212)"]]}
    primary={{ label: o.editor ? t("Schedule in Mailchimp") : o.draft ? t("Save as a draft in Mailchimp") : t("Schedule in Mailchimp"), disabled: o.editor ? t("You can edit; Jordan approves sending") : o.disabled }}
    secondary={{ label: t("Send me a test"), result: t("Test sent to sarah@fernway.io (from Mailchimp)") }} third={{ label: t("Edit"), open: "issue" }} teammate>
    <SubjectPick />
  </Ask>
);
const AiCard = () => <AiConnect title={t("Connect your AI to write issue #8")} line={t("Your Claude or ChatGPT writes it, on your plan.")} later={t("Issue #8 waiting for your AI")} />;
const IssueFlow = (at: number, line: string, fail?: boolean, open?: string) => <FlowCard name={t("Issue #8 · The Clause")} steps={ISSUE_STEPS} at={at} line={line} fail={fail} open={open} openLabel={t("Open issue #8")} />;
const ReportCard = () => <Ask title={t("Issue #7: 172 clicks (4.1%)")} line={t("Top link: the Q4 benchmark (64). 6 unsubscribed. 7-day numbers on Tue.")} primary={{ label: t("Open the report"), open: "report" }} secondary={{ label: t("Add the best link to issue #8"), result: t("Added to issue #8's plan") }} />;
const SetupCard = (state?: "open" | "readonly", steps?: { flow: string; names: string[]; at: number }) => (
  <Ask steps={steps} title={t("Every other Tuesday, 9:00 AM ET")} state={state} result="Sarah sets up the newsletter" rows={[["List", "The Clause (4,212) · Mailchimp"], ["From", "Sarah at Fernway"], ["Sections", "Lead story, 3 reads, product news"], ["Issue #1", "Lands as a draft in Mailchimp"]]}
    primary={{ label: t("Looks right"), result: t("Set up. Issue #1 will be planned 6 days before Tue Dec 15.") }} secondary={{ label: t("Edit"), open: "setup" }} />
);
const ToolPick = () => <PickOne title={t("Which tool do you use?")} line={t("I write your newsletter and put it in your own tool.")} options={[{ label: "Mailchimp", sub: t("Drafts and scheduling") }, { label: "Kit", sub: t("Drafts and scheduling") }, { label: "beehiiv", sub: t("Drafts; you send in beehiiv") }, { label: t("Something else"), sub: t("Substack, Brevo, MailerLite…: copy and paste") }]} then={(l) => [nl(l === "Something else" ? "Copy-and-paste mode: I write each issue and you paste it into your tool." : `Reading your last 10 sends in ${l}…`, l === "Something else" ? SetupCard() : <ConnectTool tool={l === "beehiiv" ? "beehiiv" : l} line={t("I read your lists and last 10 sends, then save each issue in {l}.", { l })} />)]} />;

// ------------------------------------------------------------------ spec
/** A real company's first jobs (live): read from its own saved newsletter when the card shows (live.tsx NlCard), never
 *  the demo's; each opens the company's own panel (live-resolve.tsx). */
function liveFirstJob(id: string): MMsg[] | null {
  if (!liveCompany()) return null;
  return ["setup", "plan", "review", "another", "report", "subscribers"].includes(id) ? [nl(undefined, liveNlCard(id))] : null;
}
export const newsletterSpec: MediaSpec = {
  key: N,
  fresh: msg("What should go in the next issue?"),
  attach: [{ id: "notes", label: msg("Upload release notes"), hint: msg("Text or PDF · added to the next issue's plan"), accept: ".txt,.md,.pdf,text/plain,application/pdf" }],
  onAttach: (k) => (k.includes("notes") ? "Got the release notes. I added them to issue #8's plan as an item you can tick." : undefined),
  groups: ["Write", "Track", "Set up"],
  flows: FLOWS,
  pictures: ["plan", "review", "report", "another"],
  chips: ["plan", "review", "report", "subscribers"],
  scenes: [],
  row: {},

  start: (id) => {
    const live = liveFirstJob(id); if (live) return live;
    switch (id) {
      case "plan": return [nl("Issue #8 is planned: 5 items from what you shipped, wrote and got covered.", PlanCard())];
      case "review": return [nl("Issue #8 is written. Here it is, with a subject picked.", <>{SendCard()}<AutoOpen id="issue" /></>)];
      case "another": return [nl(undefined, <Ask title={t("Start The Clause for customers")} rows={[["Name", "The Clause for customers"], ["List", "Customers (812) · Mailchimp segment"], ["Rhythm", "Monthly, first Thursday, 10:00 AM"], ["Sections", "What's new, one tip, one customer story"], ["First topic", "Clause search, explained"]]} primary={{ label: t("Start The Clause for customers"), price: "$0.015", result: t("Started · issue #1 plan arrives here") }} secondary={{ label: t("Edit") }} />)];
      case "report": return [nl("Issue #7: 172 clicks (4.1%). Top link: the Q4 benchmark.", ReportCard())];
      case "subscribers": return [nl("4,212 subscribers today, up 107 this month.", <Ask title={t("Subscribers")} line={t("Customers 812 · on a trial 340 · newsletter only 3,060")} primary={{ label: t("Open subscribers"), open: "subscribers" }} />)];
      case "setup": return [nl(undefined, <ToolPick />)];
      default: return [];
    }
  },
  route: (text) => {
    if (isViewAsk(text)) return null;
    const localT = text.toLowerCase();
    const go = (id: string) => newsletterSpec.start(id);
    if (/another|second|customer newsletter/.test(localT)) return go("another");
    if (/how did|results|report|click|open rate/.test(localT)) return go("report");
    if (/subscriber|list size|audience/.test(localT)) return go("subscribers");
    if (/set ?up|mailchimp|kit|beehiiv/.test(localT)) return go("setup");
    if (/review|show|issue #?8|schedule|send/.test(localT)) return go("review");
    if (/plan|next issue|write/.test(localT)) return go("plan");
    if (/^(hi|hello|hey|thanks)/.test(localT)) return liveCompany() ? go("plan") : [nl("Want to approve issue #8's plan?")];
    // A real company's questions go to its AI (the chat's ask path); the scripted answer is the demo's.
    if (/\?|why|what|which|should/.test(localT) && asksLive()) return null;
    if (/\?|why|what|which|should/.test(localT)) return [nl("Your AI says: issues that lead with one practical how-to get about a third more clicks than news round-ups. Issue #8 does that.", <Ask title={t("Worth doing next")} primary={{ label: t("Approve the plan"), open: "plan" }} secondary={{ label: t("How the last issue did"), flow: "report" }} />)];
    return null;
  },
  resolve: (id): FrameArtifact | null => {
    const live = liveNewsletterArtifact(id); if (live) return live;
    const [k, v] = id.split(":");
    switch (k) {
      case "plan": return { id, label: t("Issue plan"), icon: RiListCheck2, content: <PlanView key={id} variant={v} />, wide: true };
      case "issue": return { id, label: t("Issue #8"), icon: RiMailLine, content: <IssueView key={id} variant={v} />, wide: true, bleed: true };
      case "issues": return { id, label: t("Issues"), icon: RiFileList3Line, content: <IssuesView key={id} variant={v} />, wide: true };
      case "report": return { id, label: t("Report"), icon: RiBarChartBoxLine, content: <ReportView key={id} variant={v} />, wide: true };
      case "subscribers": return { id, label: t("Subscribers"), icon: RiGroupLine, content: <SubscribersView key={id} /> };
      case "setup": return { id, label: t("Setup"), icon: RiSettings3Line, content: <SetupView key={id} variant={v} /> };
      default: return null;
    }
  },
  profile: <NewsletterProfile />,
};

// ------------------------------------------------------------------ every state
const S = (id: string, flow: string, title: string, msgs: MMsg[] = [], o: Partial<MScene> = {}): MScene => ({ id, flow, title, msgs, greeting: "short", ...o });

export const SCENES: MScene[] = [
  // frame
  S("new-chat", "Frame", "New chat: one question and 3 quiet suggestions", [], { greeting: "fresh" }),
  S("profile", "Frame", "Agent profile", [], { profile: true }),
  S("work", "Frame", "Work (Newsletter): waiting on you, scheduled, done", [], { open: ["work"], dark: true }),
  S("work-empty", "Frame", "Work empty: nothing waiting", [nl(undefined, <Card title="Nothing waiting on you."><Line>Issue #9 is planned on Wed Dec 23.</Line></Card>)], { open: ["work:empty"], row: { needs: 0 } }),
  S("flows", "Frame", "Flows panel at full width (picture cards + every flow)", [], { open: ["flows"], x: true }),
  S("issues", "Frame", "Issues list: coming up and sent", [], { open: ["issues"] }),
  S("offline", "Frame", "Offline: composer disabled", [], { offline: true, greeting: "full" }),

  // shared
  S("ai-not-connected", "Shared states", "AI not connected: writing waits", [you("Approve the plan"), nl(undefined, AiCard())]),
  S("ai-writing", "Shared states", "Your AI is writing (you can leave)", [nl(undefined, IssueFlow(2, "Your AI is writing the issue and 3 subject lines · usually 1 to 3 minutes · you can leave…"), "thinking")], { open: ["issue:writing"] }),
  S("ai-silent", "Shared states", "AI silent after 10 min: Write the issue", [nl("Your AI didn't finish. Nothing was lost.", <StopCard job="writing issue #8" reason="Your AI didn't finish in 10 minutes. The plan and your edits are kept." fix="Write the issue" />, "stopped")]),
  S("tool-not-connected", "Shared states", "Tool not connected (at schedule)", [you("Schedule in Mailchimp"), nl(undefined, <ConnectTool tool="Mailchimp" title="Connect Mailchimp · issue #8 waiting" line="Issue #8 goes into your own Mailchimp; nothing sends without your yes." alt="Use Kit instead" alt2="Copy and paste instead" />)]),
  S("tool-signed-out", "Shared states", "Mailchimp signed us out", [nl(undefined, <ConnectTool tool="Mailchimp" title="Reconnect Mailchimp" line="Mailchimp signed us out · issue #8 can't be scheduled until you reconnect." />, "stopped")], { dark: true }),
  S("wallet-empty", "Shared states", "Wallet empty: planning stopped", [nl(undefined, <StopCard job="planning issue #8" reason="Not enough in your wallet: it needs $0.015, the wallet has $0.00. Nothing was queued." fix="Add money" alt="Try again" altPrice="$0.015" open="settings" />, "stopped")]),
  S("teammate-ask", "Shared states", "Ask a teammate: waiting for Marcus", [nl(undefined, PlanCard({ state: "waiting" }), "waiting")]),
  S("teammate-edit", "Shared states", "Teammate (edit only): Send to Jordan to approve", [nl(undefined, PlanCard({ editor: true }))], { role: "editor" }),
  S("teammate-view", "Shared states", "Teammate (view only): read-only", [nl(undefined, PlanCard({ state: "readonly", result: "Sarah decides this" }))], { role: "viewer", open: ["issue:readonly"] }),
  S("refresh-mid-flow", "Shared states", "Refresh / back: the issue reopens at its server state", [nl("Picking up where you were.", IssueFlow(3, "Step 4 of 5 · You approve the issue", false, "issue"))], { open: ["issue"] }),
  S("huge", "Shared states", "Huge lists: 10 issues then Show all", [], { open: ["issues:huge"] }),

  // N1
  S("setup-empty", "N1 Set up", "Empty: which tool do you use?", [nl(undefined, <ToolPick />)], { row: { needs: 0, last: "Not set up" } }),
  S("setup-loading", "N1 Set up", "Loading: reading your last 10 sends", [nl(undefined, <FlowCard name="Set up the newsletter" steps={flow("setup").steps} at={1} line="Reading your last 10 sends in Mailchimp…" />, "thinking")], { open: ["setup:loading"] }),
  S("setup-settings", "N1 Set up", "Waiting on you: your settings · Looks right", [nl("Here's what I found in Mailchimp.", SetupCard(undefined, { flow: "Set up the newsletter", names: flow("setup").steps.map((x) => x.name), at: 1 }), "needs")], { open: ["setup:first"] }),
  S("setup-done", "N1 Set up", "Done: issue #1 planned 6 days before", [nl("Set up. Issue #1 will be planned 6 days before Tue Dec 15. It lands as a draft in Mailchimp first; scheduling is offered after that.", undefined, "done")]),
  S("setup-no-lists", "N1 Set up", "Failed: Mailchimp has no audience", [nl("Mailchimp has no audience yet. Make one in Mailchimp, then check again.", <Ask title="No audience in Mailchimp" primary={{ label: "Check again" }} />, "stopped")]),
  S("setup-kit-key", "N1 Set up", "Failed: Kit key wrong", [nl(undefined, <ConnectTool tool="Kit" title="Kit didn't accept that key" line="Paste it again. Find it in Kit › Settings › Developer." error="Kit said: invalid API key" />, "stopped")]),
  S("setup-paste-mode", "N1 Set up", "Copy-and-paste mode (Substack, Brevo…)", [you("We use Substack"), nl("Copy-and-paste mode: I write each issue; you paste it into Substack.", SetupCard())]),
  S("setup-teammate", "N1 Set up", "Teammate: read-only setup", [nl(undefined, SetupCard("readonly"))], { role: "editor" }),
  S("setup-huge-lists", "N1 Set up", "Huge: 24 audiences, searchable picker", [nl(undefined, <PickOne title="Which audience?" line="24 audiences in Mailchimp. Search or pick." options={[{ label: "The Clause", sub: "4,212" }, { label: "Customers", sub: "812" }, { label: "Webinar sign-ups", sub: "1,340" }, { label: "Show 21 more" }]} />)], { open: ["setup:huge"] }),

  // N2
  S("plan-ready", "N2 Plan and write", "Waiting on you: Approve issue #8 plan", [nl("Issue #8 is planned: 5 items from what you shipped, wrote and got covered.", PlanCard(), "needs")], { dark: true }),
  S("plan-open", "N2 Plan and write", "Issue plan artifact", [nl(undefined, PlanCard(), "needs")], { open: ["plan"] }),
  S("plan-thin", "N2 Plan and write", "Empty: not much new since issue #7", [nl("Not much new since issue #7. Add an item, or plan it anyway.", <Ask title="Plan it anyway?" primary={{ label: "Plan it anyway", price: "$0.015" }} secondary={{ label: "Add an item", open: "plan:thin" }} />)], { open: ["plan:thin"] }),
  S("plan-loading", "N2 Plan and write", "Loading: planning issue #8", [nl(undefined, IssueFlow(0, "Planning issue #8…"), "thinking")], { open: ["plan:loading"] }),
  S("plan-writing", "N2 Plan and write", "Running: your AI writes the issue and 3 subjects", [nl(undefined, PlanCard({ state: "done" })), nl(undefined, IssueFlow(2, "Your AI is writing the issue and 3 subject lines · 1 of 2…"), "thinking")], { row: { needs: 0, running: 1 } }),
  S("plan-waiting-marcus", "N2 Plan and write", "Waiting on Marcus to approve the plan", [nl(undefined, <Ask title="Approve issue #8 plan · 5 items" rows={planRows()} state="waiting" waitingOn="Waiting for Marcus to approve the plan since Wed · reminded today 9:00" primary={{ label: "Approve the plan" }} teammate />, "waiting")]),
  S("plan-written", "N2 Plan and write", "Done: issue #8 is written → review it", [nl("Issue #8 is written. Review it.", SendCard(), "needs")], { open: ["issue"] }),
  S("plan-failed", "N2 Plan and write", "Failed: the news search didn't answer", [nl(undefined, <StopCard job="planning issue #8" reason="The news search didn't answer. Nothing was charged." fix="Try again" fixPrice="$0.015" />, "stopped")]),
  S("plan-max", "N2 Plan and write", "Huge: plan max 8 items, more go to Next time", [], { open: ["plan:max"] }),

  // N3
  S("send-ready", "N3 Review, test, schedule", "Waiting on you: Send issue #8 (subject inside the card)", [nl("Issue #8 is ready. Subject picked; tap another to swap.", SendCard(), "needs")], { dark: true }),
  S("issue", "N3 Review, test, schedule", "Issue artifact: Ghost canvas", [nl(undefined, SendCard(), "needs")], { open: ["issue"], dark: true }),
  S("issue-x", "N3 Review, test, schedule", "Issue large view: canvas + Issue settings side by side", [], { open: ["issue:settings"], x: true, dark: true }),
  S("issue-mobile", "N3 Review, test, schedule", "Issue: mobile preview", [], { open: ["issue:mobile"] }),
  S("issue-settings", "N3 Review, test, schedule", "Issue settings: To, From, Subject, Send time, Checks, Facts, Versions", [], { open: ["issue:settings"] }),
  S("issue-loading", "N3 Review, test, schedule", "Loading: canvas skeleton", [], { open: ["issue:loading"] }),
  S("issue-blocked", "N3 Review, test, schedule", "Blocked: fix 1 thing first (a button links outside fernway.io)", [nl("1 thing to fix before it can be scheduled.", SendCard({ disabled: "Fix 1 thing first: a button links outside fernway.io" }), "needs")], { open: ["issue:blocked"] }),
  S("issue-blocked-x", "N3 Review, test, schedule", "Blocked, large view: the flagged block in the canvas", [], { open: ["issue:blocked"], x: true }),
  S("test-sent", "N3 Review, test, schedule", "Send me a test: sent from Mailchimp", [you("Send me a test"), nl("Test sent to sarah@fernway.io from Mailchimp. It looks exactly like what subscribers get.", undefined, "done")]),
  S("scheduling", "N3 Review, test, schedule", "Running: putting issue #8 into Mailchimp", [nl(undefined, <Card title="Putting issue #8 into Mailchimp…"><Progress line="Creating the campaign and setting the time" value={1} max={2} /></Card>, "thinking")]),
  S("scheduled", "N3 Review, test, schedule", "Done: scheduled · Unschedule", [nl("Scheduled in Mailchimp for Tue Dec 15, 9:00 AM.", <Ask title="Issue #8 is scheduled" state="done" result="Scheduled in Mailchimp · Tue Dec 15, 9:00 AM · 4,212 people" primary={{ label: "Unschedule" }} />, "done")], { open: ["issue:scheduled"], row: { needs: 0 } }),
  S("sent", "N3 Review, test, schedule", "Done: Mailchimp sent it", [nl("Mailchimp sent issue #8 to 4,212 people. Results tomorrow morning.", undefined, "done")], { row: { needs: 0 } }),
  S("first-draft", "N3 Review, test, schedule", "First issue lands as a draft in Mailchimp (default)", [nl("Issue #1 goes into Mailchimp as a draft. Send it there; after that I can schedule them for you.", SendCard({ draft: true }), "needs")], { open: ["issue:draft"] }),
  S("tool-refused", "N3 Review, test, schedule", "Failed: Mailchimp needs a paid plan to schedule", [nl(undefined, <Ask title="Mailchimp said: scheduling needs a paid plan" line="Nothing was scheduled. Save it as a draft and send it from Mailchimp." primary={{ label: "Save as a draft in Mailchimp", result: "Saved as a draft in Mailchimp" }} />, "stopped")]),
  S("kit-test", "N3 Review, test, schedule", "Failed: Kit doesn't take test sends from apps", [you("Send me a test"), nl("Kit doesn't take test sends from apps. Send a test from Kit; it opens on the draft.", <Ask title="Send a test from Kit" primary={{ label: "Open the draft in Kit", result: "Opened in Kit" }} />)]),
  S("copy-paste", "N3 Review, test, schedule", "Copy-and-paste tools: Copy issue #8 into beehiiv", [nl(undefined, <Ask title="Copy issue #8 into beehiiv" line="beehiiv takes drafts only. Paste it, send it there, then tell me." primary={{ label: "Copy HTML", result: "Copied" }} secondary={{ label: "Download" }} third={{ label: "I sent it", result: "Marked sent · results come in by hand" }} />, "needs")]),
  S("issue-waiting-marcus", "N3 Review, test, schedule", "Waiting on Marcus to approve the issue", [nl(undefined, SendCard({ state: "waiting" }), "waiting")], { open: ["issue:waiting"] }),
  S("issue-editor", "N3 Review, test, schedule", "Teammate (edit only): Schedule disabled", [nl(undefined, SendCard({ editor: true }))], { role: "editor" }),

  // N4
  S("another", "N4 Start another newsletter", "Waiting on you: Start The Clause for customers · $0.015", [you("Start a customer newsletter"), ...newsletterSpec.start("another")]),
  S("another-list", "N4 Start another newsletter", "Live limit: needs its own Mailchimp audience", [nl("Your second newsletter needs its own Mailchimp audience. Pick one:", <PickOne title="Which audience?" options={[{ label: "All subscribers", sub: "4,212" }, { label: "Customers", sub: "812 · segment" }]} />)]),
  S("issues-two", "N4 Start another newsletter", "Two newsletters: picker in Issues", [], { open: ["issues:two"] }),

  // N5
  S("report-ready", "N5 Results", "Day after send: 4.1% clicked · Open report", [nl("Issue #7: 172 clicks (4.1%). Top link: the Q4 benchmark.", ReportCard(), "done")]),
  S("report", "N5 Results", "Report: click rate first, clicks per link, click map", [], { open: ["report"], dark: true }),
  S("report-7d", "N5 Results", "Report at 7 days", [nl("Issue #7 at 7 days: 210 clicked (5.0%).")], { open: ["report:7d"] }),
  S("report-x", "N5 Results", "Report large view: click map full size", [], { open: ["report"], x: true }),
  S("report-empty", "N5 Results", "Empty: no issue sent yet", [], { open: ["report:empty"] }),
  S("report-loading", "N5 Results", "Loading: getting results from Mailchimp", [], { open: ["report:loading"] }),
  S("report-failed", "N5 Results", "Failed: Mailchimp didn't send results", [nl(undefined, <StopCard job="issue #7 results" reason="Mailchimp didn't send results." fix="Try again" />, "stopped")], { open: ["report:failed"] }),
  S("subscribers", "N5 Results", "Subscribers: today, by month, segments", [], { open: ["subscribers"] }),
  S("ask-free", "N5 Results", "Free question: your AI answers + 2 buttons", [you("What should the next issue lead with?"), ...(newsletterSpec.route("what should the next issue lead with?") ?? [])]),
  S("ask-no-ai", "N5 Results", "AI not connected: free questions", [you("What should the next issue lead with?"), nl(undefined, <AiConnect title="Connect your AI to ask free questions" later="Free questions waiting for your AI" />)]),
];
newsletterSpec.scenes = SCENES;

// Shared patterns: Library items, tools and typed asks.
registerNewsletter(FLOWS);
