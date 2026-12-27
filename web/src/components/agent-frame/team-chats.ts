"use client";
// @demo-data — the demo store for team chats; screens read it through team-chats-api.ts (useView "frame.teamChats").
// Team chats: people and agents in one thread, a pinned goal, @mentions, agents
// posting key events as cards, replies in a thread on the right. Demo data for Fernway; new chats and new messages are
// kept for this tab (module state), so switching agents and coming back keeps them.
import { useSyncExternalStore } from "react";
import type { AgentKey } from "./registry";

export type { ChatEvent, Person, TeamChat, TMsg } from "@/contracts/frame";
import type { Person, TeamChat } from "@/contracts/frame";
export const PEOPLE: Person[] = [
  { id: "sarah", name: "Sarah Kim", first: "Sarah", role: "Owner · Marketing" },
  { id: "jordan", name: "Jordan Lee", first: "Jordan", role: "Sales lead" },
  { id: "marcus", name: "Marcus Reed", first: "Marcus", role: "Sales rep" },
  { id: "priya", name: "Priya Nair", first: "Priya", role: "Sales rep · view only" },
];
export const personOf = (id: string) => PEOPLE.find((p) => p.id === id);

const LAUNCH: TeamChat = {
  id: "launch-plan", name: "Launch plan", goal: { title: "Launch plan", due: "Dec 18", line: "Clause library v2 goes live; 3 posts, a newsletter and 40 accounts warmed" },
  people: ["sarah", "jordan", "marcus"], agents: ["chief", "search", "linkedin", "newsletter", "abm"],
  msgs: [
    { id: "l1", from: "sarah", at: "Mon 9:12", text: "Kicking off the clause library launch. Goal is Dec 18. @Chief can you keep the plan in one place?" },
    { id: "l2", from: "chief", at: "Mon 9:13", text: "On it. 6 jobs across Search, LinkedIn, Newsletter and ABM. I'll post here when one needs a person.",
      replies: [
        { id: "l2r1", from: "jordan", at: "Mon 9:40", text: "Can ABM start with the 40 legal-ops accounts we already scored?" },
        { id: "l2r2", from: "abm", at: "Mon 9:41", text: "Yes. I'll use the Q1 list; 12 of them visited the clause pages this month." },
        { id: "l2r3", from: "sarah", at: "Mon 9:55", text: "Good, go with those." },
      ] },
    { id: "l3", from: "search", at: "Tue 11:02", event: { k: "handoff", title: "Search → LinkedIn: the launch page brief", line: "Keyword plan done. LinkedIn takes the 3 posts from the brief.", open: "/agent/linkedin" } },
    { id: "l4", from: "marcus", at: "Tue 14:20", text: "@Jordan I'll post the first carousel from my profile on Thursday, ok?" },
    { id: "l5", from: "jordan", at: "Tue 14:31", text: "Ok by me. @Sarah want to see it first?" },
    { id: "l6", from: "linkedin", at: "Wed 10:05", event: { k: "approve", title: "Approve the launch carousel", line: "8 slides from the clause library page · posts Thu 9:00 from Marcus", open: "/agent/linkedin?open=work" } },
    { id: "l7", from: "abm", at: "Wed 16:48", event: { k: "win", title: "Brightwell booked a demo", line: "Came from the clause library ad · 4 people from their legal team visited", open: "/agent/abm" } },
    { id: "l8", from: "newsletter", at: "Today 8:30", text: "Issue #8 leads with the launch. Draft is in Work when you're ready." },
  ],
  unread: true,
};
const ABM: TeamChat = {
  id: "q1-abm", name: "Q1 ABM", goal: { title: "Q1 ABM", due: "Mar 31", line: "60 target accounts · 15 meetings" },
  people: ["sarah", "jordan", "marcus", "priya"], agents: ["abm", "outbound"],
  msgs: [
    { id: "a1", from: "abm", at: "Mon 8:00", text: "This week: 9 accounts warmed up, 3 went quiet. Brightwell is the hottest." },
    { id: "a2", from: "jordan", at: "Mon 10:15", text: "@Sarah can we move the ad budget from the quiet three to Brightwell and Northpine?" },
    { id: "a3", from: "outbound", at: "Tue 9:20", event: { k: "approve", title: "Approve 38 emails · Legal ops Q1", line: "Second step of the sequence · sends Wed 9:00", price: "$1.90", open: "/agent/outbound?open=work" } },
  ],
  mentions: 1,
};
const WEBINAR: TeamChat = {
  id: "webinar-dec-18", name: "Webinar Dec 18", goal: { title: "Webinar", due: "Dec 18", line: "120 sign-ups from legal ops" },
  people: ["sarah", "priya"], agents: ["newsletter", "linkedin", "creatives"],
  msgs: [
    { id: "w1", from: "creatives", at: "Fri 15:10", text: "Two banner options are in Approved creatives." },
    { id: "w2", from: "priya", at: "Fri 15:30", text: "The second one reads better on phones." },
  ],
};

let chats: TeamChat[] = [LAUNCH, ABM, WEBINAR];
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
export const allChats = () => chats;
export function subscribeChats(f: () => void) { subs.add(f); return () => { subs.delete(f); }; }
export function useTeamChats(): TeamChat[] {
  return useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => chats, () => chats);
}
export const chatById = (id: string) => chats.find((c) => c.id === id);
export function createChat(c: Omit<TeamChat, "id" | "msgs">): TeamChat {
  const slug = c.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "chat";
  let id = slug; let n = 2; while (chats.some((x) => x.id === id)) id = `${slug}-${n++}`;
  const made: TeamChat = { ...c, id, msgs: [] };
  chats = [made, ...chats]; emit();
  return made;
}
export function patchChat(id: string, f: (c: TeamChat) => TeamChat) { chats = chats.map((c) => (c.id === id ? f(c) : c)); emit(); }
export function markRead(id: string) { const c = chatById(id); if (c && (c.unread || c.mentions)) patchChat(id, (x) => ({ ...x, unread: false, mentions: 0 })); }

/** "@Jordan", "@ABM", "@Search & AI answers": who a message mentions, by name (people by first name, agents by name or short). */
export function mentionsIn(text: string, names: { id: string; names: string[] }[]): string[] {
  const low = text.toLowerCase();
  return names.filter((n) => n.names.some((x) => low.includes(`@${x.toLowerCase()}`))).map((n) => n.id);
}

/** Demo answers when someone asks an agent in a team chat. */
export function agentAnswer(agent: string, ask: string): string {
  const t = ask.toLowerCase();
  const by: Partial<Record<AgentKey, string>> = {
    chief: "Launch is on track: 4 of 6 jobs done. Two need a person: the carousel (Sarah) and the ad budget move (Jordan).",
    search: "The launch page ranks #9 for “clause library software”. Two more internal links would help; I can add them for $0.04.",
    abm: /budget|move/.test(t) ? "Moving $400 from the 3 quiet accounts to Brightwell and Northpine. It waits for Jordan's yes before it changes the ads." : "12 of the 40 accounts visited the clause pages this month; Brightwell and Northpine lead.",
    outbound: "38 emails are ready for Legal ops Q1. Open them from the card above to approve.",
    linkedin: "The carousel is ready: 8 slides. Marcus posts it Thu 9:00 once it's approved.",
    newsletter: "Issue #8 leads with the launch, then the renewal checklist. 2,140 readers.",
    creatives: "Two banners are ready. The second one tested better on phones.",
    pr: "Six journalists cover contract software this month; two wrote about clause libraries.",
    ads: "The launch ad is paused until the page is live. It restarts Dec 18 at 9:00.",
  };
  return by[agent as AgentKey] ?? "On it. I'll post the result here; anything I write waits for your yes.";
}
