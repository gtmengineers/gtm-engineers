"use client";
import { msg, t, tn, tx } from "@/lib/i18n";
// LinkedIn's trending posts and comments on the company's own data, in the new look. Same server routes as
// the old screens: /api/social/trending (a paid read per topic, run when the person presses Read now), its talking
// points (the company's AI, no data cost), and /api/social/comments ("Comment today": the AI picks posts worth a comment
// and drafts each; the person posts it themselves, we never post comments).
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { RiExternalLinkLine, RiLoader4Line, RiRefreshLine } from "@remixicon/react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { useCredits } from "@/lib/credits-store";
import { everyVisible } from "@/lib/poll";
import { gtm, useGtm } from "@/lib/gtm";
import { Group, PanelTitle, Primary, Tabs } from "../_shared/panels";
import { Line, Warn } from "../_shared/cards";
import { centsPrice } from "@/lib/job-price";

type T = { network: "linkedin" | "x"; id: string; topic: string; author: string; handle: string | null; role: string | null; followers: number | null; text: string; url: string | null; postedAt: string | null; likes: number; comments: number; shares: number; saves?: number | null };
type Feed = { readAt: string | null; posts: T[] };
const short = (v: number) => (v >= 1e6 ? `${Math.round(v / 1e5) / 10}M` : v >= 1e4 ? `${Math.round(v / 1e3)}K` : v >= 1e3 ? `${Math.round(v / 100) / 10}K` : String(v));
const age = (at: string | null) => { if (!at) return ""; const h = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 36e5)); return h < 1 ? t("just now") : h < 48 ? t("{hours}h ago", { hours: h }) : t("{days}d ago", { days: Math.round(h / 24) }); };
const eng = (p: T) => p.likes + p.comments + p.shares + (p.saves ?? 0);
const score = (p: T) => (p.followers ? (eng(p) / Math.max(p.followers, 500)) * 1000 : eng(p) / 5);
const card = "flex flex-col gap-2 rounded-2xl bg-background-primary-default p-3 ring-1 ring-separator-border";
const input = "w-full rounded-xl bg-background-primary-default px-3 py-2 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const Initial = ({ name }: { name: string }) => <span aria-hidden className="flex size-8 shrink-0 items-center justify-center rounded-full bg-[#dbe7f3] text-body-2-medium text-[#0a66c2]">{(name || "?").slice(0, 1).toUpperCase()}</span>;

/** The topics trending follows: the ones picked, else the voice's topics. Edited in place. */
function Topics({ topics, on, onPick }: { topics: string[]; on: string; onPick: (localT: string) => void }) {
  const [edit, setEdit] = useState(!topics.length); const [add, setAdd] = useState("");
  const chip = "flex min-h-9 cursor-pointer items-center gap-1 rounded-full px-3 text-body-2-regular max-lg:min-h-11";
  return (
    <div className="flex flex-wrap items-center gap-1.5 px-1">
      {topics.map((localT) => edit
        ? <button key={localT} type="button" title={t("Remove")} onClick={() => gtm.setTopics(topics.filter((x) => x !== localT))} className={cx(chip, "bg-background-secondary-default text-text-primary")}>{localT}<span className="text-text-tertiary">✕</span></button>
        : <button key={localT} type="button" aria-pressed={on === localT} onClick={() => onPick(on === localT ? "" : localT)} className={cx(chip, on === localT ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-default")}>{localT}</button>)}
      {edit && <input aria-label={t("Add a topic")} placeholder={t("Add a topic, then Enter")} value={add} onChange={(e) => setAdd(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && add.trim()) { gtm.setTopics([...topics, add.trim()].slice(0, 10)); setAdd(""); } }} className="h-9 w-52 rounded-full bg-background-primary-default px-3 text-body-2-regular outline-none ring-1 ring-border-button-default" />}
      <button type="button" onClick={() => setEdit(!edit)} className="min-h-9 cursor-pointer rounded-full px-2 text-body-2-medium text-accent-600 hover:underline">{edit ? t("Save topics") : t("Edit topics")}</button>
    </div>
  );
}

/** Trending on X and LinkedIn for your topics, talking points from them, and Write my LinkedIn post on any of them. */
export function LiveTrending() {
  const g = useGtm(); const { openArtifact } = useFrame(); const me = useCredits();
  const topics = (g.social.topics ?? []).length ? g.social.topics : g.social.voice.pillars ?? [];
  const [d, setD] = useState<Feed | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false); const [tick, setTick] = useState(0);
  const [net, setNet] = useState<"x" | "linkedin">("x"); const [topic, setTopic] = useState("");
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => { setFailed(false); return fetch("/api/social/trending", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then(setD).catch(() => setFailed(true)); }, []);
  useEffect(() => { void load(); }, [load]);
  const each = me?.numbers ? me.prices?.["social.viral_search"] : undefined;
  const read = async () => {
    setBusy(true); setErr("");
    const r = await fetch("/api/social/trending", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ topics }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? t("Couldn't read posts. Try again.")); else { setD(j); setTick((n) => n + 1); }
    setBusy(false);
  };
  const list = useMemo(() => (d?.posts ?? []).filter((p) => p.network === net && (!topic || p.topic.toLowerCase() === topic.toLowerCase())).sort((a, b) => score(b) - score(a)), [d, net, topic]);
  const count = (n: "x" | "linkedin") => (d?.posts ?? []).filter((p) => p.network === n).length;
  const price = each !== undefined && topics.length ? ` · ${centsPrice(each * topics.length) ?? ""}` : "";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Trending")} sub={!topics.length ? t("Add the topics you post about (3 to 10)") : d?.readAt ? tn(topics.length, "Read {age} · {count} topic", "Read {age} · {count} topics", { age: age(d.readAt) }) : topics.length === 1 ? t("On X and LinkedIn, for your topic") : tn(topics.length, "On X and LinkedIn, for your {count} topic", "On X and LinkedIn, for your {count} topics")}
        right={<Primary busy={!!busy} label={busy ? t("Reading…") : d?.readAt ? t("Read trending posts again") : t("Read trending posts")} price={busy ? undefined : price.replace(" · ", "") || undefined} disabled={busy || !topics.length} title={topics.length ? undefined : t("Add a topic first")} onClick={() => void read()} />} />
      <Topics topics={topics} on={topic} onPick={setTopic} />
      {err && <Warn>{tx(err)}</Warn>}
      {!!d?.posts.length && <Points topic={topic || topics.find((localT) => d.posts.some((p) => p.topic.toLowerCase() === localT.toLowerCase())) || topics[0] || ""} tick={tick} feed={d.posts} onWrite={(id) => openArtifact(`post:${id}`)} />}
      {d && d.posts.length > 0 && <Tabs items={[["x", t("On X · {count}", { count: count("x") })], ["linkedin", t("On LinkedIn · {count}", { count: count("linkedin") })]]} value={net} onChange={(v) => setNet(v as "x" | "linkedin")} />}
      {!d ? (failed ? <LoadFailed what={t("trending posts")} onRetry={() => void load()} /> : <Skeleton rows={3} />)
        : !d.posts.length ? (
          <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
            <p className="text-body-medium text-text-primary">{t("Nothing read yet")}</p>
            <Line>{topics.length ? topics.length === 1 ? t("Read what's trending on X (last 2 days) and LinkedIn (last week) for your topic{price}.", { price }) : tn(topics.length, "Read what's trending on X (last 2 days) and LinkedIn (last week) for your {count} topic{price}.", "Read what's trending on X (last 2 days) and LinkedIn (last week) for your {count} topics{price}.", { price }) : t("Add the topics you post about, then read what's trending on them.")}</Line>
          </div>)
        : !list.length ? <Line>{topic ? t("Nothing for this topic here · try another") : t("Nothing here yet · read again later")}</Line>
        : <div className="grid gap-3 lg:grid-cols-2">{list.map((p) => <TrendCard key={`${p.network}:${p.id}`} p={p} onWrite={(id) => openArtifact(`post:${id}`)} />)}</div>}
    </div>
  );
}

function TrendCard({ p, onWrite }: { p: T; onWrite: (id: string) => void }) {
  const [more, setMore] = useState(false);
  const long = p.text.length > 260 && !more;
  return (
    <div className={card}>
      <div className="flex items-center gap-2">
        <Initial name={p.author} />
        <div className="min-w-0 flex-1">
          <a href={p.url ?? undefined} target="_blank" rel="noopener noreferrer" className="flex items-center gap-1 text-body-2-medium text-text-primary hover:underline">{p.author}<RiExternalLinkLine className="size-3.5 text-foreground-icon-tertiary" aria-hidden /></a>
          <p className="truncate text-caption-1-regular text-text-tertiary">{[p.handle && p.network === "x" ? `@${p.handle}` : p.role, p.followers ? t("{count} followers", { count: short(p.followers) }) : null, age(p.postedAt)].filter(Boolean).join(" · ")}</p>
        </div>
        <Status size="sm">{p.network === "x" ? "X" : "LinkedIn"}</Status>
      </div>
      <p className="whitespace-pre-wrap text-body-2-regular text-text-primary">{long ? p.text.slice(0, 260) : p.text}{long && <button type="button" className="cursor-pointer text-text-tertiary hover:underline" onClick={() => setMore(true)}>{t("…more")}</button>}</p>
      <p className="text-caption-1-regular text-text-tertiary">{short(p.likes)} {p.network === "x" ? t("likes") : t("reactions")} · {short(p.comments)} {p.network === "x" ? t("replies") : t("comments")}{p.followers ? t(" · {value1} per 1k followers", { value1: Math.round(score(p)) }) : ""} · {p.topic}</p>
      <div><Primary label={t("Write my LinkedIn post")} variant="secondary" title={p.network === "x" ? t("Your AI writes your own post on it: credits the author, adds your angle, never copies") : t("Your AI writes your version")} onClick={() => onWrite(gtm.fromTrend(p))} /></div>
    </div>
  );
}

// Talking points: the company's AI reads the posts that went furthest for a topic and says what to post next.
type Point = { idea: string; opening?: string; format?: string; beats?: string[]; saying?: string; evidence?: string; where?: string; posts?: number[] };
type TP = { topic: string; state: "writing" | "ready" | "failed"; points: Point[]; skip: { idea: string; why: string }[]; posts: { n: number; network: "x" | "linkedin"; author: string; url: string | null; text: string }[]; error?: string | null; madeAt: string };
const WHERE: Record<string, string> = { "x-only": msg("On X, not yet on LinkedIn"), both: msg("On X and LinkedIn"), "linkedin-only": msg("LinkedIn only") };

function Points({ topic, tick, feed, onWrite }: { topic: string; tick: number; feed: T[]; onWrite: (id: string) => void }) {
  const [all, setAll] = useState<TP[] | null>(null); const [err, setErr] = useState(""); const [every, setEvery] = useState(false);
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => fetch("/api/social/trending/points", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => { setFailed(false); setAll(j.topics); }).catch(() => setFailed(true)), []);
  useEffect(() => { void load(); }, [load, tick]);
  const localT = all?.find((x) => x.topic.toLowerCase() === topic.toLowerCase());
  const writing = all?.some((x) => x.state === "writing") ?? false;
  useEffect(() => (writing ? everyVisible(() => void load(), 4000) : undefined), [writing, load]);
  const n = feed.filter((p) => p.topic.toLowerCase() === topic.toLowerCase()).length;
  const make = async () => {
    setErr("");
    const r = await fetch("/api/social/trending/points", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ topic }) }).catch(() => null);
    const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? t("Couldn't start. Try again.")); else setAll(j.topics);
  };
  const pts = localT?.state === "ready" ? localT.points : [];
  return (
    <Group title={t("Posts to write next · {topic}", { topic })} action={localT?.state !== "writing" ? <Primary label={localT?.state === "ready" ? t("Again") : t("Get talking points")} variant={localT?.state === "ready" ? "ghost" : "secondary"} title={t("Your AI reads the posts that went furthest and groups them into ideas · no data cost")} onClick={() => void make()} /> : undefined}>
      <div className="flex flex-col gap-2 p-1">
        {localT?.state === "writing" ? <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{tn(localT.posts.length, "Your AI is reading {count} post", "Your AI is reading {count} posts")}</p>
          : localT?.state === "failed" ? <Warn>{localT.error ? tx(localT.error) : t("Couldn't write them")}</Warn>
          : !localT && failed && !all ? <LoadFailed what={t("talking points")} onRetry={() => void load()} />
          : !localT ? <Line>{t("Your AI reads the {value1} latest posts and says what's being said, what's on X but not yet on LinkedIn, and your angle.", { value1: Math.min(n, 50) })}</Line> : null}
        {err && <Warn>{tx(err)}</Warn>}
        {(every ? pts : pts.slice(0, 3)).map((p, i) => {
          const from = (p.posts ?? []).map((k) => localT!.posts.find((x) => x.n === k)).filter(Boolean) as TP["posts"];
          return (
            <div key={i} className={card}>
              <p className="text-body-2-medium text-text-primary">{p.opening || p.idea}<span className="font-normal text-text-tertiary"> {t("…see more")}</span></p>
              <p className="text-caption-1-regular text-text-tertiary">{[p.format, p.where && tx(WHERE[p.where] ?? p.where), p.saying].filter(Boolean).join(" · ")}</p>
              <div className="flex flex-wrap items-center gap-2">
                {from.slice(0, 3).map((x) => <a key={x.n} href={x.url ?? undefined} target="_blank" rel="noopener noreferrer" title={x.text} className="text-caption-1-regular text-text-secondary hover:underline">{x.author}</a>)}
                <span className="flex-1" />
                <Primary label={t("Write the full post")} variant="secondary" onClick={() => onWrite(gtm.fromPoint({ topic, idea: p.idea, opening: p.opening, format: p.format, beats: p.beats, saying: p.saying, where: p.where, posts: from }))} />
              </div>
            </div>
          );
        })}
        {pts.length > 3 && <button type="button" className="self-start cursor-pointer text-body-2-medium text-accent-600 hover:underline" onClick={() => setEvery(!every)}>{every ? t("Show fewer") : t("Show all {value1}", { value1: pts.length })}</button>}
      </div>
    </Group>
  );
}

// ---- Comment today ----------------------------------------------------------------------------------------
type Pick = { post: number; tier?: number; why?: string; comment: string };
type Picks = { done?: Record<string, "commented" | "skipped">; state: "writing" | "ready" | "failed"; picks: Pick[]; dropped: number; droppedWhy?: string; posts: { n: number; id: string; author: string; role: string | null; url: string | null; text: string; postedAt: string | null; likes: number; comments: number }[]; error?: string | null; madeAt: string };
const TIER: Record<number, string> = { 1: msg("Worth a real reply"), 2: msg("Add one sharp point"), 3: msg("Quick reaction") };

/** Posts on your topics worth a comment today, each with a draft from your AI. You post the comment yourself. */
export function LiveComments() {
  const { openArtifact } = useFrame();
  const [d, setD] = useState<Picks | null | undefined>(undefined); const [err, setErr] = useState(""); const [text, setText] = useState<Record<number, string>>({}); const [done, setDone] = useState<Record<number, "commented" | "skipped">>({});
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => fetch("/api/social/comments", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => {
    const p: Picks | null = j?.picks ?? null; setD(p); setFailed(false);
    if (p?.done) setDone(Object.fromEntries(p.posts.filter((x) => p.done![x.id]).map((x) => [x.n, p.done![x.id]!])));
  }).catch(() => setFailed(true)), []);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => (d?.state === "writing" ? everyVisible(() => void load(), 4000) : undefined), [d?.state, load]);
  const record = (p: Pick, action: "commented" | "skipped") => {
    setDone((y) => ({ ...y, [p.post]: action }));
    const id = d?.posts.find((x) => x.n === p.post)?.id;
    if (id) void fetch("/api/social/comments", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ post: id, action }) }).catch(() => {});
  };
  const make = async () => {
    setErr(""); const r = await fetch("/api/social/comments", { method: "POST" }).catch(() => null); const j = await r?.json().catch(() => null);
    if (!r?.ok) setErr(j?.error ?? t("Couldn't start. Try again.")); else { setD(j.picks); setDone({}); setText({}); }
  };
  const open = async (p: Pick, url: string | null, c: string) => { try { await navigator.clipboard.writeText(c); } catch { /* the text is still on screen */ } if (url) window.open(url, "_blank", "noopener"); record(p, "commented"); };
  const left = (d?.picks ?? []).filter((p) => !done[p.post]);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Comments")} sub={d?.state === "ready" ? t("Picked {value1} from {value2} LinkedIn posts{value3} · you post each comment yourself", { value1: age(d.madeAt), value2: d.posts.length, value3: d.dropped ? t(" · {count} not worth it", { count: d.dropped }) : "" }) : t("Posts on your topics worth a comment, with a draft for each · you post them yourself")}
        right={d === undefined || d?.state === "writing" ? undefined : <Primary label={d ? t("Pick again") : t("Pick today's posts")} variant={d ? "secondary" : "primary"} title={t("Your AI scores each post (who wrote it, what they ask, whether you can add something, reach, age) and drafts a comment · no data cost")} onClick={() => void make()} />} />
      {err && <Warn>{tx(err)}{/Viral posts|trending/i.test(err) ? <> · <button type="button" className="cursor-pointer font-medium underline" onClick={() => openArtifact("trending")}>{t("Open Trending")}</button></> : null}</Warn>}
      {d === undefined ? (failed ? <LoadFailed what={t("today's posts")} onRetry={() => void load()} /> : <Skeleton rows={3} />)
        : d?.state === "writing" ? <p className="flex items-center gap-2 px-1 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{tn(d.posts.length, "Your AI is reading {count} post", "Your AI is reading {count} posts")}</p>
        : d?.state === "failed" ? <Warn>{d.error ? tx(d.error) : t("Couldn't pick them")}</Warn>
        : !d ? <Line>{t("Your AI picks up to 10 posts from Trending worth a comment today and drafts each one. Read Trending first if you haven't.")}</Line>
        : !d.picks.length ? <Line>{d.droppedWhy ? tx(d.droppedWhy) : t("None of these posts gave you something to add. Read Trending again, then pick again.")}</Line>
        : !left.length ? <Line>{t("Done for today. Posts you commented on or skipped won't come back.")}</Line>
        : left.map((p) => {
          const x = d.posts.find((y) => y.n === p.post)!; const c = text[p.post] ?? p.comment;
          return (
            <div key={p.post} className={card}>
              <div className="flex items-center gap-2"><Initial name={x.author} />
                <div className="min-w-0 flex-1"><p className="text-body-2-medium text-text-primary">{x.author}</p><p className="truncate text-caption-1-regular text-text-tertiary">{[x.role, age(x.postedAt), t("{reactions} reactions · {comments} comments", { reactions: x.likes, comments: x.comments })].filter(Boolean).join(" · ")}</p></div>
                {p.tier ? <Status size="sm">{TIER[p.tier] ? tx(TIER[p.tier]!) : t("Tier {value1}", { value1: p.tier })}</Status> : null}
              </div>
              <p className="rounded-xl bg-background-secondary-default p-2.5 text-body-2-regular text-text-secondary">{x.text.length > 320 ? `${x.text.slice(0, 320)}…` : x.text}</p>
              {p.why && <p className="text-caption-1-regular text-text-tertiary">{t("Why: {value1}", { value1: p.why })}</p>}
              <AutoTextarea aria-label={t("Drafted by your AI")} value={c} onChange={(e) => setText((localT) => ({ ...localT, [p.post]: e.target.value }))} className={cx(input, "min-h-16 resize-none")} />
              <div className="flex justify-end gap-2"><Primary label={t("Skip")} variant="ghost" onClick={() => record(p, "skipped")} /><Primary label={t("Copy and open on LinkedIn")} variant="secondary" onClick={() => void open(p, x.url, c)} /></div>
            </div>
          );
        })}
      {d && <button type="button" className="flex items-center gap-1.5 self-start px-1 text-body-2-medium text-accent-600 hover:underline" onClick={() => openArtifact("trending")}><RiRefreshLine className="size-4" aria-hidden />{t("Trending posts")}</button>}
    </div>
  );
}
