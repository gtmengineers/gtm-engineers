"use client";
// LinkedIn › Infographics, all AI-made. Start from a post, from content you have, or from an idea; pick a look (ours,
// or a saved style; the main one is picked already); their AI writes the words and the picture is made and checked. Then Edit (main) or Create
// new. Every version is kept. Pages: the list, ?new (start one), ?look=new (make a new look), ?id= (one infographic).
import { fitPicture } from "@/lib/fit-picture";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useRef, useState } from "react";
import { AgentPage } from "@/components/gtm-ui";
import { Empty, PageHeader, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { gtm, gtmNow, useGtm, type Post } from "@/lib/gtm";
import { downloadUrl, fromPost, type Infographic } from "@/lib/infographic";
import { PayWith } from "@/components/own-keys";
import { useCredits } from "@/components/credits";
import type { Pay } from "@/lib/ad-pay";
import { brandLookId, lookOf, type LookKind, type SlideChecks, type Source } from "@/lib/ig-looks";
import { cents } from "@/lib/money";
import { fileUrl, getPayPick, lookName, looksFor, onLinkedIn, setPayPick, shown, startJob, useFollow } from "@/lib/ig-make";

export default function Infographics() { return <AgentPage agent="social"><Suspense><Inner /></Suspense></AgentPage>; }
function Inner() {
  const q = useSearchParams(); const id = q.get("id");
  return id ? <Detail id={id} /> : q.get("look") === "new" ? <NewLook /> : q.has("new") ? <NewIg post={q.get("post") ?? undefined} look={q.get("with") ?? undefined} kind={q.get("kind") === "carousel" ? "carousel" : undefined} /> : <List />;
}

/** The list follows each job too, so a card never says "Being made" after it stopped. */
function Follow({ x }: { x: Infographic }) { useFollow(x); return null; }

// ---- the list ---------------------------------------------------------------------------------------------------------
function List() {
  const g = useGtm();
  const mine = (g.social.infographics ?? []).filter((x) => x.v2);
  const drafts = g.social.posts.filter((p) => ["review", "scheduled"].includes(p.state) && !p.infographicId && !p.igOff && p.text.trim() && fromPost(p.text, p.angle)).slice(0, 3);
  return (
    <>
      <PageHeader title="Infographics" sub={mine.length ? `${mine.length} made` : "Made by AI, in your brand's look"} actions={<Link className="btn primary" href="/social/infographics?new"><Icon name="plus" size={14} />New infographic</Link>} />
      {drafts.length > 0 && <>
        <h2 className="ighead">Your drafts that would make a good one</h2>
        <div className="col" style={{ gap: 6, marginBottom: 28 }}>{drafts.map((p) => (
          <div key={p.id} className="row igdraft"><b className="small grow">{p.title}</b>
            <Link className="btn small" href={`/social/infographics?new&post=${p.id}`}>Make infographic</Link>
            <button className="btn ghost small" onClick={() => gtm.skipInfographic(p.id)}>Not for this post</button></div>))}</div>
      </>}
      {mine.length === 0
        ? <Empty icon="grid" title="No infographics yet" text="Start from a post, from content you have, or from an idea" action={<Link className="btn" href="/social/infographics?new">New infographic</Link>} />
        : <div className="iggrid">{mine.filter((x) => x.making && x.making.state !== "failed").map((x) => <Follow key={`f${x.id}`} x={x} />)}{mine.map((x) => { const v = shown(x); const busy = x.making && x.making.state !== "failed"; return (
          <Link key={x.id} href={`/social/infographics?id=${x.id}`} className="igcard" style={{ textDecoration: "none" }}>
            <div className="igthumb igpic">{v ? <img src={fileUrl(v.keys[0]!)} alt="" /> : <span className="dim small">{busy ? "Being made…" : "Not made yet"}</span>}</div>
            <div className="col" style={{ gap: 2, minWidth: 0 }}><b className="small igtitle">{x.title}</b>
              <span className="tiny dim">{lookName(g, x.lookId)}{x.kind === "carousel" ? ` · ${v?.keys.length ?? ""} slides` : ""}{busy ? " · being made" : ""}</span>
              {v && !busy && <span className="tiny dim">{onLinkedIn(g.social.posts.find((p) => p.id === x.postId))}</span>}</div>
          </Link>); })}</div>}
    </>
  );
}

// ---- the look picker ----------------------------------------------------------------------------------------------------
function LookPicker({ value, kind, onPick }: { value?: string; kind: LookKind; onPick: (key: string) => void }) {
  const g = useGtm(); const looks = looksFor(g, kind);
  return (
    <div className="iglooks">
      {looks.map((l) => (
        <button key={l.key} className={`iglook ${value === l.key ? "on" : ""}`} onClick={() => onPick(l.key)} title={l.suits}>
          <img src={l.src} alt="" loading="lazy" />
          <span className="row" style={{ gap: 6 }}><b className="small">{l.name}</b>{l.brand && (l.brand.id === g.social.igLooks?.[0]?.id ? <span className="tag good" title="Picked already on every new infographic and carousel. Change it in Company › Brand.">Main style</span> : <span className="tag mute">Your style</span>)}</span>
          {l.suits && <span className="tiny dim">{l.suits}</span>}
        </button>))}
      <Link className="iglook newlook" href="/social/infographics?look=new"><Icon name="plus" size={18} /><b className="small">New style</b><span className="tiny dim">Describe it or add an example picture</span></Link>
    </div>
  );
}

// ---- start one ----------------------------------------------------------------------------------------------------------
function NewIg({ post, look: suggested, kind: asked }: { post?: string; look?: string; kind?: LookKind }) {
  const g = useGtm(); const router = useRouter();
  const posts = g.social.posts.filter((p) => p.text.trim() && p.state !== "skipped");
  const [from, setFrom] = useState<Source["kind"]>(post ? "post" : posts.length ? "post" : "idea");
  const [postId, setPostId] = useState(post ?? posts[0]?.id ?? ""); const [text, setText] = useState(""); const [idea, setIdea] = useState("");
  const [kind, setKind] = useState<LookKind>(asked ?? "single"); const [look, setLook] = useState<string>(suggested ?? (g.social.igLooks?.[0] ? brandLookId(g.social.igLooks[0].id) : ""));
  const p = posts.find((x) => x.id === postId);
  const source: Source | null = from === "post" ? (p ? { kind: "post", text: p.text, postId: p.id } : null) : from === "text" ? (text.trim() ? { kind: "text", text } : null) : (idea.trim() ? { kind: "idea", text: idea } : null);
  const ok = !!source && !!look && looksFor(g, kind).some((l) => l.key === look);
  const make = () => { if (!source) return; const id = gtm.newIg({ source, lookId: look, kind }); router.push(`/social/infographics?id=${id}`); };
  return (
    <>
      <PageHeader title="New infographic" back={["/social/infographics", "Infographics"]} />
      <div className="col" style={{ gap: 28, maxWidth: 1100 }}>
        <section className="col" style={{ gap: 10 }}>
          <h2 className="ighead">1. What's it about?</h2>
          <div className="chips" role="group" aria-label="Start from">
            {posts.length > 0 && <button className={from === "post" ? "on" : ""} onClick={() => setFrom("post")}>A post</button>}
            <button className={from === "text" ? "on" : ""} onClick={() => setFrom("text")}>Content I have</button>
            <button className={from === "idea" ? "on" : ""} onClick={() => setFrom("idea")}>Just an idea</button>
          </div>
          {from === "post" && <select className="input" value={postId} onChange={(e) => setPostId(e.target.value)} aria-label="Post">{posts.map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}</select>}
          {from === "post" && p && <p className="small dim igsource">{p.text.slice(0, 280)}{p.text.length > 280 ? "…" : ""}</p>}
          {from === "text" && <textarea className="input" rows={6} value={text} onChange={(e) => setText(e.target.value)} placeholder="Paste notes, an article, a list, an old post…" />}
          {from === "idea" && <input className="input" value={idea} onChange={(e) => setIdea(e.target.value)} placeholder="Write your title" />}
          {from === "idea" && <span className="tiny dim">Your AI writes the content, then the picture is made. You can write a post from it after.</span>}
        </section>
        <section className="col" style={{ gap: 10 }}>
          <div className="row" style={{ gap: 12 }}><h2 className="ighead" style={{ margin: 0 }}>2. Pick a style</h2>
            <div className="chips" role="group" aria-label="Kind"><button className={kind === "single" ? "on" : ""} onClick={() => setKind("single")}>One image</button><button className={kind === "carousel" ? "on" : ""} onClick={() => setKind("carousel")} title="A cover, one slide per point, a closing slide: posted as a PDF">Carousel</button></div></div>
          <LookPicker value={look} kind={kind} onPick={setLook} />
        </section>
        <PayRow />
        <div className="row igmake"><button className="btn primary" disabled={!ok} onClick={make}>Make infographic</button>
          <span className="small dim">{!source ? "Say what it's about" : !look ? "Pick a style" : `${kind === "carousel" ? "About 10–15 minutes" : "About 2–3 minutes"} · words, colors and look checked`}</span></div>
      </div>
    </>
  );
}

// ---- a new look --------------------------------------------------------------------------------------------------------
function NewLook() {
  const g = useGtm(); const router = useRouter();
  const [name, setName] = useState(""); const [desc, setDesc] = useState(""); const [pic, setPic] = useState<string>(""); const [err, setErr] = useState("");
  const pick = (f?: File) => { if (!f) return; fitPicture(f).then((small) => { const r = new FileReader(); r.onload = () => { setPic(String(r.result)); setErr(""); }; r.readAsDataURL(small); }, (e: Error) => setErr(e.message)); };
  const ok = (desc.trim().length > 10 || !!pic);
  const make = async () => {
    const id = gtm.newIg({ source: { kind: "idea", text: "Five practical tips for our audience, in a list" }, lookId: "new", kind: "single" });
    gtm.editNewLook(id, { name: name.trim() || "My look", layout: desc.trim(), finish: "" });
    const x = gtmNow().social.infographics.find((i) => i.id === id)!;
    const go = startJob(g, x, { action: "look", lookPicture: pic || undefined, newLook: { name: name.trim() || "My look", layout: desc.trim(), finish: "" } }); // marks it a look job at once
    router.push(`/social/infographics?id=${id}`); await go;
  };
  const [over, setOver] = useState(false);
  return (
    <>
      <PageHeader title="New look" back={["/social/infographics?new", "New infographic"]} />
      <div className="col" style={{ gap: 18, maxWidth: 720 }}>
        <label className={`igdrop ${over ? "over" : ""} ${pic ? "has" : ""}`}
          onDragOver={(e) => { e.preventDefault(); setOver(true); }} onDragLeave={() => setOver(false)}
          onDrop={(e) => { e.preventDefault(); setOver(false); pick(e.dataTransfer.files?.[0]); }}>
          <input type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => pick(e.target.files?.[0])} />
          {pic ? <><img src={pic} alt="" /><span className="col" style={{ gap: 6 }}><b>Reference image added</b><span className="small dim">The new look copies its style: finish, type and decoration, in your brand colors.</span>
            <span className="row" style={{ gap: 6 }}><span className="btn small">Change image</span><button className="btn ghost small" onClick={(e) => { e.preventDefault(); setPic(""); }}>Remove</button></span></span></>
            : <><Icon name="image" size={28} /><b>Upload a reference image</b><span className="small dim">An infographic whose look you like. Drop it here or click to choose · PNG, JPG or WebP</span></>}
        </label>
        {err && <Status tone="warn">{err}</Status>}
        <label className="col" style={{ gap: 4 }}><span className="small"><b>{pic ? "Anything to add?" : "Or describe it"}</b> <span className="dim">(optional{pic ? "" : " with an image"})</span></span><textarea className="input" rows={3} value={desc} onChange={(e) => setDesc(e.target.value)} placeholder="Describe the look" /></label>
        <label className="col" style={{ gap: 4 }}><span className="small"><b>Name</b></span><input className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Name the look" /></label>
        <div className="row igmake"><button className="btn primary" disabled={!ok} onClick={make}>Make a sample</button><span className="small dim">{ok ? "In your brand colors · about 2–3 minutes · then save it as your style" : "Add a reference image or describe the look"}</span></div>
      </div>
    </>
  );
}

// ---- one infographic -----------------------------------------------------------------------------------------------------
function Detail({ id }: { id: string }) {
  const g = useGtm(); const router = useRouter(); const x = (g.social.infographics ?? []).find((i) => i.id === id);
  useFollow(x);
  const started = useRef(false);
  useEffect(() => { if (x?.making?.state === "starting" && x.making.action === "make" && !started.current) { started.current = true; void startJob(g, x, { action: "make" }); } }); // eslint-disable-line react-hooks/exhaustive-deps
  const [panel, setPanel] = useState<"" | "edit" | "new" | "save">(""); const [change, setChange] = useState(""); const [look, setLook] = useState(""); const [saveName, setSaveName] = useState("");
  if (!x) return <Empty icon="grid" title="Not found" action={<Link className="btn" href="/social/infographics">Infographics</Link>} />;
  const v = shown(x); const m = x.making; const busy = !!m && m.state !== "failed"; const post = x.postId ? g.social.posts.find((p) => p.id === x.postId) : undefined;
  const issues = (v?.checks ?? []).flatMap((c, n) => [c.text, c.colour, c.look].filter((k) => k && !k.ok).map((k) => `${(v?.keys.length ?? 0) > 1 ? `Slide ${n + 1}: ` : ""}${k!.note}`));
  // a check nobody could run passes, but is never shown as checked.
  const unchecked = [...new Set((v?.checks ?? []).flatMap((c) => [c.text, c.look].filter((k) => k && (k as { unchecked?: boolean }).unchecked).map((k) => k!.note.split(":")[0]!)))];
  const by = v?.checks.find((c) => c.by)?.by;
  const isNewLook = x.lookId === "new";
  const edit = async () => { if (!change.trim()) return; setPanel(""); await startJob(g, x, { action: "edit", instruction: change.trim() }); setChange(""); };
  const again = async (o: { lookId?: string; kind?: LookKind }) => { setPanel(""); gtm.restartIg(x.id, o); started.current = false; };
  const savedAs = (g.social.igLooks ?? []).find((l) => brandLookId(l.id) === x.lookId); const mainId = g.social.igLooks?.[0]?.id;
  const save = (main?: boolean) => {
    if (!v) return; const nl = x.newLook; const ours = lookOf(x.lookId); const bl = (g.social.igLooks ?? []).find((l) => brandLookId(l.id) === x.lookId);
    gtm.saveBrandLook({ name: saveName.trim() || nl?.name || `${ours?.name ?? bl?.name ?? "Look"} (ours)`, layout: nl?.layout || bl?.layout || "", finish: nl?.finish || ours?.finish || bl?.finish || "", kind: x.kind ?? "single", exampleKey: v.keys[0]! }, { main, igId: x.id });
    setPanel("");
  };
  return (
    <>
      <PageHeader title={x.title} back={["/social/infographics", "Infographics"]} sub={<span>{isNewLook ? `New look: ${x.newLook?.name ?? ""}` : lookName(g, x.lookId)} · {x.kind === "carousel" ? "Carousel" : "One image"}{x.source ? ` · from ${x.source.kind === "post" ? "your post" : x.source.kind === "idea" ? "an idea" : "your content"}` : ""}</span>}
        actions={<button className="btn ghost small" title="Delete this infographic" onClick={() => { gtm.removeInfographic(x.id); router.push("/social/infographics"); }}><Icon name="x" size={14} /></button>} />
      <div className="igview">
        <div className="col" style={{ gap: 12, minWidth: 0 }}>
          <div className={`igbig ${busy ? "busy" : ""}`}>
            {v ? (v.keys.length > 1 ? <div className="igslides">{v.keys.map((k) => <img key={k} src={fileUrl(k)} alt="" />)}</div> : <img src={fileUrl(v.keys[0]!)} alt="" />)
              : <div className="igwait"><span className="dim small">{busy ? "Your first version is being made" : "Nothing made yet"}</span></div>}
            {busy && <div className="igprogress"><span className="spin" /><span>{m!.step}{m!.seconds && m!.seconds >= 60 ? ` · ${Math.floor(m!.seconds / 60)} min so far` : ""}</span>
              {m!.slides && m!.slides.length > 1 && <span className="row" style={{ gap: 4, flexWrap: "wrap" }}>{m!.slides.map((s2: SlideChecks, n: number) => <span key={n} className={`tag ${s2.state === "ready" ? "good" : s2.state === "failed" ? "bad" : "mute"}`}>{n + 1}{s2.state === "ready" ? " ✓" : s2.state === "failed" ? " ✕" : " …"}</span>)}</span>}</div>}
          </div>
          {(x.versions?.length ?? 0) > 1 && <div className="igversions">{x.versions!.map((ver, n) => (
            <button key={n} className={n === (x.cur ?? x.versions!.length - 1) ? "on" : ""} title={ver.note} onClick={() => gtm.pickVersion(x.id, n)}><img src={fileUrl(ver.keys[0]!)} alt="" /><span className="tiny">{n + 1}</span></button>))}</div>}
        </div>
        <aside className="col igside" style={{ gap: 14 }}>
          {m?.state === "failed" && <span className="col" style={{ gap: 6 }}><Status tone="warn">{m.error ?? "Couldn't make it"}</Status><button className="btn small primary" style={{ alignSelf: "flex-start" }} onClick={() => again({})}>Make it again</button></span>}
          {v && !busy && (issues.length ? <div className="col" style={{ gap: 4 }}>{issues.slice(0, 4).map((t) => <Status key={t} tone="warn">{t}</Status>)}<span className="tiny dim">Fix it with Edit, e.g. "the word says X, it should say Y"</span></div>
            : unchecked.length ? <span title="No AI could look at the picture just now. It's kept; check it yourself before posting."><Status tone="mute">{unchecked.join(" · ")}</Status></span>
            : <Status tone="good">Checked: words, colors and brand look</Status>)}
          {v && !busy && by && by !== "this-computer" && <span className="tiny dim">{by === "your-ai" ? "Checked by your AI" : "Checked by the backup checker"}</span>}
          {v && <div className="tiny dim">{(x.versions?.length ?? 0) > 1 ? `Version ${(x.cur ?? x.versions!.length - 1) + 1} of ${x.versions!.length} · ` : ""}{v.note}</div>}

          {v && !busy && !isNewLook && <div className="col" style={{ gap: 6 }}><PostIt post={post} onWrite={() => router.push(`/social/write?id=${gtm.infographicToPost(x.id, x.account ?? "profile")}`)} /></div>}

          {!isNewLook && <div className="col" style={{ gap: 8 }}>
            <button className="btn" disabled={busy || !v} onClick={() => setPanel(panel === "edit" ? "" : "edit")}><Icon name="pen" size={14} />Edit infographic</button>
            {panel === "edit" && <div className="col igpanel" style={{ gap: 6 }}>
              <textarea className="input" rows={3} autoFocus value={change} onChange={(e) => setChange(e.target.value)} placeholder={'What should change? e.g. "Change Owners to Approvers", "dark background", "drop the last point"'} />
              <div className="row" style={{ gap: 6 }}><button className="btn small primary" disabled={!change.trim()} onClick={edit}>Make the change</button><button className="btn ghost small" onClick={() => setPanel("")}>Cancel</button></div></div>}
            <button className="btn" disabled={busy} onClick={() => setPanel(panel === "new" ? "" : "new")}>Create new</button>
            {panel === "new" && <div className="col igpanel" style={{ gap: 8 }}>
              <button className="btn small" onClick={() => again({})}>Try again in this look</button>
              <button className="btn small" onClick={() => again({ kind: x.kind === "carousel" ? "single" : "carousel" })}>{x.kind === "carousel" ? "As one image instead" : "As a carousel instead"}</button>
              <span className="tiny dim">Or pick another look:</span>
              <LookPicker value={look} kind={x.kind ?? "single"} onPick={(k) => setLook(k)} />
              <button className="btn small primary" disabled={!look} onClick={() => again({ lookId: look })}>Make it in this look</button></div>}
          </div>}

          {v && !busy && <div className="col" style={{ gap: 6, paddingTop: 10, borderTop: "1px solid var(--n150)" }}>
            <button className="btn small" onClick={() => (v.pdfKey ? downloadUrl(fileUrl(v.pdfKey), x.title, "pdf") : downloadUrl(fileUrl(v.keys[0]!), x.title))}><Icon name="down" size={14} />{v.pdfKey ? "Download PDF" : "Download"}</button>
            {savedAs
              ? (savedAs.id === mainId ? <span className="small dim" title="Picked already on every new infographic and carousel">In your main style</span>
                : <button className="btn small ghost" title="Pick it already on every new infographic and carousel" onClick={() => gtm.makeMainLook(savedAs.id)}>Make &quot;{savedAs.name}&quot; the main style</button>)
              : <button className={`btn small ${isNewLook ? "primary" : "ghost"}`} title="Use it again without making a new look: the main style is picked already on every new infographic and carousel" onClick={() => { setSaveName(x.newLook?.name ?? ""); setPanel(panel === "save" ? "" : "save"); }}>Save as our style</button>}
            {panel === "save" && !savedAs && <div className="row igpanel" style={{ gap: 6, flexWrap: "wrap" }}><input className="input" aria-label="Style name" value={saveName} onChange={(e) => setSaveName(e.target.value)} placeholder="Name" />
              {mainId ? <><button className="btn small primary" onClick={() => save(true)}>Save as main style</button><button className="btn small" onClick={() => save()}>Save</button></> : <button className="btn small primary" onClick={() => save()}>Save as main style</button>}</div>}
            {isNewLook && <Link className="btn small ghost" href="/social/infographics?look=new">Make another sample</Link>}
          </div>}
        </aside>
      </div>
    </>
  );
}

function PostIt({ post, onWrite }: { post?: Post; onWrite: () => void }) {
  const line = <span className="small dim">{onLinkedIn(post)}</span>;
  if (!post) return <>{line}<button className="btn primary" title="Your AI writes the post for it; then post it now or schedule it" onClick={onWrite}><Icon name="send" size={14} />Post on LinkedIn</button></>;
  if (post.state === "posted") return <>{line}{post.postUrl ? <a className="btn" href={post.postUrl} target="_blank" rel="noreferrer">See it on LinkedIn</a> : <Link className="btn" href={`/social/write?id=${post.id}`}>Open the post</Link>}</>;
  const go = post.state === "review" || post.state === "planned" || post.state === "writing" || post.state === "waiting_claude";
  return <>{line}<Link className={`btn ${go ? "primary" : ""}`} href={`/social/write?id=${post.id}`}>{go ? <><Icon name="send" size={14} />Post on LinkedIn</> : "Open the post"}</Link></>;
}

/** Pay from the wallet or the customer's own key; the usual price per picture when known. */
function PayRow() {
  const [p, setP] = useState<Pay | null>(getPayPick()); const me = useCredits(); const each = me?.numbers ? me.prices?.["social.infographic_image"] : undefined;
  return <PayWith value={p} onChange={(v) => { setPayPick(v); setP(v); }} credits={each !== undefined ? `About ${cents(each)} a picture · what it really costs` : undefined} />;
}
