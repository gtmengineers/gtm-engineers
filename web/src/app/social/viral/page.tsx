"use client";
// Viral posts, built around the customer's topics. First visit: pick topics, suggested from the site, Search's
// keywords, Social's topics and the best past posts. Then a feed for those topics with search (keyword or author),
// format and date filters, sorted by reactions per 1k followers so small accounts with big posts rise. Each card says
// in one line why it worked. Live data: a weekly LinkedIn post search per topic on the server (lib/gtm-demo.ts
// demoViral marks the seam).
import { useState } from "react";
import { useRouter } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { CheckChips, Empty, PageHeader } from "@/components/ui";
import { swipe, useSwipe } from "@/lib/swipe";
import { act } from "@/lib/store";
import { Icon } from "@/components/icons";
import Link from "next/link";
import { gtm, useGtm, type Viral } from "@/lib/gtm";
import { suggestTopics } from "@/lib/gtm-kit";
import { helpers } from "@/lib/store";
import { withCredits } from "@/components/credits";
import { isLive } from "@/lib/mode";
import { TrendingLive } from "@/components/trending-live";

const KINDS = ["All", "Text", "Image", "Carousel", "Poll"];
const WHEN: [number, string][] = [[7, "7 days"], [30, "30 days"], [90, "90 days"]];
const ratio = (x: Viral) => Math.round((x.reactions / x.followers) * 1000);

export default function ViralPosts() {
  const g = useGtm(); const so = g.social; const router = useRouter();
  const [tab, setTab] = useState<"feed" | "saved">("feed"); const [q, setQ] = useState(""); const [kind, setKind] = useState("All");
  const [days, setDays] = useState(30); const [sort, setSort] = useState<"ratio" | "reactions" | "new">("ratio"); const [editing, setEditing] = useState(() => typeof window !== "undefined" && new URLSearchParams(window.location.search).get("edit") === "1");
  // The topics from setup count, so the page goes straight to posts.
  const topics = (so.topics ?? []).length ? so.topics : so.voice.pillars ?? [];
  if (!topics.length || editing) return <AgentPage agent="social"><PickTopics first={!topics.length} onDone={() => setEditing(false)} /></AgentPage>;
  if (isLive()) return <AgentPage agent="social"><TrendingLive topics={topics} onEdit={() => setEditing(true)} /></AgentPage>;
  const on = (x: Viral) => x.tags.some((t) => topics.some((tp) => tp.toLowerCase() === t.toLowerCase())) || topics.some((tp) => x.text.toLowerCase().includes(tp.toLowerCase()));
  const pool = tab === "saved" ? so.viral.filter((x) => so.saved.includes(x.id)) : so.viral.filter((x) => (q ? `${x.text} ${x.author} ${x.tags.join(" ")}`.toLowerCase().includes(q.toLowerCase()) : on(x)));
  const list = pool.filter((x) => (kind === "All" || x.kind === kind.toLowerCase()) && (tab === "saved" || x.days <= days))
    .sort((a, b) => (sort === "ratio" ? ratio(b) - ratio(a) : sort === "reactions" ? b.reactions - a.reactions : a.days - b.days));
  const filtered = kind !== "All" || q || days < 90;
  return (
    <AgentPage agent="social">
      <PageHeader title="Viral posts" sub={`${list.length} post${list.length === 1 ? "" : "s"} · last ${days} days`} />
      {/* Sections are underline tabs; filters are two plain selects. */}
      <div className="tabs" role="tablist" style={{ marginBottom: 16 }}><button role="tab" aria-selected={tab === "feed"} className={tab === "feed" ? "on" : ""} onClick={() => setTab("feed")}>For your topics</button><button role="tab" aria-selected={false} title="Saved posts live in Swipe files" onClick={() => router.push("/swipe?group=social")}>Saved {so.saved.length ? <span className="dim">{so.saved.length}</span> : null}</button></div>
      <div className="vtopics">
        <span className="small dim">Topics</span>
        {topics.map((t) => <button key={t} className={`topicchip ${q.toLowerCase() === t.toLowerCase() ? "on" : ""}`} title="Show only this topic" onClick={() => setQ(q.toLowerCase() === t.toLowerCase() ? "" : t)}>{t}</button>)}
        <button className="btn ghost small" onClick={() => setEditing(true)}>Edit topics</button>
      </div>
      <div className="vbar">
        <input aria-label="Search a keyword or author" className="input" placeholder="Search a keyword or author" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="input" style={{ width: "auto" }} aria-label="Format" value={kind} onChange={(e) => setKind(e.target.value)}>{KINDS.map((k) => <option key={k} value={k}>{k === "All" ? "Any format" : k}</option>)}</select>
        {tab === "feed" && <select className="input" style={{ width: "auto" }} aria-label="Posted in" value={days} onChange={(e) => setDays(Number(e.target.value))}>{WHEN.map(([d, l]) => <option key={d} value={d}>Last {l}</option>)}</select>}
        <select className="input" style={{ width: "auto" }} value={sort} onChange={(e) => setSort(e.target.value as typeof sort)} aria-label="Sort">
          <option value="ratio">Most reactions per follower</option><option value="reactions">Most reactions</option><option value="new">Newest</option>
        </select>
      </div>
      {list.length === 0 ? (tab === "saved" && !filtered
        ? <Empty icon="inbox" title="Nothing saved yet" text="Save posts to come back to them" action={<button className="btn" onClick={() => setTab("feed")}>Browse posts</button>} />
        : <Empty icon="search" title="No posts match" text={days < 90 ? "Try a longer date range" : "Try another keyword"} action={<button className="btn" onClick={() => { setQ(""); setKind("All"); setDays(90); }}>Clear filters</button>} />)
        : <div className="vpgrid">{list.map((x) => <Card key={x.id} x={x} saved={so.saved.includes(x.id)} />)}</div>}
    </AgentPage>
  );
}

/** Pick the topics Viral posts follow: suggestions with where each came from, plus your own. */
function PickTopics({ first, onDone }: { first: boolean; onDone: () => void }) {
  const g = useGtm(); const s = helpers.state();
  const best = g.social.posts.filter((p) => p.stats).sort((a, b) => b.stats!.impressions - a.stats!.impressions).slice(0, 3).map((p) => p.pillar);
  const sugg = suggestTopics(s.context?.offerings ?? [], [...new Set(s.pages.map((p) => p.keyword))].slice(0, 4), g.social.voice.pillars, best);
  const [pick, setPick] = useState<string[]>(g.social.topics?.length ? g.social.topics : sugg.slice(0, 5).map((x) => x.topic)); const [own, setOwn] = useState("");
  const add = () => { const t = own.trim(); if (t && !pick.includes(t)) setPick([...pick, t]); setOwn(""); };
  const extra = pick.filter((t) => !sugg.some((x) => x.topic === t));
  return (
    <div className="pgnarrow">
      <PageHeader title={first ? "Pick your topics" : "Edit topics"} sub={`${pick.length} picked · 3 to 10 works best`} back={first ? undefined : ["/social/viral", "Viral posts"]} />
      <div className="formbox">
        <CheckChips label="Topics" value={pick} onChange={setPick} options={[...sugg, ...extra.map((t) => ({ topic: t, from: "Added by you" }))].map((x) => ({ value: x.topic, label: x.topic, hint: x.from }))} />
        <div className="row" style={{ gap: 8 }}>
          <input aria-label="Add a topic or keyword" className="input grow" placeholder="Add a topic or keyword" value={own} onChange={(e) => setOwn(e.target.value)} onKeyDown={(e) => e.key === "Enter" && add()} />
          <button className="btn" disabled={!own.trim()} onClick={add}>Add topic</button>
        </div>
      </div>
      <div className="row" style={{ justifyContent: "flex-end", gap: 8, marginTop: 16 }}>
        {!first && <button className="btn ghost" onClick={onDone}>Cancel</button>}
        <button className="btn primary" disabled={!pick.length} onClick={() => { if (isLive()) { gtm.setTopics(pick); onDone(); return; } void withCredits("social.viral_search", () => { gtm.setTopics(pick); onDone(); }, { units: pick.length }); }}>{first ? `Show posts for ${pick.length} topics` : "Save topics"}</button>
      </div>
    </div>
  );
}

/** One Save: keeps the post here (the Saved tab) and in Swipe files › Post hooks, together. */
function SaveBoth({ x, saved }: { x: Viral; saved: boolean }) {
  const s = useSwipe(); const inSwipe = s.items.find((i) => i.url === x.url);
  if (saved && inSwipe) return <Link className="btn small ghost" href={`/swipe?folder=${inSwipe.folder}`} title="Saved here and in Swipe files"><Icon name="bookmark" size={12} />Saved</Link>;
  return <button className="btn small ghost" title="Save here and to Swipe files › Post hooks" onClick={() => {
    if (!saved) gtm.save(x.id);
    if (!inSwipe) { try { const r = swipe.save({ url: x.url, title: x.text.split("\n")[0]!.slice(0, 120), text: x.text, type: "post", folder: "Post hooks", tags: x.tags, source: "app" }); act.notify(`Saved to ${r.folder.name}`, `/swipe?folder=${r.folder.id}`); } catch { /* still saved here */ } }
  }}><Icon name="bookmark" size={12} />Save</button>;
}

function Card({ x, saved }: { x: Viral; saved: boolean }) {
  const [more, setMore] = useState(false); const [done, setDone] = useState(false);
  const short = x.text.length > 220 && !more;
  return (
    <div className="vcard">
      <div className="row" style={{ gap: 8 }}><span className="liav">{x.author[0]}</span><div className="grow" style={{ minWidth: 0 }}><a className="small vauthor" href={x.url} target="_blank" rel="noopener noreferrer" title="Open the post on LinkedIn"><b>{x.author}</b><Icon name="out" size={11} /></a><div className="tiny dim">{x.role} · {(x.followers / 1000).toFixed(x.followers < 10000 ? 1 : 0)}k followers · {x.ago}</div></div><span className="tag mute">{x.kind === "carousel" ? "Carousel" : x.kind[0]!.toUpperCase() + x.kind.slice(1)}</span></div>
      <div className="small" style={{ whiteSpace: "pre-wrap" }}>{short ? x.text.slice(0, 220) : x.text}{short && <button className="linkbtn" onClick={() => setMore(true)}>…more</button>}</div>
      <div className="vwhy small"><span className="ai">✦</span>{x.why}</div>
      <div className="row tiny dim" style={{ gap: 12, flexWrap: "wrap" }}>
        <span>{x.reactions.toLocaleString("en-US")} reactions</span><span>{x.comments} comments</span>
        <span className="good" title="Reactions per 1,000 followers: how far past their own audience it went">{ratio(x)} per 1k followers</span>
        <span className="grow" />{x.tags.map((t) => <span key={t} className="tag mute">{t}</span>)}
      </div>
      <div className="row" style={{ gap: 8, marginTop: 4 }}>
        <span className="grow" /><SaveBoth x={x} saved={saved} />
        <button className="btn small" disabled={done} title="Your Claude writes your version; it lands in Drafts" onClick={() => { gtm.fromViral(x.id); setDone(true); }}>{done ? "In Drafts" : "Remix it"}</button>
      </div>
    </div>
  );
}
