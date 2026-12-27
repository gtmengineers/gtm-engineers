"use client";
// Social: a 3-step setup (connect LinkedIn → we read your posts → confirm voice and slots), then a calm overview:
// next week's plan (review 1) until it's approved, what needs you (review 2), this week's posts, results.
// What Social can do lives in the sidebar, not as cards here. The week is a 7-day strip of slots (drafted, scheduled,
// posted or empty), so drafts never read as "Nothing scheduled".
import { AgentHomeHead, StartCards } from "@/components/agent-home";
import { TurnList, useTurnItems } from "@/components/turn-list";
import { PinnedBar } from "@/components/pinned-bar";
import { AgentMark } from "@/components/agent-mark";
import { Empty, Glyph, List, PageHeader, Row, Section, Status, Working } from "@/components/ui";
import { MetricStrip } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import Link from "next/link";
import { Suspense, useEffect, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { AccountPicker, AgentPage, ClaudeGate, PostStatus, SetupChecklist, Slots, UndoBar, useFirstVisit } from "@/components/gtm-ui";
import { allSlots, cantSend as cantSendG, dayLabel, linkedinAnalytics, gtm, slotLabel, team, today, useGtm, type Gtm, type Post } from "@/lib/gtm";
import { blankIn } from "@/lib/article";

const KINDS: Post["kind"][] = ["text", "image", "carousel", "poll"];

import { WeekView } from "./week";
import { SwitchAccount, useLinkedInPeople } from "@/app/connections/linkedin-who";
import { isLive } from "@/lib/mode";

export default function SocialHome() {
  const g = useGtm();
  return <AgentPage agent="social">{g.social.setup === "done" ? <Dashboard /> : <Setup />}</AgentPage>;
}

/** The ways to start something on LinkedIn (the home's cards). */
const LI_START = [
  { href: "/social/write", icon: "pen", label: "Write a LinkedIn post", line: "In your voice, ready to post", cta: "Write", img: "/cards/li-write.jpg" },
  { href: "/social/infographics?new", icon: "grid", label: "Make an infographic", line: "One idea as a picture", cta: "Make one", img: "/cards/li-infographic.jpg" },
  { href: "/social/viral", icon: "flame", label: "Find viral posts in your niche", line: "Top posts and why they worked", cta: "Browse", img: "/cards/li-viral.jpg" },
  { href: "/social/engage", icon: "chat", label: "Engage with your network", line: "Replies and posts worth a comment", cta: "Engage", img: "/cards/li-engage.jpg" },
  { href: "/social/schedule", icon: "calendar", label: "Schedule your posts", line: "Your slots, 2 weeks ahead", cta: "Open schedule", img: "/cards/li-schedule.jpg" },
];

function Setup() {
  const g = useGtm(); const so = g.social; const v = so.voice;
  useLinkedInPeople();  // live: who is connected comes from the server; a connected profile moves setup on to the voice
  const linked = so.accounts.profile.connected || so.accounts.page.connected;
  const mates = team(g).filter((p) => p.id !== "profile" && p.connected);
  return (
    <div className="setup">
      <PageHeader icon={<AgentMark agent="social" size={32} />} title="Set up LinkedIn" sub="Weekly LinkedIn posts in your voice" />
      <Step n={1} title="Connect LinkedIn" done={linked}>
        <List>
          <Row icon={<ToolLogo name="LinkedIn" size={28} />} title={so.accounts.profile.name === "You" ? "Your profile" : `${so.accounts.profile.name}'s profile`} meta="Posts as you" right={so.accounts.profile.connected ? <span className="row" style={{ gap: 8 }}><Status tone="good">Connected</Status><SwitchAccount /></span> : <button className="btn primary small" onClick={() => gtm.connectLinkedIn("profile")}>Connect my profile</button>} />
          {/* The same connection state as Connections, so teammates already connected show here too. */}
          {/* : yes, each
              person connects their own; offered here, not only under People. */}
          <Row icon={<ToolLogo name="LinkedIn" size={28} />} title={mates.length === 0 ? "Teammates" : mates.length === 1 ? mates[0]!.name : `${mates.slice(0, -1).map((m) => m.name.split(" ")[0]).join(", ")} and ${mates.at(-1)!.name.split(" ")[0]}`}
            meta="Optional · each connects their own LinkedIn and posts as themselves" right={<span className="row" style={{ gap: 8 }}>{mates.length > 0 && <Status tone="good">{mates.length} connected</Status>}<Link className="btn small" href="/social/people?add=1">Add a teammate</Link></span>} />
          {/* Live: page posts are never sent for him; there's nothing to connect, so no button that goes nowhere. */}
          {isLive() ? <Row icon={<ToolLogo name="LinkedIn" size={28} />} title="Company page" meta="We write page posts and keep them ready · you copy them onto the page" right={<span className="tag mute" title="Approve a page post and it waits under Needs you with Copy text and Download picture">You post these</span>} />
            : <Row icon={<ToolLogo name="LinkedIn" size={28} />} title="Company page" meta="Optional · you need to be a page admin" right={so.accounts.page.connected ? <Status tone="good">Connected</Status> : <button className="btn small" onClick={() => gtm.connectLinkedIn("page")}>Connect the page</button>} />}
        </List>
      </Step>
      <Step n={2} title="Your voice" done={so.setup === "voice"} hint={so.setup === "voice" ? (isLive() ? "From your brand · edit it" : "From your last 200 posts") : isLive() ? "How you sound" : "We read your recent posts to learn how you sound"} off={!linked}>
        {so.setup === "reading" ? <div className="row small dim"><span className="spin" />Reading your last 200 posts</div> : so.setup === "voice" ? (
          <div className="col" style={{ gap: 16 }}>
            <Field label="About you"><textarea className="input" rows={2} value={v.about} onChange={(e) => gtm.editVoice({ about: e.target.value })} /></Field>
            <Field label="Who you write for"><input className="input" value={v.audience} onChange={(e) => gtm.editVoice({ audience: e.target.value })} /></Field>
            <Field label="How you sound"><input className="input" value={v.tone} onChange={(e) => gtm.editVoice({ tone: e.target.value })} /></Field>
            <Field label="Topics"><div className="row" style={{ gap: 8 }}>{v.pillars.map((p) => <button key={p} className="chip" style={{ cursor: "pointer", border: 0 }} title="Remove" onClick={() => gtm.editVoice({ pillars: v.pillars.filter((x) => x !== p) })}>{p} <span className="dim">✕</span></button>)}<AddChip onAdd={(t) => gtm.editVoice({ pillars: [...v.pillars, t] })} /></div></Field>
          </div>) : null}
      </Step>
      <Step n={3} title="When to post" hint={so.setup === "voice" ? `${so.slots.length} a week` : "The days and times you post"} off={so.setup !== "voice"}>
        {so.setup === "voice" && <Slots />}
      </Step>
      {so.setup === "voice" && <PinnedBar note="Saved to Settings › Voice; change it any time"><button className="btn primary" onClick={() => gtm.confirmVoice()}>Plan my first week</button></PinnedBar>}
    </div>
  );
}

function Step({ n, title, done, hint, off, children }: { n: number; title: string; done?: boolean; hint?: string; off?: boolean; children?: React.ReactNode }) {
  return (
    <section className={`step ${off ? "off" : ""}`}>
      <div className="stephd"><span className={`stepno ${done ? "done" : ""}`}>{done ? "✓" : n}</span><b className="grow">{title}</b>{hint && <span className="small dim">{hint}</span>}</div>
      {!off && children && <div className="stepbd">{children}</div>}
    </section>
  );
}
const Field = ({ label, children }: { label: string; children: React.ReactNode }) => <label className="col" style={{ gap: 8 }}><span className="small" style={{ fontWeight: 500 }}>{label}</span>{children}</label>;

function AddChip({ onAdd }: { onAdd: (t: string) => void }) {
  const [t, setT] = useState("");
  return <span className="row" style={{ gap: 4 }}><input aria-label="Add a topic" className="input" style={{ width: 150, padding: "4px 12px" }} placeholder="Add a topic" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && t.trim()) { onAdd(t.trim()); setT(""); } }} /></span>;
}

/** ?approve=week (Your turn's "Approve next week's posts"): scroll to the week's plan and put focus on its Approve button,
 *  then drop the param so the same link works again from this page. */
function ApproveFocus() {
  const sp = useSearchParams(); const router = useRouter(); const want = sp.get("approve") === "week";
  useEffect(() => {
    if (!want) return;
    const t = setTimeout(() => {
      const box = document.getElementById("approve-week"); const btn = box?.querySelector<HTMLButtonElement>("[data-approve]");
      box?.scrollIntoView({ block: "start", behavior: "smooth" });
      if (btn) { btn.focus({ preventScroll: true }); btn.classList.add("primary"); setTimeout(() => btn.classList.remove("primary"), 2400); }
      router.replace("/social", { scroll: false });
    }, 120);
    return () => clearTimeout(t);
  }, [want, router]);
  return null;
}

const KIND_ICON: Record<Post["kind"], string> = { text: "pen", image: "image", carousel: "layers", poll: "bars" };
const kindName = (k: Post["kind"]) => (k === "carousel" ? "PDF carousel" : k[0]!.toUpperCase() + k.slice(1));

function Dashboard() {
  const g = useGtm(); const so = g.social; const first = useFirstVisit("social");
  const [undo, setUndo] = useState<string[] | null>(null); const turn = useTurnItems("social");
  // Everyone, the company page, or one person: the founder plus any number of teammates.
  const [acct, setAcct] = useState("all"); const mine = (p: Post) => acct === "all" || p.account === acct;
  const ppl = team(g).filter((p) => p.connected); const perWeek = allSlots(g).length;
  const planned = so.posts.filter((p) => p.state === "planned" && mine(p)).sort((a, b) => (a.slot ?? "").localeCompare(b.slot ?? ""));
  const review = so.posts.filter((p) => p.state === "review" && mine(p));
  // Approvable in one go: written, and no red check left open (those still need the editor).
  const ready = review.filter((p) => p.text && !p.flags.some((f) => f.level === "red" && !f.done) && !blankIn(p.text) && !cantSendG(g, p));
  const writing = so.posts.filter((p) => p.state === "writing" || p.state === "waiting_claude");
  const posted = so.posts.filter((p) => p.stats);
  const steps = [
    { label: "Connect LinkedIn", done: so.accounts.profile.connected || so.accounts.page.connected },
    { label: "Your voice", done: !!so.voice.tone },
    { label: "Posting slots", done: so.slots.length > 0 },
    { label: "Pick topics", done: (so.topics ?? []).length > 0, href: "/social/viral", why: "Viral posts and ideas follow them" },
    { label: "Watch 10 profiles", done: (so.watch?.profiles ?? []).length >= 10, href: "/social/engage?tab=watch", why: "Their new posts come to you with a drafted comment" },
    { label: "Approve your first post", done: so.posts.some((p) => p.state === "scheduled" || p.state === "posted"), href: review[0] ? `/social/write?id=${review[0].id}` : undefined },
  ];
  const approveAll = () => { const ids = ready.map((p) => p.id); gtm.approvePosts(ids); setUndo(ids); };
  const header = (action: React.ReactNode) => <AgentHomeHead agent="social" name="LinkedIn" extra={<span title="Everyone who posts, and their days, are on People">{perWeek} post{perWeek === 1 ? "" : "s"} a week · {ppl.length} {ppl.length === 1 ? "person" : "people"}{so.accounts.page.connected ? " and the company page" : ""}</span>} actions={<><Link className="btn" href="/cmo?agent=social" title="Questions about your LinkedIn: one chat for every agent">Ask AI CMO</Link>{action}</>} />;
  // Mo, 3 Dec: posts waiting for a connection aren't "being written".
  const busyN = writing.filter((p) => p.state === "writing").length; const waitN = writing.length - busyN;
  const progress = writing.length > 0 && (busyN ? <Working>Your Claude is writing {busyN} post{busyN > 1 ? "s" : ""}{waitN ? ` · ${waitN} waiting for your Claude` : ""} · {review.length} ready for you</Working>
    : <span className="small dim">{waitN} post{waitN > 1 ? "s" : ""} waiting for your Claude · connect it and they get written · {review.length} ready for you</span>);

  if (first) {
    // First visit: their first week, written from their own site and voice, and what's working in their topics.
    const week = [...review, ...planned].slice(0, 3);
    const lead = review[0];
    return (
      <>
        {header(turn.length ? null : lead ? <Link className="btn primary" href={`/social/write?id=${lead.id}`}>Edit and schedule post</Link> : planned.length ? <button className="btn primary" onClick={() => gtm.approveWeek()} title="Your Claude writes them; each post still comes to you">Approve this week ({planned.length})</button> : <Link className="btn primary" href="/social/write">Write post</Link>)}
        <StartCards agent="social" items={LI_START} max={5} />
        <TurnList agent="social" />
        <Suspense fallback={null}><ApproveFocus /></Suspense>
        <div id="approve-week" style={{ scrollMarginTop: 24 }}>
        <Section title={<>Your first week <span className="dim" style={{ fontWeight: 400 }}>{week.length}</span></>} action={<span className="row" style={{ gap: 12 }}>{planned.length > 0 && <button className="btn small" data-approve onClick={() => gtm.approveWeek()} title="Your Claude writes them; each post still comes to you">Approve this week ({planned.length})</button>}<Link href="/social/posts">All posts</Link></span>}>
          {progress}
          <List>{week.map((p) => (
            <Row key={p.id} href={`/social/write?id=${p.id}`} icon={<Glyph icon={KIND_ICON[p.kind]} tint="var(--ag-social)" />} title={p.title}
              meta={<span title={`Why this post: ${p.from} · ${p.pillar}`}>{p.from} · {slotLabel(p.slot)}</span>} right={<PostStatus s={p.state} />} />
          ))}</List>
        </Section>
        </div>
        <TopInTopics g={g} />
        {steps.some((s) => !s.done) && <Section title="Setup"><SetupChecklist steps={steps} /></Section>}
        <Section title="Next 7 days" action={<Link href="/social/posts">All posts</Link>}><WeekStrip g={g} acct="all" /></Section>
      </>
    );
  }

  return (
    <>
      {/* One blue button: the first "Your turn" row when there is one, else the header's. */}
      {header(ready.length > 1 ? <button className={`btn ${turn.length ? "" : "primary"}`} title="Schedules the drafts with no open red check; you can undo" onClick={approveAll}>Approve {ready.length} posts</button>
        : turn.length ? null : review[0] ? <Link className="btn primary" href={`/social/write?id=${review[0].id}`}>Review post</Link> : <Link className="btn primary" href="/social/write">Write post</Link>)}
      {undo && <UndoBar text={`${undo.length} post${undo.length === 1 ? "" : "s"} approved`} onUndo={() => undo.forEach((id) => gtm.unschedule(id))} onDone={() => setUndo(null)} />}
      <StartCards agent="social" items={LI_START} max={5} />
      <TurnList agent="social" />

      <Suspense fallback={null}><ApproveFocus /></Suspense>
      {planned.length > 0 && (<div id="approve-week" style={{ scrollMarginTop: 24 }}>
        <Section title={<>Next week&apos;s plan <span className="dim" style={{ fontWeight: 400 }}>{planned.length}</span></>} action={<button className="btn small" data-approve onClick={() => gtm.approveWeek()} title="Claude writes them; each post still comes to you">Approve this week ({planned.length})</button>}>
          <ClaudeGate what="Posts are" />
          <List>
            {planned.map((p) => (
              <Row key={p.id} icon={<Glyph icon={KIND_ICON[p.kind]} tint="var(--ag-social)" />} title={p.title} meta={<span title={`Why this post: ${p.from}`}>{slotLabel(p.slot)} · {p.pillar}</span>}
                right={<>
                  <select aria-label="Format" className="input" style={{ width: 128, padding: "4px 8px" }} value={p.kind} onChange={(e) => gtm.setKind(p.id, e.target.value as Post["kind"])}>{KINDS.map((k) => <option key={k} value={k}>{kindName(k)}</option>)}</select>
                  <select aria-label="Who posts it" className="input" style={{ width: 140, padding: "4px 8px" }} title="Who posts it" value={p.account} onChange={(e) => gtm.setAccount(p.id, e.target.value)}>{ppl.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}<option value="page" disabled={!so.accounts.page.connected}>Company page</option></select>
                  <select aria-label="When it goes out" className="input" style={{ width: 150, padding: "4px 8px" }} title="When it goes out" value={p.slot ?? ""} onChange={(e) => gtm.moveSlot(p.id, e.target.value)}>{p.slot && <option value={p.slot}>{slotLabel(p.slot)}</option>}{Array.from({ length: 10 }, (_, d) => { const t = new Date(); t.setDate(t.getDate() + d + 1); t.setHours(8, 30, 0, 0); return t.toISOString(); }).filter((x) => x !== p.slot).map((x) => <option key={x} value={x}>{slotLabel(x)}</option>)}</select>
                  <button className="btn small" title="Claude writes this one now; you review it before it's scheduled" onClick={() => gtm.writePost(p.id)}>Write now</button>
                  <button className="btn ghost small" onClick={() => gtm.swapIdea(p.id)}>Swap idea</button>
                  <button className="btn ghost small" onClick={() => gtm.dropIdea(p.id)}>Drop</button>
                </>} />
            ))}
            <AddIdea />
          </List>
        </Section>
      </div>)}

      {progress}

      <Section title="Next 7 days" action={<span className="row" style={{ gap: 12 }}><AccountPicker value={acct} onChange={setAcct} /><Link href="/social/posts">All posts</Link></span>}>
        <WeekStrip g={g} acct={acct} />
      </Section>

      <Results g={g} posted={posted} />
      {steps.some((s) => !s.done) && <Section title="Setup"><SetupChecklist steps={steps} /></Section>}

    </>
  );
}

function AddIdea() {
  const [title, setTitle] = useState("");
  const add = () => { if (title.trim()) { gtm.addIdea(title.trim(), "text", "profile"); setTitle(""); } };
  return <div className="lrow"><input aria-label="Add an idea" className="input grow" placeholder="Add an idea" value={title} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") add(); }} /><button className="btn small" disabled={!title.trim()} onClick={add}>Add idea</button></div>;
}

/** Top posts in their topics (or their voice's topics until they pick some), with why each worked. */
function TopInTopics({ g }: { g: Gtm }) {
  const so = g.social; const topics = (so.topics ?? []).length ? so.topics : so.voice.pillars;
  const hit = (v: (typeof so.viral)[number]) => topics.some((t) => v.tags.some((x) => x.toLowerCase().includes(t.toLowerCase()) || t.toLowerCase().includes(x.toLowerCase())) || v.text.toLowerCase().includes(t.toLowerCase()));
  const pool = so.viral.filter(hit); const top = [...(pool.length >= 3 ? pool : so.viral)].sort((a, b) => b.reactions / b.followers - a.reactions / a.followers).slice(0, 3);
  if (!top.length) return null;
  return (
    <Section title="Working in your topics" action={<Link href="/social/viral">Viral posts</Link>}>
      <List>{top.map((v) => (
        <Row key={v.id} href="/social/viral" icon={<span className="liav" style={{ width: 28, height: 28 }}>{v.author[0]}</span>} title={v.text.split("\n")[0]!.slice(0, 90)}
          meta={<span title={v.why}>{v.author} · {v.reactions.toLocaleString("en-US")} reactions · {v.why}</span>}
          right={<button className="btn small" onClick={(e) => { e.preventDefault(); e.stopPropagation(); gtm.fromViral(v.id); }} title="Your Claude writes your version; it lands in Drafts">Remix it</button>} />
      ))}</List>
    </Section>
  );
}

function Results({ g, posted }: { g: Gtm; posted: Post[] }) {
  const a = linkedinAnalytics();
  // Live with no LinkedIn data yet: say where numbers come from instead of showing zeros.
  const linked = g.social.accounts.profile.connected || g.social.accounts.page.connected;
  if (!a.followers.length && !posted.length) return <Section title="Results">{linked
    ? <Empty icon="bars" title="No numbers yet" text="Your posts show here once they go out" action={<Link className="btn" href="/social/posts">See posts</Link>} />
    : <Empty icon="bars" title="No numbers yet" text="Followers and impressions show here once LinkedIn is connected and your first posts go out." action={<Link className="btn" href="/connections#linkedin">Connect LinkedIn</Link>} />}</Section>;
  const sum = (k: "impressions" | "reactions") => posted.reduce((n, p) => n + p.stats![k], 0);
  const t0 = today(g).getTime(); const recent = posted.filter((p) => p.postedAt && t0 - new Date(p.postedAt).getTime() < 7 * 864e5);
  const best = [...(recent.length ? recent : posted)].sort((x, y) => y.stats!.impressions - x.stats!.impressions)[0];
  return (
    <Section title="Results" action={<Link href="/social/analytics">Analytics</Link>}>
      <MetricStrip items={[
        ...(a.followers.length ? [{ label: "Followers", value: a.followers.at(-1)!.toLocaleString("en-US"), sub: <span className="good">+{a.followers.at(-1)! - (a.followers.at(-5) ?? a.followers[0]!)} in 4 weeks</span>, spark: a.followers }] : []),
        { label: "Impressions", value: sum("impressions").toLocaleString("en-US"), sub: "All posts", spark: a.impressions },
        { label: "Reactions", value: sum("reactions").toLocaleString("en-US"), sub: "All posts" },
        ...(a.profileViews.length ? [{ label: "Profile views", value: a.profileViews.at(-1)!, sub: "This week", spark: a.profileViews }] : []),
      ]} />
      {best && <List><Row href={`/social/write?id=${best.id}`} icon={<Glyph icon="flame" tint="var(--ag-social)" />} title={best.title} meta={`${recent.length ? "Best post this week" : "Best recent post"} · ${dayLabel(best.postedAt)}`} right={<span className="small dim">{best.stats!.impressions.toLocaleString("en-US")} impressions · {best.stats!.reactions} reactions</span>} /></List>}
    </Section>
  );
}

/** The next 7 days as a week view (app/social/week.tsx). */
function WeekStrip({ g, acct }: { g: Gtm; acct: string }) {
  const d0 = today(g); d0.setHours(0, 0, 0, 0);
  return <WeekView g={g} acct={acct} start={d0} />;
}
