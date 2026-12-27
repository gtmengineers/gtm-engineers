"use client";
// ---------------------------------------------------------------------------------------------------------- Repurpose
// .
// . Three steps on screen: pick formats,
// check each draft, send it where it's published. Live, each format is written by the customer's own AI with its own
// skill (pipeline/write/skills.ts): the LinkedIn post, the carousel (angle first, then slides, then made in Infographics
// in the brand's look), a 30–60 s video script with captions, a 250–400 word newsletter section with subject lines, an
// X thread. Demo keeps the stand-ins built from the post's headings.
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { act, helpers, REPURPOSE_KINDS, REPURPOSE_LABEL } from "@/lib/store";
import { gtm, useGtm } from "@/lib/gtm";
import { Skel, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { isLive } from "@/lib/mode";
import { brandLookId } from "@/lib/ig-looks";
import { blocksToMarkdown } from "@/lib/markdown";
import { writeFormat, type FormatId } from "@/lib/write";
import type { Page, Repurpose, RepurposeKind } from "@/lib/types";

export const canRepurpose = (p: Page) => !!p.repurpose?.length || ["approved", "pr", "published"].includes(p.state);
export const repurposed = (p: Page) => (p.repurpose ?? []).filter((r) => r.state !== "draft").length;

const ICON: Record<RepurposeKind, string> = { "li-post": "at", "li-carousel": "layers", video: "video", newsletter: "mail", ads: "image", "x-thread": "list", "ig-carousel": "layers" };
const WHERE: Record<RepurposeKind, string> = { "li-post": "LinkedIn", "li-carousel": "Infographics", video: "Creatives", newsletter: "Newsletter", ads: "Creatives", "x-thread": "", "ig-carousel": "" };
const NEXT: Record<RepurposeKind, string> = {
  "li-post": "Goes to LinkedIn drafts for your review", "li-carousel": "Slides are drawn in Infographics in your brand's look",
  video: "A presenter video is made in Creatives, with captions", newsletter: "Added as a section of your next issue",
  ads: "An ad set is made in Creatives", "x-thread": "Copy it to X", "ig-carousel": "Copy it",
};
const FORMAT: Partial<Record<RepurposeKind, FormatId>> = { "li-post": "linkedin-post", "li-carousel": "carousel", video: "short-video", newsletter: "newsletter-section", "x-thread": "x-thread" };
const lines = (t: string) => t.split("\n").map((x) => x.trim()).filter(Boolean);

/** What the AI returned, as text people can edit. */
export function textOf(kind: RepurposeKind, d: any): string {
  if (!d) return "";
  if (kind === "li-post") return String(d.text ?? "");
  if (kind === "li-carousel") return (d.slides ?? []).map((s: any, i: number) => `Slide ${i + 1}: ${(s.texts ?? []).join(" | ")}`).join("\n");
  if (kind === "video") return (d.beats ?? []).map((b: any) => String(b.say ?? "")).join("\n");
  if (kind === "newsletter") return [d.title, d.body].filter(Boolean).join("\n\n");
  if (kind === "x-thread") return (d.posts ?? []).join("\n\n");
  return "";
}

export function RepurposeTab({ p }: { p: Page }) {
  const g = useGtm(); const [, tick] = useState(0);
  const list = p.repurpose ?? [];
  const pending = list.some((r) => r.readyAt > Date.now());
  useEffect(() => { if (!pending) return; const t = setInterval(() => tick((n) => n + 1), 700); return () => clearInterval(t); }, [pending]); // local-only
  const title = p.outline?.title ?? p.planTitle ?? p.keyword;
  const on = (k: RepurposeKind) => list.some((r) => r.kind === k);
  const kinds = [...REPURPOSE_KINDS, ...list.map((r) => r.kind).filter((k) => !REPURPOSE_KINDS.includes(k))];
  const brand = g.creatives.brand; const color = brand?.colors?.[0] ?? "var(--acc)";
  const author = g.social.accounts?.profile?.name ?? "You";
  const site = helpers.state().context?.site;
  const url = `https://${site ?? "your-site.com"}${p.action === "improve" && p.url ? p.url : `/guides/${p.keyword.replace(/\s+/g, "-")}`}`;

  // Live: each format being written gets written once, by the customer's AI with its skill.
  const started = useRef(new Set<string>());
  useEffect(() => {
    if (!isLive()) return;
    for (const r of list) {
      const f = FORMAT[r.kind]; const key = `${p.id}:${r.kind}`;
      if (!r.writing || !f || started.current.has(key)) continue;
      started.current.add(key);
      const md = blocksToMarkdown(helpers.current(p).blocks, { links: [] });
      void writeFormat(f, { kind: "page", title, text: md, url }, { extra: r.data?.useAngle ? `Use this angle: ${r.data.useAngle}` : undefined })
        .then((w) => act.setRepurpose(p.id, r.kind, { writing: false, data: w.out, text: textOf(r.kind, w.out), unmet: w.failed.length ? w.failed : undefined, facts: w.facts, error: undefined }))
        .catch((e) => act.setRepurpose(p.id, r.kind, { writing: false, error: (e as Error)?.message || "Couldn't write it" }))
        .finally(() => started.current.delete(key));
    }
  }, [list, p, title, url]);

  const send = (r: Repurpose) => {
    if (r.kind === "li-post") {
      const id = gtm.fromPage(title, r.text, "text", title);
      act.markRepurpose(p.id, r.kind, "sent", id, `/social/write?id=${id}`, "LinkedIn drafts");
    } else if (r.kind === "li-carousel") {
      // Demo and live take the same path (the demo once sent a text draft instead, so walks never saw this one).
      {
        const slides = r.data?.slides ?? lines(r.text).map((x) => ({ texts: x.replace(/^Slide \d+:\s*/, "").split(" | ") }));
        const text = [`Carousel for: ${title}`, `Angle: ${r.data?.angles?.[r.data?.picked ?? 0]?.angle ?? ""}`, ...slides.map((s: any, i: number) => `Slide ${i + 1}: ${(s.texts ?? []).join(" — ")}`), `Post text: ${r.data?.post ?? ""}`, `Full article: ${url}`].join("\n");
        const lookId = g.social.igLooks?.[0] ? brandLookId(g.social.igLooks[0].id) : "minimal"; // the main style (it was the bare id, so the style was never used)
        const plan = { title, slides: slides.map((s: any, i: number) => ({ role: i === 0 ? "cover" : i === slides.length - 1 ? "closing" : "point", texts: (s.texts ?? []).map(String).filter(Boolean), arrangement: i === 0 ? "Big headline, subline below" : i === slides.length - 1 ? "The takeaway large, the next step under it" : "Headline on top, body below, following the slide's layout", ...(s.layout ? { layout: String(s.layout) } : {}) })) } as const;
        // The LinkedIn post already made from this page and waiting for slides (a customer, 4 Dec: a carousel post from
        // this page had no slides, and the carousel made here was a separate thing): the slides go on that post.
        const postId = (p.repurpose ?? []).find((x) => x.kind === "li-post")?.postId;
        const post = postId ? g.social.posts.find((x) => x.id === postId && x.state !== "posted" && !x.infographicId && (x.kind === "carousel" || x.kind === "image")) : undefined;
        const id = gtm.newIg({ source: { kind: "text", text, ...(post ? { postId: post.id } : {}) }, lookId, kind: "carousel", plan: plan as any });
        act.markRepurpose(p.id, r.kind, "sent", undefined, `/social/infographics?id=${id}`, "Infographics");
        location.assign(`/social/infographics?id=${id}`);
      }
    } else if (r.kind === "newsletter") {
      const d = r.data;
      gtm.addNlIdea(d ? `${d.title}: ${String(d.body ?? "").slice(0, 2000)}${d.subjects?.length ? `\n\nSubject lines: ${d.subjects.join(" / ")}` : ""}` : `${lines(r.text)[0]}: ${lines(r.text)[1] ?? ""}`.slice(0, 280));
      act.markRepurpose(p.id, r.kind, "sent", undefined, "/newsletter", "the next newsletter issue");
    } else if (r.kind === "video") {
      const script = r.data?.beats ? r.data.beats.map((b: any) => b.say).join(" ") : lines(r.text).join(" ");
      const href = `/creatives/presenter?script=${encodeURIComponent(script)}`;
      act.markRepurpose(p.id, r.kind, "sent", undefined, href, "Creatives › Presenter video"); location.assign(href);
    } else if (r.kind === "ads") {
      const href = `/creatives/sets?idea=${encodeURIComponent(lines(r.text).join(" · "))}`;
      act.markRepurpose(p.id, r.kind, "sent", undefined, href, "Creatives › a new ad set"); location.assign(href);
    } else { void navigator.clipboard?.writeText(r.text).catch(() => {}); act.markRepurpose(p.id, r.kind, "copied"); }
  };
  const verb: Record<RepurposeKind, string> = { "li-post": "Send to LinkedIn drafts", "li-carousel": "Make the slides", video: "Make the video", newsletter: "Add to the next issue", ads: "Make the ad set", "x-thread": "Copy", "ig-carousel": "Copy" };

  return (
    <div className="col" style={{ gap: 16 }}>
      <ol className="rp-steps small" aria-label="How it works"><li className="on">Pick formats</li><li className={list.length ? "on" : ""}>Check each draft</li><li className={repurposed(p) ? "on" : ""}>Send it where it&apos;s published</li></ol>
      <div className="rp-pick">
        <span className="small dim">Turn this post into</span>
        <div className="chips" role="group" aria-label="Formats">{kinds.map((k) => (
          <button key={k} className={on(k) ? "on" : ""} aria-pressed={on(k)} onClick={() => (on(k) ? act.removeRepurpose(p.id, k) : act.addRepurpose(p.id, k))}><Icon name={ICON[k]} size={13} />{REPURPOSE_LABEL[k]}</button>))}</div>
        <span className="grow" /><span className="tiny dim" title="LinkedIn drafts wait for your review there; slides, the video and the ad set are made where you see the cost first">Nothing goes out from here</span>
      </div>
      {!list.length ? <div className="small dim">Pick a format above.</div> : <div className="rpgrid">{list.map((r) => <Card key={r.kind} p={p} r={r} title={title} color={color} author={author} onSend={() => send(r)} verb={verb[r.kind]} />)}</div>}
    </div>
  );
}

function Card({ p, r, title, color, author, onSend, verb }: { p: Page; r: Repurpose; title: string; color: string; author: string; onSend: () => void; verb: string }) {
  const [edit, setEdit] = useState(false);
  const writing = r.writing || r.readyAt > Date.now(); const sent = r.state === "sent";
  const L = lines(r.text);
  const remake = (useAngle?: string) => isLive() && FORMAT[r.kind] ? act.setRepurpose(p.id, r.kind, { writing: true, error: undefined, unmet: undefined, data: useAngle ? { useAngle } : undefined }) : act.remakeRepurpose(p.id, r.kind);
  return (
    <div className="rpcard">
      <div className="spread"><b className="row" style={{ gap: 6 }}><Icon name={ICON[r.kind]} size={14} />{REPURPOSE_LABEL[r.kind]}</b>
        {writing ? <Status tone="mute">{isLive() ? "Your AI is writing" : "Making"}</Status> : sent ? <Status tone="good">In {WHERE[r.kind]}</Status> : r.state === "copied" ? <Status tone="good">Copied</Status> : null}</div>
      {writing ? <div className="col" style={{ gap: 8, padding: "4px 0" }}><Skel h={120} r={8} /><Skel w="80%" /></div>
        : r.error ? <div className="small" role="alert"><span style={{ color: "var(--bad)" }}>{r.error}</span></div>
        : edit ? <textarea className="input rptext" aria-label={`${REPURPOSE_LABEL[r.kind]} text`} rows={10} value={r.text} onChange={(e) => act.editRepurpose(p.id, r.kind, e.target.value)} />
        : <Preview r={r} L={L} title={title} color={color} author={author} onAngle={(a) => remake(a)} />}
      {!writing && r.unmet?.length ? <div className="tiny dim">Rules your AI didn&apos;t meet: {r.unmet.join("; ")}</div> : null}
      {!writing && <div className="tiny dim">{NEXT[r.kind]}</div>}
      {!writing && <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {!sent && !r.error && <button className="btn ghost small" onClick={() => setEdit(!edit)}>{edit ? "Done" : "Edit"}</button>}
        {!sent && <button className="btn ghost small" title="Write it again from the post" onClick={() => remake()}>{r.error ? "Try again" : "Remake"}</button>}
        {sent && r.href ? <Link className="btn small" href={r.href}>Open in {WHERE[r.kind]}</Link> : !r.error && <button className="btn small" disabled={!r.text.trim()} onClick={onSend}>{r.state === "copied" ? "Copy again" : verb}</button>}
      </div>}
    </div>
  );
}

/** Each format the way it will look. */
function Preview({ r, L, title, color, author, onAngle }: { r: Repurpose; L: string[]; title: string; color: string; author: string; onAngle: (angle: string) => void }) {
  const d = r.data;
  if (r.kind === "li-post") return (
    <div className="rp-li"><div className="row" style={{ gap: 8 }}><span className="rp-av">{author.slice(0, 1)}</span><span className="col" style={{ gap: 0 }}><b className="small">{author}</b><span className="tiny dim">now · LinkedIn</span></span></div>
      <div className="rp-litext">{r.text}</div></div>);
  if (r.kind === "li-carousel" || r.kind === "ig-carousel") {
    const slides: string[][] = d?.slides ? d.slides.map((s: any) => (s.texts ?? []).map(String)) : L.map((x) => [x.replace(/^Slide \d+:\s*/, "")]);
    const angles: { angle: string; why?: string }[] = Array.isArray(d?.angles) ? d.angles : [];
    return <div className="col" style={{ gap: 8 }}>
      {angles.length > 0 && <div className="rp-angles small">
        <span className="tiny dim">What it says</span>
        {angles.map((a, i) => <button key={i} type="button" className={`rp-angle ${i === (d.picked ?? 0) ? "on" : ""}`} title={a.why} disabled={i === (d.picked ?? 0)} onClick={() => onAngle(a.angle)}>{i === (d.picked ?? 0) ? <Icon name="check" size={12} /> : null}{a.angle}</button>)}
      </div>}
      <div className="rp-slides" aria-label={`${slides.length} slides`}>{slides.map((s, i) => (
        <div key={i} className="rp-slide" style={i === 0 ? { background: color, color: "#fff" } : undefined}><span className="tiny" style={{ opacity: 0.7 }}>{i + 1}/{slides.length}</span><b>{s[0]}</b>{s[1] && <span className="tiny">{s.slice(1).join(" ")}</span>}</div>))}</div>
    </div>;
  }
  if (r.kind === "video") {
    if (d?.beats) return <div className="rp-video"><div className="rp-phone" style={{ background: `linear-gradient(160deg, ${color}, #111)` }}><span className="rp-cap">{d.beats[0]?.caption}</span><Icon name="video" size={18} /></div>
      <ol className="rp-lines">{d.beats.map((b: any, i: number) => <li key={i}><span className="tiny dim">{b.at}</span> {b.say}{b.screen ? <span className="tiny dim"> · {b.screen}</span> : null}</li>)}<li className="tiny dim">{Math.round(d.beats.map((b: any) => String(b.say ?? "")).join(" ").split(/\s+/).length / 2.5)} s · 9:16 · captions burned in</li></ol></div>;
    return (
      <div className="rp-video"><div className="rp-phone" style={{ background: `linear-gradient(160deg, ${color}, #111)` }}><span className="rp-cap">{(L[0] ?? "").split(/\s+/).slice(0, 8).join(" ")}…</span><Icon name="video" size={18} /></div>
        <ol className="rp-lines">{L.map((x, i) => <li key={i}>{x}</li>)}<li className="tiny dim">About {Math.max(10, Math.round(r.text.split(/\s+/).length / 2.6))} s · 9:16 · a presenter says it, with captions</li></ol></div>);
  }
  if (r.kind === "newsletter") {
    if (d?.body) return <div className="rp-nl">
      {Array.isArray(d.subjects) && <div className="tiny dim">Subject: <b>{d.subjects[0]}</b>{d.subjects.length > 1 ? ` · or ${d.subjects.slice(1).join(" · ")}` : ""}</div>}
      <b>{d.title}</b>{String(d.body).split(/\n\n+/).map((x, i) => <p key={i} className="small" style={{ whiteSpace: "pre-wrap" }}>{x}</p>)}
      <span className="tiny dim">{String(d.body).split(/\s+/).length} words</span></div>;
    return <div className="rp-nl"><b>{L[0]}</b>{L.slice(1, -1).map((x, i) => <p key={i} className="small">{x}</p>)}<span className="rp-nlbtn" style={{ background: color }}>Read the guide</span></div>;
  }
  if (r.kind === "ads") return (
    <div className="rp-ads">{L.slice(0, 3).map((x, i) => <div key={i} className="rp-ad" style={{ borderTopColor: color }}><b className="small">{x}</b><span className="tiny dim">{title.split(/[:|]/)[0]}</span></div>)}</div>);
  return <div className="rp-thread">{r.text.split(/\n\n+/).map((x, i) => <p key={i} className="small">{x}</p>)}</div>;
}
