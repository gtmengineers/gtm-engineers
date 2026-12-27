"use client";
// Viral posts, live. Two feeds for the same topics: On X (last 2 days, fresher) and LinkedIn (last
// week). Each post says how far it went; "Write my version" hands its words to your AI with the right skill. Reading is
// paid per topic and runs when you press Read now, or each morning once you switch it on in Schedules.
import Link from "next/link";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Empty, PageHeader, Skel } from "@/components/ui";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { CreditTag } from "@/components/credits";
import { gtm } from "@/lib/gtm";
import { everyVisible } from "@/lib/poll";

type T = { network: "linkedin" | "x"; id: string; topic: string; author: string; handle: string | null; role: string | null; followers: number | null; text: string; url: string | null; picture: string | null; postedAt: string | null; likes: number; comments: number; shares: number; saves: number | null; kind: string };
type Feed = { readAt: string | null; posts: T[] };

const short = (v: number) => (v >= 1e6 ? `${Math.round(v / 1e5) / 10}M` : v >= 1e4 ? `${Math.round(v / 1e3)}K` : v >= 1e3 ? `${Math.round(v / 100) / 10}K` : String(v));
const age = (at: string | null) => { if (!at) return ""; const h = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 36e5)); return h < 1 ? "just now" : h < 48 ? `${h}h ago` : `${Math.round(h / 24)}d ago`; };
const eng = (p: T) => p.likes + p.comments + p.shares + (p.saves ?? 0);
/** How far past their own audience it went: engagement per 1,000 followers, else raw engagement. */
const score = (p: T) => (p.followers ? (eng(p) / Math.max(p.followers, 500)) * 1000 : eng(p) / 5);

export function TrendingLive({ topics, onEdit }: { topics: string[]; onEdit: () => void }) {
  const [d, setD] = useState<Feed | null>(null); const [err, setErr] = useState("");
  const [net, setNet] = useState<"x" | "linkedin">("x"); const [topic, setTopic] = useState(""); const [sort, setSort] = useState<"far" | "new">("far");
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => fetch("/api/social/trending", { cache: "no-store" }).then((r) => r.ok ? r.json() : Promise.reject()).then(setD).catch(() => setErr("Couldn't load posts. Try again in a moment.")), []);
  useEffect(() => { void load(); }, [load]);
  const read = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/social/trending", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ topics }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? "Couldn't read posts. Try again."); else { setD(j); setTick((n) => n + 1); }
    setBusy(false);
  };
  const [tick, setTick] = useState(0);
  const list = useMemo(() => (d?.posts ?? []).filter((p) => p.network === net && (!topic || p.topic.toLowerCase() === topic.toLowerCase()))
    .sort((a, b) => (sort === "new" ? Date.parse(b.postedAt ?? "0") - Date.parse(a.postedAt ?? "0") : score(b) - score(a))), [d, net, topic, sort]);
  const count = (n: "x" | "linkedin") => (d?.posts ?? []).filter((p) => p.network === n).length;
  return (
    <>
      <PageHeader title="Viral posts" sub={d?.readAt ? `Read ${age(d.readAt)} · ${topics.length} topic${topics.length === 1 ? "" : "s"}` : `${topics.length} topic${topics.length === 1 ? "" : "s"}`}
        actions={<button className="btn primary" disabled={busy} onClick={read}>{busy ? <><span className="spin" />Reading…</> : <><Icon name="refresh" size={13} />Read now</>}<CreditTag action="social.viral_search" units={topics.length} /></button>} />
      <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>
        <button role="tab" aria-selected={net === "x"} className={net === "x" ? "on" : ""} onClick={() => setNet("x")} title="Last 2 days. Ideas show up here first"><ToolLogo name="x" size={13} /> On X <span className="dim">{count("x") || ""}</span></button>
        <button role="tab" aria-selected={net === "linkedin"} className={net === "linkedin" ? "on" : ""} onClick={() => setNet("linkedin")} title="Last 7 days"><ToolLogo name="linkedin" size={13} /> On LinkedIn <span className="dim">{count("linkedin") || ""}</span></button>
      </div>
      <div className="vtopics">
        <span className="small dim">Topics</span>
        {topics.map((t) => <button key={t} className={`topicchip ${topic.toLowerCase() === t.toLowerCase() ? "on" : ""}`} onClick={() => setTopic(topic.toLowerCase() === t.toLowerCase() ? "" : t)}>{t}</button>)}
        <button className="btn ghost small" onClick={onEdit}>Edit topics</button>
        <span className="grow" />
        <select className="input" style={{ width: "auto" }} aria-label="Sort" value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}><option value="far">Went furthest</option><option value="new">Newest</option></select>
      </div>
      {err && <div className="nudge small" role="alert" style={{ marginBottom: 12 }}>{err}</div>}
      {!!d?.posts.length && <TalkingPoints topic={topic || topics.find((t) => d.posts.some((p) => p.topic.toLowerCase() === t.toLowerCase())) || topics[0] || ""} tick={tick} feed={d.posts} />}
      {!d ? <div className="vpgrid">{[0, 1, 2].map((i) => <div key={i} className="vcard"><Skel w="50%" /><Skel w="90%" /><Skel w="70%" /></div>)}</div>
        : !d.posts.length ? <Empty icon="search" title="No posts read yet" text={`Read what's trending on X and LinkedIn for your ${topics.length} topics.`} action={<button className="btn primary" disabled={busy} onClick={read}>Read now<CreditTag action="social.viral_search" units={topics.length} /></button>} />
        : !list.length ? <Empty icon="search" title={net === "x" ? "Nothing on X yet" : "Nothing on LinkedIn yet"} text={topic ? "Try another topic" : "Read again later"} />
        : <div className="vpgrid">{list.map((p) => <Card key={`${p.network}:${p.id}`} p={p} />)}</div>}
      <div className="row tiny dim" style={{ marginTop: 12, gap: 6 }}>
        <span>Read each morning?</span><Link className="lnk" href="/activity#schedules">Switch it on in Schedules</Link>
      </div>
    </>
  );
}

function Card({ p }: { p: T }) {
  const [more, setMore] = useState(false); const [done, setDone] = useState(false);
  const long = p.text.length > 260 && !more;
  return (
    <div className="vcard">
      <div className="row" style={{ gap: 8 }}>
        <span className="liav">{(p.author || "?")[0]}</span>
        <div className="grow" style={{ minWidth: 0 }}>
          <a className="small vauthor" href={p.url ?? "#"} target="_blank" rel="noopener noreferrer" title={`Open on ${p.network === "x" ? "X" : "LinkedIn"}`}><b>{p.author}</b><Icon name="out" size={11} /></a>
          <div className="tiny dim">{[p.handle && p.network === "x" ? `@${p.handle}` : p.role, p.followers ? `${short(p.followers)} followers` : null, age(p.postedAt)].filter(Boolean).join(" · ")}</div>
        </div>
        <ToolLogo name={p.network} size={16} />
      </div>
      <div className="small" style={{ whiteSpace: "pre-wrap" }}>{long ? p.text.slice(0, 260) : p.text}{long && <button className="linkbtn" onClick={() => setMore(true)}>…more</button>}</div>
      <div className="row tiny dim" style={{ gap: 12, flexWrap: "wrap" }}>
        <span>{short(p.likes)} {p.network === "x" ? "likes" : "reactions"}</span><span>{short(p.comments)} {p.network === "x" ? "replies" : "comments"}</span>
        {p.saves ? <span>{short(p.saves)} saves</span> : null}
        {p.followers ? <span className="good" title="Engagement per 1,000 followers: how far past their own audience it went">{Math.round(score(p))} per 1k followers</span> : null}
        <span className="grow" /><span className="tag mute">{p.topic}</span>
      </div>
      <div className="row" style={{ gap: 8, marginTop: 4 }}>
        <span className="grow" />
        <button className="btn small" disabled={done} title={p.network === "x" ? "Your AI writes your own LinkedIn post on it: credits the author, adds your angle, never copies" : "Your AI writes your version; it lands in Drafts"}
          onClick={() => { gtm.fromTrend(p); setDone(true); }}>{done ? "In Drafts" : "Write my LinkedIn post"}</button>
      </div>
    </div>
  );
}

// ---- talking points. Your AI reads the posts that went furthest for the topic and says what to post next.
type Point = { idea: string; opening?: string; format?: string; beats?: string[]; saying?: string; evidence?: string; where?: string; posts?: number[] };
type TP = { topic: string; state: "writing" | "ready" | "failed"; points: Point[]; skip: { idea: string; why: string }[]; posts: { n: number; network: "x" | "linkedin"; author: string; url: string | null; text: string }[]; error?: string | null; madeAt: string };
const WHERE: Record<string, string> = { "x-only": "On X, not yet on LinkedIn", both: "On X and LinkedIn", "linkedin-only": "LinkedIn only" };

function TalkingPoints({ topic, tick, feed }: { topic: string; tick: number; feed: T[] }) {
  const [all, setAll] = useState<TP[] | null>(null); const [err, setErr] = useState(""); const [all3, setAll3] = useState(false); const [sent, setSent] = useState<Record<number, boolean>>({});
  const load = useCallback(() => fetch("/api/social/trending/points", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j && setAll(j.topics)).catch(() => {}), []);
  useEffect(() => { void load(); }, [load, tick]);
  const t = all?.find((x) => x.topic.toLowerCase() === topic.toLowerCase());
  const writing = all?.some((x) => x.state === "writing") ?? false;
  useEffect(() => (writing ? everyVisible(() => void load(), 4000) : undefined), [writing, load]);
  useEffect(() => { setAll3(false); setSent({}); }, [topic]);
  const n = feed.filter((p) => p.topic.toLowerCase() === topic.toLowerCase()).length;
  const make = async () => {
    setErr("");
    const r = await fetch("/api/social/trending/points", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ topic }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? "Couldn't start. Try again."); else setAll(j.topics);
  };
  const pts = t?.state === "ready" ? t.points : [];
  const shown = all3 ? pts : pts.slice(0, 3);
  return (
    <section className="vcard tpoints" style={{ marginBottom: 16 }}>
      <div className="row" style={{ gap: 8 }}>
        <b>Posts to write next · {topic}</b>
        <span className="tiny dim">{t?.state === "ready" ? `From ${t.posts.length} posts, ${age(t.madeAt)}` : `${Math.min(n, 50)} posts to read`}</span>
        <span className="grow" />
        {t?.state !== "writing" && <button className={`btn small ${t?.state === "ready" ? "ghost" : ""}`} onClick={make} title="Your AI reads the posts that went furthest (up to 30 from X, 20 from LinkedIn) and groups them into ideas. No data cost.">{t?.state === "ready" ? "Again" : "Get talking points"}</button>}
      </div>
      {t?.state === "writing" ? <div className="row small"><span className="spin" />Your AI is reading {t.posts.length} posts</div>
        : t?.state === "failed" ? <div className="tiny" role="alert" style={{ color: "var(--bad)" }}>{t.error || "Couldn't write them"}</div>
        : !t ? <div className="small dim">Your AI reads the latest posts and tells you what's being said, what's on X but not yet on LinkedIn, and your angle.</div> : null}
      {err && <div className="tiny" role="alert" style={{ color: "var(--bad)" }}>{err}</div>}
      {shown.map((p, i) => {
        const from = (p.posts ?? []).map((k) => t!.posts.find((x) => x.n === k)).filter(Boolean) as TP["posts"];
        return (
          <div key={i} className="tpoint">
            <div className="tpost small">{p.opening || p.idea}<span className="dim"> …see more</span></div>
            <div className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}>
              {p.format && <span className="tag mute" title={p.beats?.length ? p.beats.join(" → ") : undefined}>{p.format}</span>}
              {p.where && <span className={`tag ${p.where === "x-only" ? "good" : "mute"}`} title={p.where === "x-only" ? "Post it first: it hasn't reached LinkedIn yet" : undefined}>{WHERE[p.where] ?? p.where}</span>}
              {p.saying && <span className="dim">{p.saying}</span>}
            </div>
            <div className="row tiny dim" style={{ gap: 8, flexWrap: "wrap" }}>
              {p.evidence && <span>{p.evidence}</span>}
              {from.slice(0, 4).map((x) => <a key={x.n} className="lnk" href={x.url ?? "#"} target="_blank" rel="noopener noreferrer" title={x.text}>{x.author}</a>)}
              <span className="grow" />
              <button className="btn small" disabled={sent[i]} onClick={() => { gtm.fromPoint({ topic, idea: p.idea, opening: p.opening, format: p.format, beats: p.beats, saying: p.saying, where: p.where, posts: from }); setSent((s) => ({ ...s, [i]: true })); }}>{sent[i] ? "In Drafts" : "Write the full post"}</button>
            </div>
          </div>
        );
      })}
      {pts.length > 3 && <button className="linkbtn small" onClick={() => setAll3(!all3)}>{all3 ? "Show fewer" : `Show all ${pts.length}`}</button>}
      {all3 && !!t?.skip.length && <div className="tiny dim">Skip: {t.skip.map((x) => `${x.idea} (${x.why})`).join(" · ")}</div>}
    </section>
  );
}
