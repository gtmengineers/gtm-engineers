// Newsletter: connecting the tool, settings, planning and writing an issue, review checks, sending, more newsletters.
import { isLive } from "../mode";
import { GTM_NAMES, NL_IDEAS } from "../demo-lazy";
import { uid } from "../uid";
import { helpers } from "../store";
import { gtmNow, now, set, stamp } from "./state";
import { copyOnly, pickCopyTool } from "./nlsend";
import { liveFixIssue } from "./livewrite";
import { claudeOn, find, issueFlags, keepDone, sameFlags, toast, toConnections } from "./shared";
import { planIssue } from "./schedule";
import { issueDay, issueTime, planItems, planPicks } from "./issue";
import type { Gtm, Issue, NlList } from "./types";

const setItems = (i: Issue, items: string[]) => { i.plan = { ...i.plan, lead: items[0] ?? "", items: items.slice(1) }; };

export const newsletterActions = {
  // Connecting the tool and setup
  connectTool(name: string) {
    // Live: Mailchimp and Kit sign in on Connections; every other tool is copy and paste for now.
    if (isLive()) { if (name === "Mailchimp" || name === "Kit") toConnections(name.toLowerCase()); else pickCopyTool(name); return; }
    set((g) => { g.newsletter.tool = { name, audience: GTM_NAMES.newsletter, count: 2391 }; g.newsletter.setup = "reading"; g.jobs.push({ kind: "nlRead", due: now() + 2600 }); });
  },
  disconnectTool() { set((g) => { g.newsletter.tool = null; g.newsletter.setup = "connect"; }); },
  editNl(v: Partial<Pick<Gtm["newsletter"], "cadence" | "day" | "time" | "sections" | "fromName" | "fromEmail" | "draftOnly">>) { set((g) => { Object.assign(g.newsletter, v); }); },
  confirmNl() { set((g) => { g.newsletter.setup = "done"; planIssue(g); toast(g, "Your next issue is planned. Pick what goes in, then approve the plan.", `/newsletter/i/${g.newsletter.issues[0]!.id}`); }); },

  // Ideas, the issue plan, writing and sending
  toggleIdea(id: string) { set((g) => { const i = g.newsletter.ideas.find((x) => x.id === id); if (i) i.on = !i.on; }); },
  /** Newsletter items from an uploaded content plan: picked for the next issue, and kept when a new issue
   *  is planned (planIssue keeps ideas "From your plan"). */
  nlFromPlan(items: { title: string; notes?: string | null; source?: string | null }[]): number {
    let n = 0;
    set((g) => {
      for (const it of items) {
        const text = it.title.trim(); if (!text || g.newsletter.ideas.some((x) => x.text === text)) continue;
        g.newsletter.ideas.push({ id: uid(), text: it.notes ? `${text}: ${it.notes.slice(0, 300)}` : text, from: "Your plan", on: true }); n++;
      }
    });
    return n;
  },
  addNlIdea(text: string) { set((g) => { g.newsletter.ideas.push({ id: uid(), text, from: "You", on: true }); }); },
  /** The issue's one call to action, in the person's own words; the next issue starts with it. */
  editIssueCta(issueId: string, cta: string) { set((g) => { find(g.newsletter.issues, issueId).plan.cta = cta; }); },
  // The issue's own items (the lead is the first).
  addPlanItem(issueId: string, text: string) { set((g) => { const i = find(g.newsletter.issues, issueId); setItems(i, [...planItems(i), text]); }); },
  /** Its new words; empty takes it out. */
  editPlanItem(issueId: string, n: number, text: string) { set((g) => { const i = find(g.newsletter.issues, issueId); setItems(i, planItems(i).map((x, k) => (k === n ? text.trim() : x)).filter(Boolean)); }); },
  leadPlanItem(issueId: string, n: number) { set((g) => { const i = find(g.newsletter.issues, issueId); const all = planItems(i); const [x] = all.splice(n, 1); if (x) setItems(i, [x, ...all]); }); },
  approveIssuePlan(issueId: string) {
    set((g) => {
      const i = find(g.newsletter.issues, issueId); const picks = planPicks(g, i);
      i.plan = { ...i.plan, lead: picks[0] ?? "Lead piece", items: picks.slice(1), cta: i.plan.cta.trim() || (isLive() ? "" : "Book a 20-minute demo") };
      i.state = "writing"; i.t = now(); i.log.unshift({ at: stamp(), text: "Plan approved" });
      g.jobs.push({ kind: "writeIssue", due: now() + 3200, id: issueId });
      toast(g, claudeOn() ? "Plan approved. Your Claude is writing the issue." : "Plan approved. The issue waits for your Claude: connect it and it gets written.");
    });
  },
  pickSubject(issueId: string, n: number) { set((g) => { const i = find(g.newsletter.issues, issueId); const o = i.subjectOptions[n]!; i.subject = o.subject; i.preview = o.preview; i.flags = keepDone(i.flags, issueFlags(i)); }); },
  /** Live: a segment read from their tool (`segmentId` empty = the whole list) with its real count (0 = not known). */
  editIssue(issueId: string, v: Partial<Pick<Issue, "subject" | "preview" | "sendAt" | "sendTime">> & { segment?: string; segmentId?: string; count?: number }) {
    set((g) => {
      const i = find(g.newsletter.issues, issueId); const { segment, segmentId, count, ...rest } = v;
      if (segment && isLive()) { i.to = { segment, count: count ?? 0 }; i.segmentId = segmentId || undefined; }
      else if (segment) i.to = { segment, count: segment === "All subscribers" ? 2391 : segment === "Customers" ? 412 : 1979 };
      Object.assign(i, rest); i.flags = keepDone(i.flags, issueFlags(i));
    });
  },
  /** An issue a chat wrote arrives without its checks: run them once it's open (as a post's checkPost). */
  checkIssue(issueId: string) {
    const i0 = gtmNow().newsletter.issues.find((x) => x.id === issueId); if (!i0 || i0.state !== "review" || !i0.blocks.length || sameFlags(i0.flags, issueFlags(i0))) return;
    set((g) => { const i = g.newsletter.issues.find((x) => x.id === issueId); if (i) i.flags = keepDone(i.flags, issueFlags(i)); });
  },
  editBlock(issueId: string, blockId: string, text: string) { set((g) => { const i = find(g.newsletter.issues, issueId); const b = i.blocks.find((x) => x.id === blockId); if (b) b.text = text; i.flags = keepDone(i.flags, issueFlags(i)); }); },
  addBlock(issueId: string, kind: Issue["blocks"][number]["kind"], after: number) { set((g) => { const i = find(g.newsletter.issues, issueId); i.blocks.splice(after + 1, 0, { id: uid(), kind, text: kind === "button" ? "Read more" : kind === "heading" ? "New heading" : kind === "text" ? "New paragraph" : "", href: kind === "button" ? (isLive() ? helpers.state().context?.site ?? "" : "fernway.io") : undefined }); }); },
  moveBlock(issueId: string, idx: number, dir: -1 | 1) { set((g) => { const b = find(g.newsletter.issues, issueId).blocks; const j = idx + dir; if (j < 0 || j >= b.length) return; [b[idx], b[j]] = [b[j]!, b[idx]!]; }); },
  removeBlock(issueId: string, blockId: string) { set((g) => { const i = find(g.newsletter.issues, issueId); i.blocks = i.blocks.filter((b) => b.id !== blockId); }); },
  fixIssueFlag(issueId: string, flagId: string, how: "ok" | "claude") {
    // Live: the issue and the check go to the customer's own AI, which sends back the fixed issue.
    if (how === "claude" && isLive()) { const f = find(gtmNow().newsletter.issues, issueId).flags.find((x) => x.id === flagId); if (f) void liveFixIssue(issueId, `Fix this check: ${f.text}. ${f.fix}.`); return; }
    set((g) => { const i = find(g.newsletter.issues, issueId); const f = i.flags.find((x) => x.id === flagId); if (!f) return;
      if (how === "claude") i.blocks.forEach((b) => { b.text = b.text.replace(/ and the price went up 7%/, ""); });
      f.done = true; i.log.unshift({ at: stamp(), text: how === "claude" ? `Claude fixed: ${f.text}` : `You marked OK: ${f.text}` }); });
  },
  sendTest(issueId: string, emails: string[]) { set((g) => { const i = find(g.newsletter.issues, issueId); i.tested = emails; i.log.unshift({ at: stamp(), text: `Test sent through ${g.newsletter.tool?.name} to ${emails.join(", ")}` }); toast(g, `Test sent to ${emails.join(", ")} through ${g.newsletter.tool?.name}.`); }); },
  approveIssue(issueId: string) {
    // Live, copy and paste: approved here; nothing goes anywhere until they paste it into their tool.
    if (copyOnly()) { set((g) => { const i = find(g.newsletter.issues, issueId); i.state = "scheduled"; i.log.unshift({ at: stamp(), text: `Approved · copy it into ${g.newsletter.tool?.name}` }); toast(g, `Approved. Copy it into ${g.newsletter.tool?.name} from the issue page.`, `/newsletter/i/${issueId}`); }); return; }
    set((g) => {
      const i = find(g.newsletter.issues, issueId); i.state = "scheduled";
      i.blocks.forEach((b) => { if (b.creativeId) { const c = g.creatives.items.find((x) => x.id === b.creativeId); if (c) c.state = "approved"; } });
      const tool = g.newsletter.tool?.name ?? "your tool";
      i.log.unshift({ at: stamp(), text: g.newsletter.draftOnly ? `Approved · saved as a draft in ${tool}` : `Approved · scheduled in ${tool} for ${new Date(`${issueDay(i)}T12:00:00`).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })} ${issueTime(i, g.newsletter)}` });
      toast(g, g.newsletter.draftOnly ? `Saved as a draft in ${tool}. Send it from there.` : `Scheduled in ${tool}. Stats come back a day after it goes out.`, "/newsletter");
    });
  },
  /** Delete an issue; restoreIssue puts the same issue back (Undo). A scheduled one is unscheduled first. */
  deleteIssue(issueId: string) { set((g) => { g.newsletter.issues = g.newsletter.issues.filter((x) => x.id !== issueId); }); },
  restoreIssue(issue: Issue) { set((g) => { if (!g.newsletter.issues.some((x) => x.id === issue.id)) g.newsletter.issues.push(issue); }); },
  unscheduleIssue(issueId: string) { set((g) => { const i = find(g.newsletter.issues, issueId); i.state = "review"; i.log.unshift({ at: stamp(), text: "Unscheduled" }); }); },
  planNextIssue() { set((g) => { planIssue(g, g.newsletter.active); }); },
  /** Newsletter › New newsletter: name, list, cadence and sections; the first issue is planned and drafted at once. */
  createNewsletter(v: Omit<NlList, "id">, topic: string) {
    const id = uid();
    set((g) => {
      g.newsletter.lists.push({ id, ...v }); g.newsletter.active = id;
      const issue = planIssue(g, id);
      issue.plan = { lead: topic || NL_IDEAS[0]?.text || "", items: NL_IDEAS.slice(1, 3).map((x) => x.text), cta: isLive() ? "" : "Book a 20-minute demo" };
      issue.state = "writing"; issue.t = now(); issue.log.unshift({ at: stamp(), text: `New newsletter "${v.name}": first issue planned from ${topic ? "your topic" : "your recent content"}` });
      g.jobs.push({ kind: "writeIssue", due: now() + 3200, id: issue.id });
    });
    return id;
  },
  setActiveNl(id: string) { set((g) => { g.newsletter.active = id; }); },
};
