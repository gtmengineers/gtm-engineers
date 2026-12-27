// LinkedIn slots, people and consistency, the week's plan, posting, and the newsletter's issue plan and sends.
import { isLive } from "../mode";
import { NL_IDEAS } from "../demo-lazy";
import { uid } from "../uid";
import { fmtDay } from "../dates";
import { nextIssueDate } from "./issue-date";
import { iso, nextDay, now, stamp, today } from "./state";
import { ideaPool } from "./shared";
import type { Gtm, Issue, Person, Post } from "./types";

export const slotLabel = (slot?: string) => (slot ? new Date(slot).toLocaleString("en-US", { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) : "Next free slot");
/** A posting day the same way everywhere: "30 Sept". */
export const dayLabel = (iso?: string) => (iso ? fmtDay(iso) : "");
/** Post format, capitalized the same way everywhere. */
export const kindLabel = (k: string) => ({ text: "Text", image: "Image", carousel: "Carousel", poll: "Poll", video: "Video", document: "Document" } as Record<string, string>)[k] ?? k[0].toUpperCase() + k.slice(1);

// ---- people, slots and consistency ---------------------------------------------------------------------------------
/** Everyone who posts. The founder's name and connection come from the LinkedIn setup. */
export function team(g: Gtm): Person[] {
  const a = g.social.accounts.profile;
  // The founder is always in the team (live starts with nobody in the list), connected as the server says.
  const list = g.social.people ?? [];
  const all = list.some((p) => p.id === "profile") ? list : [{ id: "profile", name: a.name, role: "", connected: a.connected, days: [], time: "08:30", voice: "" } as Person, ...list];
  return all.map((p) => (p.id === "profile" ? { ...p, name: a.name, connected: a.connected } : p));
}
/** Who a post goes out as: the company page, the founder or a teammate. */
/** The infographic's made slides (on the server), if any: the approved ones once it's approved, else the current ones. */
export function slidesOfPost(g: Gtm, p: Post): string[] {
  if (p.picture && p.picture.ig === p.infographicId && ["scheduled", "ready", "posted"].includes(p.state)) return p.picture.keys;
  return currentSlides(g, p);
}
/** Approving a post keeps the picture it was approved with. */
export function keepPicture(g: Gtm, p: Post) {
  const keys = p.infographicId && !p.igOff ? currentSlides(g, p) : [];
  if (keys.length) p.picture = { ig: p.infographicId!, keys }; else p.picture = undefined;
}
/** An infographic is about to change: its approved posts keep the picture they had until they're back in drafts, to be
 *  approved again. Returns their ids. */
export function askAgain(g: Gtm, on: (p: Post) => boolean): string[] {
  const ids: string[] = [];
  for (const p of g.social.posts) {
    if (p.igOff || !on(p)) continue;
    const held = p.state === "review" && !!p.failed?.reconnect;   // approved too: it goes out by itself on reconnecting
    if (p.state !== "scheduled" && p.state !== "ready" && !held) continue;
    if (!p.picture) keepPicture(g, p);
    if (held) p.failed = undefined; else ids.push(p.id);
    p.log.unshift({ at: stamp(), text: "Its picture changed · approve it again" });
  }
  return ids;
}
function currentSlides(g: Gtm, p: Post): string[] {
  const ig = p.infographicId ? g.social.infographics.find((x) => x.id === p.infographicId) : undefined;
  const v = ig?.versions?.[ig.cur ?? ig.versions.length - 1];
  return (v?.keys ?? []).filter((k): k is string => typeof k === "string");
}
/** Live: why this post can't go to LinkedIn by itself, or null. Pictures from Creatives are drawn in the browser and
 *  can't be sent; a company page post never goes (he posts it). */
export function cantSend(g: Gtm, p: Post): string | null {
  if (!isLive() || p.account === "page") return null;
  if ((p.kind === "image" || p.kind === "carousel") && !slidesOfPost(g, p).length)
    return p.infographicId ? (p.kind === "carousel" ? "The slides aren't made yet" : "The infographic isn't made yet")
      : p.kind === "carousel" ? "Make the slides first (Make carousel), or switch the post to Text" : "This picture can't be sent to LinkedIn yet · make it an infographic, or switch the post to Text";
  if (p.infographicId && !p.igOff && slidesOfPost(g, p).length > 20) return "LinkedIn takes up to 20 slides from an app · download the PDF and post it yourself, or make it shorter";
  return null;
}

export function whoOf(g: Gtm, account: string): { name: string; role: string; page: boolean } {
  if (account === "page") return { name: g.social.accounts.page.name || "Company page", role: "Company page", page: true };
  const p = team(g).find((x) => x.id === account);
  return { name: p?.name ?? g.social.accounts.profile.name, role: p?.role ?? "", page: false };
}
/** Every posting slot in a week: the founder's and the page's (Settings › slots), plus each connected teammate's days. */
/** "your profile" when the name is the plain "You" (no name set yet), else "Ana's profile". */
export function profileOf(g: Gtm, account: string): string {
  const n = whoOf(g, account).name;
  return !n || n === "You" ? "your profile" : `${n}'s profile`;
}
export function allSlots(g: Gtm): { day: number; time: string; account: string }[] {
  const mates = team(g).filter((p) => p.id !== "profile" && p.connected).flatMap((p) => p.days.map((day) => ({ day, time: p.time, account: p.id })));
  return [...g.social.slots, ...mates];
}
const hash = (t: string) => { let h = 7; for (const c of t) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h; };
const monday = (d: Date) => { const x = new Date(d); x.setHours(0, 0, 0, 0); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return x; };
export type CWeek = { start: Date; days: { date: Date; n: number; future: boolean; before: boolean }[]; planned: number; done: number; current: boolean; on: boolean };
/**
 * Weekly consistency for everyone, the page or one person: a GitHub-style grid of posting days, and how many weeks met
 * the plan. Weekly with grace (broken daily streaks backfire): a missed week never resets the count; it reads
 * "back on track". Past weeks are demo history from the slots; this week counts real posts only.
 */
export function consistency(g: Gtm, who = "all", weeks = 12) {
  const t = today(g); t.setHours(0, 0, 0, 0); const thisMon = monday(t);
  const slots = allSlots(g).filter((s) => who === "all" || s.account === who);
  // Live: the plan starts this week and only real posts count; the demo fills in past weeks.
  const liveStart = iso(monday(t));
  const ppl = team(g); const since = (acct: string) => (isLive() ? liveStart : acct === "page" ? "2026-08-17" : ppl.find((p) => p.id === acct)?.since);
  const real = g.social.posts.filter((p) => p.state === "posted" && p.postedAt && (who === "all" || p.account === who));
  const out: CWeek[] = [];
  for (let w = 0; w < weeks; w++) {
    const start = new Date(thisMon); start.setDate(start.getDate() - (weeks - 1 - w) * 7);
    const current = w === weeks - 1; const ago = weeks - 1 - w;
    const days = Array.from({ length: 7 }, (_, k) => { const date = new Date(start); date.setDate(date.getDate() + k); return { date, n: 0, future: date > t, before: false }; });
    let planned = 0;
    slots.forEach((s, k) => {
      const date = days[(s.day + 6) % 7]!.date; const from = since(s.account);
      if (!from || iso(date) < from) return;
      planned++;
      if (current || isLive()) return;
      const skip = (s.account === "profile" && ago === 6 && k === 0) || (s.account !== "profile" && s.account !== "page" && hash(s.account + ago) % 11 === 0);
      if (!skip) days[(s.day + 6) % 7]!.n++;
    });
    if (current || isLive()) real.forEach((p) => { const d = days.find((x) => iso(x.date) === p.postedAt); if (d) d.n++; });
    const firstPlan = slots.map((s) => since(s.account)).filter(Boolean).sort()[0];
    days.forEach((d) => { d.before = !firstPlan || iso(d.date) < firstPlan; });
    const done = days.reduce((n, d) => n + d.n, 0);
    out.push({ start, days, planned, done, current, on: planned > 0 && done >= planned });
  }
  const past = out.filter((w) => !w.current && w.planned > 0);
  let run = 0; for (let i = past.length - 1; i >= 0 && past[i]!.on; i--) run++;
  const missed = [...past].reverse().find((w) => !w.on);
  return { weeks: out, planWeeks: past.length, onWeeks: past.filter((w) => w.on).length, run, perWeek: slots.length, missed: missed?.start, posts: out.reduce((n, w) => n + w.done, 0) };
}

export function slotsAhead(g: Gtm, weeks = 3): { at: string; account: Post["account"] }[] {
  const out: { at: string; account: Post["account"] }[] = [];
  const t = today(g);
  for (let w = 0; w < weeks; w++) for (const s of allSlots(g)) {
    const d = nextDay(t, s.day); d.setDate(d.getDate() + w * 7); const [h, m] = s.time.split(":").map(Number); d.setHours(h!, m!, 0, 0);
    out.push({ at: d.toISOString(), account: s.account });
  }
  return out.sort((a, b) => a.at.localeCompare(b.at));
}
export function nextFreeSlot(g: Gtm, account: Post["account"]): string {
  const taken = new Set(g.social.posts.filter((p) => !["skipped", "posted"].includes(p.state)).map((p) => p.slot));
  const ahead = slotsAhead(g, 6);
  const free = ahead.find((s) => s.account === account && !taken.has(s.at)) ?? ahead.at(-1);
  if (free) return free.at;
  // No posting days set (a customer, 4 Dec: Write a post crashed, "This page couldn't load"): the next weekday at 8:30.
  const d = today(g); d.setDate(d.getDate() + 1); while (d.getDay() === 0 || d.getDay() === 6) d.setDate(d.getDate() + 1);
  d.setHours(8, 30, 0, 0); return d.toISOString();
}
export function planWeek(g: Gtm) {
  const slots = slotsAhead(g, 1);
  // Ideas not already in the pipeline first, then the rest (past posts can be revisited from a new angle).
  const active = new Set(g.social.posts.filter((p) => !["posted", "skipped"].includes(p.state)).map((p) => p.angle));
  const recent = new Set(g.social.posts.filter((p) => p.state === "posted").map((p) => p.angle));
  const pool = ideaPool();
  const ideas = [...pool.filter((i) => !active.has(i.angle) && !recent.has(i.angle)), ...pool.filter((i) => !active.has(i.angle) && recent.has(i.angle))];
  // One idea per slot and never the same title twice in a week; spare slots stay open for the team.
  slots.forEach((s, n) => { if (n >= ideas.length) return; const i = ideas[n]!; g.social.posts.push({ id: uid(), ...i, account: s.account, text: "", state: "planned", slot: s.at, flags: [], log: [{ at: stamp(), text: `Idea from ${i.from}` }] }); });
  g.social.weekApproved = false;
}
export function queueWrite(g: Gtm, p: Post) { p.t = now(); g.jobs.push({ kind: "writePost", due: now() + 2200 + Math.random() * 2000, id: p.id }); }
export function publish(g: Gtm, p: Post) {
  p.state = "posted"; p.postedAt = iso(today(g));
  const base = p.infographicId ? 14000 : p.kind === "carousel" ? 11000 : p.kind === "poll" ? 9000 : p.kind === "image" ? 8000 : 6500;
  p.stats = { impressions: Math.round(base * (0.8 + Math.random() * 0.6)), reactions: 0, comments: 0, reposts: 0, clicks: 0 };
  p.stats.reactions = Math.round(p.stats.impressions * 0.022); p.stats.comments = Math.round(p.stats.reactions * 0.16); p.stats.reposts = Math.round(p.stats.reactions * 0.05); p.stats.clicks = Math.round(p.stats.impressions * 0.011);
  if (p.infographicId) p.stats.saves = Math.round(p.stats.impressions * (0.004 + Math.random() * 0.003));
  p.log.unshift({ at: stamp(), text: `Posted on ${p.account === "page" ? "the company page" : profileOf(g, p.account)}${p.firstComment ? " · first comment added 1 minute later" : ""}` });
}
export function publishDue(g: Gtm) {
  const t = today(g).toISOString();
  // Never with a blank left in it: it stays scheduled and the post says what to fill.
  g.social.posts.filter((p) => p.state === "scheduled" && p.slot && p.slot <= t && !/\[(?:NEED\b[^\]]*|(?:add|insert|your|placeholder|tbd|todo|before publish(?:ing)?|before you publish|replace with|editor.?s? note|note to (?:the )?editor)\b[^\]]*)\]/i.test(p.text)).forEach((p) => publish(g, p));
  if (g.social.setup === "done" && !g.social.posts.some((p) => ["planned", "writing", "waiting_claude", "review", "scheduled"].includes(p.state))) planWeek(g);
}
export function planIssue(g: Gtm, nlId = "main"): Issue {
  const nl = g.newsletter; const list = nl.lists?.find((x) => x.id === nlId); const mine = nl.issues.filter((i) => (i.nl ?? "main") === nlId);
  // Live: the first issue is #1 (the demo carries on from its past issues).
  const no = list || isLive() ? Math.max(0, ...mine.map((i) => i.no)) + 1 : Math.max(7, ...mine.map((i) => i.no)) + 1;
  const cadence = list?.cadence ?? nl.cadence; const day = list?.day ?? nl.day;
  const last = mine.filter((i) => i.state === "sent").map((i) => i.sendAt).sort().at(-1) ?? iso(today(g));
  const d = nextIssueDate(new Date(last), today(g), cadence, day);
  // Items from an uploaded content plan stay, first; the rest are fresh ideas.
  const fromPlan = (nl.ideas ?? []).filter((x) => x.from === "Your plan");
  nl.ideas = [...fromPlan, ...NL_IDEAS.map((x, i) => ({ ...x, on: i < Math.max(0, 3 - fromPlan.length) }))];
  const issue: Issue = { id: uid(), ...(list ? { nl: nlId } : {}), no, subject: "", preview: "", subjectOptions: [], to: { segment: list?.audience ?? (isLive() ? nl.tool?.audience ?? "Your list" : "All subscribers"), count: list?.count ?? nl.tool?.count ?? 0 }, from: { name: nl.fromName, email: nl.fromEmail }, sendAt: iso(d), state: "plan", plan: { lead: "", items: [], cta: isLive() ? mine.find((x) => x.plan.cta)?.plan.cta ?? "" : "" }, blocks: [], flags: [], log: [{ at: stamp(), text: `Planned for ${d.toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })}` }] };
  nl.issues.unshift(issue); return issue;
}
export function sendDue(g: Gtm) {
  const t = iso(today(g));
  g.newsletter.issues.filter((i) => i.state === "scheduled" && !g.newsletter.draftOnly && i.sendAt <= t).forEach((i) => {
    const n = i.to.count; const clicks = Math.round(n * (0.085 + Math.random() * 0.03));
    i.state = "sent"; i.stats = { delivered: n - 6, opens: Math.round(n * 0.43), clicks, unsubs: 3 + Math.round(Math.random() * 4),
      links: i.blocks.filter((b) => b.kind === "button" && b.href).map((b, k) => ({ url: b.href!, clicks: Math.round(clicks * (k === 0 ? 0.55 : 0.45 / Math.max(1, k))) })), first24: [0.4, 0.17, 0.1, 0.07, 0.05, 0.04, 0.03, 0.03] };
    i.log.unshift({ at: stamp(), text: `Sent by ${g.newsletter.tool?.name} to ${n.toLocaleString("en-US")} people · stats pulled` });
    if (!g.newsletter.issues.some((x) => x.state !== "sent" && !x.nl)) planIssue(g);
  });
}

/** Where an idea came from, in words: "Added by you", "From your Search agent". */
export const fromLabel = (from: string) => (from === "You" ? "Added by you" : ({ Social: "From your LinkedIn agent", Search: "From your Search agent", Proof: "From your examples", Creatives: "From your Creatives agent", PR: "From your PR agent" } as Record<string, string>)[from] ?? `From ${from}`);
