"use client";
import { tx, t } from "@/lib/i18n";

// Creatives' galleries and pictures: Approved creatives, the Ad library (rail of categories and funnel stages, filters,
// masonry wall, full view), Swipe files, the Infographic / carousel maker, Our styles.
import { RiArrowLeftSLine, RiArrowRightSLine, RiBookmarkLine, RiCheckLine, RiExternalLinkLine, RiLoader4Line, RiSearchLine, RiStarFill } from "@remixicon/react";
import { useContext, useState } from "react";
import { Status, useFrame, useView, ViewSkeleton } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, Primary, Row, Tabs } from "../../linkedin/_shared/panels";
import { Line, Warn } from "../../linkedin/_shared/cards";
import { Ad, LOOKS, Slide, useSamples, type LookId } from "../../linkedin/_shared/visuals";
import type { LibAd } from "./adlib";
import { LibTile } from "./lib-tile";
import { InView, ViewHead, PhoneNote, Then } from "./make";
import { runFlow } from "../../linkedin/_shared/patterns";
import { postMsgs } from "../../linkedin/_shared/chat";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liUrl } from "@/lib/ad-library";
import { saveSwipe } from "./live-swipe";
import { LiveAdLibrary } from "./live-adlib";

function Find({ label }: { label: string }) {
  return <label className="flex h-11 min-w-0 flex-1 max-sm:basis-full items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10"><RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden /><input aria-label={tx(label)} placeholder={tx(label)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" /></label>;
}

// ------------------------------------------------------------------ Approved creatives
export function ApprovedView({ variant }: { variant?: string }) {
  const [kind, setKind] = useState("All");
  const [where, setWhere] = useState("Everywhere");
  const [gone, setGone] = useState<string | null>(null);
  const [got, setGot] = useState<string[]>([]);
  const [all, setAll] = useState(false);
  const { openArtifact } = useFrame();
  const approved = useView("creatives.approved").data;
  const APPROVED = approved?.rows ?? [];
  if (variant === "empty") return <><ViewHead title={t("Approved creatives")} /><Empty agent="creatives" title={t("Nothing approved yet.")} action={<Primary label={t("Make ads")} price="$0.01 a picture" onClick={() => openArtifact("make", { expand: true })} />} /></>;
  if (variant === "loading") return <><ViewHead title={t("Approved creatives")} /><div className="grid grid-cols-2 gap-3 @3xl:grid-cols-4">{[0, 1, 2, 3].map((i) => <span key={i} className="aspect-[4/5] animate-pulse rounded-lg bg-background-secondary-default motion-reduce:animate-none" />)}</div></>;
  const list = APPROVED.filter((a) => (kind === "All" || a.kind === kind.replace(/s$/, "")) && (where === "Everywhere" || a.where.includes(where)));
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Approved creatives")} sub={t("{value1} approved · each says where it runs", { value1: approved?.summary.total ?? 0 })} right={<Then label={t("Download all")} variant="secondary" done={t("Downloaded {value1} creatives", { value1: list.length })} />} />
      <Tabs items={[["All", t("All")], ["Pictures", t("Pictures")], ["Videos", t("Videos")]]} value={kind} onChange={setKind} />
      <Tabs items={["Everywhere", "LinkedIn", "Meta", "Google", t("Newsletter")].map((x) => [x, x] as [string, string])} value={where} onChange={setWhere} />
      <div className="grid grid-cols-2 gap-4 @3xl:grid-cols-3 @5xl:grid-cols-4">
        {list.map((a) => (
          <figure key={a.id} className={cx("flex flex-col gap-2", gone === a.id && "opacity-40")}>
            <Ad ad={a.ad} ratio={a.ratio === "1.91:1" ? "1:1" : a.ratio} />
            <figcaption className="flex flex-col gap-0.5 px-0.5"><span className="truncate text-body-2-medium text-text-primary">{a.ad.headline}</span><span className="text-caption-1-regular text-text-tertiary">{a.where} · {a.ratio} · {a.when}</span>
              {gone === a.id ? <Done onUndo={() => setGone(null)}>{t("Unapproved")}</Done> : <span className="flex gap-1">{got.includes(a.id) ? <Done>{t("In the demo there's no file to save")}</Done> : <Quiet onClick={() => setGot([...got, a.id])}>{t("Download")}</Quiet>}<Quiet onClick={() => setGone(a.id)}>{t("Unapprove")}</Quiet></span>}
            </figcaption>
          </figure>
        ))}
      </div>
      {variant === "huge" && <div className="px-1">{all ? <p className="text-body-2-regular text-text-tertiary">{t("Showing all {value1}", { value1: approved?.summary.total ?? list.length })}</p> : <Primary label={t("Show 40 more")} variant="secondary" onClick={() => setAll(true)} />}</div>}
    </div>
  );
}

// ------------------------------------------------------------------ Ad library
const STAGE_ORDER = ["Awareness", "Consideration", "Conversion"];
export function AdLibrary({ variant }: { variant?: string }) {
  return liveCompany() ? <LiveAdLibrary /> : <DemoAdLibrary variant={variant} />;
}
function DemoAdLibrary({ variant }: { variant?: string }) {
  const { state, openArtifact } = useFrame();
  const [group, setGroup] = useState("All");
  const [stage, setStage] = useState("All");
  const [proven, setProven] = useState(false);
  const [open, setOpen] = useState<number | null>(variant === "full" ? 3 : null);
  const [pages, setPages] = useState(0);
  const inView = useContext(InView);
  const big = state.expanded || inView;
  const lib = useView("creatives.library", { group, stage, proven }).data;
  if (variant === "loading") return <><ViewHead title={t("Ad library")} /><div className="columns-2 gap-3 @3xl:columns-4">{[1.2, 1, 1.25, 0.9, 1.1, 1, 1.2, 0.8].map((r, i) => <span key={i} className="mb-3 block animate-pulse rounded-lg bg-background-secondary-default motion-reduce:animate-none" style={{ aspectRatio: `1/${r}` }} />)}</div></>;
  if (!lib) return <ViewSkeleton />;
  const list = lib.rows, L = lib.summary;
  const shown = list.slice(0, (big ? 40 : 12) + pages * 40);
  if (open !== null) return <LibFull ad={list[open % list.length]!} n={open} of={list.length} onBack={() => setOpen(null)} onMove={(d) => setOpen((o) => ((o ?? 0) + d + list.length) % list.length)} make={() => openArtifact(liveCompany() ? `make:library:${list[open % list.length]!.id}` : "make:library", { expand: !liveCompany() })} />;
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Ad library")} sub={t("{value1} LinkedIn ads from {companies} B2B companies · Picked by Understory · shuffled daily", { value1: L.total.toLocaleString("en-US"), companies: L.companies })} right={<Primary label={t("Make one like this")} variant="secondary" onClick={() => openArtifact("make:library", { expand: !liveCompany() })} />} />
      <div className={cx("flex min-w-0 gap-5", !big ? "flex-col" : "max-lg:flex-col")}>
        <aside className={cx("flex shrink-0 flex-col gap-4", big ? "lg:w-52" : "")}>
          {!big || <div className="lg:hidden"><Tabs items={[["All", t("All stages")], ...STAGE_ORDER.map((s) => [s, s] as [string, string])]} value={stage} onChange={setStage} /></div>}
          {big ? (
            <div className="hidden flex-col gap-4 lg:flex">
              <nav className="flex flex-col"><p className="px-2 pb-1 text-caption-1-medium tracking-wide text-text-tertiary uppercase">{t("Category")}</p>{[["All", L.total] as [string, number], ...Object.entries(L.groups)].map(([g, n]) => <button key={g} type="button" onClick={() => setGroup(g)} className={cx("flex min-h-9 cursor-pointer items-center justify-between rounded-lg px-2 text-body-2-regular", group === g ? "bg-accent-500/12 text-accent-600" : "text-text-secondary hover:bg-background-secondary-hover")}><span>{g}</span><span className="tabular-nums">{n}</span></button>)}</nav>
              <nav className="flex flex-col"><p className="px-2 pb-1 text-caption-1-medium tracking-wide text-text-tertiary uppercase">{t("Funnel stage")}</p>{[["All", L.total] as [string, number], ...STAGE_ORDER.map((s) => [s, L.stages[s] ?? 0] as [string, number])].map(([g, n]) => <button key={g} type="button" onClick={() => setStage(g)} className={cx("flex min-h-9 cursor-pointer items-center justify-between rounded-lg px-2 text-body-2-regular", stage === g ? "bg-accent-500/12 text-accent-600" : "text-text-secondary hover:bg-background-secondary-hover")}><span>{g}</span><span className="tabular-nums">{n}</span></button>)}</nav>
            </div>
          ) : <Tabs items={[["All", t("All stages")], ...STAGE_ORDER.map((s) => [s, s] as [string, string])]} value={stage} onChange={setStage} />}
        </aside>
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <Find label={t("Search ads, companies, words")} />
            {["Format", "Hook", "Offer", "Look", "Tone"].map((f) => <button key={f} type="button" className="flex min-h-11 cursor-pointer items-center rounded-full px-3 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-default lg:min-h-9">{f}</button>)}
            <button type="button" aria-pressed={proven} onClick={() => setProven(!proven)} title={t("Ran as 10 or more ads")} className={cx("flex min-h-11 cursor-pointer items-center gap-1 rounded-full px-3 text-body-2-medium ring-1 ring-inset lg:min-h-9", proven ? "bg-accent-500/12 text-accent-600 ring-accent-500" : "text-text-secondary ring-border-button-default")}><RiStarFill className="size-3.5" aria-hidden />{t("Proven")}</button>
          </div>
          <div className={cx("gap-3 [&>*]:mb-3", big ? "columns-2 @3xl:columns-3 @5xl:columns-4" : "columns-2")}>
            {shown.map((a, i) => (
              <button key={a.id} type="button" onClick={() => setOpen(i)} className="group block w-full break-inside-avoid text-start">
                <LibTile ad={a} />
                <span className="flex items-center gap-1.5 px-0.5 pt-1.5 text-caption-1-regular text-text-tertiary"><span className="truncate">{a.company}</span>·<span>{a.stage}</span>{a.runsAs >= 10 && <span className="ms-auto shrink-0" title={t("Ran as {runsAs} ads", { runsAs: a.runsAs })}>{t("Proven")}</span>}</span>
              </button>
            ))}
          </div>
          {list.length > shown.length && <div className="px-1"><Primary label={t("Show {value1} more", { value1: Math.min(40, list.length - shown.length) })} variant="secondary" onClick={() => setPages(pages + 1)} /></div>}
        </div>
      </div>
    </div>
  );
}


function LibFull({ ad, n, of, onBack, onMove, make }: { ad: LibAd; n: number; of: number; onBack: () => void; onMove: (d: number) => void; make: () => void }) {
  const [saved, setSaved] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-2 px-1">
        <Quiet onClick={onBack}><RiArrowLeftSLine className="size-4" aria-hidden />{t("Ad library")}</Quiet>
        <span className="ms-auto text-body-2-regular text-text-tertiary tabular-nums">{t("{value1} of {of}", { value1: (n % of) + 1, of })}</span>
        <Quiet onClick={() => onMove(-1)} title={t("Previous (←)")}><RiArrowLeftSLine className="size-5" aria-label={t("Previous")} /></Quiet>
        <Quiet onClick={() => onMove(1)} title={t("Next (→)")}><RiArrowRightSLine className="size-5" aria-label={t("Next")} /></Quiet>
      </div>
      <div className="grid gap-5 @3xl:grid-cols-[minmax(0,420px)_1fr]">
        <LibTile ad={ad} big />
        <div className="flex flex-col gap-4">
          <div><p className="text-body-medium text-text-primary">{ad.company}</p><p className="text-body-regular text-text-secondary">{ad.headline}</p></div>
          <div className="flex flex-wrap gap-2"><Primary label={t("Make one like this")} onClick={make} /><Primary label={saved ? t("Saved to swipe files") : t("Save to swipe files")} variant="secondary" disabled={saved} onClick={() => { if (liveCompany()) void saveSwipe(ad).then(setSaved); else setSaved(true); }} /><Quiet onClick={liveCompany() ? () => window.open(liUrl(ad.id), "_blank", "noopener") : undefined}><RiExternalLinkLine className="size-4" aria-hidden />{t("Open on LinkedIn")}</Quiet></div>
          <Group>
            <Row label={t("Stage")} value={ad.stage} /><Row label={t("Format")} value={ad.format} /><Row label={t("Hook")} value={ad.hook} /><Row label={t("Offer")} value={ad.offer} /><Row label={t("Look")} value={ad.look} /><Row label={t("Tone")} value={ad.tone} />
            <Row label={t("Ran as")} sub={ad.runsAs >= 10 ? t("Proven: 10 or more ads") : undefined} value={`${ad.runsAs} ads`} />
          </Group>
          <p className="text-body-2-regular text-text-tertiary">{t("Making one like this copies the layout and feel only, never their words. Picked by Understory.")}</p>
        </div>
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ Swipe files
/** Find patterns: the tags that repeat across the saves, said in the chat (worked out from what's shown, no AI call). */
function findPatterns(saves: { tags: string[] }[]) {
  const n = new Map<string, number>();
  saves.forEach((s) => s.tags.forEach((t) => n.set(t, (n.get(t) ?? 0) + 1)));
  const top = [...n.entries()].sort((a, b) => b[1] - a[1]).slice(0, 3);
  postMsgs([{ from: "creatives", say: top.length ? `Across your ${saves.length} saves: ${top.map(([t, k]) => `${t} (${k})`).join(", ")}. Want ads that use the top one?` : "Save a few more and I'll find what they share." }]);
}
export function SwipeView({ variant }: { variant?: string }) {
  const { state, openArtifact } = useFrame();
  const [told, setTold] = useState(false);
  const inView = useContext(InView);
  const roomy = state.expanded || inView;
  const [open, setOpen] = useState<string | null>(variant === "full" ? "s1" : null);
  const [board, setBoard] = useState("All saves");
  const sw = useView("creatives.swipes").data;
  if (variant === "empty") return (
    <div className="flex flex-col gap-4"><ViewHead title={t("Swipe files")} />
      <div className="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-border-button-default px-6 py-10 text-center"><RiBookmarkLine className="size-6 text-foreground-icon-tertiary" aria-hidden /><p className="text-headline-medium text-text-primary">{t("Save ads and posts you like.")}</p><Line>{t("Paste a screenshot (⌘V), drop a picture, or add a link.")}</Line>{told ? <Done onUndo={() => setTold(false)}>{t("We'll email you when it's ready")}</Done> : <Primary label={t("Tell me when the Chrome extension is ready")} variant="secondary" onClick={() => setTold(true)} />}</div>
    </div>
  );
  if (!sw) return <ViewSkeleton />;
  const SWIPES = sw.rows;
  const by = (look: string, skip = 0) => sw.summary.examples[look]?.[skip] ?? sw.summary.fallback;
  const pics = [by("Data / chart"), by("Photo of people"), by("Text only"), by("Illustration"), by("Product UI"), by("Text only", 1)];
  if (open) {
    const s = SWIPES.find((x) => x.id === open)!;
    return (
      <div className="flex flex-col gap-4">
        <Quiet onClick={() => setOpen(null)} className="self-start"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Swipe files")}</Quiet>
        <div className="grid gap-5 @3xl:grid-cols-[minmax(0,360px)_1fr]">
          <LibTile ad={pics[0]!} big />
          <div className="flex flex-col gap-3">
            <p className="text-body-medium text-text-primary">{s.title}</p>
            <Group><Row label={t("Board")} value={s.board} /><Row label={t("Tags")} value={s.tags.join(", ")} /><Row label={t("Saved from")} value={s.from} /><Row label={t("Why it works")} sub={s.why} /><Row label={t("Note")} sub="Try this for the Brightwell story" /></Group>
            <div className="flex flex-wrap gap-2"><Primary label={t("Ads like this")} onClick={() => openArtifact("make:library", { expand: true })} /><Quiet onClick={runFlow("linkedin", "post")}>{t("LinkedIn post like this")}</Quiet><Quiet onClick={runFlow("ads", "ads")}>{t("Page like this")}</Quiet></div>
          </div>
        </div>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Swipe files")} sub={t("{value1} saves · {value2} boards", { value1: sw.summary.total, value2: sw.summary.boards })} right={<Primary label={t("Find patterns")} variant="secondary" onClick={() => findPatterns(SWIPES)} />} />
      {variant === "importing" && <div className="flex flex-col gap-1.5 rounded-xl bg-background-secondary-default px-3 py-2.5"><p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Importing 312 X bookmarks · 120 of 312")}</p><span className="block h-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full w-[38%] rounded-full bg-accent-500" /></span></div>}
      {variant === "save-failed" && <Warn>{t("This picture is over 5 MB. Try a smaller screenshot.")}</Warn>}
      {variant === "x-signed-out" && <Warn>{t("X signed us out.")} <b className="font-medium">{t("Connect X again")}</b></Warn>}
      {variant === "saved" && <Done>{t("Saved to Board “Hooks” · tagged: big number, social proof")}</Done>}
      <div className={cx("flex min-w-0 gap-5", !roomy ? "flex-col" : "max-lg:flex-col")}>
        {roomy ? <nav className="hidden w-48 shrink-0 flex-col lg:flex">{["All saves", "What it's for", "Hooks", "Proof", "Carousels", "Product"].map((b) => <button key={b} type="button" onClick={() => setBoard(b)} className={cx("flex min-h-9 cursor-pointer items-center rounded-lg px-2 text-body-2-regular", board === b ? "bg-accent-500/12 text-accent-600" : "text-text-secondary hover:bg-background-secondary-hover")}>{b}</button>)}<button type="button" className="min-h-9 px-2 text-start text-body-2-medium text-accent-600">{t("+ New board")}</button></nav> : null}
        {roomy ? <div className="lg:hidden"><Tabs items={["All saves", t("Hooks"), t("Proof"), t("Carousels")].map((b) => [b, b] as [string, string])} value={board} onChange={setBoard} /></div> : <Tabs items={["All saves", t("Hooks"), t("Proof"), t("Carousels")].map((b) => [b, b] as [string, string])} value={board} onChange={setBoard} />}
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <div className="flex flex-wrap gap-2"><Find label={t("Search saves")} />{["Type", "Platform", "Tag"].map((f) => <button key={f} type="button" className="flex min-h-11 items-center rounded-full px-3 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default lg:min-h-9">{f}</button>)}</div>
          <div className="columns-2 gap-3 @3xl:columns-3 [&>*]:mb-3">
            {SWIPES.filter((s) => board === "All saves" || board === "What it's for" || s.board === board).map((s, i) => (
              <button key={s.id} type="button" onClick={() => setOpen(s.id)} className="block w-full break-inside-avoid text-start"><LibTile ad={pics[i]!} /><span className="block px-0.5 pt-1.5 text-body-2-medium text-text-primary">{s.title}</span><span className="block px-0.5 text-caption-1-regular text-text-tertiary">{s.board} · {s.tags.join(", ")}</span></button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ Infographic / carousel
export function InfographicView({ variant }: { variant?: string }) {
  const { deck: RENEWAL_DECK } = useSamples();
  const [look, setLook] = useState<LookId>("navy");
  const [ver, setVer] = useState(2);
  const [saved, setSaved] = useState(false);
  const [change, setChange] = useState("");
  const [changed, setChanged] = useState(false);
  const running = variant === "running";
  const made = running ? 3 : variant === "stopped" ? 6 : 10;
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("5 clauses to check before a contract renews")} sub={running ? t("Making slide 4 of 10 · about 8 min left") : t("10 slides · 4:5 · {value1}{value2} · v{ver}", { value1: LOOKS[look].name, value2: look === "navy" ? " (main)" : "", ver })}
        right={variant === "posted" ? <Primary label={t("See it on LinkedIn")} variant="secondary" href="https://www.linkedin.com" /> : variant === "scheduled" ? <Primary label={t("Open the post")} variant="secondary" href="/agent/linkedin?open=post:scheduled" /> : <Primary label={t("Post on LinkedIn")} disabled={running} title={running ? t("Slides are still being made") : undefined} />} />
      <PhoneNote />
      <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">
        {variant === "posted" ? t("Posted on LinkedIn · Tue Dec 8, 8:31 AM · See it on LinkedIn") : variant === "scheduled" ? "Posts Tue 8:30 AM as Sarah · open the post to change it" : variant === "drafted" ? t("Post drafted, not posted · Post on LinkedIn") : t("Not on LinkedIn yet · Post on LinkedIn opens a post with these slides attached")}
      </p>
      {variant === "stopped" && <Warn>{t("It stopped before it finished (6 of 10).")} <b className="font-medium">{t("Make it again")}</b> {t("· nothing was charged for the unfinished part")}</Warn>}
      {variant === "name" && <Warn>{t("Slide 3 shows a name. It was made again once and still does.")} <b className="font-medium">{t("Make slide 3 again · $0.03")}</b></Warn>}
      <div className="grid grid-cols-2 gap-3 @2xl:grid-cols-3 @4xl:grid-cols-5">
        {RENEWAL_DECK.map((s, i) => i < made ? (
          <figure key={i} className={cx("flex flex-col gap-1", variant === "name" && i === 2 && "rounded-md ring-2 ring-text-secondary")}><Slide s={s} n={i + 1} of={10} look={look} /><figcaption className="text-caption-1-regular text-text-tertiary tabular-nums">{i + 1} · {s.kind === "cover" ? t("Cover") : s.kind === "close" ? t("Last slide") : s.kind === "number" ? t("Big number") : s.kind === "check" ? t("Checklist") : s.kind === "table" ? t("Table") : s.kind === "steps" ? t("Steps") : s.kind === "icons" ? t("Icons") : s.kind === "quote" ? t("Quote") : t("Point")}</figcaption></figure>
        ) : <div key={i} className="flex aspect-[4/5] items-center justify-center rounded-md bg-background-secondary-default">{i === made && running ? <RiLoader4Line className="size-5 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-label={t("Making")} /> : <span className="text-caption-1-regular text-text-tertiary">{i + 1}</span>}</div>)}
      </div>
      {!running && (
        <>
          <div className="flex flex-wrap items-center gap-2 px-1">
            <input aria-label={t("Change it in plain words")} value={change} onChange={(e) => { setChange(e.target.value); setChanged(false); }} placeholder={t("Change it in plain words: “make slide 6 a table of 3 rows”")} className="h-11 min-w-60 flex-1 rounded-full bg-background-primary-default px-4 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10" />

            {changed ? <Done onUndo={() => setChanged(false)}>{t("Changed · new version saved")}</Done> : <Primary label={t("Change it")} price="$0.02 a slide" variant="secondary" disabled={!change.trim()} title={change.trim() ? undefined : t("Say the change first")} onClick={() => { setChanged(true); setChange(""); }} />}
          </div>
          <Group title={t("Style")}>
            <div className="flex flex-wrap gap-2 py-3 pe-3">{(Object.keys(LOOKS) as LookId[]).map((k) => <button key={k} type="button" onClick={() => setLook(k)} aria-pressed={look === k} className={cx("flex items-center gap-2 rounded-xl p-1.5 pe-3 text-body-2-medium ring-inset", look === k ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><span className="w-9"><Slide s={RENEWAL_DECK[0]!} n={1} of={10} look={k} /></span>{LOOKS[k].name}{k === "navy" && <span className="text-text-tertiary">{t("· Main")}</span>}</button>)}</div>
          </Group>
          <Group title={t("Checks")}>
            <Row label={t("Words fit every slide")} value={<Status size="sm">{t("OK")}</Status>} />
            <Row label={t("No person's name or bait on a slide")} value={variant === "name" ? <Status size="sm">{t("Slide 3")}</Status> : <Status size="sm">{t("OK")}</Status>} />
            <Row label={t("Last slide never says Swipe")} value={<Status size="sm">{t("OK")}</Status>} />
            <Row label={t("Brand look")} sub={variant === "unchecked" ? t("Nobody could look at it") : t("Checked by your AI (Claude)")} value={variant === "unchecked" ? <Status size="sm">{t("Brand look not checked")}</Status> : <Status size="sm">{t("OK")}</Status>} />
          </Group>
          <div className="flex flex-wrap items-center gap-1 px-1">
            <span className="text-body-2-regular text-text-tertiary">{t("Versions")}</span>
            {[1, 2].map((v) => <button key={v} type="button" onClick={() => setVer(v)} className={cx("w-10 overflow-hidden rounded-md ring-inset", ver === v ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><Slide s={RENEWAL_DECK[0]!} n={1} of={10} look={v === 1 ? "paper" : look} /></button>)}
            <span className="ms-auto flex gap-1"><Then label={t("Download PNG")} done={t("In the demo there's no file to save")} /><Then label={t("Download PDF")} done={t("In the demo there's no file to save")} /><Quiet onClick={runFlow("creatives", "carousel")}>{t("Create new")}</Quiet>{saved ? <Done onUndo={() => setSaved(false)}>{t("Saved as our style")}</Done> : <Quiet onClick={() => setSaved(true)}>{t("Save as our style")}</Quiet>}</span>
          </div>
        </>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ Our styles
export function StylesView({ variant }: { variant?: string }) {
  const { deck: RENEWAL_DECK } = useSamples();
  const [main, setMain] = useState<LookId>("navy");
  const [gone, setGone] = useState<LookId | null>(null);
  const [using, setUsing] = useState<LookId | null>(null);
  if (variant === "empty") return <><ViewHead title={t("Our styles")} sub={t("Same list as Company › Brand › Style")} /><Empty agent="creatives" title={t("No saved style yet.")} line={t("Finish an infographic and Save as our style.")} /></>;
  const ids = (Object.keys(LOOKS) as LookId[]).sort((a, b) => (a === main ? -1 : b === main ? 1 : 0));
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Our styles")} sub={t("Same list as Company › Brand › Style · the main style is picked on every new picture")} right={<Then label={t("Make a new style")} price="$0.02" variant="secondary" undo done={t("Making a sample of the new style · about a minute")} />} />
      {variant === "sample-failed" && <Warn>{t("The sample didn't draw.")} <b className="font-medium">{t("Try again · $0.02")}</b></Warn>}
      <div className="grid grid-cols-1 gap-3 @2xl:grid-cols-3">
        {ids.map((k) => (
          <div key={k} className={cx("flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3", gone === k && "opacity-40")}>
            <div className="grid grid-cols-2 gap-2"><Slide s={RENEWAL_DECK[0]!} n={1} of={10} look={k} /><Slide s={RENEWAL_DECK[4]!} n={5} of={10} look={k} /></div>
            <p className="flex items-center gap-2 text-body-medium text-text-primary">{LOOKS[k].name}{k === main && <Status size="sm">{t("Main style")}</Status>}</p>
            {gone === k ? <Done onUndo={() => setGone(null)}>{t("Removed")}</Done> : <span className="flex gap-1">{k !== main && <Quiet onClick={() => setMain(k)}>{t("Make main")}</Quiet>}{using === k ? <Done onUndo={() => setUsing(null)}>{t("Used for the next picture")}</Done> : <Quiet onClick={() => setUsing(k)}>{t("Use")}</Quiet>}{k !== main && <Quiet onClick={() => setGone(k)}>{t("Remove")}</Quiet>}</span>}
          </div>
        ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("New style from a picture (up to 6 MB) or a description.")} <RiCheckLine className="inline size-3.5" aria-hidden /> {t("Works for pictures and carousels.")}</p>
    </div>
  );
}
