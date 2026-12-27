"use client";
// Engage: three tabs.
// Comment today: the 10 LinkedIn posts on your topics most worth a comment, picked and drafted by your AI.
// Replies: comments on your own posts, each with a reply your Claude suggests; what you do is saved.
// Profiles to watch: 10–20 people you pick. We check each for new posts (daily or every 2 days) and your Claude
// drafts a comment. You comment on LinkedIn yourself: "Copy and open" copies the draft and opens that exact post.
// We never post comments (LinkedIn bans tools that do).
import { Suspense, useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { everyVisible } from "@/lib/poll";
import { useRouter, useSearchParams } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { Empty, List, PageHeader, Row, Section } from "@/components/ui";
import { gtm, useGtm } from "@/lib/gtm";
import { COMMENTS, SUGGESTED_PROFILES } from "@/lib/demo-lazy";
import { watchPosts, type Watched } from "@/lib/gtm-kit";

export default function Engage() { return <AgentPage agent="social"><Suspense><Tabs /></Suspense></AgentPage>; }

function Tabs() {
  const g = useGtm(); const router = useRouter(); const sp = useSearchParams();
  const tab = sp.get("tab") === "watch" ? "watch" : sp.get("tab") === "people" ? "people" : sp.get("tab") === "today" ? "today" : "replies";
  const w = g.social.watch ?? { profiles: [], seen: {}, drafts: {}, every: "daily" };
  const replies = COMMENTS.filter((c) => !g.social.replies?.[c.id]?.state).length;
  const fresh = w.profiles.flatMap(watchPosts).filter((x) => !w.seen[x.id]).length;
  const go = (t: string) => router.replace(t === "replies" ? "/social/engage" : `/social/engage?tab=${t === "watch" && !w.profiles.length ? "people" : t}`);
  return (
    <>
      <PageHeader title="Engage" sub={tab === "replies" ? `${replies} to reply` : tab === "today" ? "Posts on your topics worth a comment, with a draft for each" : `${w.profiles.length} of 10–20 watched`}
        actions={<div className="chips"><button className={tab === "replies" ? "on" : ""} onClick={() => go("replies")}>Replies {replies || ""}</button><button className={tab === "today" ? "on" : ""} onClick={() => go("today")}>Comment today</button><button className={tab === "watch" || tab === "people" ? "on" : ""} onClick={() => go("watch")}>Profiles to watch {fresh || ""}</button></div>} />
      {tab === "replies" ? <Replies /> : tab === "today" ? <Today /> : tab === "people" || w.profiles.length === 0 ? <People first={w.profiles.length === 0} /> : <Feed />}
    </>
  );
}

function Replies() {
  const g = useGtm(); const r = g.social.replies ?? {};
  const left = COMMENTS.filter((c) => !r[c.id]?.state); const done = COMMENTS.filter((c) => r[c.id]?.state);
  return (
    <>
      {left.length === 0 ? <Empty icon="check2" title="All replied" text="New comments on your posts show up here" />
        : <div className="lst">{left.map((c) => {
          const text = r[c.id]?.text ?? c.reply;
          return (
            <div key={c.id} className="cmt">
              <div className="row" style={{ gap: 12 }}><span className="liav" style={{ width: 32, height: 32 }}>{c.who[0]}</span><div className="grow" style={{ minWidth: 0 }}><b className="small">{c.who}</b><div className="tiny dim">{c.role} · on &ldquo;{c.post}&rdquo;</div></div></div>
              <div className="small">{c.text}</div>
              <textarea aria-label="Suggested by your Claude" className="input" rows={2} title="Suggested by your Claude · edit, then paste it on LinkedIn" value={text} onChange={(e) => gtm.editReply(c.id, e.target.value)} />
              <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn ghost small" onClick={() => gtm.reply(c.id, "skipped", text)}>Skip</button><button className="btn small" disabled={!text.trim()} title="Copies your reply and opens the comment on LinkedIn; paste it there" onClick={async () => { try { await navigator.clipboard.writeText(text); } catch {} window.open(`https://www.linkedin.com/feed/?commentUrn=${c.id}`, "_blank", "noopener"); gtm.reply(c.id, "replied", text); }}>Copy and open on LinkedIn</button></div>
            </div>);
        })}</div>}
      {done.length > 0 && <Section title={<>Done <span className="dim" style={{ fontWeight: 400 }}>{done.length}</span></>}>
        <List>{done.map((c) => <Row key={c.id} muted icon={<span className="liav" style={{ width: 28, height: 28 }}>{c.who[0]}</span>} title={c.who} meta={r[c.id]?.state === "replied" ? `Replied: ${r[c.id]?.text ?? c.reply}` : "Skipped"} right={<button className="btn ghost small" onClick={() => gtm.undoReply(c.id)}>Undo</button>} />)}</List>
      </Section>}
    </>
  );
}

/** New posts from the people you watch, each with a comment your Claude drafted. */
function Feed() {
  const g = useGtm(); const w = g.social.watch; const router = useRouter();
  const [copied, setCopied] = useState("");
  const posts = w.profiles.flatMap((p) => watchPosts(p).map((x) => ({ ...x, who: p })));
  const left = posts.filter((x) => !w.seen[x.id]); const done = posts.filter((x) => w.seen[x.id]);
  const open = async (x: (typeof posts)[number], text: string) => {
    try { await navigator.clipboard.writeText(text); setCopied(x.id); } catch { setCopied(""); }
    window.open(x.url, "_blank", "noopener"); gtm.markWatched(x.id, "commented");
  };
  return (
    <>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 16, gap: 12, flexWrap: "wrap" }}>
        <span className="small dim">Last checked {w.checkedAt ?? "today"}</span>
        <button className="btn small" onClick={() => router.replace("/social/engage?tab=people")}>Manage people ({w.profiles.length})</button>
      </div>
      {left.length === 0 ? <Empty icon="check2" title="You're up to date" text={`We check ${w.every === "daily" ? "every day" : "every 2 days"} for new posts`} action={<button className="btn" onClick={() => router.replace("/social/engage?tab=people")}>Add people</button>} />
        : <div className="lst">{left.map((x) => {
          const text = w.drafts[x.id] ?? x.draft;
          return (
            <div key={x.id} className="cmt">
              <div className="row" style={{ gap: 12 }}><span className="liav" style={{ width: 32, height: 32 }}>{x.who.name[0]}</span><div className="grow" style={{ minWidth: 0 }}><b className="small">{x.who.name}</b><div className="tiny dim">{x.who.role} · {x.ago} ago</div></div></div>
              <div className="small wquote">{x.text}</div>
              <textarea aria-label="Drafted by your Claude" className="input" rows={2} title="Drafted by your Claude · edit, then paste it on LinkedIn" value={text} onChange={(e) => gtm.editDraft(x.id, e.target.value)} />
              <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
                <button className="btn ghost small" onClick={() => gtm.markWatched(x.id, "skipped")}>Skip</button>
                <button className="btn small" title="Copies your comment and opens the post on LinkedIn; paste it there" onClick={() => open(x, text)}>Copy and open on LinkedIn</button>
              </div>
            </div>);
        })}</div>}
      {copied && <div className="tiny dim" style={{ marginTop: 8 }}>Comment copied. Paste it on LinkedIn.</div>}
      {done.length > 0 && <Section title={<>Done <span className="dim" style={{ fontWeight: 400 }}>{done.length}</span></>}>
        <List>{done.map((x) => <Row key={x.id} muted icon={<span className="liav" style={{ width: 28, height: 28 }}>{x.who.name[0]}</span>} title={x.who.name} meta={`${w.seen[x.id] === "commented" ? "Opened to comment" : "Skipped"} · ${x.text.slice(0, 70)}…`} right={<button className="btn ghost small" onClick={() => gtm.undoWatched(x.id)}>Undo</button>} />)}</List>
      </Section>}
    </>
  );
}

/** Pick 10–20 people to watch: add by profile link or name, or from suggestions. */
function People({ first }: { first: boolean }) {
  const g = useGtm(); const w = g.social.watch; const router = useRouter(); const [q, setQ] = useState(""); const [err, setErr] = useState("");
  const left = SUGGESTED_PROFILES.filter((s) => !w.profiles.some((p) => p.url === s.url));
  const full = w.profiles.length >= 20;
  // Stay on this screen while picking the first few (the feed would otherwise take over after the first add).
  const stay = () => { if (first) router.replace("/social/engage?tab=people"); };
  const add = () => {
    const t = q.trim(); if (!t) return;
    const isUrl = /linkedin\.com\/in\/[\w-]+/i.test(t);
    if (/^https?:|linkedin\.com/i.test(t) && !isUrl) { setErr("Use a profile link like linkedin.com/in/name"); return; }
    const slug = isUrl ? t.match(/in\/([\w-]+)/i)![1]! : t.toLowerCase().replace(/[^a-z0-9]+/g, "-");
    const name = isUrl ? slug.split("-").map((x) => x[0]!.toUpperCase() + x.slice(1)).join(" ") : t;
    const p: Watched = { id: `u-${slug}`, name, role: "Added by you", url: `https://www.linkedin.com/in/${slug}` };
    if (w.profiles.some((x) => x.url === p.url)) { setErr("Already watched"); return; }
    gtm.watchProfile(p); setQ(""); setErr("");
  };
  return (
    <>
      <Section title={first ? "Pick 10–20 people to watch" : <>Watching <span className="dim" style={{ fontWeight: 400 }}>{w.profiles.length} of 20</span></>}
        action={<div className="chips" title="How often we check for new posts"><button className={w.every === "daily" ? "on" : ""} onClick={() => gtm.watchEvery("daily")}>Daily</button><button className={w.every === "2days" ? "on" : ""} onClick={() => gtm.watchEvery("2days")}>Every 2 days</button></div>}>
        <div className="formbox">
          <div className="row" style={{ gap: 8 }}>
            <input aria-label="Paste a LinkedIn profile link or type a name" className="input grow" placeholder="Paste a LinkedIn profile link or type a name" value={q} disabled={full} onChange={(e) => { setQ(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && add()} />
            <button className="btn" disabled={!q.trim() || full} onClick={add}>Watch</button>
          </div>
          {err ? <span className="tiny" style={{ color: "var(--bad)" }}>{err}</span> : full && <span className="tiny dim">20 is the most · remove someone to add another</span>}
        </div>
        {w.profiles.length > 0 && <List>{w.profiles.map((p) => <Row key={p.id} icon={<span className="liav" style={{ width: 28, height: 28 }}>{p.name[0]}</span>} title={p.name} meta={p.role} right={<><a className="btn ghost small" href={p.url} target="_blank" rel="noreferrer">Profile</a><button className="btn ghost small" onClick={() => gtm.unwatch(p.id)}>Remove</button></>} />)}</List>}
      </Section>
      {left.length > 0 && <Section title="Suggested" action={<span className="row" style={{ gap: 8 }}><span className="small dim">Active in your topics</span><button className="btn small" disabled={full} onClick={() => { left.slice(0, Math.max(0, 20 - w.profiles.length)).forEach((p) => gtm.watchProfile(p)); stay(); }}>Watch these {Math.min(left.length, 20 - w.profiles.length)}</button></span>}>
        <List>{left.map((p) => <Row key={p.id} icon={<span className="liav" style={{ width: 28, height: 28 }}>{p.name[0]}</span>} title={p.name} meta={p.role} right={<button className="btn small" disabled={full} onClick={() => { gtm.watchProfile(p); stay(); }}>Watch</button>} />)}</List>
      </Section>}
      {w.profiles.length > 0 && <div className="row" style={{ justifyContent: "flex-end", marginTop: 16 }}><button className="btn primary" onClick={() => router.replace("/social/engage?tab=watch")}>See new posts</button></div>}
    </>
  );
}

// ---- Comment today ----------------------------------------------------------------------------------------
type Pick = { post: number; score?: number; tier?: number; why?: string; comment: string };
type Picks = { done?: Record<string, "commented" | "skipped">; state: "writing" | "ready" | "failed"; picks: Pick[]; dropped: number; droppedWhy?: string; unmet: string[]; posts: { n: number; id: string; author: string; role: string | null; url: string | null; text: string; postedAt: string | null; likes: number; comments: number; topic: string }[]; error?: string | null; madeAt: string };
const TIER: Record<number, string> = { 1: "Worth a real reply", 2: "Add one sharp point", 3: "Quick reaction" };
const ago = (at: string | null) => { if (!at) return ""; const h = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 36e5)); return h < 1 ? "just now" : h < 48 ? `${h}h ago` : `${Math.round(h / 24)}d ago`; };

function Today() {
  const [d, setD] = useState<Picks | null | undefined>(undefined); const [err, setErr] = useState(""); const [text, setText] = useState<Record<number, string>>({}); const [done, setDone] = useState<Record<number, "commented" | "skipped">>({});
  const load = useCallback(() => fetch("/api/social/comments", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { setD(j?.picks ?? null); const p: Picks | null = j?.picks ?? null; if (p?.done) setDone(Object.fromEntries(p.posts.filter((x) => p.done![x.id]).map((x) => [x.n, p.done![x.id]]))); }).catch(() => setD(null)), []);
  const record = (p: Pick, action: "commented" | "skipped") => {
    setDone((y) => ({ ...y, [p.post]: action }));
    const id = d?.posts.find((x) => x.n === p.post)?.id;
    if (id) void fetch("/api/social/comments", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ post: id, action }) }).catch(() => {});
  };
  useEffect(() => { void load(); }, [load]);
  useEffect(() => (d?.state === "writing" ? everyVisible(() => void load(), 4000) : undefined), [d?.state, load]);
  const make = async () => {
    setErr(""); const r = await fetch("/api/social/comments", { method: "POST" }).catch(() => null); const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? "Couldn't start. Try again."); else { setD(j.picks); setDone({}); setText({}); }
  };
  const open = async (p: Pick, url: string | null, c: string) => { try { await navigator.clipboard.writeText(c); } catch { /* copy refused: the text is still on screen */ } if (url) window.open(url, "_blank", "noopener"); record(p, "commented"); };
  if (d === undefined) return <div className="small dim">Loading…</div>;
  const left = (d?.picks ?? []).filter((p) => !done[p.post]);
  return (
    <>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 16, gap: 12, flexWrap: "wrap" }}>
        <span className="small dim">{d?.state === "ready" ? `Picked ${ago(d.madeAt)} from ${d.posts.length} LinkedIn posts${d.dropped ? ` · ${d.dropped} not worth it${d.droppedWhy ? ` (${d.droppedWhy})` : ""}` : ""}` : "From the LinkedIn posts read on Viral posts"}</span>
        {d?.state !== "writing" && <button className={`btn small ${d ? "" : "primary"}`} onClick={make} title="Your AI scores each post on who wrote it, what they're asking, whether you can add something, reach and age, then drafts a comment. No data cost.">{d ? "Pick again" : "Pick today's posts"}</button>}
      </div>
      {err && <div className="nudge small" role="alert" style={{ marginBottom: 12 }}>{err} {/Viral posts/.test(err) && <Link className="lnk" href="/social/viral">Open Viral posts</Link>}</div>}
      {d?.state === "writing" ? <div className="row small"><span className="spin" />Your AI is reading {d.posts.length} posts</div>
        : d?.state === "failed" ? <div className="small" role="alert" style={{ color: "var(--bad)" }}>{d.error || "Couldn't pick them"}</div>
        : !d ? <Empty icon="chat" title="Comment where your buyers are" text="Your AI picks up to 10 posts on your topics worth a comment today and drafts each one. You post the comment yourself." action={<button className="btn primary" onClick={make}>Pick today's posts</button>} />
        : !d.picks.length ? <Empty icon="chat" title="Nothing worth a comment" text={d.droppedWhy || "None of these posts gave you something to add. Read new posts on Viral posts, then pick again."} />
        : !left.length ? <Empty icon="check2" title="Done for today" text="Posts you commented on or skipped won't come back. Tomorrow's picks come from new posts." />
        : <div className="lst">{left.map((p) => {
          const x = d.posts.find((y) => y.n === p.post)!; const c = text[p.post] ?? p.comment;
          return (
            <div key={p.post} className="cmt">
              <div className="row" style={{ gap: 12 }}><span className="liav" style={{ width: 32, height: 32 }}>{x.author[0]}</span>
                <div className="grow" style={{ minWidth: 0 }}><b className="small">{x.author}</b><div className="tiny dim">{[x.role, ago(x.postedAt), `${x.likes} reactions · ${x.comments} comments`].filter(Boolean).join(" · ")}</div></div>
                {p.tier ? <span className={`tag ${p.tier === 1 ? "good" : "mute"}`}>{TIER[p.tier] ?? `Tier ${p.tier}`}</span> : null}
              </div>
              <div className="small wquote">{x.text.length > 320 ? `${x.text.slice(0, 320)}…` : x.text}</div>
              {p.why && <div className="tiny dim">Why: {p.why}</div>}
              <textarea aria-label="Drafted by your AI" className="input" rows={p.tier === 1 ? 3 : 2} value={c} onChange={(e) => setText((t) => ({ ...t, [p.post]: e.target.value }))} />
              <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
                <button className="btn ghost small" title="Won't show this post again" onClick={() => record(p, "skipped")}>Skip</button>
                <button className="btn small" title="Copies your comment and opens the post on LinkedIn; paste it there" onClick={() => open(p, x.url, c)}>Copy and open on LinkedIn</button>
              </div>
            </div>);
        })}</div>}
    </>
  );
}
