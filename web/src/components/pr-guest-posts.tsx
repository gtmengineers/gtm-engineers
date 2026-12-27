"use client";
// PR › Guest posts (C3): sites in your niche that take guest posts, by authority; the editor; three
// topic ideas and the pitch from your own AI; the draft once they say yes (checked against their word limit, one link
// back); the live link, checked weekly. Live reads /api/pr/guest-posts; the demo runs the same card on sample sites.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { everyVisible } from "@/lib/poll";
import { CreditTag } from "./credits";
import { Empty, PageHeader, Section, Status, Working } from "./ui";
import { api, Copy, download, Ext, Flash, Loading, useBusy, useLoad } from "./pr-outreach";

export type Site = {
  id: string; domain: string; name: string; guidelinesUrl: string; guidelines: string; recent: { title: string; url: string }[]; authority: number | null; linkingDomains: number | null; topic: string;
  editor: { id: string; name: string; email: string | null; emailStatus: string } | null; ideas: { title: string; why: string }[]; ideasState: string | null; chosen: number | null;
  draft: string | null; draftState: string | null; checks: { words?: number; links_to_us?: number; em_dashes?: number; max_words?: number | null; score?: Score };
  state: string; pitchId: string | null; liveUrl: string | null; linkState: string | null; linkCheckedAt: string | null; limit?: number | null;
};
type Act = (id: string, action: string, extra?: Record<string, unknown>) => Promise<unknown>;

const STATUS = (s: Site): [string, "good" | "warn" | "acc" | "mute" | "bad"] =>
  s.linkState === "live" ? ["Live · link found", "good"] : s.linkState === "missing" ? ["Live · our link is missing", "bad"] : s.state === "published" ? ["Live", "acc"]
    : s.state === "drafted" ? ["Draft ready", "warn"] : s.state === "accepted" ? ["They said yes", "acc"] : s.state === "pitched" ? ["Pitched", "acc"] : ["Not pitched", "mute"];

export function LiveGuestPosts() {
  const router = useRouter();
  const { data, setData, err, load } = useLoad<{ sites: Site[] }>("/api/pr/guest-posts");
  const b = useBusy(); const [topic, setTopic] = useState("");
  useEffect(() => { if (!data?.sites.some((s) => s.ideasState === "writing" || s.draftState === "writing")) return; return everyVisible(load, 4000); }, [data, load]);
  const search = () => b.run("search", async () => {
    const r = await api<{ status: string; sites: Site[] }>("/api/pr/guest-posts", { topic });
    if (r.status === "out_of_credits") throw new Error("Not enough in your wallet · add money in Settings › Plan & usage");
    if (r.status !== "done") throw new Error("We couldn't search this time. Try again in a few minutes.");
    if (!r.sites.length) b.setNote("No sites that take guest posts came up. Try a broader topic. You weren't charged.");
    setData({ sites: [...r.sites, ...(data?.sites ?? []).filter((x) => !r.sites.some((y) => y.id === x.id))] });
  });
  const act: Act = async (id, action, extra) => {
    const r = await api<any>(`/api/pr/guest-posts/${id}`, { action, ...extra });
    if (action === "pitch" && r?.pitchId) router.push(`/pr/pitches/${r.pitchId}`); else load();
    return r;
  };
  return <GuestPosts sites={data?.sites ?? null} err={b.err || err} note={b.note} busy={b.busy === "search"} topic={topic} setTopic={setTopic} search={search} act={act} />;
}

const DEMO: Site[] = [
  { id: "d1", domain: "financeopsweekly.com", name: "Finance Ops Weekly", guidelinesUrl: "https://financeopsweekly.com/write-for-us", limit: 1500, guidelines: "Write for us\n\nWe publish practical guides for controllers and finance teams at growing companies. Articles should be between 900 and 1,500 words, original, and not published elsewhere. One link to your company is fine in the body or bio. Pitch your idea first to editor@financeopsweekly.com.", recent: [{ title: "how to shorten month end close", url: "#" }, { title: "accruals without spreadsheets", url: "#" }], authority: 52, linkingDomains: 1840, topic: "finance operations", editor: { id: "e1", name: "Dana Ruiz", email: "editor@financeopsweekly.com", emailStatus: "from_page" }, ideas: [{ title: "What we learned closing the books in 3 days", why: "Their readers ask how to shorten close; recent posts cover tools, not the process." }, { title: "The 5 reconciliations that slow every month end", why: "Practical checklist format they publish often." }, { title: "When to stop using spreadsheets for accruals", why: "Follows their accruals post with the next question." }], ideasState: null, chosen: null, draft: null, draftState: null, checks: {}, state: "pitched", pitchId: null, liveUrl: null, linkState: null, linkCheckedAt: null },
  { id: "d2", domain: "thecontrollerdesk.com", name: "The Controller Desk", guidelinesUrl: "https://thecontrollerdesk.com/contribute", guidelines: "Contribute\n\nGuest posts: 1,000 to 2,000 words. No promotional content. Include a short author bio with one link.", recent: [{ title: "audit readiness checklist", url: "#" }], authority: 41, linkingDomains: 960, topic: "finance operations", editor: null, ideas: [], ideasState: null, chosen: null, draft: null, draftState: null, checks: {}, state: "idea", pitchId: null, liveUrl: null, linkState: null, linkCheckedAt: null },
  { id: "d3", domain: "saascfo.io", name: "SaaS CFO Notes", guidelinesUrl: "https://saascfo.io/guest-posts", guidelines: "Guest post guidelines\n\nWe accept 800 to 1,200 word posts on SaaS finance.", recent: [], authority: 36, linkingDomains: 410, topic: "finance operations", editor: { id: "e3", name: "Priya Shah", email: null, emailStatus: "unknown" }, ideas: [{ title: "Revenue recognition for annual plans, in plain words", why: "Most read topic on the site." }], ideasState: null, chosen: 0, draft: "## Revenue recognition for annual plans, in plain words\n\nWhen a customer pays for a year up front…\n\n(1,104 words, with one link to [Fernway](https://fernway.com/guides/close))", draftState: null, checks: { words: 1104, links_to_us: 1, em_dashes: 0, max_words: 1200 }, state: "published", pitchId: null, liveUrl: "https://saascfo.io/blog/revenue-recognition-annual-plans", linkState: "live", linkCheckedAt: new Date(Date.now() - 2 * 864e5).toISOString() },
];
/** A draft's Content Score: the same scoring as Search & AI's editor, against the keyword the post should rank for. */
type Score = { total: number; seo: number; ai: number; keyword: string; missing: string[]; low: string[]; questions: string[]; at: string };
const DEMO_SCORE = (n: number): Score => ({ total: n, seo: n + 4, ai: n - 7, keyword: "month end close", missing: ["reconciliation", "close checklist", "accruals"], low: ["controller"], questions: ["How long should a month-end close take?"], at: new Date().toISOString() });

export function DemoGuestPosts() {
  const [sites, setSites] = useState<Site[]>(DEMO); const [topic, setTopic] = useState("finance operations"); const [note, setNote] = useState("");
  const set = (id: string, p: Partial<Site>) => setSites((xs) => xs.map((x) => x.id === id ? { ...x, ...p } : x));
  const act: Act = async (id, action, extra) => {
    await new Promise((r) => setTimeout(r, 400));
    if (action === "editor") set(id, { editor: { id: "e", name: String(extra?.name), email: null, emailStatus: "unknown" } });
    if (action === "ideas") set(id, { ideas: [{ title: "Audit-ready every month, not just in March", why: "Their audit checklist post is their most shared." }, { title: "The controller's first 90 days with new software", why: "Fits their readers and isn't covered yet." }, { title: "Close faster without hiring", why: "Matches your wanted keyword 'faster month end close'." }] });
    if (action === "pitch") set(id, { state: "pitched" });
    if (action === "draft") set(id, { state: "drafted", chosen: Number(extra?.chosen), draft: "## " + (sites.find((x) => x.id === id)?.ideas[Number(extra?.chosen)]?.title ?? "Draft") + "\n\n(sample draft)", checks: { words: 1180, links_to_us: 1, em_dashes: 0, max_words: 1500, score: DEMO_SCORE(68) } });
    if (action === "score") setSites((xs) => xs.map((x) => x.id === id ? { ...x, checks: { ...x.checks, score: DEMO_SCORE(74) } } : x));
    if (action === "live") set(id, { state: "published", liveUrl: String(extra?.url), linkState: "live", linkCheckedAt: new Date().toISOString() });
    if (action === "check") set(id, { linkCheckedAt: new Date().toISOString() });
    if (action === "state") setSites((xs) => xs.filter((x) => x.id !== id));
    return {};
  };
  return <GuestPosts sites={sites} err="" note={note} busy={false} topic={topic} setTopic={setTopic} search={() => setNote("Sample sites shown · live search runs in your workspace")} act={act} />;
}

function GuestPosts({ sites, err, note, busy, topic, setTopic, search, act }: { sites: Site[] | null; err: string; note?: string; busy: boolean; topic: string; setTopic: (t: string) => void; search: () => void; act: Act }) {
  const [sel, setSel] = useState<string | null>(null);
  const cur = sites?.find((s) => s.id === sel) ?? sites?.[0] ?? null;
  return (
    <div>
      <PageHeader title="Guest posts" sub={sites?.length ? `${sites.filter((s) => (s.authority ?? 0) >= 40).length} sites with DA 40+ that take guest posts` : "Sites in your niche that take guest posts"} />
      <div className="row" style={{ gap: 8, marginBottom: 16 }}>
        <input className="input grow" aria-label="Topic" placeholder="Topic, e.g. finance operations" value={topic} onChange={(e) => setTopic(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && topic.trim().length > 2) search(); }} />
        <CreditTag action="pr.find_guest_posts" />
        <button className="btn primary" disabled={busy || topic.trim().length < 3} onClick={search}>{busy ? "Searching…" : "Find sites"}</button>
      </div>
      <Flash err={err} note={note} />
      {!sites ? <Loading /> : !sites.length ? <Empty icon="agent-pr" title="No sites yet" text="Search a topic to find sites that take guest posts." /> : <>
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>Site</th><th className="num" title="Domain authority, 0 to 100">DA</th><th>Editor</th><th>Topic</th><th>Status</th></tr></thead>
          <tbody>{sites.map((x) => { const [label, tone] = STATUS(x); return (
            <tr key={x.id} className={`click${cur?.id === x.id ? " on" : ""}`} onClick={() => setSel(x.id)}>
              <td><b>{x.name || x.domain}</b> <span className="dim">· {x.domain}</span></td>
              <td className="num">{x.authority ?? "–"}</td>
              <td>{x.editor?.name ?? <span className="dim">Not named yet</span>}</td>
              <td className="dim">{x.topic}</td>
              <td><Status tone={tone}>{label}</Status></td>
            </tr>); })}</tbody>
        </table></div>
        {cur && <Detail key={cur.id} s={cur} act={act} />}
      </>}
    </div>
  );
}

function Detail({ s, act }: { s: Site; act: Act }) {
  const b = useBusy(); const [name, setName] = useState(""); const [url, setUrl] = useState("");
  const run = (what: string, action: string, extra?: Record<string, unknown>) => b.run(what, () => act(s.id, action, extra));
  const c = s.checks; const over = c.max_words && c.words ? c.words > c.max_words : false;
  const who = s.editor?.name && !/^Editor at /.test(s.editor.name) ? s.editor.name.split(" ")[0] : "the editor";
  const yes = s.state === "pitched" || s.state === "accepted";
  return (
    <div className="grid2 ob-pair" style={{ marginTop: 24 }}>
      {/* Left: who to pitch and what */}
      <Section title={<>Pitch to {who} <span className="dim" style={{ fontWeight: 400 }}>{s.name || s.domain}</span></>}>
        <div className="card col" style={{ gap: 12 }}>
          <Flash err={b.err} note={b.note} />
          {!s.editor ? (
            <div className="col" style={{ gap: 6 }}>
              <span className="small dim">Name the editor, from their guidelines or the site's about page</span>
              <div className="row" style={{ gap: 6 }}>
                <input className="input grow" aria-label="Editor's full name" placeholder="Editor's full name" value={name} onChange={(e) => setName(e.target.value)} />
                <button className="btn" disabled={!name.trim() || !!b.busy} onClick={() => run("editor", "editor", { name })}>Save editor</button>
              </div>
            </div>
          ) : <span className="small">{s.editor.name}{s.editor.email ? <span className="dim"> · {s.editor.email}</span> : <> · <Link className="lnk" href={`/pr/journalists/${s.editor.id}`}>Find their email</Link></>}</span>}

          {s.ideasState === "writing" ? <Working>Your AI is writing 3 topic ideas from their recent posts</Working>
            : s.ideasState === "waiting_ai" ? <span className="small dim">Ideas wait for your AI · <Link className="lnk" href="/settings/your-ai">Reconnect</Link></span>
            : s.ideas.length ? (
              <div className="col" style={{ gap: 8 }}>
                {s.ideas.map((x, i) => (
                  <div key={i} style={{ display: "flex", gap: 10, justifyContent: "space-between", alignItems: "flex-start" }}>
                    <span className="col" style={{ gap: 2, minWidth: 0 }}><span className="small">{i + 1}. {x.title}{s.chosen === i && s.draft ? <span className="dim"> · written</span> : null}</span><span className="tiny dim">{x.why}</span></span>
                    {yes && !s.draft && s.draftState !== "writing" && <button className="btn small" disabled={!!b.busy} style={{ flexShrink: 0 }} title="They said yes to this one: your AI writes the draft" onClick={() => run("draft", "draft", { chosen: i })}>Write it</button>}
                  </div>))}
              </div>
            ) : <span className="small dim">{s.ideasState === "failed" ? "Couldn't write ideas this time." : "Three topics that fit their readers, from their recent posts and the keywords you want."}</span>}

          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
            {s.state === "idea" && <button className="btn ghost" disabled={!!b.busy} onClick={() => run("skip", "state", { state: "skipped" })}>Skip this site</button>}
            {!s.ideas.length && s.ideasState !== "writing" && <button className="btn primary" disabled={!!b.busy} onClick={() => run("ideas", "ideas")}>Get 3 topic ideas</button>}
            {s.ideas.length > 0 && s.state === "idea" && (s.pitchId ? <Link className="btn primary" href={`/pr/pitches/${s.pitchId}`}>Open the pitch</Link>
              : <button className="btn primary" disabled={!!b.busy || !s.editor} title={s.editor ? "Your AI writes a short pitch offering the 3 topics; you review it before it's sent" : "Name the editor first"} onClick={() => run("pitch", "pitch")}>Draft pitch</button>)}
            {s.pitchId && s.state !== "idea" && <Link className="btn" href={`/pr/pitches/${s.pitchId}`}>Open the pitch</Link>}
          </div>
        </div>
      </Section>

      {/* Right: their rules, the draft, the live link */}
      <Section title="The post" action={s.draft ? <Copy text={s.draft} label="Copy draft" /> : undefined}>
        <div className="card col" style={{ gap: 12 }}>
          <dl className="wdl">
            <div><dt>Authority</dt><dd>{s.authority != null ? `DA ${s.authority}${s.linkingDomains ? ` · ${s.linkingDomains.toLocaleString("en-US")} sites link to it` : ""}` : "–"}</dd></div>
            <div><dt>Their limit</dt><dd>{(c.max_words ?? s.limit) ? `${(c.max_words ?? s.limit)!.toLocaleString("en-US")} words` : "Not stated"}</dd></div>
            <div><dt>Recent posts</dt><dd>{s.recent.length ? s.recent.slice(0, 3).map((r) => r.title).join(" · ") : "–"}</dd></div>
            <div><dt>Guidelines</dt><dd><Ext href={s.guidelinesUrl}>Open their page</Ext></dd></div>
          </dl>
          {s.draftState === "writing" && <Working>Your AI is writing the draft</Working>}
          {s.draftState === "waiting_ai" && <span className="small dim">The draft waits for your AI · <Link className="lnk" href="/settings/your-ai">Reconnect</Link></span>}
          {s.draft && <>
            <div className="row small" style={{ gap: 6, flexWrap: "wrap" }}>
              <Status tone={over ? "bad" : "good"}>{c.words?.toLocaleString("en-US")} words{over ? ", over their limit" : ""}</Status>
              <Status tone={c.links_to_us === 1 ? "good" : "bad"}>{c.links_to_us === 1 ? "One link back to you" : c.links_to_us ? `${c.links_to_us} links back, keep one` : "No link back to you"}</Status>
              {!!c.em_dashes && <Status tone="bad">{c.em_dashes} em dashes</Status>}
            </div>
            {c.score ? <ScoreBox sc={c.score} busy={b.busy === "score"} onAgain={() => run("score", "score")} /> : <button className="btn small" style={{ alignSelf: "flex-start" }} disabled={!!b.busy} onClick={() => run("score", "score")} title="Scored like a page in Search & AI, against the keyword this post should rank for">{b.busy === "score" ? "Scoring…" : "Get its Content Score"}</button>}
            <pre className="prquote small" style={{ whiteSpace: "pre-wrap", maxHeight: 280, overflow: "auto", margin: 0 }}>{s.draft}</pre>
            <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn small" onClick={() => download(`guest-post-${s.domain}.md`, s.draft!)}>Download</button></div>
          </>}
          {!s.draft && s.draftState !== "writing" && <span className="small dim">{yes ? "When they pick a topic, press Write it next to that idea." : "The draft comes after the editor says yes."}</span>}
          {(s.state === "drafted" || s.state === "accepted") && !s.liveUrl && (
            <div className="row" style={{ gap: 6 }}>
              <input className="input grow" aria-label="Live post address" placeholder={`It's live: https://${s.domain}/…`} value={url} onChange={(e) => setUrl(e.target.value)} />
              <button className="btn" disabled={!url.trim() || !!b.busy} title="We check your link is on it now and every week" onClick={() => run("live", "live", { url })}>Check the link</button>
            </div>)}
          {s.liveUrl && (
            <div className="row small" style={{ gap: 8, justifyContent: "space-between" }}>
              <span><Ext href={s.liveUrl}>{s.liveUrl.replace(/^https?:\/\/(www\.)?/, "")}</Ext>{s.linkCheckedAt && <span className="dim"> · checked {new Date(s.linkCheckedAt).toLocaleDateString("en-US", { month: "short", day: "numeric" })}, weekly</span>}</span>
              <button className="btn ghost small" disabled={!!b.busy} onClick={() => run("check", "check")}>Check again</button>
            </div>)}
        </div>
      </Section>
    </div>
  );
}

/** The Content Score as the editor shows it: the number, its two halves, what's missing, Score again. */
function ScoreBox({ sc, busy, onAgain }: { sc: Score; busy: boolean; onAgain: () => void }) {
  const tone = sc.total >= 75 ? "var(--ok)" : sc.total >= 55 ? "var(--wa, #b4530a)" : "var(--er)";
  return (
    <div className="card col" style={{ gap: 8, padding: 12 }}>
      <div className="row" style={{ gap: 12, alignItems: "center", flexWrap: "nowrap" }}>
        <span style={{ fontSize: 28, fontWeight: 600, color: tone, lineHeight: 1, fontVariantNumeric: "tabular-nums" }}>{sc.total}</span>
        <span className="col" style={{ gap: 0, minWidth: 0 }}><b className="small">Content Score</b><span className="tiny dim">for “{sc.keyword}” · SEO {sc.seo} · AI answers {sc.ai}</span></span>
        <button className="btn ghost small" style={{ marginLeft: "auto" }} disabled={busy} onClick={onAgain} title="After you edit the draft, score it again">{busy ? "Scoring…" : "Score again"}</button>
      </div>
      {sc.missing.length > 0 && <span className="tiny"><span className="dim">Missing terms: </span>{sc.missing.join(", ")}</span>}
      {sc.low.length > 0 && <span className="tiny"><span className="dim">Use more: </span>{sc.low.join(", ")}</span>}
      {sc.questions.length > 0 && <span className="tiny"><span className="dim">Not answered yet: </span>{sc.questions.join(" · ")}</span>}
    </div>
  );
}
