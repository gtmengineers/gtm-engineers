"use client";
// LinkedIn analytics: impressions, followers, profile views over 12 weeks; every post with its numbers, sortable;
// Repurpose turns a winner into next week's idea. Each row shows the post itself (its image, or a tile with its first
// words) and opens a panel with the LinkedIn preview and its numbers.
import { useEffect, useState } from "react";
import { writeFormat } from "@/lib/write";
import Link from "next/link";
import { Drawer } from "@/components/shell";
import { Icon } from "@/components/icons";
import { PostInfographic, AccountPicker, AgentPage, Consistency, CreativeArt, Line, LinkedInPreview, Who } from "@/components/gtm-ui";
import { Empty, PageHeader, Section, Stat, Stats } from "@/components/ui";
import { dayLabel, linkedinAnalytics, gtm, kindLabel, useGtm, type Post } from "@/lib/gtm";

type K = "impressions" | "reactions" | "comments" | "clicks";
const HELP: Record<K, string> = {
  impressions: "Times the post was shown in someone's feed",
  reactions: "Likes and other reactions",
  comments: "Comments, including replies",
  clicks: "Clicks on a link in the post or first comment",
};
const rate = (p: Post) => ((p.stats!.reactions + p.stats!.comments) / Math.max(1, p.stats!.impressions)) * 100;

export default function Analytics() {
  const g = useGtm(); const a = linkedinAnalytics(); const [sort, setSort] = useState<K>("impressions"); const [acct, setAcct] = useState("all"); const [done, setDone] = useState<string[]>([]);
  const [open, setOpen] = useState<string | null>(null);
  const posted = g.social.posts.filter((p) => p.state === "posted" && p.stats && (acct === "all" || p.account === acct)).sort((x, y) => y.stats![sort] - x.stats![sort]);
  const sum = (k: K) => posted.reduce((n, p) => n + p.stats![k], 0);
  const weeks = a.followers.map((_, i) => `W${i + 1}`);
  const sel = posted.find((p) => p.id === open);
  const halves = (xs: number[]): [number, number] => { const h = Math.floor(xs.length / 2); return [xs.slice(0, h).reduce((x, y) => x + y, 0), xs.slice(h).reduce((x, y) => x + y, 0)]; };
  const cut = new Date(Date.now() - 42 * 864e5).toISOString().slice(0, 10);
  const split = (k: K): [number, number] => [posted.filter((p) => (p.postedAt ?? "") < cut).reduce((n, p) => n + p.stats![k], 0), posted.filter((p) => (p.postedAt ?? "") >= cut).reduce((n, p) => n + p.stats![k], 0)];
  const vs = ([before, after]: [number, number], label = "vs the 6 weeks before"): { note?: string; tone?: "good" | "bad" } => {
    if (!before) return after ? { note: "new in the last 6 weeks" } : {};
    const pct = Math.round(((after - before) / before) * 100);
    return { note: `${pct >= 0 ? "▲" : "▼"}${Math.abs(pct)}% ${label}`, tone: pct >= 0 ? "good" : "bad" };
  };
  // Live with nothing connected or posted: one honest state instead of empty charts.
  const linked = g.social.accounts.profile.connected || g.social.accounts.page.connected;
  const out = g.social.posts.filter((p) => p.state === "posted").length;
  if (!a.followers.length && !posted.length) return <AgentPage agent="social"><PageHeader title="Analytics" />{linked
    ? <Empty icon="bars" title="No LinkedIn numbers yet" text={out ? `${out} post${out === 1 ? "" : "s"} out · numbers per post open on LinkedIn for now` : "Your posts show here once they go out"} action={<Link className="btn" href="/social/posts">See posts</Link>} />
    : <Empty icon="bars" title="No LinkedIn numbers yet" text="Followers, impressions and each post's results show here once LinkedIn is connected and posts go out." action={<Link className="btn primary" href="/connections#linkedin">Connect LinkedIn</Link>} />}</AgentPage>;
  return (
    <AgentPage agent="social">
      <PageHeader title="Analytics" sub="Last 12 weeks" actions={<AccountPicker value={acct} onChange={setAcct} />} />
      {/* Every number with a comparison: the last 6 weeks against the 6 before. */}
      <Stats>
        <Stat label="Followers" value={a.followers.at(-1)!.toLocaleString("en-US")} note={`+${a.followers.at(-1)! - a.followers[0]!} in 12 weeks`} tone="good" />
        {/* The tiles agree with the charts. Impressions come from the same 12 weeks as the chart; the per-post
           numbers show "–" until a post has gone out, instead of 0 next to a rising arrow. */}
        <Stat label="Impressions" value={(a.impressions.length ? a.impressions.reduce((x, y) => x + y, 0) : sum("impressions")).toLocaleString("en-US")} {...(a.impressions.length ? vs(halves(a.impressions)) : vs(split("impressions")))} />
        {(["reactions", "comments", "clicks"] as const).map((k) => <Stat key={k} label={k === "clicks" ? "Link clicks" : k[0]!.toUpperCase() + k.slice(1)} value={posted.length ? sum(k).toLocaleString("en-US") : "–"} {...(posted.length ? vs(split(k)) : { note: "After your first post" })} />)}
        <Stat label="Profile views" value={a.profileViews.at(-1)!} {...vs([a.profileViews.at(-2) ?? 0, a.profileViews.at(-1)!], "vs last week")} />
      </Stats>
      <Review posted={posted} />
      <Again posted={posted} />
      <Section title="Consistency"><Consistency who={acct} /></Section>
      <Section title="Trends">
        <div className="gcols">
          <div className="formbox"><span className="small dim">Impressions per week</span><Line data={a.impressions} labels={weeks} /></div>
          <div className="formbox"><span className="small dim">Followers</span><Line data={a.followers} labels={weeks} /></div>
        </div>
      </Section>
      <Section title={<>Posts <span className="dim" style={{ fontWeight: 400 }}>{posted.length}</span></>} action={<div className="chips">{(["impressions", "reactions", "comments", "clicks"] as K[]).map((k) => <button key={k} title={`Sort by ${k}`} className={sort === k ? "on" : ""} onClick={() => setSort(k)}>{k[0]!.toUpperCase() + k.slice(1)}</button>)}</div>}>
        {posted.length === 0 ? <Empty icon="bars" title="No posts yet" text="Numbers show here a day after your first post goes out" />
          : <div className="tcard"><table className="dt"><thead><tr><th>Post</th><th>Posted</th>{(["impressions", "reactions", "comments", "clicks"] as K[]).map((k) => <th key={k} className="num" title={HELP[k]}>{k[0]!.toUpperCase() + k.slice(1)}</th>)}<th className="num" title="Reactions and comments per 100 impressions">Engagement</th><th /></tr></thead><tbody>
          {posted.map((p) => <tr key={p.id} className="clickrow" onClick={() => setOpen(p.id)}>
            <td><div className="row" style={{ gap: 12, minWidth: 0 }}><Thumb p={p} /><div style={{ minWidth: 0 }}><b>{p.title}</b><div className="tiny dim pfirst" title={p.text.split("\n")[0]}>{p.text.split("\n")[0]}</div><div className="tiny dim row" style={{ gap: 8 }}><Who g={g} account={p.account} size={14} /> · {kindLabel(p.kind)}</div></div></div></td>
            <td className="dim">{dayLabel(p.postedAt)}</td><td className="num">{p.stats!.impressions.toLocaleString("en-US")}</td><td className="num">{p.stats!.reactions}</td><td className="num">{p.stats!.comments}</td><td className="num">{p.stats!.clicks}</td><td className="num">{rate(p).toFixed(1)}%</td>
            <td className="num rowact"><button className="btn small" disabled={done.includes(p.id)} title="Adds a new version of this post to next week's plan" onClick={(e) => { e.stopPropagation(); gtm.addIdea(`Repurpose: ${p.title}`, p.kind === "text" ? "carousel" : "text", p.account); setDone([...done, p.id]); }}>{done.includes(p.id) ? "In next week" : "Post a new version"}</button></td></tr>)}
        </tbody></table></div>}
      </Section>
      {sel && <Drawer onClose={() => setOpen(null)}>
        <div className="col" style={{ gap: 16 }}>
          <div className="row" style={{ justifyContent: "space-between", gap: 8 }}><b>{sel.title}</b><button className="btn ghost small" aria-label="Close" title="Close" onClick={() => setOpen(null)}><Icon name="x" size={14} /></button></div>
          <span className="small dim row" style={{ gap: 8 }}>{dayLabel(sel.postedAt)} · <Who g={g} account={sel.account} size={14} /> · {kindLabel(sel.kind)}</span>
          <div className="pnums">{(["impressions", "reactions", "comments", "clicks"] as K[]).map((k) => <div key={k} title={HELP[k]}><span className="tiny dim">{k[0]!.toUpperCase() + k.slice(1)}</span><b>{sel.stats![k].toLocaleString("en-US")}</b></div>)}<div title="Reactions and comments per 100 impressions"><span className="tiny dim">Engagement</span><b>{rate(sel).toFixed(1)}%</b></div></div>
          <div className="pscroll"><LinkedInPreview p={sel} mobile /></div>
        </div>
      </Drawer>}
    </AgentPage>
  );
}

/** The post at a glance: its image if it has one, otherwise a tile with its format (the first line sits beside it). */
function Thumb({ p }: { p: Post }) {
  const g = useGtm(); const c = p.creativeId ? g.creatives.items.find((x) => x.id === p.creativeId) : undefined; const brand = g.creatives.brand;
  if (p.infographicId && g.social.infographics.some((x) => x.id === p.infographicId)) return <span className="pthumb" style={{ overflow: "hidden" }}><PostInfographic id={p.infographicId} width={48} /></span>;
  if (c && brand) return <span className="pthumb"><CreativeArt c={c} size={c.sizes[0] ?? "li-1x1"} brand={brand} width={48} /></span>;
  return <span className="pthumb ptext" title={p.text.slice(0, 120)}><span className="pwords">{p.text.split(/\s+/).slice(0, 6).join(" ")}</span><span className="pkind">{p.kind === "carousel" ? "PDF" : p.kind === "poll" ? "Poll" : p.kind === "image" ? "Image" : "Text"}</span></span>;
}

// ---- Weekly review (Corey Haines' social skill: top 3 and bottom 3; why; what to change) ----------------------
type Rv = { top: { id: string; why: string }[]; bottom: { id: string; lesson: string }[]; patterns: string[]; next: string[]; key: string; at: string };
const RVKEY = "gtm-post-review";
function Review({ posted }: { posted: Post[] }) {
  const recent = posted.filter((p) => (p.postedAt ?? "") >= new Date(Date.now() - 56 * 864e5).toISOString().slice(0, 10)).slice(0, 30);
  const key = recent.map((p) => `${p.id}:${p.stats!.impressions}`).join(",");
  const [rv, setRv] = useState<Rv | null>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  useEffect(() => { try { const x = JSON.parse(localStorage.getItem(RVKEY) ?? "null"); if (x?.key === key) setRv(x); } catch { /* no saved review */ } }, [key]);
  if (recent.length < 4) return null;
  const run = async () => {
    setBusy(true); setErr("");
    try {
      const text = recent.map((p) => `id=${p.id} · ${dayLabel(p.postedAt)} · ${kindLabel(p.kind)} · ${p.stats!.impressions} impressions, ${p.stats!.reactions} reactions, ${p.stats!.comments} comments, ${p.stats!.clicks} clicks (${rate(p).toFixed(1)}% engagement)\n${p.text.slice(0, 600)}`).join("\n\n");
      const r = await writeFormat("post-review", { kind: "text", title: `The company's LinkedIn posts from the last 8 weeks (${recent.length})`, text });
      const x: Rv = { top: r.out?.top ?? [], bottom: r.out?.bottom ?? [], patterns: r.out?.patterns ?? [], next: r.out?.next ?? [], key, at: new Date().toISOString() };
      setRv(x); try { localStorage.setItem(RVKEY, JSON.stringify(x)); } catch { /* storage off */ }
    } catch (e) { setErr((e as Error)?.message || "Couldn't review them"); }
    setBusy(false);
  };
  const t = (id: string) => posted.find((p) => p.id === id);
  return (
    <Section title="This week's review" action={<button className={`btn small ${rv ? "ghost" : ""}`} disabled={busy} onClick={run} title="Your AI reads your last 8 weeks of posts with their numbers: what worked, what didn't, 3 changes for next week">{busy ? <><span className="spin" />Reviewing…</> : rv ? "Review again" : "Review my posts"}</button>}>
      {err && <div className="tiny" role="alert" style={{ color: "var(--bad)" }}>{err}</div>}
      {!rv ? <div className="small dim">{recent.length} posts in the last 8 weeks. Your AI says why the best ones worked, what the weakest teach, and 3 things to change next week.</div>
        : <div className="gcols">
          <div className="formbox col" style={{ gap: 8 }}><b className="small">Worked</b>{rv.top.map((x) => <div key={x.id} className="small"><b>{t(x.id)?.title ?? "A post"}</b>{t(x.id) ? <span className="dim"> · {rate(t(x.id)!).toFixed(1)}%</span> : null}<div className="dim">{x.why}</div></div>)}
            <b className="small" style={{ marginTop: 8 }}>Didn't</b>{rv.bottom.map((x) => <div key={x.id} className="small"><b>{t(x.id)?.title ?? "A post"}</b>{t(x.id) ? <span className="dim"> · {rate(t(x.id)!).toFixed(1)}%</span> : null}<div className="dim">{x.lesson}</div></div>)}</div>
          <div className="formbox col" style={{ gap: 8 }}><b className="small">Next week</b><ol className="small" style={{ margin: 0, paddingLeft: 18, display: "grid", gap: 6 }}>{rv.next.map((n, i) => <li key={i}>{n}</li>)}</ol>
            {rv.patterns.length > 0 && <><b className="small" style={{ marginTop: 8 }}>Patterns</b>{rv.patterns.map((n, i) => <div key={i} className="small dim">{n}</div>)}</>}</div>
        </div>}
    </Section>
  );
}

// ---- Worth posting again: your best posts from 2+ months ago, written fresh (same idea, new hook) ----------
function Again({ posted }: { posted: Post[] }) {
  const [sent, setSent] = useState<string[]>([]);
  if (posted.length < 4) return null;
  const rates = posted.map(rate).sort((a, b) => b - a); const bar = rates[Math.floor(rates.length / 4)] ?? 0;
  const old = new Date(Date.now() - 60 * 864e5).toISOString().slice(0, 10);
  const list = posted.filter((p) => (p.postedAt ?? "9") < old && rate(p) >= bar).sort((a, b) => rate(b) - rate(a)).slice(0, 3);
  if (!list.length) return null;
  return (
    <Section title={<>Worth posting again <span className="dim" style={{ fontWeight: 400 }} title="Your top quarter by engagement, posted 2 or more months ago. Good ideas can go out again every 3 to 6 months.">{list.length}</span></>}>
      <div className="lst">{list.map((p) => (
        <div key={p.id} className="row small" style={{ gap: 12 }}>
          <Thumb p={p} />
          <div className="grow" style={{ minWidth: 0 }}><b>{p.title}</b><div className="tiny dim">{dayLabel(p.postedAt)} · {rate(p).toFixed(1)}% engagement · {p.stats!.comments} comments</div></div>
          <button className="btn small" disabled={sent.includes(p.id)} title="Your AI writes it fresh: the same idea with a new hook and example. It lands in Drafts." onClick={() => { gtm.repost(p); setSent([...sent, p.id]); }}>{sent.includes(p.id) ? "In Drafts" : "Post it again"}</button>
        </div>))}</div>
    </Section>
  );
}
