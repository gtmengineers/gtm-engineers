// 1:1 programs (lib/abm-program.ts): coverage, the exit, running a due touch; plays firing on a new signal; drafts.
import { coverageCheck, isDraftChannel, proposeExit, type TouchStatus } from "../abm-program";
import { uid } from "../uid";
import { accOf, claudeOn, daysAgo, now, nowIso, personOf, reachable } from "./helpers";
import { committee, stageAt } from "./score";
import { blockedWhy, touchBlocked } from "./guard";
import { adsForAccount } from "./ads";
import { pageForAccount } from "./pages";
import type { AbmState, Account, Draft, Person, Program, Role, Run, Signal, Task, Touch } from "./types";

// ---- 1:1 programs -----------------------------------------------------------------------------------------------------
/** Who in the committee engaged since the program started: a signal, a reply or a connect. */
export function engagedSince(p: AbmState, accountId: string, since: string) {
  const t = new Date(since).getTime();
  return new Set(p.people.filter((x) => x.accountId === accountId && (x.replied || x.connected || p.signals.some((s) => s.personId === x.id && new Date(s.at).getTime() >= t))).map((x) => x.id));
}
export function programCheck(p: AbmState, x: Program) {
  return coverageCheck(p.people.filter((q) => q.accountId === x.accountId).map((q) => ({ id: q.id, name: q.name, role: q.role, dnc: q.dnc, left: q.left })), engagedSince(p, x.accountId, x.startAt));
}
export function programExit(p: AbmState, x: Program) {
  const a = accOf(p, x.accountId);
  return proposeExit({ hasDeal: !!a?.openDeal, replied: p.people.some((q) => q.accountId === x.accountId && !!q.replied && new Date(q.replied).getTime() >= new Date(x.startAt).getTime()), stage: a ? stageAt(p, a) : "unknown" });
}

/** Run one touch that's due: a draft to Review (their AI writes it) or a dated task for the owner. */
export function runTouch(p: AbmState, x: Program, t: Touch) {
  const a = accOf(p, x.accountId); if (!a) return;
  const who = personOf(p, t.personId);
  const blocked = touchBlocked(p, a, who, t);
  if (blocked) { const [why, wait] = blocked; t.note = why; if (!wait) t.status = "blocked"; return; }
  t.note = undefined;
  if (t.channel === "page") { t.status = "done"; t.note = pageForAccount(p, a).note; return; }
  if (t.channel === "ads") { t.status = "done"; t.note = adsForAccount(p, a).note; return; }
  if (isDraftChannel(t.channel) && who) {
    const d = startDraft(p, a, who, "program", undefined, t.brief);
    d.programId = x.id; d.touchId = t.id;
    t.status = "drafted"; t.draftId = d.id;
  } else {
    const task: Task = { id: uid(), programId: x.id, touchId: t.id, accountId: a.id, personId: who?.id, kind: t.channel, text: t.title, createdAt: nowIso(), due: t.due, owner: t.owner };
    p.tasks.unshift(task); t.status = "task"; t.taskId = task.id;
  }
}

/** Start a draft for one person: their Claude writes it (2 s here); with no Claude connected it waits. */
export function startDraft(p: AbmState, a: Account, who: Person, kind: Draft["kind"], playId?: string, brief?: string): Draft {
  const d: Draft = { id: uid(), playId, accountId: a.id, personId: who.id, kind, subject: "", body: "", state: claudeOn() ? "writing" : "waiting_claude", createdAt: nowIso(), ...(brief ? { brief } : {}) };
  p.drafts.unshift(d);
  if (claudeOn()) p.jobs.push({ kind: "draft", id: d.id, due: now() + 2000 });
  return d;
}

/** A new signal: score it, and run every play it triggers, through the guardrails. */
export function fire(p: AbmState, s: Signal) {
  const a = accOf(p, s.accountId); if (!a) return;
  const log = (playId: string, status: Run["status"], note: string, personId?: string) => p.runs.unshift({ id: uid(), playId, accountId: a.id, personId, status, note, at: nowIso() });
  const people = reachable(p, a.id);
  for (const play of p.plays.filter((x) => x.on)) {
    if (play.kind === "pricing" && s.kind === "visit" && s.high && a.tier === 1) {
      const order = ["Champion", "Economic buyer"].map((r) => people.find((x) => x.role === r)).filter(Boolean) as Person[];
      const pick = order.find((x) => !blockedWhy(p, a, x, play.id));
      if (!pick) { log(play.id, "skipped", blockedWhy(p, a, order[0], play.id) ?? "No champion or economic buyer known"); continue; }
      startDraft(p, a, pick, "pricing", play.id); log(play.id, "drafted", `Draft to ${pick.name} · owner alerted (${a.owner})`, pick.id);
    }
    if (play.kind === "champion" && s.kind === "job" && a.source !== "customer") {
      const who = personOf(p, s.personId); const why = blockedWhy(p, a, who, play.id);
      if (!who || why) { log(play.id, "skipped", why ?? "Person not known", s.personId); continue; }
      startDraft(p, a, who, "champion", play.id); log(play.id, "drafted", `Draft to ${who.name}`, who.id);
    }
    if (play.kind === "multi" && s.kind === "visit" && a.tier && a.tier <= 2) {
      const ids = [...new Set(p.signals.filter((x) => x.accountId === a.id && x.kind === "visit" && x.personId && daysAgo(x.at) < 7).map((x) => x.personId!))];
      if (ids.length < 2 || p.runs.some((r) => r.playId === play.id && r.accountId === a.id && daysAgo(r.at) < 7 && r.status === "drafted")) continue;
      const done: string[] = [];
      for (const id of ids) { const who = personOf(p, id); if (!who) continue; const why = blockedWhy(p, a, who, play.id); if (why) { log(play.id, "skipped", why, id); continue; } startDraft(p, a, who, "multi", play.id); done.push(who.name); }
      const miss = committee(p, a).missing;
      if (done.length) log(play.id, "drafted", `Drafts to ${done.join(" and ")}${miss.length ? ` · missing: ${miss.join(", ")}` : ""}`);
    }
    if (play.kind === "ads" && s.kind === "ad" && a.tier) {
      const n = p.signals.filter((x) => x.accountId === a.id && x.kind === "ad" && daysAgo(x.at) < 7).length;
      if (n < 3) continue;
      const made: string[] = [];
      for (const r of ["Economic buyer", "Champion"] as Role[]) {
        const who = people.find((x) => x.role === r); if (!who || p.tasks.some((t) => t.personId === who.id && !t.done)) continue;
        const why = blockedWhy(p, a, who, play.id); if (why) { log(play.id, "skipped", why, who.id); continue; }
        p.tasks.unshift({ id: uid(), playId: play.id, accountId: a.id, personId: who.id, kind: "connect", text: `Connect on LinkedIn with ${who.name}`, createdAt: nowIso() }); made.push(who.name);
      }
      if (made.length) log(play.id, "task", `${made.length} connect task${made.length > 1 ? "s" : ""} for ${a.owner}`);
    }
  }
}
/** A program touch follows its draft or task: sent, done or skipped. */
export function settleTouch(p: AbmState, o: { draftId?: string; taskId?: string }, status: TouchStatus, note?: string) {
  for (const x of p.programs) for (const t of x.touches) if ((o.draftId && t.draftId === o.draftId) || (o.taskId && t.taskId === o.taskId)) { t.status = status; if (note) t.note = note; }
}
