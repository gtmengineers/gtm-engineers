"use client";
import { everyVisible } from "@/lib/poll";
// The post composer: the post and its LinkedIn preview in the middle (AI edits go to the customer's Claude), a slim
// right panel with properties, image, checks and history. Red checks block Approve. The format is a switch above the
// text, and "Start from" hands an idea, a page on the site or a viral post to their Claude. A blank post becomes a
// draft the first time you type.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";
import { AgentPage, AttachedCreative, Avatar, ClaudeGate, downloadPng, LinkedInPreview, PostInfographic, PostStatus } from "@/components/gtm-ui";
import { PageHeader, Skel, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { soFar } from "@/components/shell";
import { isLive } from "@/lib/mode";
import { atLabel, cantSend, ideaPool, gtm, nextFreeSlot, slidesOfPost, slotLabel, team, useGtm, whoOf, type Post } from "@/lib/gtm";
import { authorChoices, authorGone, authorOf, authorValue, goesOutAs } from "@/lib/gtm/li-author";
import { blankIn } from "@/lib/article";
import { downloadUrl } from "@/lib/infographic";
import { copyText, useLinkedInPeople } from "@/app/connections/linkedin-who";
import { newCreative } from "@/lib/gtm-kit";
import { helpers } from "@/lib/store";
import { UsedFacts } from "@/components/used-facts";
import { fromPost } from "@/lib/infographic";

const EDITS = ["Rewrite the hook", "Make it shorter", "Add a story", "Add proof"];
const KINDS: [Post["kind"], string][] = [["text", "Text"], ["image", "Image"], ["carousel", "Carousel"], ["poll", "Poll"]];

export default function Write() { return <AgentPage agent="social"><Suspense><Composer /></Suspense></AgentPage>; }

function Composer() {
  const g = useGtm(); const router = useRouter(); const sp = useSearchParams(); const id = sp.get("id");
  // From an open slot in the week view: start as that person, in that slot.
  const slotAcct = (sp.get("account") ?? "profile") as Post["account"]; const slotAt = sp.get("at");
  const real = g.social.posts.find((x) => x.id === id);
  const [kind, setKindNew] = useState<Post["kind"]>("text");
  const blank: Post = { id: "", title: "New post", angle: "story", from: "You", pillar: "Your idea", kind, account: slotAcct, slot: slotAt ?? undefined, text: "", state: "review", flags: [], log: [] };
  const p = real ?? blank; const isNew = !real;
  const [mobile, setMobile] = useState(true); const [text, setText] = useState(p.text);
  // What the store last had from this screen: only a change from elsewhere (the AI, another tab) replaces what you type,
  // so text typed while the new draft's address swaps in is never lost.
  const sent = useRef(p.text); const pid = useRef(real?.id); const textNow = useRef(text); textNow.current = text;
  const saveT = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => { if (real) pid.current = real.id; if (real && real.text !== sent.current) { sent.current = real.text; setText(real.text); } }, [real?.id, real?.text]); // eslint-disable-line react-hooks/exhaustive-deps
  const flush = () => { clearTimeout(saveT.current); const v = textNow.current; if (pid.current && v !== sent.current) { sent.current = v; gtm.editPost(pid.current, v); } };
  useEffect(() => () => flush(), []); // eslint-disable-line react-hooks/exhaustive-deps
  const made = useRef(false);
  usePostResult(real);
  const li = useLinkedInPeople();
  if (id && !real) return <><PageHeader back={["/social/posts", "Posts"]} title={<Skel w={320} h={24} />} /><Skel h={320} r={12} /></>;
  const busy = p.state === "writing" || p.state === "waiting_claude";
  // The first keystroke turns the blank post into a draft, so nothing is saved for an empty visit; after that it saves
  // as you type. Typing while your AI writes it makes it yours (the AI's draft won't replace it).
  const type = (v: string) => {
    setText(v); textNow.current = v;
    if (isNew && v.trim() && !made.current) { made.current = true; const nid = gtm.writeNew(kind, slotAcct, v); pid.current = nid; sent.current = v; if (slotAt) gtm.moveSlot(nid, slotAt); router.replace(`/social/write?id=${nid}`); return; }
    if (busy && pid.current) gtm.takeOver(pid.current);
    clearTimeout(saveT.current); saveT.current = setTimeout(flush, 700);
  };
  const red = p.flags.filter((f) => f.level === "red" && !f.done).length;
  // what stops Approve, said once, next to the button. A blank never goes out; nor does a picture LinkedIn
  // can't get (it would have gone out as text alone).
  const blankAt = blankIn(text); const noSend = cantSend(g, { ...p, text });
  const page = p.account === "page";
  // Polls and page posts are kept ready for him to post himself (LinkedIn doesn't let apps post either).
  const byHand = page || p.kind === "poll";
  // Live: is the LinkedIn this post goes out through really working? (Connections asks LinkedIn every hour.)
  const liPerson = isLive() && !page ? li.all?.people.find((x) => x.person === p.account) : undefined;
  // The person or page this post was approved for isn't connected any more: never sent as anyone else.
  const gone = isLive() && !page && authorGone(p, li.all);
  const liBroken = isLive() && !page && !!li.all && (p.postAs ? gone : !liPerson || liPerson.status !== "active");
  const liWhy = gone ? `${p.postAs?.name || "Who it was approved for"} isn't connected any more · reconnect it, or choose who it posts as under Properties` : !liPerson ? "LinkedIn isn't connected" : liPerson.error ?? "LinkedIn stopped accepting this connection";
  // A failure from a LinkedIn sign-in that has since been fixed (a customer, 4 Dec: "Connect again" while connected).
  const liReason = !!p.failed && (!!p.failed.reconnect || /signed you out|reconnect|isn.t connected|stopped accepting/i.test(p.failed.reason));
  const liFixed = liReason && !page && (isLive() ? !!li.all && !liBroken : g.social.accounts.profile.connected);
  // Why Post again is off, said where the button is (it was greyed with no reason).
  const againStop = busy ? "Your AI is writing" : !text.trim() ? "Write something first" : blankAt ? `Fill the blank: ${blankAt}` : noSend ? noSend : red > 0 ? "Clear the red checks first" : gone ? "Choose who it posts as" : "";
  const del = () => { if (!confirm(p.state === "posted" ? "Delete this post here? It stays on LinkedIn." : "Delete this post?")) return; gtm.removePost(p.id); router.push("/social/posts"); };
  const editing = !!p.editing;
  const commit = flush;
  const setKind = (k: Post["kind"]) => (isNew ? setKindNew(k) : gtm.setKind(p.id, k));
  const posted = p.state === "posted";
  const posting = p.state === "scheduled" && !!p.slot && p.slot <= new Date().toISOString() && isLive();
  const action = posting ? <span className="row small dim" style={{ gap: 8 }}><span className="spin" />Posting…</span>
    : p.state === "scheduled" ? <><button className="btn" onClick={() => gtm.unschedule(p.id)}>Unschedule</button><button className="btn" disabled={!!blankAt || !!noSend || gone} title={gone ? "Choose who it posts as" : blankAt ? `Fill the blank first: ${blankAt}` : noSend ?? "Posts it now"} onClick={() => { commit(); gtm.postNow(p.id); }}>Post now</button></>
    : posted ? <><span className="row small" style={{ gap: 8 }}><Status tone="good">Posted ✓</Status>{p.postUrl && <a className="lnk" href={p.postUrl} target="_blank" rel="noreferrer">See on LinkedIn</a>}</span>{p.stats && <Link className="btn" href="/social/analytics">See results</Link>}</>
    : p.state === "ready" ? <button className="btn" title="Back to drafts to change it" onClick={() => gtm.unschedule(p.id)}>Back to drafts</button>
    : p.failed?.reconnect && liBroken ? <Link className="btn primary" href="/connections#linkedin" title="It goes out by itself once LinkedIn is reconnected">Reconnect LinkedIn</Link>
    : p.failed ? <><button className="btn primary" disabled={!!againStop} title={againStop || "Posts it now"} onClick={() => { commit(); gtm.postAgain(p.id); }}>Post again</button>{!!p.slot && p.slot > new Date().toISOString() && <button className="btn" disabled={!!againStop} title={againStop || undefined} onClick={() => { commit(); gtm.approvePost(p.id); }}>Approve and schedule for {slotLabel(p.slot)}</button>}</>
    : (() => {
      const stop = busy || editing ? "Your AI is writing" : !text.trim() ? "Write something first" : blankAt ? `Fill the blank: ${blankAt}` : noSend ? noSend : red > 0 ? "Clear the red checks first" : gone ? "Choose who it posts as" : "";
      const to = page ? "Company page · you post it" : p.kind === "poll" ? "Poll · you post it on LinkedIn" : `Posts as ${goesOutAs(g, p)} · ${slotLabel(p.slot ?? nextFreeSlot(g, p.account))}`;
      // no way to "go ahead and post it". A draft goes out now as well as on the schedule.
      return <span className="row" style={{ gap: 10 }}><span className={`small ${stop ? "dim" : ""}`}>{stop || to}</span>{!byHand && <button className="btn" disabled={!!stop} title={stop || `Posts it on ${goesOutAs(g, p)}'s LinkedIn now`} onClick={() => { if (!confirm(`Post it on ${goesOutAs(g, p)}'s LinkedIn now?`)) return; commit(); gtm.postNow(p.id); }}>Post now</button>}<button className="btn primary" disabled={!!stop} onClick={() => { commit(); gtm.approvePost(p.id); }}>{byHand ? "Approve" : "Approve and schedule"}</button></span>;
    })();
  return (
    <>
      <PageHeader back={["/social/posts", "Posts"]} title={isNew ? "Write a post" : p.title} sub={isNew ? undefined : <span className="row" style={{ gap: 12 }}><PostStatus s={p.state} /><span>{byHand && p.state !== "posted" ? "You post it" : slotLabel(p.slot ?? nextFreeSlot(g, p.account))}</span></span>}
        actions={<>{action}{!isNew && !posting && <button className="btn ghost" title={posted ? "Delete it here (it stays on LinkedIn)" : "Delete this post"} aria-label="Delete post" onClick={del}><Icon name="trash" size={14} /></button>}</>} />
      {!posted && <div className="sxtop">
        <div className="chips" role="group" aria-label="Format">{KINDS.map(([k, l]) => <button key={k} className={p.kind === k ? "on" : ""} disabled={busy} onClick={() => setKind(k)}>{l}</button>)}</div>
        {isNew && <StartFrom kind={kind} />}
      </div>}
      {p.failed && p.state === "review" && <div className="pubfail" role="alert"><Status tone="bad">Couldn&apos;t post</Status>
        <span>{liFixed ? `${atLabel(p.failed.at)}: ${p.failed.reason.replace(/ · (re)?connect.*$/i, "").replace(/ · Connections$/, "")}. LinkedIn is connected again now.` : `${p.failed.reason}${p.failed.reconnect ? " · it goes out by itself once you do" : ""}`}{againStop ? <b> · {againStop}</b> : null}</span>
        {p.failed.reconnect && liBroken ? <Link className="btn small primary" href="/connections#linkedin">Reconnect LinkedIn</Link> : <button className="btn small" disabled={!!againStop} title={againStop || "Posts it now"} onClick={() => { commit(); gtm.postAgain(p.id); }}>Post again</button>}</div>}
      {!p.failed && liBroken && (p.state === "scheduled" || p.state === "review") && text.trim() && <div className="pubfail" role="alert"><Status tone="bad">{p.state === "scheduled" ? "Won't post yet" : "LinkedIn"}</Status><span>{liWhy}</span><Link className="btn small primary" href="/connections#linkedin">Reconnect LinkedIn</Link></div>}
      {p.state === "scheduled" && blankAt && <div className="pubfail" role="alert"><Status tone="bad">Won&apos;t post</Status><span>Fill the blank first: {blankAt}</span></div>}
      {p.kind === "poll" && !posted && p.state !== "ready" && <div className="small dim" style={{ marginBottom: 10 }}>Write the question, then each answer on its own line starting with ◯. LinkedIn doesn&apos;t let apps post polls: once approved, you copy it and post it yourself.</div>}
      {p.state === "ready" && <ReadyToPost p={{ ...p, text }} />}
      {p.state === "waiting_claude" && <div style={{ marginBottom: 20 }}><ClaudeGate what="This post is" />{isLive() && <WriteNow id={p.id} last={p.log[0]?.text} />}<div className="tiny dim" style={{ marginTop: 6 }}>Or write it yourself below</div></div>}
      {p.unmet?.length && p.state === "review" ? <div className="nudge small" style={{ marginBottom: 12 }}><span className="ai">✦</span><span>Rules your AI didn&apos;t meet: {p.unmet.join("; ")}</span></div> : null}
      {/* The preview sits in the right column under Properties, in view while you write. */}
      <div className="ed edwide">
        <div className="edmain">
          <div className="edpaper">
            <textarea className="edwrite" aria-label="Post text" rows={14} disabled={posted} placeholder={busy ? "Your AI is writing it… or write it yourself" : "Write your post"} value={text} onChange={(e) => type(e.target.value)} onBlur={commit} autoFocus={isNew} />
            {busy && <div className="row small dim"><span className="spin" />{p.state === "writing" ? "Your AI is writing" : "Waiting for your AI"} · typing here makes it yours</div>}
            {editing && <div className="row small dim"><span className="spin" />Your AI: {p.editing}{soFar(p.editingAt)} · you can keep editing</div>}
            {!editing && p.prev !== undefined && !posted && <div className="row small dim" style={{ gap: 8 }}><span>Your AI changed it</span><button className="linkbtn" onClick={() => gtm.undoAiEdit(p.id)}>Undo</button></div>}
            <div className="sxbar">
              <div className="row" style={{ gap: 8 }}>{(isNew || !text.trim()) ? <span className="tiny dim">Write something and your AI can rewrite the hook, shorten it, add a story or add proof</span> : EDITS.map((e) => <button key={e} className="btn small" disabled={busy || editing || !text.trim() || posted || isNew} title="Your AI edits it; Undo brings yours back" onClick={() => { commit(); gtm.aiEdit(p.id, e); }}>{e}</button>)}</div>
              <span className="row" style={{ gap: 12, flexWrap: "nowrap" }}>{!busy && <UsedFacts ids={p.facts} end />}<span className="tiny dim">{text.length}/3000</span></span>
            </div>
          </div>
        </div>

        <aside className="edside">
          <div className="edgrp">
            <h3>Properties</h3>
            <div className="prop"><span title="Anyone connected on People, or the company page">Post as</span><span className="row" style={{ gap: 8, flexWrap: "nowrap", minWidth: 0 }}><Avatar name={goesOutAs(g, p)} page={p.account === "page"} size={22} /><select aria-label="Who posts" className="input" disabled={isNew || p.state === "ready"} value={authorValue(p, li.all)} onChange={(e) => { const c = authorOf(e.target.value, li.all); gtm.setAccount(p.id, c.account, c.author); }}>{authorChoices(p, team(g).filter((x) => x.connected || x.id === p.account), li.all).map((x) => <option key={x.value} value={x.value} disabled={x.gone}>{x.name}{x.page ? " (page)" : x.gone ? " (not connected)" : ""}</option>)}<option value="page" disabled={!isLive() && !g.social.accounts.page.connected} title="Kept ready for you to copy and post on the page">Company page (you post it)</option></select></span></div>
            <div className="prop"><span>Slot</span><span>{byHand ? "You post it" : slotLabel(p.slot ?? nextFreeSlot(g, p.account))}</span></div>
            {p.from && <div className="prop"><span>Idea from</span><span className="dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={p.from}>{p.from}</span></div>}
            <div className="prop"><span title="Posted 1 minute after the post. Links in the post get less reach.">1st comment</span><input aria-label="Link goes here" className="input" placeholder="Link goes here" disabled={isNew} value={p.firstComment ?? ""} onChange={(e) => gtm.setFirstComment(p.id, e.target.value)} /></div>
          </div>
          <div className="edgrp">
            <div className="spread"><h3 style={{ margin: 0 }}>Preview</h3><div className="chips"><button className={mobile ? "on" : ""} onClick={() => setMobile(true)}>Mobile</button><button className={!mobile ? "on" : ""} onClick={() => setMobile(false)}>Desktop</button></div></div>
            <div className="edprev" title="LinkedIn folds the post at …see more"><LinkedInPreview p={{ ...p, text }} mobile={mobile} /></div>
          </div>
          {p.infographicId ? (
            <div className="edgrp"><h3>Infographic</h3><Link href={`/social/infographics?id=${p.infographicId}`} title="Edit"><PostInfographic id={p.infographicId} account={p.account} width={250} /></Link>
              <span className="row" style={{ gap: 4 }}><Link className="btn small" href={`/social/infographics?id=${p.infographicId}`}>Edit infographic</Link>{!posted && <button className="btn ghost small" title="Post it without the infographic" onClick={() => gtm.detachInfographic(p.id)}>Remove</button>}</span></div>
          ) : !isNew && !posted && !busy && !p.igOff && p.kind !== "carousel" && <IgSuggest post={{ ...p, text }} />}
          {/*: a carousel is made in one place, the slide maker (Creatives made an ad titled "carousel" that
              couldn't be sent). An older carousel post with a Creatives picture gets the same button. */}
          {!p.infographicId && p.kind === "carousel" && (
            <div className="edgrp"><h3>Slides</h3>{p.creativeId && <><AttachedCreative id={p.creativeId} width={250} /><span className="tiny dim">This picture can&apos;t be sent to LinkedIn as a carousel</span></>}
              <Link className={`btn small ${p.creativeId ? "primary" : ""}`} style={{ alignSelf: "flex-start" }} aria-disabled={isNew} href={isNew ? "#" : `/social/infographics?new&post=${p.id}&kind=carousel`} onClick={() => commit()}>{p.creativeId ? "Make the slides" : "Make carousel"}</Link></div>
          )}
          {!p.infographicId && p.kind === "image" && (
            <div className="edgrp"><h3>Image</h3>{p.creativeId ? <AttachedCreative id={p.creativeId} width={250} /> : <button className="btn small" style={{ alignSelf: "flex-start" }} disabled={isNew} title={isNew ? "Write a line first" : ""} onClick={() => attachImage(p)}>Make image</button>}</div>
          )}
          <div className="edgrp">
            <h3>Checks</h3>
            {p.flags.length === 0 ? <Status tone="mute">{isNew ? "Checks run as you write" : "All clear"}</Status> : p.flags.map((f) => (
              <div key={f.id} className="col" style={{ gap: 8 }}>
                <span className="check" title={f.fix}><Status tone={f.done ? "good" : f.level === "red" ? "bad" : "warn"}>{f.text}</Status></span>
                {!f.done && <span className="row" style={{ gap: 4, paddingLeft: 16 }}><button className="btn small" disabled={editing} onClick={() => { commit(); gtm.fixFlag(p.id, f.id, "claude"); }}>Ask AI to fix</button><button className="btn ghost small" title={f.level === "red" ? "Add proof yourself, or mark it fine" : ""} onClick={() => gtm.fixFlag(p.id, f.id, "ok")}>It&apos;s OK</button></span>}
              </div>))}
          </div>
          {p.log.length > 0 && <div className="edgrp"><h3>History</h3>{p.log.slice(0, 4).map((l, i) => <div key={i} className="tiny dim">{atLabel(l.at)} · {l.text}</div>)}</div>}
        </aside>
      </div>
    </>
  );
  function attachImage(post: Post) {
    // A new creative for this post: Claude's words, the brand's picture, LinkedIn's square size. Opens in Creatives.
    const c = newCreative({ title: post.title, headline: post.title.slice(0, 40), sub: isLive() ? (g.creatives.brand?.logoText || helpers.state().context?.company || "") : "Fernway · contracts in one place", cta: "Learn more", forKind: "post", forId: post.id, sizes: [post.kind === "carousel" ? "carousel" : "li-1x1"] });
    gtm.attachCreative(post.id, c); router.push(`/creatives/c/${c.id}`);
  }
}

/** A company page post, approved: he posts it himself. Copy the text, download the picture, then
 *  "I posted it" (with its link, if he has it). */
function ReadyToPost({ p }: { p: Post }) {
  const g = useGtm(); const [copied, setCopied] = useState(false); const [url, setUrl] = useState(""); const [dl, setDl] = useState(""); const art = useRef<HTMLDivElement>(null);
  const keys = slidesOfPost(g, p); const ig = p.infographicId ? g.social.infographics.find((x) => x.id === p.infographicId) : undefined;
  const v = ig?.versions?.[ig.cur ?? ig.versions.length - 1];
  const file = (k: string) => `/api/infographics/file?k=${encodeURIComponent(k)}`;
  const download = async () => {
    try { if (v?.pdfKey && keys.length > 1) await downloadUrl(file(v.pdfKey), p.title, "pdf"); else for (const [i, k] of keys.entries()) await downloadUrl(file(k), keys.length > 1 ? `${p.title}-${i + 1}` : p.title); setDl(""); }
    catch { setDl("Couldn't download · try again"); }
  };
  return (
    <div className="pubfail" style={{ flexWrap: "wrap" }}>
      <Status tone="good">Ready to post</Status><span>{p.account === "page" ? "on your company page" : "on LinkedIn"}</span>
      <button className="btn small" onClick={async () => setCopied(await copyText(p.text))}>{copied ? "Copied" : "Copy text"}</button>
      {keys.length ? <button className="btn small" onClick={() => void download()}>{keys.length > 1 ? (v?.pdfKey ? "Download carousel (PDF)" : `Download ${keys.length} pictures`) : "Download picture"}</button>
        : p.creativeId ? <button className="btn small" onClick={() => { const svg = art.current?.querySelector("svg") ?? null; const vb = svg?.viewBox.baseVal; void downloadPng(svg, p.title, vb?.width || 1080, vb?.height || 1080); }}>Download picture</button> : null}
      {/* The picture itself, so Download saves this one. */}
      {p.creativeId && !keys.length && <div ref={art} style={{ position: "absolute", left: -10000, top: 0 }} aria-hidden><AttachedCreative id={p.creativeId} width={540} /></div>}
      {dl && <span className="small conn-warn">{dl}</span>}
      <span className="grow" />
      <input className="input" style={{ maxWidth: 240 }} aria-label="The post's link (optional)" placeholder="Its link on LinkedIn (optional)" value={url} onChange={(e) => setUrl(e.target.value)} />
      <button className="btn small primary" onClick={() => gtm.markPosted(p.id, url)}>I posted it</button>
    </div>
  );
}

/** Live: once a post's time has come, the worker posts it on LinkedIn (pipeline/social/publish.ts) and writes the result
 * to the server's copy; check that copy every few seconds until the post shows Posted or Couldn't post. */
function usePostResult(p: Post | undefined) {
  const due = !!p && isLive() && p.state === "scheduled" && !!p.slot && p.slot <= new Date(Date.now() + 60_000).toISOString();
  const id = p?.id;
  useEffect(() => {
    if (!due || !id) return;
    let stop = false;
    const look = () => fetch("/api/state?key=gtm", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => {
      const sp = (j?.doc?.social?.posts ?? []).find((x: Post) => x.id === id) as Post | undefined;
      if (!stop && sp && (sp.state === "posted" || (sp.state === "review" && sp.failed))) gtm.takePostResult(sp);
    }).catch(() => {});
    const stopPoll = everyVisible(look, 6000); void look();
    return () => { stop = true; stopPoll(); };
  }, [due, id]);
}

/** When the post has a shape worth drawing (a list, steps, a fix, numbers), its infographic, already drawn from its words. */
function IgSuggest({ post }: { post: Post }) {
  const router = useRouter(); const d = fromPost(post.text, post.angle);
  if (!d) return null;
  // The content decides the structure, so the suggestion is just "make one"; the style is picked next.
  return (
    <div className="edgrp igsuggest" title={d.why}>
      <span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><span className="ai">✦</span><span className="small grow">Would make a good infographic</span></span>
      <span className="row" style={{ gap: 4 }}>
        <button className="btn small" onClick={() => { gtm.editPost(post.id, post.text); router.push(`/social/infographics?new&post=${post.id}`); }}>Make infographic</button>
        <button className="btn ghost small" onClick={() => gtm.skipInfographic(post.id)}>Not for this post</button>
      </span>
    </div>
  );
}

/** Start from: an idea, a page on your site, or a viral post. Their Claude writes it, then it opens for review. */
function StartFrom({ kind }: { kind: Post["kind"] }) {
  const router = useRouter(); const [open, setOpen] = useState<"" | "idea" | "page">("");
  const ctx = helpers.state().context;
  useEffect(() => {  // close the open menu on a click elsewhere or Escape
    if (!open) return;
    const away = (e: Event) => { if (!(e.target as Element).closest?.(".sxfrom .pop")) setOpen(""); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(""); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  const go = (i: { title: string; from: string; angle: string; pillar: string }) => router.replace(`/social/write?id=${gtm.startFrom(i, kind, "profile")}`);
  const pages = (ctx?.offerings ?? []).slice(0, 5).map((o) => ({ title: o, from: `Your site: ${o}`, angle: /renew/i.test(o) ? "renewals" : /sign/i.test(o) ? "signature" : /templ|clause/i.test(o) ? "templates" : "story", pillar: o }));
  return (
    <div className="row sxfrom">
      <span className="small dim">Start from</span>
      <span className="pop"><button className={`btn small ${open === "idea" ? "on" : ""}`} onClick={() => setOpen(open === "idea" ? "" : "idea")}>An idea</button>
        {open === "idea" && <div className="popmenu" style={{ left: "auto", right: 0 }}>{ideaPool().length === 0 && <span className="tiny dim" style={{ padding: 10 }}>Add what you sell on Brand to get ideas</span>}{ideaPool().map((i) => <button key={i.title} onClick={() => go(i)}><span>{i.title}</span><span className="tiny dim">{i.pillar}</span></button>)}</div>}</span>
      <span className="pop"><button className={`btn small ${open === "page" ? "on" : ""}`} onClick={() => setOpen(open === "page" ? "" : "page")}>A page on your site</button>
        {open === "page" && <div className="popmenu" style={{ left: "auto", right: 0 }}>{pages.length ? pages.map((i) => <button key={i.title} onClick={() => go(i)}><span>{i.title}</span><span className="tiny dim">{ctx?.site}</span></button>) : <span className="tiny dim" style={{ padding: 12 }}>Set up Search to read your site</span>}</div>}</span>
      <Link className="btn small" href="/social/viral">A viral post</Link>
      <Link className="btn small" href="/social/write/from?src=talk" title="Paste a transcript; your AI finds the 5 to 10 posts in it">A webinar or podcast</Link>
      <Link className="btn small" href="/social/write/from?src=ship" title="Paste release notes; a post and a newsletter section about the one change customers will notice">What you shipped</Link>
    </div>
  );
}

/** Live: write it now with your AI (after a reload, or when it failed), with the last thing that happened. */
function WriteNow({ id, last }: { id: string; last?: string }) {
  const [busy, setBusy] = useState(false);
  return <div className="row small" style={{ gap: 8, marginTop: 8 }}>
    {last && <span className="dim">{last}</span>}<span className="grow" />
    <button className="btn small primary" disabled={busy} onClick={async () => { setBusy(true); const { liveWritePost } = await import("@/lib/gtm/livewrite"); await liveWritePost(id); setBusy(false); }}>{busy ? "Writing…" : "Write it now"}</button>
  </div>;
}
