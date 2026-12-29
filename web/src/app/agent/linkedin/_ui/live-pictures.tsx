"use client";
import { fitPicture } from "@/lib/fit-picture";
import { msg, t, tx } from "@/lib/i18n";
// LinkedIn's pictures (infographics and carousels) on the company's own LinkedIn, in the new look: the
// list, make one (from a post, content you have or an idea, in a style), a new style from a reference picture, and one
// picture (versions, checks, edit, make again, download, save as your style, Post on LinkedIn). The job logic is the old
// screen's, shared through lib/ig-make.ts; the pictures are made by the same server job and kept on R2.
import { centsPrice } from "@/lib/job-price";
import { RiAddLine, RiImageLine, RiLoader4Line } from "@remixicon/react";
import { useEffect, useRef, useState } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { useCredits } from "@/lib/credits-store";
import { cents } from "@/lib/money";
import { gtm, gtmNow, useGtm, type Post } from "@/lib/gtm";
import { downloadUrl, fromPost, type Infographic } from "@/lib/infographic";
import { brandLookId, lookOf, type LookKind, type SlideChecks, type Source } from "@/lib/ig-looks";
import { fileUrl, lookName, looksFor, onLinkedIn, shown, startJob, useFollow } from "@/lib/ig-make";
import { Group, PanelTitle, Primary, Row } from "../_shared/panels";
import { Line, Warn } from "../_shared/cards";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const Img = ({ src, className }: { src: string; className?: string }) => (
  // eslint-disable-next-line @next/next/no-img-element
  <img src={src} alt="" loading="lazy" className={className} />
);
function Follow({ x }: { x: Infographic }) { useFollow(x); return null; }

/** All pictures, and drafts that would make a good one. */
export function LivePictures() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const mine = (g.social.infographics ?? []).filter((x) => x.v2);
  const drafts = g.social.posts.filter((p) => ["review", "scheduled"].includes(p.state) && !p.infographicId && !p.igOff && p.text.trim() && fromPost(p.text, p.angle)).slice(0, 3);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Pictures")} sub={mine.length ? t("{value1} made · infographics and carousels in your style", { value1: mine.length }) : t("Infographics and carousels, made in your style")} right={<Primary label={t("Make a picture")} onClick={() => openArtifact("picture-new")} />} />
      {drafts.length > 0 && <Group title={t("Drafts that would make a good one")}>{drafts.map((p) => (
        <Row key={p.id} label={p.title} value={<span className="flex gap-1"><Primary label={t("Make one")} variant="secondary" onClick={() => openArtifact(`picture-new:${p.id}`)} /><Primary label={t("Not for this post")} variant="ghost" onClick={() => gtm.skipInfographic(p.id)} /></span>} />))}</Group>}
      {mine.filter((x) => x.making && x.making.state !== "failed").map((x) => <Follow key={`f${x.id}`} x={x} />)}
      {mine.length === 0 ? (
        <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
          <RiImageLine className="size-6 text-foreground-icon-tertiary" aria-hidden />
          <p className="text-body-medium text-text-primary">{t("No pictures yet")}</p>
          <Line>{t("Start from a post, from content you have, or from an idea.")}</Line>
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-3">
          {mine.map((x) => { const v = shown(x); const busy = x.making && x.making.state !== "failed"; const post = g.social.posts.find((p) => p.id === x.postId); return (
            <button key={x.id} type="button" onClick={() => openArtifact(`picture:${x.id}`)} className="flex min-w-0 cursor-pointer flex-col gap-2 rounded-2xl bg-background-primary-default p-2 text-start shadow-xs ring-1 ring-separator-border hover:shadow-md">
              <span className="flex aspect-[4/5] items-center justify-center overflow-hidden rounded-xl bg-background-secondary-default">{v ? <Img src={fileUrl(v.keys[0]!)} className="size-full object-cover" /> : <span className="text-body-2-regular text-text-tertiary">{busy ? t("Being made…") : t("Not made yet")}</span>}</span>
              <span className="line-clamp-2 px-1 text-body-2-medium text-text-primary">{x.title}</span>
              <span className="px-1 text-caption-1-regular text-text-tertiary">{lookName(g, x.lookId)}{x.kind === "carousel" ? t(" · {value1} slides", { value1: v?.keys.length ?? "" }) : ""} · {busy ? t("being made") : onLinkedIn(post)}</span>
            </button>); })}
        </div>
      )}
    </div>
  );
}

/** Style tiles: your saved styles first (the main one marked), then ours, then New style. */
function Styles({ value, kind, onPick }: { value: string; kind: LookKind; onPick: (k: string) => void }) {
  const g = useGtm(); const { openArtifact } = useFrame(); const main = g.social.igLooks?.[0]?.id;
  return (
    <div className="grid grid-cols-3 gap-2 lg:grid-cols-4">
      {looksFor(g, kind).map((l) => (
        <button key={l.key} type="button" onClick={() => onPick(l.key)} title={tx(l.suits)} aria-pressed={value === l.key}
          className={cx("flex min-w-0 cursor-pointer flex-col gap-1.5 rounded-xl p-1.5 text-start ring-1", value === l.key ? "bg-accent-500/6 ring-2 ring-accent-500" : "bg-background-primary-default ring-separator-border hover:bg-background-secondary-default")}>
          <Img src={l.src} className="aspect-[4/5] w-full rounded-lg object-cover" />
          <span className="truncate px-0.5 text-body-2-medium text-text-primary">{l.name}</span>
          {l.brand && <span className="px-0.5 text-caption-1-regular text-text-tertiary">{l.brand.id === main ? t("Main style") : t("Your style")}</span>}
        </button>
      ))}
      <button type="button" onClick={() => openArtifact("picture-look")} className="flex min-h-32 cursor-pointer flex-col items-center justify-center gap-1 rounded-xl border border-dashed border-separator-border p-2 text-center text-text-secondary hover:bg-background-secondary-default">
        <RiAddLine className="size-5" aria-hidden /><span className="text-body-2-medium">{t("New style")}</span><span className="text-caption-1-regular text-text-tertiary">{t("From a picture you like")}</span>
      </button>
    </div>
  );
}

/** What a picture usually costs, quietly. */
function PriceLine({ kind }: { kind: LookKind }) {
  const me = useCredits(); const each = me?.numbers ? me.prices?.["social.infographic_image"] : undefined;
  return <p className="px-1 text-body-2-regular text-text-tertiary">{t("{value1} · words, colors and look checked{value2}", { value1: kind === "carousel" ? "About 10–15 minutes" : "About 2–3 minutes", value2: each !== undefined ? ` · ${centsPrice(each, kind === "carousel" ? "a slide" : "a picture")}` : "" })}</p>;
}

/** Make one: what it's about, one picture or a carousel, the style. `post` and `kind` come from the address. */
export function LivePictureNew({ post, kind: asked, look: pick, text: first }: { post?: string; kind?: LookKind; /** a style to start in (Creatives › Our styles › Use) */ look?: string; /** words from a chat */ text?: string }) {
  const g = useGtm(); const { openArtifact } = useFrame();
  const posts = g.social.posts.filter((p) => p.text.trim() && p.state !== "skipped");
  // Posts arrive a moment after the panel: until something is picked, follow them.
  const [pickFrom, setFrom] = useState<Source["kind"] | null>(first ? "text" : null); const from = pickFrom ?? (post || posts.length ? "post" : "idea");
  const [pickPost, setPostId] = useState(""); const postId = pickPost || post || posts[0]?.id || ""; const [text, setText] = useState(first ?? ""); const [idea, setIdea] = useState("");
  const [kind, setKind] = useState<LookKind>(asked ?? "single");
  const [look, setLook] = useState(pick || (g.social.igLooks?.[0] ? brandLookId(g.social.igLooks[0].id) : ""));
  const p = posts.find((x) => x.id === postId);
  const source: Source | null = from === "post" ? (p ? { kind: "post", text: p.text, postId: p.id } : null) : from === "text" ? (text.trim() ? { kind: "text", text } : null) : (idea.trim() ? { kind: "idea", text: idea } : null);
  const ok = !!source && !!look && looksFor(g, kind).some((l) => l.key === look);
  const make = () => { if (!source) return; const id = gtm.newIg({ source, lookId: look, kind, account: p?.account }); openArtifact(`picture:${id}`); };
  const seg = (keys: [string, string][], value: string, on: (v: string) => void, label: string) => (
    <SegmentedControl aria-label={tx(label)} selectedKeys={new Set([value])} onSelectionChange={(k) => on(String([...k][0] ?? value))}>
      {keys.map(([k, l]) => <SegmentedControlItem key={k} id={k}>{tx(l)}</SegmentedControlItem>)}
    </SegmentedControl>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Make a picture")} sub={t("Your AI writes the words; the picture is made in your style and checked")} right={<Primary label={t("Make it")} disabled={!ok} title={!source ? t("Say what it's about") : !look ? t("Pick a style") : undefined} onClick={make} />} />
      <Group title={t("What it's about")}>
        <div className="flex flex-col gap-2 px-1">
          {seg([...(posts.length ? [["post", msg("A post")]] as [string, string][] : []), ["text", msg("Content I have")], ["idea", msg("Just an idea")]], from, (v) => setFrom(v as Source["kind"]), t("Start from"))}
          {from === "post" && <select aria-label={t("Post")} value={postId} onChange={(e) => setPostId(e.target.value)} className={input}>{posts.map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}</select>}
          {from === "post" && p && <p className="line-clamp-4 text-body-2-regular text-text-tertiary">{p.text}</p>}
          {from === "text" && <AutoTextarea aria-label={t("Your content")} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("Paste notes, an article, a list, an old post…")} className={cx(input, "min-h-32 resize-none")} />}
          {from === "idea" && <input aria-label={t("Your idea")} value={idea} onChange={(e) => setIdea(e.target.value)} placeholder={t("Write your title")} className={input} />}
        </div>
      </Group>
      <Group title={t("Style")} action={seg([["single", msg("One picture")], ["carousel", msg("Carousel")]], kind, (v) => setKind(v as LookKind), t("Kind"))}>
        <Styles value={look} kind={kind} onPick={setLook} />
      </Group>
      <PriceLine kind={kind} />
    </div>
  );
}

/** A new style: a picture whose look you like and/or words; a sample is made, then you save it as your style. */
export function LivePictureLook() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const [name, setName] = useState(""); const [desc, setDesc] = useState(""); const [pic, setPic] = useState(""); const [err, setErr] = useState("");
  const pick = (f?: File) => { if (!f) return; fitPicture(f).then((small) => { const r = new FileReader(); r.onload = () => { setPic(String(r.result)); setErr(""); }; r.readAsDataURL(small); }, (e: Error) => setErr(e.message)); };
  const ok = desc.trim().length > 10 || !!pic;
  const make = () => {
    const nl = { name: name.trim() || t("My style"), layout: desc.trim(), finish: "" };
    const id = gtm.newIg({ source: { kind: "idea", text: t("Five practical tips for our audience, in a list") }, lookId: "new", kind: "single" });
    gtm.editNewLook(id, nl);
    const x = gtmNow().social.infographics.find((i) => i.id === id)!;
    void startJob(g, x, { action: "look", lookPicture: pic || undefined, newLook: nl });
    openArtifact(`picture:${id}`);
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("New style")} sub={t("A sample in your brand colors · then save it as your style")} right={<Primary label={t("Make a sample")} disabled={!ok} title={ok ? undefined : t("Add a picture or describe the look")} onClick={make} />} />
      <label className="flex cursor-pointer flex-col items-center gap-2 rounded-2xl border border-dashed border-separator-border bg-background-secondary-default p-5 text-center hover:bg-background-secondary-hover"
        onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); pick(e.dataTransfer.files?.[0]); }}>
        <input type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => pick(e.target.files?.[0])} />
        {pic ? <><Img src={pic} className="max-h-48 rounded-lg" /><span className="text-body-2-regular text-text-secondary">{t("Its finish, type and decoration are copied, in your colors · click to change")}</span></>
          : <><RiImageLine className="size-6 text-foreground-icon-tertiary" aria-hidden /><span className="text-body-medium text-text-primary">{t("Add a picture whose look you like")}</span><span className="text-body-2-regular text-text-tertiary">{t("Drop it here or click · PNG, JPG or WebP")}</span></>}
      </label>
      {err && <Warn>{tx(err)}</Warn>}
      <AutoTextarea aria-label={t("Describe the look")} value={desc} onChange={(e) => setDesc(e.target.value)} placeholder={pic ? t("Anything to add? (optional)") : t("Or describe the look")} className={cx(input, "min-h-20 resize-none")} />
      <input aria-label={t("Name")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Name the style")} className={input} />
    </div>
  );
}

/** One picture: the slides, the job while it's made, versions, checks, what to do next. */
export function LivePicture({ id }: { id: string }) {
  const g = useGtm(); const { openArtifact } = useFrame();
  const x = (g.social.infographics ?? []).find((i) => i.id === id);
  useFollow(x);
  const started = useRef(false);
  useEffect(() => { if (x?.making?.state === "starting" && x.making.action === "make" && !started.current) { started.current = true; void startJob(g, x, { action: "make" }); } }); // eslint-disable-line react-hooks/exhaustive-deps
  const [panel, setPanel] = useState<"" | "edit" | "new" | "save">(""); const [change, setChange] = useState(""); const [look, setLook] = useState(""); const [saveName, setSaveName] = useState("");
  if (!x) return <div className="flex flex-col gap-3"><PanelTitle title={t("Picture")} /><Line>{t("This picture was deleted.")}</Line></div>;
  const v = shown(x); const m = x.making; const busy = !!m && m.state !== "failed"; const post: Post | undefined = x.postId ? g.social.posts.find((p) => p.id === x.postId) : undefined;
  const issues = (v?.checks ?? []).flatMap((c, n) => [c.text, c.colour, c.look].filter((k) => k && !k.ok).map((k) => `${(v?.keys.length ?? 0) > 1 ? t("Slide {number}: ", { number: n + 1 }) : ""}${tx(k!.note)}`));
  const unchecked = [...new Set((v?.checks ?? []).flatMap((c) => [c.text, c.look].filter((k) => k && (k as { unchecked?: boolean }).unchecked).map((k) => k!.note.split(":")[0]!)))];
  const isNewLook = x.lookId === "new";
  const again = (o: { lookId?: string; kind?: LookKind }) => { setPanel(""); gtm.restartIg(x.id, o); started.current = false; };
  const edit = async () => { if (!change.trim()) return; setPanel(""); await startJob(g, x, { action: "edit", instruction: change.trim() }); setChange(""); };
  const savedAs = (g.social.igLooks ?? []).find((l) => brandLookId(l.id) === x.lookId); const mainId = g.social.igLooks?.[0]?.id;
  const save = (main?: boolean) => {
    if (!v) return; const nl = x.newLook; const ours = lookOf(x.lookId); const bl = savedAs;
    gtm.saveBrandLook({ name: saveName.trim() || nl?.name || `${ours?.name ?? bl?.name ?? "Style"} (ours)`, layout: nl?.layout || bl?.layout || "", finish: nl?.finish || ours?.finish || bl?.finish || "", kind: x.kind ?? "single", exampleKey: v.keys[0]! }, { main, igId: x.id });
    setPanel("");
  };
  const toPost = () => { if (post) { openArtifact(`post:${post.id}`); return; } openArtifact(`post:${gtm.infographicToPost(x.id, x.account ?? "profile")}`); };
  const go = !post || ["review", "planned", "writing", "waiting_claude"].includes(post.state);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3 px-1">
        <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
          <h2 className="text-body-medium text-text-primary">{x.title}</h2>
          <p className="text-body-2-regular text-text-tertiary">{isNewLook ? t("New style: {value1}", { value1: x.newLook?.name ?? "" }) : lookName(g, x.lookId)} · {x.kind === "carousel" ? t("Carousel") : t("One picture")}{v && !isNewLook ? ` · ${tx(onLinkedIn(post))}` : ""}</p>
        </div>
        {v && !busy && !isNewLook && (post?.state === "posted" && post.postUrl ? <Primary label={t("See it on LinkedIn")} variant="secondary" href={post.postUrl} /> : <Primary label={go ? t("Post on LinkedIn") : t("Open the post")} variant={go ? "primary" : "secondary"} onClick={toPost} />)}
        <ConfirmButton label={t("Delete picture")} question={t("Delete it?")} yes={t("Delete")} onConfirm={() => { gtm.removeInfographic(x.id); openArtifact("pictures"); }} />
      </div>
      {busy && <p className="flex flex-wrap items-center gap-2 px-1 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{m!.step ? tx(m!.step) : m!.step}{m!.seconds && m!.seconds >= 60 ? t(" · {value1} min so far", { value1: Math.floor(m!.seconds / 60) }) : ""} {t("· you can leave; it keeps going")}{m!.slides && m!.slides.length > 1 && <span className="flex flex-wrap gap-1">{m!.slides.map((s: SlideChecks, n: number) => <Status key={n} size="sm">{`${n + 1} ${s.state === "ready" ? "✓" : s.state === "failed" ? "✕" : "…"}`}</Status>)}</span>}</p>}
      {m?.state === "failed" && <Warn>{m.error ?? t("Couldn't make it")} · <button type="button" className="cursor-pointer font-medium underline" onClick={() => again({})}>{t("Make it again")}</button></Warn>}
      <div className={cx("rounded-2xl bg-background-secondary-default p-3", busy && "opacity-70")}>
        {v ? (v.keys.length > 1 ? <div className="flex snap-x gap-2 overflow-x-auto pb-1">{v.keys.map((k) => <Img key={k} src={fileUrl(k)} className="w-64 shrink-0 snap-start rounded-lg" />)}</div> : <Img src={fileUrl(v.keys[0]!)} className="mx-auto max-h-[32rem] rounded-lg" />)
          : <p className="py-16 text-center text-body-2-regular text-text-tertiary">{busy ? t("Your first version is being made") : t("Nothing made yet")}</p>}
      </div>
      {(x.versions?.length ?? 0) > 1 && <div className="flex gap-2 overflow-x-auto px-1">{x.versions!.map((ver, n) => (
        <button key={n} type="button" title={ver.note} onClick={() => gtm.pickVersion(x.id, n)} className={cx("relative w-14 shrink-0 cursor-pointer overflow-hidden rounded-lg ring-1", n === (x.cur ?? x.versions!.length - 1) ? "ring-2 ring-accent-500" : "ring-separator-border")}>
          <Img src={fileUrl(ver.keys[0]!)} className="aspect-[4/5] w-full object-cover" /><span className="absolute bottom-0.5 start-1 text-caption-1-medium text-white drop-shadow">{n + 1}</span></button>))}</div>}
      {v && !busy && <p className="px-1 text-body-2-regular text-text-tertiary">{issues.length ? issues.slice(0, 4).join(" · ") : unchecked.length ? t("Not checked just now: {value1} · look it over before posting", { value1: unchecked.join(", ") }) : t("Checked: words, colors and brand look")}{(x.versions?.length ?? 0) > 1 ? t(" · version {value1} of {value2}", { value1: (x.cur ?? x.versions!.length - 1) + 1, value2: x.versions!.length }) : ""}</p>}

      {!isNewLook && (
        <div className="flex flex-wrap gap-2 px-1">
          <Primary label={t("Edit")} variant="secondary" disabled={busy || !v} onClick={() => setPanel(panel === "edit" ? "" : "edit")} />
          <Primary label={t("Make it again")} variant="secondary" disabled={busy} onClick={() => setPanel(panel === "new" ? "" : "new")} />
        </div>
      )}
      {panel === "edit" && <Group title={t("What should change?")}>
        <div className="flex flex-col gap-2 px-1"><AutoTextarea autoFocus aria-label={t("What should change")} value={change} onChange={(e) => setChange(e.target.value)} placeholder={t("e.g. “Change Owners to Approvers”, “dark background”, “drop the last point”")} className={cx(input, "min-h-20 resize-none")} />
          <div className="flex gap-2"><Primary label={t("Make the change")} disabled={!change.trim()} onClick={() => void edit()} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setPanel("")} /></div></div></Group>}
      {panel === "new" && <Group title={t("Make it again")}>
        <Row label={t("In this style")} value={<Primary label={t("Make it")} variant="secondary" onClick={() => again({})} />} />
        <Row label={x.kind === "carousel" ? t("As one picture instead") : t("As a carousel instead")} value={<Primary label={t("Make it")} variant="secondary" onClick={() => again({ kind: x.kind === "carousel" ? "single" : "carousel" })} />} />
        <div className="flex flex-col gap-2 p-1"><span className="text-body-2-medium text-text-secondary">{t("Or in another style")}</span><Styles value={look} kind={x.kind ?? "single"} onPick={setLook} />
          <div><Primary label={t("Make it in this style")} disabled={!look} onClick={() => again({ lookId: look })} /></div></div>
      </Group>}

      {v && !busy && (
        <Group>
          <Row label={v.pdfKey ? t("Download the PDF") : t("Download the picture")} value={<Primary label={t("Download")} variant="ghost" onClick={() => void (v.pdfKey ? downloadUrl(fileUrl(v.pdfKey), x.title, "pdf") : downloadUrl(fileUrl(v.keys[0]!), x.title))} />} />
          {savedAs ? (savedAs.id === mainId ? <Row label={t("In your main style")} sub={t("Picked already on every new picture")} />
            : <Row label={t("In “{value1}”", { value1: savedAs.name })} value={<Primary label={t("Make it the main style")} variant="ghost" onClick={() => gtm.makeMainLook(savedAs.id)} />} />)
            : <Row label={t("Save as our style")} sub={t("Use this look again without making a new one")} value={<Primary label={t("Save")} variant={isNewLook ? "primary" : "ghost"} onClick={() => { setSaveName(x.newLook?.name ?? ""); setPanel(panel === "save" ? "" : "save"); }} />} />}
          {panel === "save" && !savedAs && <div className="flex flex-wrap items-center gap-2 p-1"><input aria-label={t("Style name")} value={saveName} onChange={(e) => setSaveName(e.target.value)} placeholder={t("Name")} className={cx(input, "w-48")} />
            {mainId ? <><Primary label={t("Save as main style")} onClick={() => save(true)} /><Primary label={t("Save")} variant="secondary" onClick={() => save()} /></> : <Primary label={t("Save as main style")} onClick={() => save()} />}</div>}
        </Group>
      )}
    </div>
  );
}
