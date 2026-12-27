// What's waiting on you: plans, exits, drafts, tasks, accounts that just got engaged, pages, ads on hold.
import { programWeek } from "../abm-program";
import { accOf, acct, personOf, shortDate } from "./helpers";
import { moved } from "./score";
import { audience } from "./ads";
import { programExit } from "./programs";
import type { AbmState } from "./types";
import { MIN_AUDIENCE } from "./types";

// ---- what's waiting on you -------------------------------------------------------------------------------------------
export type Todo = { id: string; kind: "draft" | "task" | "hot" | "page" | "ads" | "plan" | "check"; title: string; meta: string; href: string; button: string };
export function abmTodos(p: AbmState): Todo[] {
  const out: Todo[] = [];
  for (const x of p.programs.filter((y) => y.state === "draft")) out.push({ id: `apl:${x.id}`, kind: "plan", title: `1:1 plan for ${accOf(p, x.accountId)?.name ?? "an account"}`, meta: "Approve the plan to start it", href: `${acct(x.accountId)}?tab=plan`, button: "Review plan" });
  for (const x of p.programs.filter((y) => y.state === "approved" && programWeek(y.startAt) >= y.weeks - 1)) out.push({ id: `aex:${x.id}`, kind: "check", title: `${accOf(p, x.accountId)?.name ?? "Program"}: week ${x.weeks}, decide the exit`, meta: programExit(p, x).why, href: `${acct(x.accountId)}?tab=plan`, button: "Decide" });
  for (const d of p.drafts.filter((x) => x.state === "review")) {
    const a = accOf(p, d.accountId); const who = personOf(p, d.personId);
    out.push({ id: `ad:${d.id}`, kind: "draft", title: `Email to ${who?.name ?? "contact"}, ${a?.name ?? ""}`, meta: `${d.programId ? "1:1 program" : p.plays.find((x) => x.id === d.playId)?.name ?? "Your draft"} · approve before it sends`, href: `/outbound/review?d=${d.id}`, button: "Review" });
  }
  for (const t of p.tasks.filter((x) => !x.done)) out.push({ id: `at:${t.id}`, kind: "task", title: t.text, meta: `${accOf(p, t.accountId)?.name} · ${t.owner ?? accOf(p, t.accountId)?.owner}${t.due ? ` · due ${shortDate(t.due)}` : ""}`, href: `${acct(t.accountId)}?tab=${t.programId ? "plan" : "activity"}`, button: "Open" });
  for (const m of moved(p).filter((m) => m.to === "engaged" && m.from !== "engaged")) {
    const busy = p.drafts.some((d) => d.accountId === m.a.id && ["writing", "review"].includes(d.state)) || p.tasks.some((t) => t.accountId === m.a.id && !t.done) || p.programs.some((x) => x.accountId === m.a.id && x.state !== "ended");
    if (!busy) out.push({ id: `ah:${m.a.id}`, kind: "hot", title: `${m.a.name} is engaged`, meta: `Tier ${m.a.tier} · ${m.why[0]?.text ?? "score rose"} · pick a next step`, href: acct(m.a.id), button: "Open" });
  }
  for (const v of p.pages.filter((x) => x.state === "review")) out.push({ id: `ap:${v.id}`, kind: "page", title: `Page for ${v.label}`, meta: "Personalized page · approve before it goes live", href: `/outbound/pages?v=${v.id}`, button: "Review" });
  for (const c of p.campaigns.filter((x) => x.state === "draft" && x.companies.length && x.titles.length && x.creative && audience(p, x) < MIN_AUDIENCE)) out.push({ id: `aa:${c.id}`, kind: "ads", title: `${c.name} is on hold`, meta: `Audience ${audience(p, c)} · LinkedIn needs ${MIN_AUDIENCE}+`, href: `/outbound/ads/${c.id}`, button: "Fix" });
  return out;
}
