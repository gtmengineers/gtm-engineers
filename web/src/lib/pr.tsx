"use client";
// PR & Media: state and actions, demo only. Same pattern as lib/gtm.tsx (useSyncExternalStore + localStorage), in its
// own store so it can move to the server on its own.
// Guardrails live here, not in the screens: approve each pitch, < 200 words, a personal line tied to the journalist's
// recent article, one follow-up after N working days, a 30-day cool-down, a Don't pitch list, a daily cap, no invented
// customer results, a yes before naming a competitor, and an opt-out line in every email.
import { useEffect, useSyncExternalStore } from "react";
import { act, helpers } from "./store";
import { isLive } from "./mode";
import { PLACEHOLDER } from "./search-kit";
import { demoPr, whenDemoLoaded } from "./demo-lazy";
import { uid } from "./uid";
import { PRESS_DESK_ON } from "./pr-rules";

/** Product Hunt launch checklist (Listings). */
export const PH_STEPS_LABELS: [string, string][] = [
  ["hunter", "Pick a hunter or launch it yourself"],
  ["gallery", "Gallery: 4–6 images, first one shows the product"],
  ["tagline", "Tagline under 60 characters"],
  ["first", "First comment from the maker: why you built it"],
  ["offer", "Launch-day offer for the community"],
  ["day", "Pick a Tuesday–Thursday, live at 12:01 am Pacific"],
  ["team", "Tell your customers and team the day before"],
  ["reply", "Someone answers every comment on launch day"],
];

// ---- types -------------------------------------------------------------------------------------------------------
export type Article = { title: string; date: string; url: string };
export type Journalist = { id: string; name: string; outlet: string; beat: string; email: string; topics: string[]; articles: Article[]; lastPitched?: string; replyRate: number; notes: string; dontPitch?: boolean };
export type PrList = { id: string; name: string; ids: string[]; notes?: string };
export type AngleKind = "react" | "data" | "launch" | "expert";
export type Angle = { id: string; topic: string; kind: AngleKind; match: "topic" | "competitor"; competitor?: string; fresh: string; news: { title: string; outlet: string; by: string }; angle: string; journalists: string[]; dismissed?: boolean };
export type MsgState = "draft" | "approved" | "queued" | "sent" | "opened" | "replied";
export type PitchMsg = {
  jid: string; opening: string; state: MsgState; sentAt?: string; openedAt?: string; repliedAt?: string; reply?: string; handled?: boolean;
  /** Left out of this pitch, with why (cool-down, Don't pitch). Never sent. */
  skipped?: string;
  followUp?: { text: string; state: "draft" | "sent"; at?: string };
};
export type Pitch = {
  id: string; title: string; angleId?: string; listId?: string; kind: AngleKind; subject: string; body: string;
  exclusive: "none" | "exclusive" | "embargo"; embargo?: string; competitorOk?: boolean;
  state: "writing" | "waiting_claude" | "review" | "sent"; createdAt: string; msgs: PitchMsg[]; log: { at: string; text: string }[];
};
export type PrRequest = { id: string; source: Source; outlet: string; by: string; query: string; deadline: string; fit: number; why: string; state: "new" | "writing" | "drafted" | "sent" | "skipped"; answer?: string; sentAt?: string };
export type Podcast = { id: string; name: string; host: string; about: string; listeners: string; lastEpisode: string; every: string; fit: number; why: string; state: "idea" | "writing" | "drafted" | "pitched" | "booked"; pitch?: string; pitchedAt?: string };
export type BestOf = { id: string; title: string; site: string; author: string; email: string; position: number; aiCited: number; listed: string[]; updated: string; state: "idea" | "drafted" | "pitched" | "listed"; pitch?: string; pitchedAt?: string };
export type Award = { id: string; name: string; category: string; deadline: string; fee: string; fit: number; state: "idea" | "entered" | "skipped" };
export type Coverage = { id: string; title: string; outlet: string; by: string; date: string; url: string; kind: "article" | "quote" | "podcast" | "listing"; pitchId?: string; requestId?: string; link: "followed" | "nofollow" | "none"; aiCited: number; shared?: boolean };
export type Source = "HARO" | "Source of Sources" | "Help a B2B Writer";
export type PrSettings = {
  topics: string[]; spokespeople: { name: string; title: string; about: string }[];
  dailyCap: number; followUpDays: number; dontPitch: string[]; sources: Record<Source, boolean>;
};
type Job = { kind: "write" | "answer" | "podcast" | "angles"; id?: string; due: number };
export type PrState = {
  journalists: Journalist[]; lists: PrList[]; angles: Angle[]; pitches: Pitch[]; requests: PrRequest[]; podcasts: Podcast[];
  listings: {
    reviews: { site: "G2" | "Capterra"; count: number; rating: number }[];
    ask: { state: "idea" | "drafted" | "sent"; to: string[]; text?: string; sentAt?: string };
    bestOf: BestOf[]; ph: { done: string[] }; awards: Award[];
  };
  coverage: Coverage[]; sentToday: number; sentDay: string; settings: PrSettings; jobs: Job[]; anglesAt?: string;
};

export const COOL_DOWN_DAYS = 30;
export const MAX_WORDS = 200;
export const REVIEW_BAR = 10;
export { OPT_OUT } from "./pr-rules";
export const KIND_LABEL: Record<AngleKind, string> = { react: "React to news", data: "Data story", launch: "Launch", expert: "Expert comment" };

// Live keeps its own browser copy, so a browser that ran the demo never brings demo journalists into live.
const KEY = isLive() ? "gtm-pr-live-v1" : "gtm-pr-v1";
const empty = (): PrState => ({
  journalists: [], lists: [], angles: [], pitches: [], requests: [], podcasts: [],
  listings: { reviews: [], ask: { state: "idea", to: [] }, bestOf: [], ph: { done: [] }, awards: [] },
  coverage: [], sentToday: 0, sentDay: "", jobs: [],
  settings: { topics: [], spokespeople: [], dailyCap: 20, followUpDays: 4, dontPitch: [], sources: { "HARO": true, "Source of Sources": true, "Help a B2B Writer": true } },
});
// Live mode starts empty and every screen says PR isn't connected yet.
const initial = (): PrState => (isLive() ? empty() : { ...demoPr(), jobs: [] });

// ---- the store -----------------------------------------------------------------------------------------------------
let state: PrState = empty();   // demo: the demo PR world goes in when the demo data loads (below)
let loaded = false; let ticking = false;
const listeners = new Set<() => void>();
const emit = () => { listeners.forEach((l) => l()); if (loaded) try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
const set = (fn: (p: PrState) => void) => { const next = structuredClone(state); fn(next); state = next; emit(); };
const subscribe = (l: () => void) => { listeners.add(l); return () => listeners.delete(l); };
let serverSnap = empty();
whenDemoLoaded(() => { state = initial(); serverSnap = initial(); });

export function usePr(): PrState {
  const p = useSyncExternalStore(subscribe, () => state, () => serverSnap);
  useEffect(() => {
    if (!loaded) {
      loaded = true;
      try { const raw = localStorage.getItem(KEY); if (raw) { const j = JSON.parse(raw); const i = initial(); state = { ...i, ...j, listings: { ...i.listings, ...j.listings }, settings: { ...i.settings, ...j.settings } }; } } catch { /* ignore */ }
      state = { ...state };   // a new snapshot: screens re-render now that it's loaded
      emit();
    }
    if (!ticking) { ticking = true; setInterval(tick, 400); } // local-only: demo job queue, no network
  }, []);
  return p;
}
export const prLoaded = () => loaded;
export const prSnapshot = () => state;

// ---- helpers -------------------------------------------------------------------------------------------------------
const now = () => Date.now();
const nowIso = () => new Date().toISOString();
const find = <T extends { id: string }>(xs: T[], id: string) => xs.find((x) => x.id === id)!;
const toast = (text: string, href?: string) => act.notify(text, href);
export const jOf = (p: PrState, id: string) => p.journalists.find((j) => j.id === id);
export const shortDate = (d?: string) => (d ? new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
export const daysAgo = (d?: string) => (d ? Math.floor((now() - new Date(d).getTime()) / 864e5) : Infinity);
export function agoLabel(d?: string) {
  if (!d) return "";
  const h = Math.round((now() - new Date(d).getTime()) / 36e5);
  return h < 1 ? "Just now" : h < 24 ? `${h} h ago` : `${Math.round(h / 24)} d ago`;
}
export function dueLabel(d: string) {
  const h = (new Date(d).getTime() - now()) / 36e5;
  if (h < 0) return "Closed";
  if (h < 24 && new Date(d).toDateString() === new Date().toDateString()) return `Today, ${Math.max(1, Math.round(h))} h left`;
  return new Date(d).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
}
const endOfToday = () => { const d = new Date(); d.setHours(23, 59, 59, 999); return d.getTime(); };

/** The customer's own mailbox, connected on PR Settings or Connections (kept with the other tools in Search's store). */
export function mailboxOf(tools: Record<string, { as: string; at: string; expired?: boolean } | null> | undefined): { name: "Gmail" | "Outlook"; as: string } | null {
  const g = tools?.gmail; if (g && !g.expired) return { name: "Gmail", as: g.as };
  const o = tools?.outlook; if (o && !o.expired) return { name: "Outlook", as: o.as };
  return null;
}
const mailbox = () => mailboxOf(helpers.state().connections.tools);

/** The last time we pitched someone: their record, or the latest send to them from any pitch. */
export function lastPitched(p: PrState, jid: string): string | undefined {
  const sends = p.pitches.flatMap((x) => x.msgs.filter((m) => m.jid === jid && m.sentAt).map((m) => m.sentAt!));
  const j = jOf(p, jid); const all = [...sends, ...(j?.lastPitched ? [j.lastPitched] : [])].sort();
  return all.at(-1);
}
/** Why someone can't be pitched now: Don't pitch, or pitched in the last 30 days. Null when they can. */
export function blockedWhy(p: PrState, jid: string): string | null {
  const j = jOf(p, jid); if (!j) return "Not found";
  const e = j.email.toLowerCase();
  if (j.dontPitch || p.settings.dontPitch.some((x) => x && (x === e || x === e.split("@")[1] || x === `@${e.split("@")[1]}`))) return "On your Don't pitch list";
  const last = lastPitched(p, jid); const d = daysAgo(last);
  if (d < COOL_DOWN_DAYS) return `Pitched ${d === 0 ? "today" : `${d} day${d === 1 ? "" : "s"} ago`} · cool-down until ${shortDate(new Date(new Date(last!).getTime() + COOL_DOWN_DAYS * 864e5).toISOString())}`;
  return null;
}

/** A real customer result from the Brain's proof (Search & AI's proof sources), or the placeholder. Never made up. */
export function proofLine(proof: { fact: string; type: string }[]): string {
  return proof.find((x) => x.type === "case study")?.fact ?? proof.find((x) => x.type === "number")?.fact ?? PLACEHOLDER;
}
export const bodyText = (pitch: Pitch, proof: { fact: string; type: string }[]) => pitch.body.replace("{proof}", proofLine(proof));
export const words = (t: string) => t.trim().split(/\s+/).filter(Boolean).length;
const significant = (t: string) => new Set(t.toLowerCase().replace(/[^a-z0-9 ]/g, " ").split(/\s+/).filter((w) => w.length >= 5));
/** The opening is personal when it shares at least two real words with one of their last three articles. */
export function tiedArticle(j: Journalist, opening: string): Article | null {
  const o = significant(opening);
  return j.articles.slice(0, 3).find((a) => [...significant(a.title)].filter((w) => o.has(w)).length >= 2) ?? null;
}
const competitorNames = () => helpers.state().competitors.filter((c) => c.on).map((c) => c.domain.replace(/\..*$/, "").toLowerCase());
export function namedCompetitors(text: string, names = competitorNames()): string[] {
  const t = text.toLowerCase(); return names.filter((n) => n.length > 2 && t.includes(n));
}
export type Check = { level: "red" | "amber"; text: string; fix?: "competitor" };
/** Everything that stops one pitch being approved. Approve is off while any is open. */
export function msgChecks(pitch: Pitch, m: PitchMsg, j: Journalist, proof: { fact: string; type: string }[], competitors?: string[]): Check[] {
  const body = bodyText(pitch, proof); const out: Check[] = [];
  const n = words(`${m.opening} ${body}`);
  if (n > MAX_WORDS) out.push({ level: "red", text: `${n} words · keep it under ${MAX_WORDS}` });
  if (!m.opening.trim()) out.push({ level: "red", text: "Add a personal line about their recent article" });
  else if (!tiedArticle(j, m.opening)) out.push({ level: "red", text: "The personal line doesn't mention their recent article" });
  if (body.includes(PLACEHOLDER)) out.push({ level: "red", text: "Needs a real customer result · add one in Brain" });
  const named = namedCompetitors(`${pitch.subject} ${m.opening} ${body}`, competitors);
  if (named.length && !pitch.competitorOk) out.push({ level: "amber", text: `Names ${named.map((x) => x[0]!.toUpperCase() + x.slice(1)).join(", ")} · needs your yes`, fix: "competitor" });
  return out;
}

/** Add N working days (Mon–Fri) to a date. */
export function addWorkingDays(from: string, n: number): Date {
  const d = new Date(from); let left = n;
  while (left > 0) { d.setDate(d.getDate() + 1); if (d.getDay() !== 0 && d.getDay() !== 6) left--; }
  return d;
}
/** One follow-up, after the set working days, only if they haven't replied. */
export function followUpDue(p: PrState, m: PitchMsg): boolean {
  return !!m.sentAt && (m.state === "sent" || m.state === "opened") && !m.followUp && addWorkingDays(m.sentAt, p.settings.followUpDays).getTime() <= now();
}

/** What's waiting on you in PR, one item per card (the Board, Home, the bar and the sidebar badge all read this). */
export type Todo = { id: string; kind: "approve" | "reply" | "followup" | "request"; title: string; meta: string; href: string; button: string };
export function prTodos(p: PrState): Todo[] {
  const out: Todo[] = [];
  for (const x of p.pitches) {
    const drafts = x.msgs.filter((m) => !m.skipped && m.state === "draft").length;
    const ready = x.msgs.filter((m) => !m.skipped && (m.state === "approved" || m.state === "queued")).length;
    if (x.state === "review" && drafts) out.push({ id: `pa:${x.id}`, kind: "approve", title: x.title, meta: `${drafts} pitch${drafts === 1 ? "" : "es"} to approve`, href: `/pr/pitches/${x.id}`, button: "Review" });
    else if (x.state === "review" && ready) out.push({ id: `pa:${x.id}`, kind: "approve", title: x.title, meta: `${ready} approved, ready to send`, href: `/pr/pitches/${x.id}`, button: "Send" });
    for (const m of x.msgs) {
      const j = jOf(p, m.jid);
      if (m.state === "replied" && !m.handled) out.push({ id: `pr:${x.id}:${m.jid}`, kind: "reply", title: `Reply to ${j?.name ?? "journalist"}`, meta: `${j?.outlet ?? ""} replied · ${x.title}`, href: `/pr/pitches/${x.id}?j=${m.jid}`, button: "Reply" });
      else if (followUpDue(p, m)) out.push({ id: `pf:${x.id}:${m.jid}`, kind: "followup", title: `Follow up with ${j?.name ?? "journalist"}`, meta: `No reply in ${p.settings.followUpDays} working days · ${x.title}`, href: `/pr/pitches/${x.id}?j=${m.jid}`, button: "Follow up" });
    }
  }
  for (const r of PRESS_DESK_ON ? p.requests : []) {
    const t = new Date(r.deadline).getTime();
    if ((r.state === "new" || r.state === "drafted") && r.fit >= 60 && t > now() && t <= endOfToday()) out.push({ id: `rq:${r.id}`, kind: "request", title: r.query.length > 70 ? `${r.query.slice(0, 68)}…` : r.query, meta: `${r.source} · due ${dueLabel(r.deadline).toLowerCase()}`, href: `/pr/requests?r=${r.id}`, button: "Answer" });
  }
  return out;
}

// ---- the customer's Claude, demo stand-in --------------------------------------------------------------------------
const claudeOn = () => helpers.state().connections.claude;
function opening(j: Journalist, k: number): string {
  const a = j.articles[0]!;
  const lines = [
    `Your piece "${a.title}" made a point we see with customers every week.`,
    `After "${a.title}", I thought you'd want a view from the small-team side.`,
    `"${a.title}" asked the question our customers ask us; here's what we've seen.`,
  ];
  return lines[k % lines.length]!;
}
function draftFor(a: Angle | undefined, kind: AngleKind, who: { name: string; title: string }): { subject: string; body: string } {
  const topic = a?.topic ?? "contract renewals";
  const subjects: Record<AngleKind, string> = { react: `A small-team view on ${topic}`, data: `Data: what we see on ${topic}`, launch: `Embargoed: a new way to handle ${topic}`, expert: `Expert comment on ${topic}` };
  const hooks: Record<AngleKind, string> = {
    react: `Following the news on ${topic}, a view from the small-team side.`,
    data: `A number from our customers on ${topic}:`,
    launch: `Under embargo until the date below: what we're launching for ${topic}, and one customer who already uses it.`,
    expert: `${who.name} can comment on ${topic} for small teams: what works, and where a person still has to step in.`,
  };
  return { subject: subjects[kind], body: `${hooks[kind]}\n\n{proof}\n\n${who.name} (${who.title}) is free for a 15-minute call this week, or can send two lines you can quote.` };
}
function tick() {
  const due = state.jobs.filter((j) => j.due <= now());
  if (!due.length) return;
  set((p) => {
    p.jobs = p.jobs.filter((j) => j.due > now());
    for (const job of due) {
      if (job.kind === "write") {
        const x = p.pitches.find((y) => y.id === job.id); if (!x) continue;
        x.msgs.forEach((m, k) => { if (!m.skipped) m.opening = opening(jOf(p, m.jid)!, k); });
        x.state = "review"; x.log.unshift({ at: nowIso(), text: "Openings written by your Claude" });
        toast(`Pitches for "${x.title}" are ready. Approve each one.`, `/pr/pitches/${x.id}`);
      } else if (job.kind === "answer") {
        const r = p.requests.find((y) => y.id === job.id); if (!r) continue;
        const who = p.settings.spokespeople[0];
        r.answer = `${r.query.split(/[.?]/)[0]}: in our experience, start with one place for every contract and one named owner each. ${proofLine(helpers.state().proof)}\n\n${who ? `${who.name}, ${who.title.toLowerCase()}` : "Your name"}, ${helpers.state().context?.company ?? "your company"}`;
        r.state = "drafted";
      } else if (job.kind === "podcast") {
        const pod = p.podcasts.find((y) => y.id === job.id); if (!pod) continue;
        const who = p.settings.spokespeople[0];
        pod.pitch = `Hi ${pod.host.split(" ")[0]},\n\nI enjoyed your recent episode of ${pod.name}. ${who?.name ?? "Our founder"} (${who?.title ?? "founder"}) could talk your listeners through ${p.settings.topics.slice(0, 2).join(" and ")}: what goes wrong at small companies and the simple systems that fix it.\n\nGuest sheet attached as a link. Happy to fit your schedule.`;
        pod.state = "drafted";
      } else if (job.kind === "angles") {
        p.anglesAt = nowIso();
        if (!p.angles.some((a) => a.id === "a7")) p.angles.unshift({ id: "a7", topic: "procurement", kind: "react", match: "topic", fresh: nowIso(), news: { title: "Procurement teams of one", outlet: "Midmarket Memo", by: "Paula Vance" }, angle: "What a one-person procurement team should automate first: renewals and notice dates", journalists: ["j3", "j9", "j4"] });
        toast("Angles updated from today's news.", "/pr/angles");
      }
    }
  });
}

// ---- actions -------------------------------------------------------------------------------------------------------
export const pr = {
  reset() { state = initial(); emit(); },
  findAngles() { set((p) => { p.jobs.push({ kind: "angles", due: now() + 2200 }); }); },
  dismissAngle(id: string) { set((p) => { find(p.angles, id).dismissed = true; }); },
  /** A news story picked in More tools as a story idea; the same headline twice is one idea. Returns its id. */
  addAngleFromNews(n: { title: string; outlet?: string; by?: string }) {
    let id = state.angles.find((a) => a.news.title === n.title)?.id;
    if (!id) { id = `a-${Date.now().toString(36)}`; const nid = id; set((p) => { p.angles.unshift({ id: nid, topic: p.settings.topics[0] ?? "news", kind: "react", match: "topic", fresh: nowIso(), news: { title: n.title, outlet: n.outlet ?? "", by: n.by ?? "" }, angle: `Comment on “${n.title}”`, journalists: p.journalists.slice(0, 3).map((j) => j.id) }); }); }
    else set((p) => { find(p.angles, id!).dismissed = false; });
    return id;
  },
  /** A show picked in More tools as a podcast to pitch. Returns its id. */
  addPodcastIdea(name: string) {
    let id = state.podcasts.find((x) => x.name.toLowerCase() === name.toLowerCase())?.id;
    if (!id) { id = `pod-${Date.now().toString(36)}`; const nid = id; set((p) => { p.podcasts.unshift({ id: nid, name, host: "", about: "Picked in More tools", listeners: "", lastEpisode: "", every: "", fit: 7, why: "You picked this show in More tools.", state: "idea" }); }); }
    return id;
  },

  /** Journalists and lists. */
  setNote(jid: string, notes: string) { set((p) => { find(p.journalists, jid).notes = notes; }); },
  toggleDontPitch(jid: string) {
    set((p) => {
      const j = find(p.journalists, jid); const e = j.email.toLowerCase();
      const on = j.dontPitch || p.settings.dontPitch.includes(e);
      j.dontPitch = !on; p.settings.dontPitch = on ? p.settings.dontPitch.filter((x) => x !== e) : [...p.settings.dontPitch, e];
    });
  },
  addToList(listId: string | null, name: string, jids: string[]): string {
    let id = listId ?? "";
    set((p) => {
      let l = listId ? p.lists.find((x) => x.id === listId) : undefined;
      if (!l) { l = { id: uid(), name: name.trim() || "New list", ids: [] }; p.lists.push(l); }
      id = l.id; for (const j of jids) if (!l.ids.includes(j)) l.ids.push(j);
    });
    toast(`Added ${jids.length} to the list.`, `/pr/journalists?list=${id}`);
    return id;
  },
  removeFromList(listId: string, jid: string) { set((p) => { const l = find(p.lists, listId); l.ids = l.ids.filter((x) => x !== jid); }); },
  setListNotes(listId: string, notes: string) { set((p) => { find(p.lists, listId).notes = notes; }); },

  /** A pitch campaign: an angle and a list (or one journalist). Their Claude writes one opening per journalist. */
  newPitch(o: { angleId?: string; listId?: string; jids?: string[]; kind?: AngleKind; title?: string }): string {
    const id = uid();
    set((p) => {
      const a = o.angleId ? p.angles.find((x) => x.id === o.angleId) : undefined;
      const jids = o.jids ?? (o.listId ? p.lists.find((l) => l.id === o.listId)?.ids : undefined) ?? a?.journalists ?? [];
      const kind = o.kind ?? a?.kind ?? "react";
      const who = p.settings.spokespeople[0] ?? { name: "Our founder", title: "Founder" };
      const d = draftFor(a, kind, who);
      const msgs: PitchMsg[] = jids.map((jid) => { const why = blockedWhy(p, jid); return { jid, opening: "", state: "draft", ...(why ? { skipped: why } : {}) }; });
      const short = (t: string) => (t.length > 60 ? `${t.slice(0, 58).replace(/\s+\S*$/, "")}…` : t);
      p.pitches.unshift({ id, title: o.title ?? (a ? short(a.angle) : "New pitch"), angleId: a?.id, listId: o.listId, kind, subject: d.subject, body: d.body, exclusive: kind === "launch" ? "embargo" : "none", embargo: kind === "launch" ? new Date(now() + 7 * 864e5).toISOString().slice(0, 10) : undefined,
        state: claudeOn() ? "writing" : "waiting_claude", createdAt: nowIso(), msgs, log: [{ at: nowIso(), text: `Started from ${a ? `the angle "${a.news.title}"` : "scratch"}` }] });
      if (claudeOn()) p.jobs.push({ kind: "write", id, due: now() + 2500 });
    });
    return id;
  },
  writeNow(id: string) { set((p) => { const x = find(p.pitches, id); if (x.state === "waiting_claude" && claudeOn()) { x.state = "writing"; p.jobs.push({ kind: "write", id, due: now() + 2500 }); } }); },
  editPitch(id: string, patch: Partial<Pick<Pitch, "subject" | "body" | "title" | "exclusive" | "embargo" | "competitorOk">>) {
    set((p) => { const x = find(p.pitches, id); Object.assign(x, patch); if (patch.body !== undefined || patch.subject !== undefined) x.msgs.forEach((m) => { if (m.state === "approved") m.state = "draft"; }); });
  },
  editOpening(id: string, jid: string, text: string) { set((p) => { const m = find(p.pitches, id).msgs.find((y) => y.jid === jid)!; m.opening = text; if (m.state === "approved") m.state = "draft"; }); },
  /** Approve one pitch. There is no "approve all" on purpose: every journalist gets a pitch someone read. */
  approve(id: string, jid: string) { set((p) => { const x = find(p.pitches, id); const m = x.msgs.find((y) => y.jid === jid)!; if (m.state === "draft") { m.state = "approved"; x.log.unshift({ at: nowIso(), text: `Approved the pitch to ${jOf(p, jid)?.name}` }); } }); },
  unapprove(id: string, jid: string) { set((p) => { const m = find(p.pitches, id).msgs.find((y) => y.jid === jid)!; if (m.state === "approved" || m.state === "queued") m.state = "draft"; }); },
  drop(id: string, jid: string) { set((p) => { const m = find(p.pitches, id).msgs.find((y) => y.jid === jid)!; if (m.state === "draft" || m.state === "approved") m.skipped = "Removed by you"; }); },
  /** Send the approved pitches from their own mailbox, up to today's cap; the rest wait for tomorrow. */
  send(id: string): number {
    const box = mailbox(); if (!box) return 0;
    let sent = 0; let queued = 0; let blocked = 0;
    set((p) => {
      const today = new Date().toISOString().slice(0, 10);
      if (p.sentDay !== today) { p.sentDay = today; p.sentToday = 0; }
      const x = find(p.pitches, id);
      for (const m of x.msgs) {
        if (m.skipped || (m.state !== "approved" && m.state !== "queued")) continue;
        // Checked again at send time: someone may have been pitched from another campaign since.
        if (blockedWhy(p, m.jid)) { m.skipped = blockedWhy(p, m.jid)!; blocked++; continue; }
        if (p.sentToday >= p.settings.dailyCap) { m.state = "queued"; queued++; continue; }
        m.state = "sent"; m.sentAt = nowIso(); p.sentToday++; sent++;
      }
      if (sent) x.log.unshift({ at: nowIso(), text: `Sent ${sent} from ${box.name} (${box.as})` });
      if (x.msgs.some((m) => m.sentAt) && !x.msgs.some((m) => !m.skipped && ["draft", "approved", "queued"].includes(m.state))) x.state = "sent";
    });
    const parts = [`Sent ${sent} from ${box.name}.`, queued ? `${queued} wait for tomorrow (daily limit).` : "", blocked ? `${blocked} left out (pitched in the last ${COOL_DOWN_DAYS} days or on Don't pitch).` : "", !queued && !blocked ? "Opens and replies show here." : ""];
    toast(parts.filter(Boolean).join(" "));
    return sent;
  },
  draftFollowUp(id: string, jid: string) {
    set((p) => { const x = find(p.pitches, id); const m = x.msgs.find((y) => y.jid === jid)!; if (m.followUp) return;
      m.followUp = { text: `Quick follow-up in case this got buried. Happy to send the numbers or set up 15 minutes. If it's not for you, no reply needed.`, state: "draft" }; });
  },
  editFollowUp(id: string, jid: string, text: string) { set((p) => { const f = find(p.pitches, id).msgs.find((y) => y.jid === jid)!.followUp; if (f && f.state === "draft") f.text = text; }); },
  sendFollowUp(id: string, jid: string) {
    const box = mailbox(); if (!box) return;
    set((p) => { const x = find(p.pitches, id); const f = x.msgs.find((y) => y.jid === jid)!.followUp; if (f && f.state === "draft") { f.state = "sent"; f.at = nowIso(); x.log.unshift({ at: nowIso(), text: `Followed up with ${jOf(p, jid)?.name} (the only follow-up)` }); } });
    toast(`Follow-up sent from ${box.name}. No more emails to them for this pitch.`);
  },
  markHandled(id: string, jid: string) { set((p) => { const m = find(p.pitches, id).msgs.find((y) => y.jid === jid)!; m.handled = true; }); },

  /** Requests (HARO, Source of Sources, Help a B2B Writer), read from their inbox. */
  draftAnswer(id: string) { set((p) => { const r = find(p.requests, id); if (claudeOn()) { r.state = "writing"; p.jobs.push({ kind: "answer", id, due: now() + 2000 }); } }); },
  editAnswer(id: string, text: string) { set((p) => { find(p.requests, id).answer = text; }); },
  sendAnswer(id: string) {
    const box = mailbox(); if (!box) return;
    set((p) => { const r = find(p.requests, id); r.state = "sent"; r.sentAt = nowIso(); });
    toast(`Answer sent from ${box.name}. If they use it, it shows in Coverage.`, "/pr/coverage");
  },
  skipRequest(id: string) { set((p) => { const r = find(p.requests, id); r.state = r.state === "skipped" ? "new" : "skipped"; }); },

  /** Podcasts. */
  draftPodcast(id: string) { set((p) => { const x = find(p.podcasts, id); if (claudeOn()) { x.state = "writing"; p.jobs.push({ kind: "podcast", id, due: now() + 2000 }); } }); },
  editPodcast(id: string, text: string) { set((p) => { find(p.podcasts, id).pitch = text; }); },
  pitchHost(id: string) {
    const box = mailbox(); if (!box) return;
    set((p) => { const x = find(p.podcasts, id); x.state = "pitched"; x.pitchedAt = nowIso(); });
    toast(`Pitch sent to the host from ${box.name}.`);
  },
  markBooked(id: string) { set((p) => { find(p.podcasts, id).state = "booked"; }); },

  /** Listings: reviews, "best X" lists, Product Hunt, awards. */
  draftReviewAsk() {
    set((p) => { const who = p.settings.spokespeople[0]; const co = helpers.state().context?.company ?? "us";
      p.listings.ask = { ...p.listings.ask, state: "drafted", text: `Hi {first name},\n\nYou've been with ${co} for a while, and your feedback has shaped what we built. Would you leave a short review on G2? It takes about 3 minutes and helps teams like yours find us.\n\n{review link}\n\nThank you,\n${who?.name ?? "The team"}` }; });
  },
  editReviewAsk(text: string) { set((p) => { p.listings.ask.text = text; }); },
  setReviewTo(to: string[]) { set((p) => { p.listings.ask.to = to; }); },
  sendReviewAsk() {
    const box = mailbox(); if (!box) return;
    set((p) => { p.listings.ask.state = "sent"; p.listings.ask.sentAt = nowIso(); });
    toast(`Sent one email each from ${box.name}. Reviews show up here as they land.`);
  },
  draftAuthorPitch(id: string) {
    set((p) => { const b = find(p.listings.bestOf, id); const co = helpers.state().context?.company ?? "our product"; const who = p.settings.spokespeople[0];
      b.pitch = `Hi ${b.author.split(" ")[0]},\n\nYour list "${b.title}" is one of the first things buyers read. ${co} is built for small teams, and ${proofLine(helpers.state().proof)}\n\nIf you update the list, I can send a login, pricing and a customer you can talk to.\n\n${who?.name ?? ""}`;
      b.state = "drafted"; });
  },
  editAuthorPitch(id: string, text: string) { set((p) => { find(p.listings.bestOf, id).pitch = text; }); },
  pitchAuthor(id: string) {
    const box = mailbox(); if (!box) return;
    set((p) => { const b = find(p.listings.bestOf, id); b.state = "pitched"; b.pitchedAt = nowIso(); });
    toast(`Sent to the author from ${box.name}.`);
  },
  togglePh(step: string) { set((p) => { const d = p.listings.ph.done; p.listings.ph.done = d.includes(step) ? d.filter((x) => x !== step) : [...d, step]; }); },
  setAward(id: string, s: Award["state"]) { set((p) => { find(p.listings.awards, id).state = s; }); },

  /** Coverage: "Share it" asks LinkedIn and Newsletter for a draft each, like Search's Share it. */
  shareCoverage(id: string) {
    const c = find(state.coverage, id);
    act.shareCoverage({ key: `pr:${c.id}`, title: c.title, outlet: c.outlet, url: c.url });
    set((p) => { find(p.coverage, id).shared = true; });
  },

  /** Settings. */
  editSettings(patch: Partial<PrSettings>) { set((p) => { p.settings = { ...p.settings, ...patch }; }); },

  /** Demo only: replies and opens come in, as the inbox would show them. */
  demoReplies() {
    set((p) => {
      for (const x of p.pitches) for (const m of x.msgs) {
        if (m.state === "sent") { m.state = "opened"; m.openedAt = nowIso(); }
        else if (m.state === "opened" && !m.repliedAt && Math.random() < 0.5) { m.state = "replied"; m.repliedAt = nowIso(); m.reply = "Thanks, this is timely. Can you send two lines I can quote and a number I can attribute?"; }
      }
    });
    toast("Opens and replies came in.", "/pr/pitches");
  },
};
