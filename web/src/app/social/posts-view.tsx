"use client";
// LinkedIn posts: Drafts and Schedule as two views of the same posts, with Write a post as the button.
// /social/drafts and /social/schedule open the same page on a tab.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { AccountPicker, ClaudeGate, PostStatus, Slots, Who } from "@/components/gtm-ui";
import { CheckChips, Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { allSlots, dayLabel, gtm, helpersGtm, kindLabel, slotLabel, today, useGtm, type Post } from "@/lib/gtm";
import { WeekView } from "./week";

const COLS: [string, string, Post["state"][]][] = [["Ideas", "In next week's plan", ["planned"]], ["Writing", "Your Claude is on it", ["writing", "waiting_claude"]], ["Needs you", "Review, then approve", ["review", "ready"]], ["Scheduled", "Goes out at its slot", ["scheduled"]], ["Posted", "Last 30 days", ["posted"]]];
const TYPES = ["Story", "How-to", "List", "Contrarian take", "Case study", "Lesson learned"];
const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

export function PostsPage({ tab: start }: { tab: "drafts" | "schedule" }) {
  const g = useGtm(); const router = useRouter();
  const [tab, setTab] = useState(start); const [builder, setBuilder] = useState(false); const [acct, setAcct] = useState("all");
  const live = g.social.posts.filter((p) => p.state !== "skipped" && (acct === "all" || p.account === acct)).length;
  const go = (t: "drafts" | "schedule") => { setTab(t); router.replace(t === "drafts" ? "/social/posts" : "/social/posts?tab=schedule", { scroll: false }); };
  return (
    <>
      <PageHeader title="Posts" sub={plural(live, "post")}
        actions={<><button className="btn" title="Pick a few post types and a topic; your Claude drafts one of each" onClick={() => setBuilder(true)}>Draft several posts</button><Link className="btn primary" href="/social/write">Write a post</Link></>} />
      <div className="spread" style={{ marginBottom: 16, alignItems: "flex-end" }}>
        <div className="tabs" role="tablist" style={{ marginBottom: 0 }}>
          <button role="tab" aria-selected={tab === "drafts"} className={tab === "drafts" ? "on" : ""} onClick={() => go("drafts")}>Drafts</button>
          <button role="tab" aria-selected={tab === "schedule"} className={tab === "schedule" ? "on" : ""} onClick={() => go("schedule")}>Schedule</button>
        </div>
        <AccountPicker value={acct} onChange={setAcct} />
      </div>
      <ClaudeGate what="Posts are" />
      {tab === "drafts" ? <DraftsView acct={acct} /> : <ScheduleView acct={acct} />}
      {builder && <Builder onClose={() => setBuilder(false)} />}
    </>
  );
}

/** Drafts: a list grouped by status while there are only a few; the board once there are more. */
function DraftsView({ acct }: { acct: string }) {
  const g = useGtm(); const router = useRouter();
  const mine = g.social.posts.filter((p) => p.state !== "skipped" && (acct === "all" || p.account === acct));
  const open = (p: Post) => router.push(p.state === "planned" ? "/social" : `/social/write?id=${p.id}`);
  const groups = COLS.map(([label, help, states]) => [label, help, mine.filter((p) => states.includes(p.state)).sort((a, b) => (a.slot ?? a.postedAt ?? "").localeCompare(b.slot ?? b.postedAt ?? ""))] as const);
  // A customer, 4 Dec: "needs a delete button". A posted one stays on LinkedIn; this removes it here.
  const del = (e: React.MouseEvent, p: Post) => { e.stopPropagation(); if (confirm(p.state === "posted" ? `Delete "${p.title}" here? It stays on LinkedIn.` : `Delete "${p.title}"?`)) gtm.removePost(p.id); };
  const bin = (p: Post) => <button className="btn ghost small" aria-label="Delete post" title={p.state === "posted" ? "Delete it here (it stays on LinkedIn)" : "Delete this post"} onClick={(e) => del(e, p)}><Icon name="trash" size={13} /></button>;
  const meta = (p: Post) => `${kindLabel(p.kind)} · ${p.state === "posted" ? `${dayLabel(p.postedAt)}${p.stats ? ` · ${p.stats.impressions.toLocaleString("en-US")} views` : ""}` : slotLabel(p.slot)}`;
  if (!mine.length) return <Empty icon="pen" title="No posts yet" text="Write one, or draft several at once." />;
  if (mine.filter((p) => p.state !== "posted").length <= 6) return (
    <>{groups.filter(([, , list]) => list.length).map(([label, help, list]) => (
      <Section key={label} title={<span title={help}>{label} <span className="dim" style={{ fontWeight: 400 }}>{list.length}</span></span>}>
        <List>{list.map((p) => { const red = p.flags.some((f) => f.level === "red" && !f.done); return (
          <Row key={p.id} onClick={() => open(p)} title={p.title} meta={<span className="row" style={{ gap: 8 }}><Who g={g} account={p.account} size={14} /><span>{meta(p)}</span></span>}
            right={<span className="row" style={{ gap: 6 }}>{p.state === "review" ? <Status tone={red ? "bad" : "warn"}>{red ? "Check to fix" : "Ready to review"}</Status> : p.state === "waiting_claude" ? <Status tone="warn">Waiting for Claude</Status> : <PostStatus s={p.state} />}{bin(p)}</span>} />); })}</List>
      </Section>))}</>
  );
  return (
    <div className="kanban">{groups.map(([label, help, list]) => (
      <div key={label} className="kcol"><div className="khead" title={help}><b>{label}</b><span className="dim">{list.length}</span></div>
        {list.length === 0 && <div className="kempty tiny dim">{label === "Ideas" ? "Ideas for next week land here" : label === "Writing" ? "Nothing being written" : label === "Needs you" ? "Nothing to review" : label === "Scheduled" ? "Approve a draft to schedule it" : "Posts show here once they go out"}</div>}
        {list.map((p) => { const red = p.flags.some((f) => f.level === "red" && !f.done); return (
          <div key={p.id} className="kcard2" onClick={() => open(p)}>
            <span className="row" style={{ justifyContent: "space-between", alignItems: "flex-start", gap: 6 }}><span className="kc-title">{p.title}</span>{bin(p)}</span>
            <Who g={g} account={p.account} size={16} />
            <div className="tiny dim">{meta(p)}</div>
            {p.state === "review" && <Status tone={red ? "bad" : "warn"}>{red ? "Check to fix" : "Ready to review"}</Status>}
            {p.state === "waiting_claude" && <Status tone="warn">Waiting for Claude</Status>}
          </div>); })}
      </div>))}</div>
  );
}

/** The next two weeks, your slots per day, the posts in them; move an approved post to another free slot. */
function ScheduleView({ acct }: { acct: string }) {
  const g = useGtm(); const router = useRouter(); const mine = (a: string) => acct === "all" || a === acct;
  const start = today(g); start.setHours(0, 0, 0, 0);
  const slots = helpersGtm.slotsAhead(g).filter((s) => mine(s.account));
  const live = g.social.posts.filter((p) => ["scheduled", "review", "writing", "waiting_claude", "planned"].includes(p.state) && mine(p.account));
  const free = slots.filter((s) => !live.some((p) => p.slot === s.at));
  const scheduled = live.filter((p) => p.state === "scheduled");
  return (
    <>
      <p className="small dim" style={{ margin: "0 0 12px" }}>{plural(allSlots(g).filter((s) => mine(s.account)).length, "slot")} a week · {free.length} free in 2 weeks</p>
      <Section><WeekView g={g} acct={acct} start={start} days={14} /></Section>
      {(scheduled.length > 0 || live.length === 0) && <Section title="Approved and scheduled">
        {scheduled.length === 0 ? <Empty icon="calendar" title="Nothing scheduled" text={live.some((p) => p.state === "review") ? "Approve a draft and it takes the next free slot" : "Write a post or approve next week's plan"} action={<button className="btn" onClick={() => router.push(live.some((p) => p.state === "review") ? "/social/posts" : "/social/write")}>{live.some((p) => p.state === "review") ? "Review drafts" : "Write a post"}</button>} /> : <List>{scheduled.map((p) => (
          <Row key={p.id} href={`/social/write?id=${p.id}`} title={p.title} meta={<Who g={g} account={p.account} size={14} />} right={<select aria-label="Move to a free slot" className="input" style={{ width: 220 }} title="Move to a free slot" value={p.slot} onChange={(e) => gtm.moveSlot(p.id, e.target.value)}><option value={p.slot}>{slotLabel(p.slot)}</option>{free.filter((s) => s.account === p.account).map((s) => <option key={s.at} value={s.at}>{slotLabel(s.at)}</option>)}</select>} />))}</List>}
      </Section>}
      <Section title="Slots"><div className="formbox"><Slots /></div></Section>
    </>
  );
}

/** Draft several posts: post types, a topic (typed or picked), an optional link. */
function Builder({ onClose }: { onClose: () => void }) {
  const g = useGtm(); const ai = !!useStore().connections.claude;
  const [types, setTypes] = useState<string[]>(["Story", "List"]); const [topic, setTopic] = useState(g.social.voice.pillars[0] ?? ""); const [from, setFrom] = useState("");
  return (
    <Modal onClose={onClose}>
      <h2>Draft several posts</h2>
      <div className="col" style={{ gap: 12 }}>
        <span className="tiny dim" title="One draft each">Types</span>
        <CheckChips label="Post types" value={types} onChange={setTypes} options={TYPES.map((t) => ({ value: t, label: t }))} />
        <label className="col" style={{ gap: 6 }}><span className="tiny dim">Topic</span>
          <input className="input" aria-label="Topic" placeholder="What the posts are about" value={topic} onChange={(e) => setTopic(e.target.value)} /></label>
        {g.social.voice.pillars.length > 0 && <div className="chips">{g.social.voice.pillars.map((t) => <button key={t} className={topic === t ? "on" : ""} onClick={() => setTopic(t)}>{t}</button>)}</div>}
        <label className="col" style={{ gap: 6 }}><span className="tiny dim" title="One of your pages, an article or a YouTube video">From a link (optional)</span>
          <input aria-label="From a link" className="input" placeholder="https://" value={from} onChange={(e) => setFrom(e.target.value)} /></label>
        <div className="row">
          {ai ? <button className="btn primary" disabled={!types.length || !topic.trim()} onClick={() => { types.forEach((t) => gtm.addIdea(`${t}: ${topic.trim()}${from ? ` (from ${from.replace(/^https?:\/\//, "")})` : ""}`, t === "List" ? "carousel" : "text", "profile")); onClose(); }}>Make {plural(types.length, "draft")}</button>
            : <Link className="btn primary" href={isLive() ? "/connections#claude" : "/search/settings?tab=integrations"}>Connect Claude first</Link>}
          <button className="btn ghost" onClick={onClose}>Cancel</button>
        </div>
      </div>
    </Modal>
  );
}
