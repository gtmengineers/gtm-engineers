"use client";
// The Ad library for a real company: every ad in it, with its own picture or video, a search that searches and filters
// that filter. The demo keeps its drawn slice (galleries.tsx).
import { RiArrowLeftSLine, RiArrowRightSLine, RiExternalLinkLine, RiPlayFill, RiSearchLine, RiStarFill } from "@remixicon/react";
import { useDeferredValue, useMemo, useState } from "react";
import { useFrame, ViewSkeleton } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { fileSrc, GROUP_ORDER, liUrl, mixed, PROVEN, STAGES, tagOf, useAdLibrary, type LibAd } from "@/lib/ad-library";
import { TAG_LABEL, TAGS, type TagKey } from "@/lib/ad-tags";
import { t, tx } from "@/lib/i18n";
import { Group, Primary, Row } from "../../linkedin/_shared/panels";
import { ViewHead } from "./make";
import { saveSwipe } from "./live-swipe";

const FORMATS = ["Image", "Video", "Carousel", "Document", "Text"];
const pill = "min-h-11 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:min-h-9";
const off = "bg-transparent text-text-secondary ring-border-button-default hover:bg-background-secondary-default", on = "bg-accent-500/12 text-accent-600 ring-accent-500";

/** The ad's own picture. One that can't be had (no internet) says whose it is, in the ad's words; never a made-up picture. */
function Pic({ ad, big }: { ad: LibAd; big?: boolean }) {
  const [gone, setGone] = useState(false);
  if (gone || !ad.pic) return (
    <span className="flex w-full flex-col justify-end gap-1 rounded-lg bg-background-secondary-default p-3 text-start" style={{ aspectRatio: "1" }}>
      <span className="line-clamp-5 text-body-medium text-text-primary">{ad.headline || ad.copy}</span><span className="text-caption-1-regular text-text-tertiary">{t("The picture couldn't be loaded")}</span>
    </span>
  );
  if (big && ad.video) return <video key={ad.id} controls playsInline preload="metadata" poster={fileSrc(ad.pic)} src={fileSrc(ad.video)} className="w-full rounded-[10px] bg-black" />;
  return (
    <span className="relative block w-full overflow-hidden rounded-lg bg-background-secondary-default" style={{ aspectRatio: ad.w && ad.h ? `${ad.w} / ${ad.h}` : undefined }}>
      <img src={fileSrc(ad.pic)} alt={ad.headline || ad.company} loading="lazy" decoding="async" onError={() => setGone(true)} className="block h-full w-full object-cover" />
      {ad.video && <span className="absolute end-2 bottom-2 flex size-8 items-center justify-center rounded-full bg-black/60 text-white"><RiPlayFill className="size-4" aria-label={t("Video")} /></span>}
    </span>
  );
}

function Pick({ label, all, value, options, set }: { label: string; all: string; value: string; options: readonly string[]; set: (v: string) => void }) {
  return (
    <select aria-label={label} value={value} onChange={(e) => set(e.target.value)} className={cx(pill, value ? on : off)}>
      <option value="">{all}</option>{options.map((o) => <option key={o} value={o}>{tx(o)}</option>)}
    </select>
  );
}

export function LiveAdLibrary() {
  const { openArtifact } = useFrame();
  const { lib, loaded } = useAdLibrary();
  const [group, setGroup] = useState(""), [company, setCompany] = useState(""), [format, setFormat] = useState(""), [text, setText] = useState("");
  const [pick, setPick] = useState<Partial<Record<TagKey, string>>>({});
  const [proven, setProven] = useState(false), [more, setMore] = useState(1), [open, setOpen] = useState<string>();
  const find = useDeferredValue(text.trim().toLowerCase());
  const ads = useMemo(() => lib?.ads ?? [], [lib]);
  const companies = useMemo(() => [...new Set(ads.map((a) => a.company))].sort((a, b) => a.localeCompare(b)), [ads]);
  const list = useMemo(() => {
    const words = find.split(/\s+/).filter(Boolean);
    return mixed(ads.filter((a) => (!group || a.group === group) && (!company || a.company === company) && (!format || a.format === format) && (!proven || a.runsAs >= PROVEN)
      && (Object.entries(pick) as [TagKey, string][]).every(([k, v]) => !v || tagOf(a, k) === v)
      && words.every((w) => `${a.company} ${a.headline} ${a.copy} ${a.tags?.onImage ?? ""}`.toLowerCase().includes(w))), 8);
  }, [ads, group, company, format, proven, pick, find]);
  if (!loaded) return <ViewSkeleton />;
  const again = (f: () => void) => { f(); setMore(1); };
  const clear = () => again(() => { setGroup(""); setCompany(""); setFormat(""); setText(""); setPick({}); setProven(false); });
  const make = (id: string) => openArtifact(`make:library:${id}`);
  const at = open ? list.findIndex((a) => a.id === open) : -1;
  if (at >= 0) return <Full ad={list[at]!} n={at + 1} of={list.length} back={() => setOpen(undefined)} move={(d) => setOpen(list[(at + d + list.length) % list.length]!.id)} make={make} />;
  const shown = list.slice(0, more * 40);
  return (
    <div className="flex flex-col gap-4" data-ad-library="">
      <ViewHead title={t("Ad library")} sub={t("{value1} LinkedIn ads from {companies} B2B companies · Picked by Understory", { value1: ads.length.toLocaleString("en-US"), companies: companies.length })} />
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex h-11 min-w-56 flex-1 items-center gap-2 rounded-full bg-background-primary-default px-3 ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">
          <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          <input type="search" value={text} onChange={(e) => again(() => setText(e.target.value))} aria-label={t("Search ads, companies, words")} placeholder={t("Search ads, companies, words")} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
        </label>
        <Pick label={t("Category")} all={t("Any category")} value={group} options={GROUP_ORDER} set={(v) => again(() => setGroup(v))} />
        <Pick label={t("Company")} all={t("Any company")} value={company} options={companies} set={(v) => again(() => setCompany(v))} />
        <Pick label={t("Format")} all={t("Any format")} value={format} options={FORMATS} set={(v) => again(() => setFormat(v))} />
        {(Object.keys(TAGS) as TagKey[]).map((k) => <Pick key={k} label={tx(TAG_LABEL[k])} all={tx(TAG_LABEL[k])} value={pick[k] ?? ""} options={k === "stage" ? STAGES : TAGS[k]} set={(v) => again(() => setPick({ ...pick, [k]: v }))} />)}
        <button type="button" aria-pressed={proven} onClick={() => again(() => setProven(!proven))} title={t("Ran as 10 or more ads")} className={cx(pill, "flex items-center gap-1", proven ? on : off)}><RiStarFill className="size-3.5" aria-hidden />{t("Proven")}</button>
      </div>
      {list.length !== ads.length && <p role="status" className="flex items-center gap-2 px-1 text-body-2-regular text-text-tertiary">{list.length ? t("{n} of {of} ads", { n: list.length.toLocaleString("en-US"), of: ads.length.toLocaleString("en-US") }) : t("No ads match.")}<Quiet onClick={clear}>{t("Clear")}</Quiet></p>}
      <div className="columns-2 gap-3 @3xl:columns-3 @5xl:columns-4 [&>*]:mb-3">
        {shown.map((a) => (
          <button key={a.id} type="button" onClick={() => setOpen(a.id)} className="block w-full cursor-pointer break-inside-avoid rounded-lg text-start outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring">
            <Pic ad={a} />
            <span className="flex items-center gap-1.5 px-0.5 pt-1.5 text-caption-1-regular text-text-tertiary"><span className="truncate">{a.company}</span>·<span>{tx(tagOf(a, "stage"))}</span>{a.runsAs >= PROVEN && <span className="ms-auto shrink-0" title={t("Ran as {runsAs} ads", { runsAs: a.runsAs })}>{t("Proven")}</span>}</span>
          </button>
        ))}
      </div>
      {list.length > shown.length && <div className="px-1"><Primary label={t("Show {value1} more", { value1: Math.min(40, list.length - shown.length) })} variant="secondary" onClick={() => setMore(more + 1)} /></div>}
    </div>
  );
}

function Full({ ad, n, of, back, move, make }: { ad: LibAd; n: number; of: number; back: () => void; move: (d: number) => void; make: (id: string) => void }) {
  const [saved, setSaved] = useState<Record<string, "saved" | "failed">>({});
  const s = saved[ad.id];
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-2 px-1">
        <Quiet onClick={back}><RiArrowLeftSLine className="size-4" aria-hidden />{t("Ad library")}</Quiet>
        <span className="ms-auto text-body-2-regular text-text-tertiary tabular-nums">{t("{value1} of {of}", { value1: n, of })}</span>
        <Quiet onClick={() => move(-1)}><RiArrowLeftSLine className="size-5" aria-label={t("Previous")} /></Quiet><Quiet onClick={() => move(1)}><RiArrowRightSLine className="size-5" aria-label={t("Next")} /></Quiet>
      </div>
      <div className="grid gap-5 @3xl:grid-cols-[minmax(0,420px)_1fr]">
        <div><Pic key={ad.id} ad={ad} big /></div>
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-1"><p className="text-body-medium text-text-primary">{ad.company}</p><p className="text-body-regular text-text-primary">{ad.headline}</p><p className="text-body-2-regular whitespace-pre-line text-text-secondary">{ad.copy}</p></div>
          <div className="flex flex-wrap gap-2">
            <Primary label={t("Make one like this")} onClick={() => make(ad.id)} />
            <Primary label={s === "saved" ? t("Saved to swipe files") : t("Save to swipe files")} variant="secondary" disabled={s === "saved"} onClick={() => void saveSwipe(ad).then((ok) => setSaved((x) => ({ ...x, [ad.id]: ok ? "saved" : "failed" })))} />
            <Quiet onClick={() => window.open(liUrl(ad.id), "_blank", "noopener")}><RiExternalLinkLine className="size-4" aria-hidden />{t("Open on LinkedIn")}</Quiet>
          </div>
          {s === "failed" && <p role="status" className="text-body-2-regular text-text-secondary">{t("Didn't save. Try again.")}</p>}
          <Group>
            {(Object.keys(TAGS) as TagKey[]).map((k) => <Row key={k} label={tx(TAG_LABEL[k])} value={tx(tagOf(ad, k))} />)}
            <Row label={t("Format")} value={tx(ad.format)} />
            <Row label={t("Ran as")} sub={ad.runsAs >= PROVEN ? t("Proven: 10 or more ads") : undefined} value={t("{n} ads", { n: ad.runsAs })} />
          </Group>
        </div>
      </div>
    </div>
  );
}
