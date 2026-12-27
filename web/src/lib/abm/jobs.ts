// The tick (400 ms, local only): the demo stand-in for the customer's Claude (drafts, pages, plans, assets), the tag
// check, research, and program touches that fall due.
import { helpers } from "../store";
import { draftText } from "../demo-lazy";
import { buildPlan, touchDate } from "../abm-program";
import { uid } from "../uid";
import { abmSnapshot, emit, replaceState } from "./state";
import { accOf, acct, daysAgo, now, nowIso, personOf, toast } from "./helpers";
import { assetText } from "./pages";
import { runTouch } from "./programs";
import type { AbmState } from "./types";

// ---- the customer's Claude, demo stand-in --------------------------------------------------------------------------
const touchSig = (p: AbmState) => JSON.stringify(p.programs.map((x) => x.touches.map((t) => [t.status, t.note])));
export function tick() {
  const due = abmSnapshot().jobs.filter((j) => j.due <= now());
  const touchesDue = abmSnapshot().programs.some((x) => x.state === "approved" && x.touches.some((t) => t.status === "planned" && new Date(t.due).getTime() <= now()));
  if (!due.length && !touchesDue) return;
  const before = touchSig(abmSnapshot());
  const next = structuredClone(abmSnapshot());
  next.jobs = next.jobs.filter((j) => j.due > now());
  for (const job of due) {
    if (job.kind === "draft") {
      const d = next.drafts.find((x) => x.id === job.id); if (!d || d.state !== "writing") continue;
      const a = accOf(next, d.accountId)!; const who = personOf(next, d.personId)!;
      Object.assign(d, draftText(d.kind, a, who, d.brief)); d.state = "review";
      toast(`Your Claude drafted an email to ${who.name} at ${a.name}. Approve it before it sends.`, `/outbound/review?d=${d.id}`);
    } else if (job.kind === "page") {
      const v = next.pages.find((x) => x.id === job.id); if (!v || v.state !== "writing") continue;
      const a = v.scope === "account" ? accOf(next, v.key) : undefined; const ind = a?.industry ?? (v.scope === "industry" ? v.key : "");
      v.h1 = a ? `${a.name}: every contract in one place` : ind ? `Contract management for ${ind.toLowerCase()} teams` : "Contracts for teams without a legal department";
      v.sub = a ? `Renewal dates, notice periods and owners for ${a.employees} people, without a legal team.` : "One place for every contract, and a reminder before each renewal.";
      v.state = "review"; v.updatedAt = nowIso();
      toast(`Your Claude drafted the page for ${v.label}. Approve it to go live.`, `/outbound/pages?v=${v.id}`);
    } else if (job.kind === "check") {
      next.tag.checking = false; next.tag.seenAt = nowIso();
      toast(`Tag seen on ${next.tag.site}.`);
    } else if (job.kind === "plan") {
      const x = next.programs.find((y) => y.id === job.id); if (!x || x.state !== "writing") continue;
      const a = accOf(next, x.accountId)!;
      const ps = next.people.filter((q) => q.accountId === a.id);
      const plan = buildPlan(x.template, { name: a.name, industry: a.industry, employees: a.employees, tier: a.tier, signals: next.signals.filter((s) => s.accountId === a.id && daysAgo(s.at) < 30).map((s) => s.text), hasDeal: !!a.openDeal },
        ps.map((q) => ({ id: q.id, name: q.name, role: q.role, title: q.title, replied: !!q.replied, dnc: q.dnc, left: q.left })), x.owner, helpers.state().context?.offerings?.[0] ?? "");
      const start = nowIso();
      Object.assign(x, { state: "draft", goal: plan.goal, pain: plan.pain, exit: plan.exit, weeks: plan.weeks, startAt: start, touches: plan.touches.map((t) => ({ ...t, id: uid(), due: touchDate(start, t.week, t.day), status: "planned" as const })) });
      toast(`The plan for ${a.name} is ready. Approve it to start.`, `${acct(a.id)}?tab=plan`);
    } else if (job.kind === "asset") {
      const x = next.assets.find((y) => y.id === job.id); if (!x || x.state !== "writing") continue;
      const a = accOf(next, x.accountId); if (!a) continue;
      x.blocks = assetText(next, x.kind, a); x.title = x.blocks[0]!.text; x.state = "review"; x.updatedAt = nowIso();
      toast(`Your Claude drafted the ${x.kind === "onepager" ? "one-pager" : "business case"} for ${a.name}. Approve it before the rep sends it.`, `/outbound/accounts/${a.id}?tab=assets`);
    } else if (job.kind === "research") {
      const a = next.accounts.find((y) => y.id === job.accountId); if (a) a.researchAt = nowIso();
    }
  }
  for (const x of next.programs.filter((y) => y.state === "approved")) for (const t of x.touches.filter((y) => y.status === "planned" && new Date(y.due).getTime() <= now())) runTouch(next, x, t);
  if (!due.length && touchSig(next) === before) return;
  replaceState(next); emit();
}
