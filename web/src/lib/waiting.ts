"use client";
import { everyVisible, sharedJson } from "@/lib/poll";
// What's waiting on a human, per agent. The same rule as the Board's "Your turn" column, so the slim bar at the
// top of Home and every agent overview and the Board always agree. Outbound's count lives on the server.
import { useEffect, useState } from "react";
import { useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { can } from "@/lib/access";
import { prSnapshot, prTodos, usePr, type PrState } from "@/lib/pr";
import { abmSnapshot, type AbmState } from "@/lib/abm";
import { needsYou } from "@/lib/abm-flow";
import { abmFlowSnapshot, useAbmFlow } from "@/lib/abm-flow-store";
import type { AgentId } from "@/lib/types";
import { useVideosToCheck } from "@/lib/your-turn";
import { searchWorking } from "@/lib/page-review";
import { useMyEmail } from "@/components/first-name";

export type WaitAgent = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm";
export type WaitPart = { agent: WaitAgent; label: string; n: number };

/** Outbound's messages to review, refreshed every 30 s (shared by every bar on the page). */
export function useOutboundReview(): number {
  const [n, setN] = useState(0);
  useEffect(() => {
    let live = true;
    const load = () => sharedJson("/api/outbound/summary").catch(() => null).then((j) => { if (live) setN(j?.review ?? 0); }).catch(() => {});
    load(); const stopPoll = everyVisible(load, 30000); return () => { live = false; stopPoll(); };
  }, []);
  return n;
}

/** Outbound's waiting count, the same one its Home shows: messages to review, other asks (plays to publish) and
 * replies to answer.
 */
export const outboundWaiting = (j: { review?: number; inbox_hot?: number; needs?: { href: string }[] } | null) =>
  (j?.review ?? 0) + (j?.needs ?? []).filter((n) => !n.href.includes("/review")).length + (j?.inbox_hot ?? 0);
export function useOutboundWaiting(): number {
  const [n, setN] = useState(0);
  useEffect(() => {
    let live = true;
    const load = () => sharedJson("/api/outbound/summary").catch(() => null).then((j) => { if (live) setN(outboundWaiting(j)); }).catch(() => {});
    load(); const stopPoll = everyVisible(load, 30000); return () => { live = false; stopPoll(); };
  }, []);
  return n;
}

/** Replies waiting for an answer in Outbound › Inbox. */
export function useOutboundInbox(): number {
  const [n, setN] = useState(0);
  useEffect(() => {
    let live = true;
    const load = () => sharedJson("/api/outbound/summary").catch(() => null).then((j) => { if (live) setN(j?.inbox_hot ?? 0); }).catch(() => {});
    load(); const stopPoll = everyVisible(load, 30000); return () => { live = false; stopPoll(); };
  }, []);
  return n;
}

/** Search & AI's waiting count: drafts and plans waiting for you (any page not queued, working or live) plus outreach drafts.
 *  A plain function so the sidebar badge and the bar use one rule without another poll. */
export function searchWaiting(s: ReturnType<typeof useStore>, me?: string): number {
  const working = (p: (typeof s.pages)[number]) => searchWorking(s, p, me);
  const drafts = s.pages.filter((p) => p.state !== "stopped" && p.state !== "published" && p.state !== "queued" && p.state !== "paused" && !working(p)).length;
  const outreach = (s.outreach ?? []).filter((o) => o.state !== "sent").length;
  return drafts + outreach;
}

/** Every agent's waiting count from one rule: the bar, Home's tiles, the Board header and the sidebar badges all
 * read this, so the same thing never shows four different numbers. `ob` is Outbound's server count (plays only, each
 * person once). Creatives counts a brand check that waits for you as one item, plus each set with drafts.
 */
export function waitingParts(s: ReturnType<typeof useStore>, g: ReturnType<typeof useGtm>, ob: number, pr: PrState = prSnapshot(), _ab: AbmState = abmSnapshot(), me?: string): WaitPart[] {
  const sets = g.creatives.campaigns.filter((c) => !c.making && c.creativeIds.some((id) => g.creatives.items.find((x) => x.id === id)?.state === "draft")).length;
  return [
    { agent: "search", label: "Drafts", n: searchWaiting(s, me) },
    // LinkedIn: posts to review (or waiting for Claude), plus share drafts made from published pages.
    { agent: "social", label: "Posts", n: g.social.posts.filter((p) => p.state === "review" || p.state === "waiting_claude").length + (s.shares ?? []).filter((x) => x.agent === "Social" && x.state !== "done").length },
    { agent: "newsletter", label: "Issues", n: g.newsletter.issues.filter((i) => ["plan", "review", "waiting_claude"].includes(i.state)).length },
    { agent: "outbound", label: "To do", n: ob },
    { agent: "creatives", label: "Sets", n: sets + (g.creatives.brand && !g.creatives.brand.confirmed ? 1 : 0) },
    // PR & Media: pitches to approve, replies, the one follow-up when due, and requests due today.
    { agent: "pr", label: "Pitches", n: prTodos(pr).length },
    // ABM is its own agent: pages to approve, stuck accounts and late hand-offs.
    { agent: "abm", label: "Accounts", n: needsYou(abmFlowSnapshot()).total },
  ];
}

export function useWaiting(only?: WaitAgent): { total: number; parts: WaitPart[] } {
  const s = useStore(); const g = useGtm(); const ob = useOutboundWaiting(); const pr = usePr(); useAbmFlow(); const ab = abmSnapshot();
  const vids = useVideosToCheck(!only || only === "creatives").length; const me = useMyEmail();
  const shown = waitingParts(s, g, ob, pr, ab, me).map((p) => (p.agent === "creatives" ? { ...p, n: p.n + vids } : p)).filter((p) => p.n > 0 && can(s, p.agent as AgentId, "view") && (!only || p.agent === only));
  return { total: shown.reduce((a, p) => a + p.n, 0), parts: shown };
}
