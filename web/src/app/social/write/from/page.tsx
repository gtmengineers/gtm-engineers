"use client";
// LinkedIn › Write a post › Start from a webinar or podcast, or from what you shipped (from Corey Haines'
// social skill: content atoms; ship posts). Paste the transcript or the release notes; your AI finds the posts in it
// (5 to 10 moments that stand alone, or the one change customers will notice, pain first). Check them, then add them to
// Drafts: they take the next free slots, so they spread over the coming weeks.
import { Suspense, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { PageHeader } from "@/components/ui";
import { gtm } from "@/lib/gtm";
import { writeFormat } from "@/lib/write";

type Src = "talk" | "ship";
type Atom = { type: string; moment?: string; at?: string; day?: number; text: string; firstComment?: string };
const TYPE: Record<string, string> = { quote: "Quote", story: "Story", tip: "Tip", contrarian: "Hot take", number: "Number", "behind-the-scenes": "Behind the scenes" };

export default function Page() { return <AgentPage agent="social"><Suspense><From /></Suspense></AgentPage>; }

function From() {
  const sp = useSearchParams(); const router = useRouter();
  const src: Src = sp.get("src") === "ship" ? "ship" : "talk";
  const [text, setText] = useState(""); const [name, setName] = useState(""); const [pain, setPain] = useState(""); const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState(""); const [unmet, setUnmet] = useState<string[]>([]);
  const [atoms, setAtoms] = useState<(Atom & { on: boolean })[] | null>(null);
  const [ship, setShip] = useState<{ change: string; others: string[]; post: string; update: { title: string; body: string; subjects: string[]; preview: string } } | null>(null);
  const [sent, setSent] = useState<"" | "drafts" | "both">("");
  const swap = (s: Src) => { setAtoms(null); setShip(null); setSent(""); setErr(""); router.replace(`/social/write/from?src=${s}`); };
  const file = (f?: File) => { if (!f) return; f.text().then((t) => { setText(t.replace(/^WEBVTT.*$/m, "").replace(/^\d+\s*$/gm, "").replace(/\n{3,}/g, "\n\n").slice(0, 80_000)); if (!name) setName(f.name.replace(/\.[a-z0-9]+$/i, "")); }); };
  const go = async () => {
    setBusy(true); setErr(""); setUnmet([]); setSent("");
    try {
      if (src === "talk") {
        const r = await writeFormat("content-atoms", { kind: "text", title: name || "A recording", text, url: link || undefined });
        setAtoms((Array.isArray(r.out?.atoms) ? r.out.atoms : []).map((a: Atom) => ({ ...a, on: true })).sort((a: Atom, b: Atom) => (a.day ?? 0) - (b.day ?? 0))); setUnmet(r.failed);
      } else {
        const r = await writeFormat("ship-post", { kind: "text", title: "What we shipped", text: `What was annoying before, and what's different now (the team's words): ${pain || "not given"}\n${link ? `Link: ${link}\n` : ""}\nThe changes:\n${text}` });
        setShip({ change: String(r.out?.change ?? ""), others: Array.isArray(r.out?.others) ? r.out.others.map(String) : [], post: String(r.out?.post ?? ""), update: { title: String(r.out?.update?.title ?? "What's new"), body: String(r.out?.update?.body ?? ""), subjects: Array.isArray(r.out?.update?.subjects) ? r.out.update.subjects.map(String) : [], preview: String(r.out?.update?.preview ?? "") } }); setUnmet(r.failed);
      }
    } catch (e) { setErr((e as Error)?.message || "Couldn't write them"); }
    setBusy(false);
  };
  const picked = atoms?.filter((a) => a.on) ?? [];
  const ready = text.trim().length > (src === "talk" ? 400 : 20);
  return (
    <>
      <PageHeader title={src === "talk" ? "Posts from a webinar or podcast" : "Posts from what you shipped"}
        sub={src === "talk" ? "Paste the transcript. Your AI finds the 5 to 10 moments that stand on their own and writes a post for each." : "Paste release notes, a changelog or commit messages. Your AI picks the one change customers will notice."}
        actions={<div className="chips"><button className={src === "talk" ? "on" : ""} onClick={() => swap("talk")}>Webinar or podcast</button><button className={src === "ship" ? "on" : ""} onClick={() => swap("ship")}>What you shipped</button></div>} />
      {!atoms && !ship && <div className="vcard" style={{ gap: 12 }}>
        {src === "talk" && <input className="input" placeholder="Name of the webinar, podcast or talk (and who spoke)" value={name} onChange={(e) => setName(e.target.value)} />}
        <textarea className="input" rows={12} placeholder={src === "talk" ? "Paste the transcript here" : "Paste release notes, a changelog or commit messages"} value={text} onChange={(e) => setText(e.target.value)} />
        <div className="row small" style={{ gap: 8, flexWrap: "wrap" }}>
          <label className="btn small ghost"><input type="file" hidden accept=".txt,.vtt,.srt,.md" onChange={(e) => file(e.target.files?.[0])} />Upload a file</label>
          <span className="dim tiny">{src === "talk" ? ".txt, .vtt or .srt" : ".txt or .md"}{text ? ` · ${Math.round(text.split(/\s+/).length / 100) / 10}K words` : ""}</span>
        </div>
        {src === "ship" && <label className="small col" style={{ gap: 4 }}>In one sentence: what was annoying before, and what's different now?<input className="input" placeholder="Sending invoices to your accountant meant copying them by hand. Now it's one click." value={pain} onChange={(e) => setPain(e.target.value)} /></label>}
        <input className="input" placeholder={src === "talk" ? "Link to the recording (optional, goes in the first comment)" : "Link to try it (optional)"} value={link} onChange={(e) => setLink(e.target.value)} />
        <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>
          {!ready && text.trim() && <span className="small dim">{src === "talk" ? "Paste at least a few paragraphs" : "Paste a little more"}</span>}
          <button className="btn primary" disabled={busy || !ready} title={ready ? undefined : src === "talk" ? "Paste the transcript first" : "Paste what you shipped first"} onClick={go}>{busy ? <><span className="spin" />Your AI is reading it…</> : src === "talk" ? "Find the posts" : "Write the post"}</button>
        </div>
      </div>}
      {err && <div className="nudge small" role="alert">{err}</div>}
      {unmet.length > 0 && <div className="nudge small">Check before posting: {unmet.join("; ")}</div>}
      {atoms && <>
        <div className="row small" style={{ gap: 8, margin: "4px 0 12px" }}><span className="dim">{atoms.length} posts from {name || "the recording"}. Untick any you don't want.</span><span className="grow" /><button className="btn ghost small" onClick={() => setAtoms(null)}>Start again</button></div>
        <div className="lst">{atoms.map((a, i) => (
          <div key={i} className={`vcard ${a.on ? "" : "muted"}`} style={{ gap: 8, opacity: a.on ? 1 : 0.55 }}>
            <div className="row small" style={{ gap: 8 }}>
              <input type="checkbox" checked={a.on} aria-label="Use this post" onChange={(e) => setAtoms(atoms.map((x, k) => (k === i ? { ...x, on: e.target.checked } : x)))} />
              <span className="tag mute">{TYPE[a.type] ?? a.type}</span>{a.day ? <span className="tiny dim">Day {a.day}</span> : null}
              {a.moment && <span className="tiny dim grow" style={{ minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={a.moment}>{a.at ? `${a.at} · ` : ""}“{a.moment}”</span>}
            </div>
            <textarea className="input small" rows={Math.min(14, a.text.split("\n").length + 2)} value={a.text} onChange={(e) => setAtoms(atoms.map((x, k) => (k === i ? { ...x, text: e.target.value } : x)))} />
          </div>))}</div>
        <div className="row" style={{ justifyContent: "flex-end", gap: 8, marginTop: 12 }}>
          {sent ? <button className="btn" onClick={() => router.push("/social/posts")}>Open Drafts</button>
            : <button className="btn primary" disabled={!picked.length} title="They take the next free slots, so they spread out" onClick={() => { gtm.addDrafts(picked.map((a) => ({ title: a.text.split("\n")[0] ?? "", text: a.text, from: name || "a recording", pillar: TYPE[a.type] ?? "Webinar", firstComment: a.firstComment || (link ? link : undefined) }))); setSent("drafts"); }}>Add {picked.length} to Drafts</button>}
        </div>
      </>}
      {ship && <>
        <div className="row small" style={{ gap: 8, margin: "4px 0 12px" }}><span><span className="dim">The change:</span> {ship.change}</span><span className="grow" /><button className="btn ghost small" onClick={() => setShip(null)}>Start again</button></div>
        <div className="vcard" style={{ gap: 8 }}><b className="small">LinkedIn post</b><textarea className="input small" rows={12} value={ship.post} onChange={(e) => setShip({ ...ship, post: e.target.value })} /></div>
        <div className="vcard" style={{ gap: 8, marginTop: 12 }}>
          <b className="small">Newsletter: {ship.update.title}</b>
          <div className="tiny dim">Subject lines: {ship.update.subjects.join(" · ")}{ship.update.preview ? ` · Preview: ${ship.update.preview}` : ""}</div>
          <textarea className="input small" rows={10} value={ship.update.body} onChange={(e) => setShip({ ...ship, update: { ...ship.update, body: e.target.value } })} />
        </div>
        {ship.others.length > 0 && <details className="tiny dim" style={{ marginTop: 8 }}><summary>Also shipped: {ship.others.length} other change{ship.others.length === 1 ? "" : "s"} (one post each would read like a changelog)</summary><ul style={{ margin: "6px 0 0", paddingLeft: 18 }}>{ship.others.map((o, i) => <li key={i}>{o}</li>)}</ul></details>}
        <div className="row" style={{ justifyContent: "flex-end", gap: 8, marginTop: 12 }}>
          {sent ? <button className="btn" onClick={() => router.push("/social/posts")}>Open Drafts</button>
            : <button className="btn primary" onClick={() => { gtm.addDrafts([{ title: ship.post.split("\n")[0] ?? ship.change, text: ship.post, from: "what you shipped", pillar: "Product" }]); gtm.addNlIdea(`${ship.update.title}: ${ship.update.body.slice(0, 2000)}${ship.update.subjects.length ? `\n\nSubject lines: ${ship.update.subjects.join(" / ")}` : ""}`); setSent("both"); }} title="The post goes to Drafts; the section goes into your next newsletter issue's ideas">Add the post and the newsletter section</button>}
        </div>
      </>}
    </>
  );
}
