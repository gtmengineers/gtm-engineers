"use client";
// What's waiting on you, item by item. The same rules as the counts in lib/waiting.ts and the Board's "Your turn"
// column, so a home, the sidebar badge and the Board always agree; here each item also carries the words and the one
// button that does it.
import { everyVisible, sharedJson } from "@/lib/poll";
import { useEffect, useState } from "react";
import { useStore } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { usePr, prTodos } from "@/lib/pr";
import { useAbmFlow, abmFlowSnapshot } from "@/lib/abm-flow-store";
import { approvals, daysInStage, isStuck } from "@/lib/abm-flow";
import { keywordTitle } from "@/lib/keyword-title";
import { walletOn } from "@/lib/mode";
import { nextStep, taskLine } from "@/components/shell";
import { searchWorking } from "@/lib/page-review";
import { useMyEmail } from "@/components/first-name";
import type { WaitAgent } from "@/lib/waiting";

export type TurnItem = {
  id: string; agent: WaitAgent; icon: string;
  /** What to do, in plain words ("Approve the “Renewal season” set"). */
  title: string;
  /** Why or what's in it, one line. */
  sub?: string;
  /** A short state ("4 drafts", "Due today"). */
  tag?: string;
  href: string;
  /** The button: a verb and its object, or a verb alone when the title says the rest. */
  verb: string;
  /** Rough minutes it takes you, for "about N minutes". */
  mins: number;
  /** Shown first (due today, a reply waiting). */
  urgent?: boolean;
  /** A picture of the thing itself, when there is one (a storyboard frame, the logo). */
  img?: string;
  /** A setup ask that Home's setup checklist also makes (connect your AI, LinkedIn, the email sender), so Home's
   * "Waiting on you" can leave it out instead of asking twice.
   */
  setup?: "ai" | "linkedin" | "sender";
};

type Vid = { job: { id: string; name: string; v2?: boolean }; status: { stage: string; storyboardOk?: boolean } };
/** Talking-head videos with a storyboard ready and not yet looked over (Creatives). Polled once a minute. */
export function useVideosToCheck(on: boolean): Vid[] {
  const [v, setV] = useState<Vid[]>([]);
  useEffect(() => {
    if (!on) return;
    let live = true;
    const load = () => sharedJson("/api/video", 30_000).catch(() => null).then((j: any) => { if (live && j) setV((j.videos ?? []) as Vid[]); }).catch(() => {});
    load(); const stop = everyVisible(load, 120_000); return () => { live = false; stop(); };
  }, [on]);
  return v.filter((x) => x.job.v2 && x.status.stage === "preview" && !x.status.storyboardOk);
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Outbound's asks (its server says what waits: messages to review, plays to publish, replies), every 30 s. */
function useOutboundNeeds(on: boolean): { text: string; href: string; button: string }[] {
  const [v, setV] = useState<{ text: string; href: string; button: string }[]>([]);
  useEffect(() => {
    if (!on) return;
    let live = true;
    const load = () => sharedJson("/api/outbound/summary").catch(() => null).then((j: any) => {
      if (!live || !j) return;
      const needs = (j.needs ?? []) as { text: string; href: string; button?: string }[];
      setV([...needs.map((x) => ({ text: x.text, href: x.href, button: x.button ?? "Open" })), ...(j.inbox_hot ? [{ text: `${plural(j.inbox_hot, "reply", "replies")} to answer`, href: "/outbound/inbox", button: "Answer" }] : [])]);
    }).catch(() => {});
    load(); const stop = everyVisible(load, 60_000); return () => { live = false; stop(); };
  }, [on]);
  return v;
}

type BudgetTurn = { alerts: { id: string; name: string; pct: number; spentUsd: number; capUsd: number; full: boolean; areas: string[] }[];
  requests: { id: string; name: string; budget: string; amountUsd: number; why: string; areas: string[] }[]; wallet: { usd: number; days: number } | null; daysLeft: number };
/** Budgets: requests to answer, budgets past their alert, a wallet that won't last a week. Once a minute. */
function useBudgetTurn(on: boolean): BudgetTurn | null {
  const [v, setV] = useState<BudgetTurn | null>(null);
  useEffect(() => {
    if (!on) return;
    let live = true;
    const load = () => sharedJson("/api/budgets?turn=1").then((j: any) => { if (live && j && Array.isArray(j.alerts)) setV(j); }).catch(() => {});
    load(); const stop = everyVisible(load, 60_000); return () => { live = false; stop(); };
  }, [on]);
  return v;
}

/** Meta changes waiting for a person: an AI asked to turn an ad on, or the media buyer suggests a pause or a
 * budget raise (Creatives › Approved › Running on Meta). Live only. */
type MetaAsk = { id: string; adId: string; who: string; title: string; sub: string };
function useMetaAsks(on: boolean): MetaAsk[] {
  const [v, setV] = useState<MetaAsk[]>([]);
  useEffect(() => {
    if (!on || (process.env.NEXT_PUBLIC_APP_MODE ?? "demo") !== "live") return;
    let live = true;
    const load = () => sharedJson("/api/meta", 30_000).catch(() => null).then((j: any) => {
      if (!live || !j || !j.canDecide) return;
      setV(((j.writes ?? []) as any[]).filter((w) => w.status === "needs_approval").map((w) => {
        const p = w.payload ?? {}, who = String(w.requested_by ?? "");
        const title = w.kind === "set_budget" ? `Raise “${p.name ?? p.adSetId}” to $${p.dailyBudgetUsd} a day?` : w.kind === "upload_paused_ad" ? `Upload “${p.name ?? "ad"}” to Meta, paused?` : p.status === "PAUSED" ? `Pause Meta ad ${p.adId}?` : `Turn on Meta ad ${p.adId}?`;
        const sub = p.reason ? String(p.reason) : w.kind === "upload_paused_ad" ? `Asked by ${who} · it goes up paused` : `Asked by ${who} · it's uploaded and paused until you say yes`;
        return { id: w.id, adId: String(p.adId ?? ""), who, title, sub };
      }));
    }).catch(() => {});
    load(); const stop = everyVisible(load, 120_000); return () => { live = false; stop(); };
  }, [on]);
  return v;
}

/** Suggested changes waiting for a yes (the Board's to-do cards), so Home, the Board and the badges count them too. */
export type TodoCard = { id: string; agent: string; kind: string; title: string; reasoning?: { saw?: string } };
export function useTodoCards(on = true): TodoCard[] {
  const [v, setV] = useState<TodoCard[]>([]);
  useEffect(() => {
    if (!on) return;
    let live = true;
    const load = () => sharedJson("/api/todo", 30_000).catch(() => null).then((j: any) => { if (live && j) setV((j.cards ?? []) as TodoCard[]); }).catch(() => {});
    load(); const stop = everyVisible(load, 120_000); return () => { live = false; stop(); };
  }, [on]);
  return v;
}
const TODO_AGENTS: string[] = ["search", "social", "newsletter", "outbound", "creatives", "pr", "abm"];

/** The one "needs you" count: Home's title, the Board's Your turn and every sidebar badge read this. */
export function turnCounts(items: TurnItem[]): { total: number; by: Partial<Record<WaitAgent, number>> } {
  const by: Partial<Record<WaitAgent, number>> = {};
  for (const x of items) by[x.agent] = (by[x.agent] ?? 0) + 1;
  return { total: items.length, by };
}

export function useYourTurn(only?: WaitAgent): TurnItem[] {
  const s = useStore(); const g = useGtm(); const pr = usePr(); useAbmFlow(); const me = useMyEmail();
  const vids = useVideosToCheck(!only || only === "creatives");
  const obNeeds = useOutboundNeeds(!only || only === "outbound");
  const todos = useTodoCards();
  const metaAsks = useMetaAsks(!only || only === "creatives");
  const bt = useBudgetTurn(true);
  const out: TurnItem[] = [];
  const want = (a: WaitAgent) => !only || only === a;

  // Nothing gets written until the customer's own Claude (or ChatGPT) is connected: the first thing to do, on every agent
  // that writes, and once on Home.
  if (!s.connections.claude) {
    // One ask, counted once: it sits under Search, so the agent badges add up to Home's count. Every
    // other agent's pages show the "Connect your AI" banner (components/ai-connect) instead of a second item.
    const on: WaitAgent[] = !only || only === "search" ? ["search"] : [];
    for (const a of on) out.push({ id: `claude:${a}`, agent: a, icon: "sparkles", href: "/settings/your-ai", mins: 2, urgent: true, setup: "ai",
      title: "Connect your Claude or ChatGPT", sub: "Your own AI writes your pages, posts, issues and edits, on your plan. Nothing is written until it's connected.", verb: "Connect" });
  }

  if (want("creatives")) for (const m of metaAsks)
    out.push({ id: `meta:${m.id}`, agent: "creatives", icon: "megaphone", href: "/creatives/library?tab=running", mins: 1, urgent: true,
      title: m.title, sub: m.sub, verb: "Review" });

  if (want("search")) {
    const working = (p: (typeof s.pages)[number]) => searchWorking(s, p, me);
    for (const p of s.pages.filter((p) => !["stopped", "published", "queued", "paused"].includes(p.state) && !working(p))) {
      const n = nextStep(s, p, me);
      const what = keywordTitle(p.keyword);
      const verb = n.button ?? "Open";
      // Verb + what + why: "Merge or close the pull request for “How GTM works”" · "It isn't live until then".
      const t = taskLine(s, p, what); const why = t.why.charAt(0).toUpperCase() + t.why.slice(1);
      out.push({ id: `se:${p.id}`, agent: "search", icon: p.action === "improve" ? "wand" : "pen", href: `/content/${p.id}`, mins: p.state === "proposed" ? 1 : 6,
        title: p.state === "proposed" ? `Add “${what}” to your plan or skip it` : t.what, sub: p.action === "improve" ? `Rewrite of ${p.url} · ${t.why}` : why, tag: p.state === "proposed" ? "Suggested" : undefined, verb });
    }
    for (const o of (s.outreach ?? []).filter((o) => o.state !== "sent"))
      out.push({ id: `so:${o.domain}`, agent: "search", icon: "sparkles", href: "/ai/overview", mins: 2, title: `Send the pitch to ${o.domain}`, sub: "AI answers cite this site; your pitch asks to be mentioned", tag: "Draft ready", verb: "Review pitch" });
  }

  if (want("social")) {
    const so = g.social;
    if (so.setup === "done" && !so.accounts.profile.connected && !so.accounts.page.connected)
      out.push({ id: "li:connect", agent: "social", icon: "link", href: "/social/settings", mins: 2, setup: "linkedin", title: "Connect your LinkedIn", sub: "So approved posts go out on their own, at your posting slots", verb: "Connect LinkedIn" });
    // Next week's plan waits for a yes.
    const planned = so.setup === "done" && !so.weekApproved ? so.posts.filter((p) => p.state === "planned").length : 0;
    if (planned) out.push({ id: "li:week", agent: "social", icon: "calendar", href: "/social?approve=week", mins: 3, title: `Approve next week's ${plural(planned, "post")}`, sub: "Your Claude writes them; each post still comes to you", verb: "Approve week" });
    // Company page posts he posts himself.
    for (const p of g.social.posts.filter((p) => p.state === "ready"))
      out.push({ id: `lr:${p.id}`, agent: "social", icon: "send", href: `/social/write?id=${p.id}`, mins: 2, title: `Post “${p.title}” on your company page`, sub: "Copy the text and the picture", verb: "Post it" });
    for (const p of g.social.posts.filter((p) => p.state === "review" || p.state === "waiting_claude"))
      out.push({ id: `li:${p.id}`, agent: "social", icon: "pen", href: `/social/write?id=${p.id}`, mins: p.state === "review" ? 3 : 1,
        title: p.state === "review" ? `Review the post “${p.title}”` : `Connect your Claude to write “${p.title}”`, sub: p.kind === "carousel" ? "PDF carousel" : "Post", verb: p.state === "review" ? "Review post" : "Connect Claude", setup: p.state === "review" ? undefined : "ai" });
    for (const x of (s.shares ?? []).filter((x) => x.agent === "Social" && x.state !== "done"))
      out.push({ id: `ls:${x.id}`, agent: "social", icon: "send", href: "/board?agent=social&col=you", mins: 2, title: `Post about “${x.title}”`, sub: "A draft from your new page", tag: "Draft ready", verb: "Post it" });
  }

  if (want("newsletter")) {
    for (const i of g.newsletter.issues.filter((i) => ["plan", "review", "waiting_claude"].includes(i.state)))
      out.push({ id: `nl:${i.id}`, agent: "newsletter", icon: "mail", href: `/newsletter/i/${i.id}`, mins: i.state === "review" ? 5 : 2,
        title: i.state === "plan" ? `Pick what goes in issue #${i.no}` : i.state === "review" ? `Review issue #${i.no}${i.subject ? `: “${i.subject}”` : ""}` : `Connect your Claude to write issue #${i.no}`,
        verb: i.state === "plan" ? "Pick stories" : i.state === "review" ? "Review issue" : "Connect Claude", setup: i.state === "waiting_claude" ? "ai" : undefined });
  }

  if (want("creatives")) {
    const cr = g.creatives;
    if (cr.brand && !cr.brand.confirmed)
      out.push({ id: "cr:brand", agent: "creatives", icon: "palette", href: "/company/brand", mins: 2, title: "Check your brand", img: cr.brand.logoUrl, sub: `Colors, fonts and logo read from ${cr.brand.site} · every picture uses them`, verb: "Check brand" });
    for (const c of cr.campaigns.filter((c) => !c.making)) {
      const drafts = c.creativeIds.filter((id) => cr.items.find((x) => x.id === id)?.state === "draft").length;
      if (drafts) out.push({ id: `cs:${c.id}`, agent: "creatives", icon: "layers", href: `/creatives/sets?c=${c.id}`, mins: 3, title: `Approve the “${c.title}” set`, sub: `For ${c.where.join(" · ")}`, tag: plural(drafts, "draft"), verb: "Review set" });
    }
    // More than two: one row (a list of the same thing reads as noise).
    if (vids.length > 2) out.push({ id: "cv:many", agent: "creatives", icon: "video", href: "/creatives/video", mins: 4 * vids.length, img: `/api/video/${vids[0].job.id}/preview/shots/shot-0.jpg`, title: `${vids.length} talking-head videos are ready to check`, sub: "Each has your Claude's storyboard and 4 hook directions", tag: "Storyboards ready", verb: "See videos" });
    else for (const v of vids)
      out.push({ id: `cv:${v.job.id}`, agent: "creatives", icon: "video", href: `/creatives/video/${v.job.id}`, mins: 4, img: `/api/video/${v.job.id}/preview/shots/shot-0.jpg`, title: `Pick a hook for “${v.job.name.replace(/\.[a-z0-9]{2,4}$/i, "").replace(/[-_]+/g, " ")}”`, sub: "Your Claude's storyboard and 4 hook directions are ready", tag: "Storyboard ready", verb: "Open storyboard" });
  }

  if (want("outbound")) {
    // Outbound's asks in the words its Overview uses ("Review 16 messages", "Publish the … play"), so the Overview, the
    // Board and the top bar read the same.
    for (const [k, n] of obNeeds.entries()) {
      const review = n.href.startsWith("/outbound/review") && /message/.test(n.text);
      const play = n.text.match(/^“(.+)” test finished/);
      const reply = n.href.startsWith("/outbound/inbox");
      out.push({ id: `ob:${k}:${n.href}`, agent: "outbound", icon: review ? "send" : play ? "zap" : reply ? "mail" : n.href.includes("tab=connections") ? "link" : "info", href: n.href, mins: review ? 10 : 3,
        title: play ? `Publish the “${play[1]}” play` : n.text.replace(/: connect Claude or ChatGPT to write them$/, "").replace(/^(\d+ messages?) to review/, "Review $1"),
        sub: play ? "Test finished" : /first lines are waiting/.test(n.text) ? "Connect Claude or ChatGPT to write them" : undefined,
        verb: review ? "Review messages" : play ? "Publish play" : reply ? "Answer replies" : n.button, urgent: reply,
        setup: !n.href.includes("tab=connections") ? undefined : /Claude|ChatGPT/.test(n.text) ? "ai" : /^(Smartlead|Instantly)\b/.test(n.text) ? "sender" : undefined });
    }
  }

  if (want("pr")) {
    for (const t of prTodos(pr))
      out.push({ id: `pr:${t.id}`, agent: "pr", icon: t.kind === "reply" ? "mail" : t.kind === "followup" ? "clock" : t.kind === "request" ? "inbox" : "send", href: t.href, mins: t.kind === "approve" ? 4 : 3,
        title: t.title, sub: t.meta, verb: t.button, urgent: t.kind === "reply" || t.kind === "request", tag: t.kind === "request" ? "Due today" : t.kind === "reply" ? "Replied" : undefined });
  }

  if (want("abm")) {
    const st = abmFlowSnapshot();
    for (const a of approvals(st)) out.push({ id: `ab:${a.kind}:${a.title}`, agent: "abm", icon: a.kind === "page" ? "globe" : a.kind === "campaign" ? "megaphone" : "check", href: a.href, mins: 3, title: `Approve: ${a.title}`, verb: "Review" });
    const stuck = st.accounts.filter(isStuck);
    if (stuck.length) out.push({ id: "ab:stuck", agent: "abm", icon: "clock", href: "/abm/accounts", mins: 5, title: `${plural(stuck.length, "account")} stuck in the same stage`, sub: stuck.slice(0, 3).map((a) => a.name).join(", ") + (stuck.length > 3 ? "…" : ""), verb: "See accounts" });
    const late = st.accounts.filter((a) => a.handoff && !a.handoff.accepted && !a.handoff.notNow && Date.now() - new Date(a.handoff.at).getTime() >= 86_400_000);
    if (late.length) out.push({ id: "ab:late", agent: "abm", icon: "send", href: "/abm/handoffs", mins: 2, title: `${plural(late.length, "hand-off")} to sales not picked up`, sub: late.slice(0, 3).map((a) => a.name).join(", "), verb: "Nudge sales", urgent: true });
    const held = st.accounts.filter((a) => a.handoff?.holdUntil && !a.handoff.accepted);
    if (held.length) out.push({ id: "ab:held", agent: "abm", icon: "pen", href: `/abm/handoffs?brief=${held[0]!.id}`, mins: 2, title: `${plural(held.length, "brief")} to check before sales gets it`, sub: held.slice(0, 3).map((a) => a.name).join(", "), verb: "Check briefs", urgent: true });
    const quiet = st.accounts.filter((a) => a.stage === "sales" && a.handoff?.accepted && daysInStage(a) >= 10);
    if (quiet.length) out.push({ id: "ab:quiet", agent: "abm", icon: "clock", href: "/abm/handoffs", mins: 2, title: `${plural(quiet.length, "account")} going quiet with sales`, sub: quiet.slice(0, 3).map((a) => a.name).join(", "), verb: "Ask sales" });
    const min = st.rules?.matchMin ?? 0.7;
    const unsure = st.accounts.flatMap((a) => (a.signals ?? []).filter((x) => x.match !== undefined && x.match < min && !x.confirmed && !x.ignored).map(() => a));
    if (unsure.length) out.push({ id: "ab:unsure", agent: "abm", icon: "users", href: `/abm/accounts/${unsure[0]!.id}?tab=journey`, mins: 1, title: `${plural(unsure.length, "visitor")} to confirm`, sub: [...new Set(unsure.map((a) => a.name))].slice(0, 3).join(", "), verb: "Confirm" });
  }

  for (const t of todos) {
    const a = (TODO_AGENTS.includes(t.agent) ? t.agent : "search") as WaitAgent;
    if (want(a)) out.push({ id: `td:${t.id}`, agent: a, icon: "sparkles", href: `/board?col=you&todo=${t.id}`, mins: 2, title: t.title, sub: t.reasoning?.saw, tag: t.kind === "yes" ? "Needs your yes" : "Suggested change", verb: "See why" });
  }

  // Budgets: each counted under the first agent it covers (Search for whole-company ones), like the AI ask above.
  if (bt) {
    const money = (n: number) => `$${n.toLocaleString("en-US", { maximumFractionDigits: n < 100 ? 2 : 0 })}`;
    const home = (areas: string[]) => ((areas.find((a) => TODO_AGENTS.includes(a as WaitAgent)) ?? "search") as WaitAgent);
    for (const r of bt.requests) if (want(home(r.areas)))
      out.push({ id: `bq:${r.id}`, agent: home(r.areas), icon: "wallet", href: "/settings/plan?view=budgets", mins: 1, urgent: true,
        title: `${r.name} asks for ${money(r.amountUsd)} more on ${r.budget}`, sub: r.why || undefined, tag: "Asking", verb: "Answer" });
    for (const a of bt.alerts) if (want(home(a.areas)))
      out.push({ id: `ba:${a.id}`, agent: home(a.areas), icon: "wallet", href: "/settings/plan?view=budgets", mins: 1, urgent: a.full,
        title: a.full ? `${a.name} is used up` : `${a.name} is at ${a.pct}%`, sub: `${money(a.spentUsd)} of ${money(a.capUsd)} this month · resets in ${plural(bt.daysLeft, "day")}`, tag: a.full ? "Stopped" : undefined, verb: "Open budgets" });
    if (bt.wallet && walletOn() && want("search"))
      out.push({ id: "bw:low", agent: "search", icon: "wallet", href: "/settings/plan?view=budgets", mins: 2, urgent: bt.wallet.days < 3,
        title: "Add money to the wallet", sub: `${money(bt.wallet.usd)} left, about ${plural(bt.wallet.days, "day")} at this month's pace`, verb: "Add money" });
  }

  // Only the agents picked in setup; older setups saved no pick and see every agent.
  const picked = s.onboard?.agents;
  return out.filter((x) => !picked?.length || picked.includes(x.agent)).sort((a, b) => Number(!!b.urgent) - Number(!!a.urgent));
}
