"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// Reach side of ABM (F6, F7, F8, F13): the Ad maker (Large: Library · Format · Ads · Audience · Budget, LinkedIn feed
// preview), Ads, Ads by account (company level), Pick a look (the 134 reference pages), the Landing page (Look) and its
// editor (Large, Ghost-calm canvas, settings slide-in), the Hand-off brief (Ghost doc), Rep emails, Gift.
import { RiCheckLine, RiComputerLine, RiMoreFill, RiSmartphoneLine, RiUploadLine } from "@remixicon/react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { useRef, useState } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { ChartCard, DataTable, PersonAvatar, useFrame, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Card, Done, Group, Line, Row, Skeleton, Warn } from "@/components/agent-frame/ui";
import { Act, CopyButton, Primary, AccountName, BiggerScreen, Chips, Doc, H2, P, Src, StepLine, UL, PanelTitle } from "./ui";
import { MiniPage } from "./cards";
import type { LibAd } from "./model";
import { useAdLibrary, useAdsByAccount, useOurAds, useTailored } from "./use-abm";
import type { AbmAdByAccount } from "@/contracts/abm";
import { PagePicture } from "@/components/page-picture";
import { LOOKS } from "./looks";
import { walletOn } from "@/lib/mode";

/* ================================================================ Ad maker (Large) */

const AD_STEPS = [msg("Library"), msg("Format"), msg("Ads"), msg("Audience"), msg("Budget")];
const STEP_OF: Record<string, number> = { library: 0, format: 1, ads: 2, audience: 3, budget: 4 };

/** One ad drawn as a LinkedIn feed post (LinkedIn's own light look, even in dark mode). */
function FeedAd({ company, headline, intro, ratio = "wide", small }: { company: string; headline: string; intro?: string; ratio?: LibAd["ratio"]; small?: boolean }) {
  const hue = [...company].reduce((h, ch) => h + ch.charCodeAt(0), 0) % 360;
  return (
    <div className="overflow-hidden rounded-xl bg-white text-[#191919] ring-1 ring-black/10">
      <div className="flex items-center gap-2 px-3 pt-3">
        <span className="flex size-8 items-center justify-center rounded-md text-[12px] font-semibold text-white" style={{ background: `hsl(${hue} 45% 38%)` }}>{company.slice(0, 1)}</span>
        <span className="flex min-w-0 flex-col"><span className="truncate text-[12px] font-semibold">{company}</span><span className="text-[11px] text-[#666]">{t("Promoted")}</span></span>
      </div>
      {intro && !small && <p className="line-clamp-2 px-3 pt-2 text-[12px] leading-4 text-[#333]">{intro}</p>}
      <div className={cx("mt-2 flex items-end p-3", ratio === "tall" ? "aspect-[4/5]" : ratio === "square" ? "aspect-square" : "aspect-[1.91/1]")} style={{ background: `linear-gradient(135deg, hsl(${hue} 40% 92%), hsl(${(hue + 40) % 360} 45% 80%))` }}>
        <span className={cx("font-semibold leading-tight", small ? "text-[12px]" : "text-[15px]")} style={{ color: `hsl(${hue} 50% 22%)` }}>{headline}</span>
      </div>
      <div className="flex items-center gap-2 border-t border-black/5 px-3 py-2"><span className="min-w-0 flex-1 truncate text-[11px] text-[#444]">{headline}</span><span className="shrink-0 rounded-full border border-[#0a66c2] px-2 py-0.5 text-[11px] font-semibold text-[#0a66c2]">{t("Learn more")}</span></div>
    </div>
  );
}

export function AdMaker({ step: stepId, variant }: { step?: string; variant?: string }) {
  const [step, setStep] = useState(STEP_OF[stepId ?? "library"] ?? 0);
  const [picked, setPicked] = useState<Set<string>>(new Set(stepId && stepId !== "library" ? ["1480170026", "1600856094"] : []));
  const [fmt, setFmt] = useState("Single image");
  const [sel, setSel] = useState(0);
  const { openArtifact } = useFrame();
  const { rows: FERNWAY_ADS } = useOurAds();
  const preview = step >= 2 ? FERNWAY_ADS[sel] ?? null : null;
  return (
    <div className="flex min-h-full flex-col gap-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="flex min-w-0 flex-col"><h2 className="text-title-3-semibold text-text-primary">{t("Tier 1 ads")}</h2><p className="text-body-2-regular text-text-tertiary">{t("{value} · 8 accounts + 2 clusters", { value: variant === "restored" ? "Draft restored at step 3 · Saved" : "Saved" })}</p></div>
        <div className="min-w-0 flex-1 max-lg:hidden"><StepLine steps={AD_STEPS} at={step} onPick={setStep} /></div>
        <p className="w-full text-body-medium text-text-secondary lg:hidden">{t("Step {value} of {length} · {value2}", { value: step + 1, length: AD_STEPS.length, value2: tx(AD_STEPS[step]!) })}</p>
      </div>
      <BiggerScreen what={t("start, pause and read results")} />
      <div className={cx("grid min-h-0 flex-1 gap-5", step >= 2 && "@4xl:grid-cols-[minmax(0,1fr)_340px]")}>
        <div className="flex min-w-0 flex-col gap-4">
          {step === 0 && <Library variant={variant} picked={picked} onPick={(id) => { const n = new Set(picked); if (n.has(id)) n.delete(id); else if (n.size < 3) n.add(id); setPicked(n); }} />}
          {step === 1 && (
            <div className="flex flex-col gap-3">
              <p className="px-1 text-body-regular text-text-secondary">{t("From your 2 picks (6sense, Vidyard): single images with one bold line.")}</p>
              <div className="grid gap-3 @2xl:grid-cols-2">
                {([["Single image", "1200×627 or 1080×1080 · the most common"], ["Document", "A short PDF people swipe in the feed"], ["Video", "15–30 s · your own clip or made from a picture"], ["Thought-leader post", "A post by someone at Fernway, boosted"]] as const).map(([textValue, s]) => (
                  <button key={textValue} type="button" onClick={() => setFmt(textValue)} className={cx("flex cursor-pointer flex-col gap-1 rounded-2xl border-2 p-4 text-start", fmt === textValue ? "border-accent-500 bg-background-primary-default" : "border-transparent bg-background-secondary-default hover:bg-background-secondary-hover")}>
                    <span className="text-body-medium text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-tertiary">{s}</span>
                  </button>
                ))}
              </div>
              <p className="px-1 text-body-2-regular text-text-tertiary">{t("Carousel ads: not through LinkedIn's API yet. Conversation ads: not offered.")}</p>
            </div>
          )}
          {step === 2 && <AdsStep variant={variant} sel={sel} setSel={setSel} />}
          {step === 3 && <Audience variant={variant} />}
          {step === 4 && <Budget />}
          <div className="mt-auto flex flex-col gap-2 pt-2 sm:flex-row sm:items-center sm:justify-end">
            {step > 0 && <Primary label={t("Back")} variant="ghost" onClick={() => setStep(step - 1)} />}
            {step < 4 ? <Primary label={step === 0 ? picked.size ? tn(picked.size, "Use {count} look", "Use {count} looks") : t("Pick 1–3 looks") : t("Next")} disabled={(step === 0 && !picked.size) || (step === 3 && variant === "under300")} title={step === 3 && variant === "under300" ? "Fix Ardent's audience first" : undefined} onClick={() => setStep(step + 1)} />
              : <Primary label={t("Create as a draft on LinkedIn")} price={t("Nothing runs yet")} onClick={() => openArtifact("ads:draft")} />}
          </div>
        </div>
        {preview && (
          <aside className="flex flex-col gap-3 @4xl:sticky @4xl:top-0 @4xl:self-start">
            <div className="flex items-center gap-2 px-1"><p className="min-w-0 flex-1 text-body-medium text-text-secondary">{t("LinkedIn preview")}</p><RiComputerLine className="size-4 text-accent-600" aria-label={t("Desktop")} /><RiSmartphoneLine className="size-4 text-foreground-icon-tertiary" aria-label={t("Phone")} /></div>
            <FeedAd company="Fernway" headline={preview.headline} intro={preview.intro} />
            <p className="px-1 text-body-2-regular text-text-tertiary">{t("{who} · {accounts}", { who: preview.who, accounts: tn(preview.accounts, "{count} account", "{count} accounts") })}</p>
          </aside>
        )}
      </div>
    </div>
  );
}

function Library({ variant, picked, onPick }: { variant?: string; picked: Set<string>; onPick: (id: string) => void }) {
  const [f, setF] = useState("All formats");
  const [limit, setLimit] = useState(16);
  const { rows: AD_LIBRARY } = useAdLibrary();
  if (variant === "loading") return <Skeleton rows={6} />;
  const all = AD_LIBRARY.filter((a) => f === "All formats" || a.format === f.replace(/s$/, ""));
  const list = variant === "huge" ? all.slice(0, limit) : all;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Chips label={t("Format")} items={[msg("All formats"), msg("Images"), msg("Documents"), msg("Videos")]} value={f} onChange={setF} />
        <span className="ms-auto text-body-2-regular text-text-tertiary">{t("{value} · pick 1–3 · {size} picked", { value: variant === "huge" ? `1–${list.length} of 1,067 real LinkedIn B2B ads` : "1,067 real LinkedIn B2B ads", size: picked.size })}</span>
      </div>
      <Chips label={t("Stage")} items={[msg("Any stage"), msg("Awareness"), msg("Consideration"), msg("Conversion")]} value="Any stage" onChange={() => {}} />
      <div className="columns-2 gap-3 @3xl:columns-4">
        {list.map((a) => {
          const on = picked.has(a.id);
          return (
            <button key={a.id} type="button" onClick={() => onPick(a.id)} className={cx("group mb-3 block w-full break-inside-avoid cursor-pointer rounded-2xl border-2 p-1.5 text-start transition-colors", on ? "border-accent-500 bg-background-primary-default" : "border-transparent hover:bg-background-secondary-hover")}>
              <FeedAd company={a.company} headline={a.headline} ratio={a.ratio} small />
              <span className="flex items-center gap-2 px-1 pt-1.5 text-body-2-regular text-text-tertiary"><span className="min-w-0 flex-1 truncate">{a.format} · {a.stage}</span><span className="tabular-nums">{a.days >= 90 ? t("running 90+ days") : t("{days} days", { days: a.days })}</span></span>
              <span className={cx("block px-1 pb-1 text-body-2-medium", on ? "text-accent-600" : "text-accent-600 opacity-0 group-hover:opacity-100 [@media(hover:none)]:opacity-100")}>{on ? t("Picked") : t("Use this look")}</span>
            </button>
          );
        })}
      </div>
      {variant === "huge" && list.length < all.length && <div className="flex justify-center"><Primary label={t("Load more")} variant="secondary" onClick={() => setLimit(limit + 16)} /></div>}
    </div>
  );
}

function AdsStep({ variant, sel, setSel }: { variant?: string; sel: number; setSel: (n: number) => void }) {
  const { openSettings } = useFrame();
  const [mine, setMine] = useState(false);
  const [editing, setEditing] = useState<number | null>(null);
  const [heads, setHeads] = useState<Record<number, string>>({});
  const [remade, setRemade] = useState<Set<number>>(new Set());
  const [upload, setUpload] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const { rows: FERNWAY_ADS } = useOurAds();
  if (variant === "noai" && !mine) return <Card title={t("Connect your AI to write the ads")} footer={<><Primary label={t("Connect your AI")} onClick={() => openSettings("ai")} /><Primary label={t("Write them myself")} variant="secondary" onClick={() => setMine(true)} /></>}><Line>{t("Or write them yourself. Your Claude or ChatGPT writes; we never write for you.")}</Line></Card>;
  const writing = variant === "writing";
  return (
    <div className="flex flex-col gap-3">
      {writing && <p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary"><span className="size-2 motion-safe:animate-pulse rounded-full bg-accent-500" />{t("Your AI is writing 11 ads · 6 of 11 · Making 11 pictures · 4 of 11 · $0.28 so far")}</p>}
      {variant === "refused" && <Warn>{"LinkedIn refused the draft: 'Image must be at least 1200×627' (LinkedIn's words). Make the Brightwell picture again or upload one."}</Warn>}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {FERNWAY_ADS.map((a, i) => (
          <div key={a.id} className={cx("flex flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0 sm:flex-row sm:items-start sm:gap-3", i === sel && "bg-background-primary-default/60")}>
            <button type="button" onClick={() => setSel(i)} className="flex min-w-0 flex-1 cursor-pointer flex-col gap-0.5 text-start">
              <span className="text-body-2-regular text-text-tertiary">{a.who}</span>
              <span className="text-body-medium text-text-primary">{writing && i > 1 ? t("Writing…") : heads[i] ?? a.headline}</span>
              {remade.has(i) && <span className="text-body-2-regular text-text-tertiary">{t("Asked your AI to write this one again")}</span>}
              <span className="text-body-2-regular text-text-secondary">{writing && i > 1 ? "" : a.intro}</span>
              <span className="text-body-2-regular text-text-tertiary">{t("Picture: {value}", { value: writing && i > 0 ? "making…" : variant === "refused" && i === 3 ? "too small (1000×523)" : a.pic })}</span>
            </button>
            <span className="flex shrink-0 gap-1"><Primary label={t("Edit")} variant="ghost" onClick={() => { setSel(i); setEditing(editing === i ? null : i); }} /><Primary label={t("Remake")} variant="ghost" onClick={() => setRemade(new Set(remade).add(i))} /></span>
            {editing === i && (
              <span className="flex w-full gap-1 sm:w-auto">
                <input aria-label={t("Headline")} autoFocus defaultValue={heads[i] ?? a.headline} onKeyDown={(e) => { if (e.key === "Enter") { setHeads({ ...heads, [i]: e.currentTarget.value }); setEditing(null); } }} onBlur={(e) => setHeads({ ...heads, [i]: e.currentTarget.value })} className="h-11 min-w-0 flex-1 rounded-lg bg-background-primary-default px-2 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-8" />
                <Primary label={t("Save")} variant="secondary" onClick={() => setEditing(null)} />
              </span>
            )}
          </div>
        ))}
      </div>
      <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Act label={t("Make pictures")} price={t("$0.07 each (GPT Image)")} variant="secondary" done={t("Making the pictures")} /><Primary label={t("Upload")} variant="ghost" onClick={() => file.current?.click()} /><input ref={file} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => setUpload(e.target.files?.[0]?.name ?? null)} />{upload && <span className="text-body-2-regular text-text-secondary">{t("Added {upload} to ad {value}", { upload: upload, value: sel + 1 })}</span>}<span className="flex items-center gap-1 text-body-2-regular text-text-tertiary"><RiUploadLine className="size-4" aria-hidden />{t("PNG, JPG or WebP up to 5 MB")}</span></div>
    </div>
  );
}

function Audience({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  if (variant === "connect") return <Card title={t("Ads run on your own LinkedIn ad account")} footer={<><Primary label={t("Connect LinkedIn Ads")} onClick={() => openArtifact("connections")} /><Act label={t("Save and finish later")} variant="secondary" done={t("Saved · pick up here any time")} /></>}><Line>{t("Connect LinkedIn Ads (you sign in; we never connect for you). Then pick the ad account.")}</Line></Card>;
  const under = variant === "under300";
  return (
    <div className="flex flex-col gap-3">
      <Group title={t("Who sees it")}>
        <Row label={t("8 accounts get their own ad")} sub={t("300+ members each")} value="1:1" />
        <Row label={t("13 share 2 cluster ads")} sub={t("Hospital groups · Regional banks")} value={t("Clusters")} />
        <Row label={t("Companies")} sub={t("Uploaded to LinkedIn as a company list (up to 200 per 1:1 group)")} value="21" />
      </Group>
      <Group title={t("Titles")}>
        <div className="flex flex-wrap gap-1.5 py-3 pe-3">{["General Counsel", "Legal Operations", "Chief Financial Officer", "Procurement", "Contracts Manager", ...(under ? [] : ["VP Finance"])].map((textValue) => <span key={textValue} className="rounded-full bg-background-primary-default px-3 py-1 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default">{textValue}</span>)}<button type="button" className="rounded-full px-3 py-1 text-body-2-medium text-accent-600 hover:underline">{t("+ Add titles")}</button></div>
        <Row label={t("Audience size")} value={under ? "1,100 members" : "1,240 members"} />
      </Group>
      {under && <Warn>{"Ardent's audience is 140 members; LinkedIn needs 300. Add VP Finance titles (+220) · Put Ardent in the bank cluster · Add 2 similar banks. Create stays off until it's fixed."}</Warn>}
    </div>
  );
}

function Budget() {
  const [ok, setOk] = useState(true);
  return (
    <div className="flex flex-col gap-3">
      <Group title={t("Budget")}>
        <Row label={t("Daily")} value="$40" />
        <Row label={t("Dates")} value="Jan 8 – Mar 31" />
        <Row label={t("Total")} sub={walletOn() ? t("Paid to LinkedIn, not your wallet") : t("Paid to LinkedIn")} value="$3,320" />
        <Row label={t("Monthly cap")} sub={t("Ads stop at the cap and I ask you")} value="$500" />
      </Group>
      <label className="flex cursor-pointer items-center gap-2 px-1 text-body-regular text-text-primary"><Checkbox aria-label={t("Not political advertising")} isSelected={ok} onChange={setOk} />{t("Not political advertising (LinkedIn asks)")}</label>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Created as a draft on LinkedIn. Nothing runs until you press Start.")}</p>
    </div>
  );
}

/* ================================================================ Ads, ads by account */

export function AdsView({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Ads")} /><p className="px-1 py-8 text-center text-body-regular text-text-secondary">{t("No ads yet. Make your first: pick from ads that already work.")}</p></div>;
  const status = variant === "draft" ? "Draft on LinkedIn" : variant === "cap" ? "Stopped at the $500 cap" : "Live";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Ads")} sub={t("Ad account 519401000 · paid to LinkedIn")} right={<span className="flex flex-wrap gap-1">{variant === "draft" ? <Primary label={t("Start Tier 1 ads")} price={t("$40/day · ends Mar 31")} onClick={() => openArtifact("ads")} /> : variant === "cap" ? <Act label={t("Raise to $700")} price={t("+$200 this month")} done={t("Cap raised to $700 · Tier 1 runs again")} /> : null}<Primary label={t("Ads by account")} variant="secondary" onClick={() => openArtifact("ads-by-account")} /><Primary label={t("Open in LinkedIn")} variant="ghost" href="https://www.linkedin.com/campaignmanager/" /></span>} />
      <Group title={t("Campaigns")}>
        <Row label={t("Tier 1 · 1:1 and clusters")} sub={t("{status} · $40/day · Jan 8 – Mar 31{value}", { status: status, value: variant === "draft" ? "" : " · $280 spent" })} value={<span className={cx("text-body-2-regular", variant === "cap" ? "text-text-secondary" : variant === "draft" ? "text-text-tertiary" : "text-text-secondary")}>{variant === "draft" ? t("Draft") : variant === "cap" ? t("Stopped") : t("Live")}</span>} />
        <Row label={t("Tier 2 · Hospital groups")} sub={t("Live · $25/day · $1,680 spent")} value={<span className="text-body-2-regular text-text-secondary">{t("Live")}</span>} />
        <Row label={t("Tier 3 · awareness")} sub={t("Live · $8/day · $510 spent")} value={<span className="text-body-2-regular text-text-secondary">{t("Live")}</span>} />
      </Group>
    </div>
  );
}

type AdRow = AbmAdByAccount;
export function AdsByAccount() {
  const { state, setExpanded } = useFrame();
  const { rows: ADS_BY_ACCOUNT } = useAdsByAccount();
  const cols: Column<AdRow>[] = [
    { id: "a", label: t("Account"), cell: (r) => <AccountName id={r.id} size="xs" sub={null} />, sort: (r) => r.name },
    { id: "imp", label: t("Impressions"), num: true, cell: (r) => (r.low ? <span className="text-text-tertiary" title={t("LinkedIn hides companies with too little activity.")}>{t("below LinkedIn's minimum")}</span> : r.imp.toLocaleString("en-US")), sort: (r) => r.imp },
    { id: "clicks", label: t("Clicks"), num: true, cell: (r) => (r.low ? "" : r.clicks), sort: (r) => r.clicks },
    { id: "ctr", label: "CTR", num: true, cell: (r) => (r.low ? "" : `${((r.clicks / r.imp) * 100).toFixed(1)}%`), sort: (r) => (r.imp ? r.clicks / r.imp : 0) },
    { id: "spend", label: t("Spend"), num: true, cell: (r) => `$${r.spend}`, sort: (r) => r.spend },
    { id: "eng", label: t("Engagement since ads"), num: true, cell: (r) => (r.low ? "—" : `+${Math.round(r.clicks / 3)}`), sort: (r) => r.clicks },
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Tier 1 ads by account")} sub={t("Jan 8 – now · $280 spent of $3,320")} />
      {state.expanded && <ChartCard title={t("Impressions per tier")} value="17,180" caption={t("Last 6 weeks · company level")} data={["Jan 8", "Jan 15", "Jan 22", "Jan 29", "Feb 5", "Feb 12"].map((label, i) => ({ label, t1: 1800 + i * 420, t2: 1200 + i * 260 }))} series={[{ key: "t1", label: t("Tier 1"), color: "blue" }, { key: "t2", label: t("Tier 2"), color: "grey" }]} className="h-[260px]" />}
      {state.expanded ? (
        <DataTable label={t("Ads by account")} rows={ADS_BY_ACCOUNT} columns={cols} minWidth="min-w-[640px]" mobileCard={(r) => <div className="flex items-center gap-3"><span className="min-w-0 flex-1"><AccountName id={r.id} size="xs" sub={r.low ? t("below LinkedIn's minimum") : t("{value} impressions · {clicks} clicks", { value: r.imp.toLocaleString("en-US"), clicks: r.clicks })} /></span><span className="text-body-medium tabular-nums">${r.spend}</span></div>} />
      ) : (
        <>
          <Group>{ADS_BY_ACCOUNT.slice(0, 6).map((r) => <Row key={r.id} label={<AccountName id={r.id} size="xs" sub={r.low ? t("below LinkedIn's minimum") : t("{value} impressions · {clicks} clicks", { value: r.imp.toLocaleString("en-US"), clicks: r.clicks })} />} value={`$${r.spend}`} />)}</Group>
          <div><Primary label={t("Open the full view")} variant="secondary" onClick={() => setExpanded(true)} /></div>
        </>
      )}
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("LinkedIn reports by company, 12–24 h late. It never names people. Hover a row to exclude it.")}</p>
      {state.expanded && <Group title={t("Who saw it (job function)")}><Row label={t("Legal")} value="41%" /><Row label={t("Finance")} value="27%" /><Row label={t("Purchasing")} value="18%" /><Row label={t("Operations")} value="14%" /></Group>}
    </div>
  );
}

/* ================================================================ Landing pages */

export function LpPick({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const [kind, setKind] = useState("All");
  const [pick, setPick] = useState<string | null>(null);
  const prompt = variant === "prompt";
  if (variant === "loading") return <Skeleton rows={6} />;
  const kinds = ["All", ...Array.from(new Set(LOOKS.map((l) => l[2])))];
  const list = prompt ? [LOOKS.find((l) => l[1] === "Hinge Health Google")!, LOOKS.find((l) => l[2] === "Case study")!, LOOKS.find((l) => l[2] === "ABM 1:1")!].filter(Boolean) : LOOKS.filter((l) => kind === "All" || l[2] === kind);
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={prompt ? t("The 3 closest looks") : t("Pick a look")} sub={prompt ? "From the 134, for “a page for Brightwell's CFO about cutting review time”" : t("{length} reference pages · the look only, the words are yours", { length: LOOKS.length })} right={pick ? <Primary label={t("Use this look")} onClick={() => openArtifact("lp-editor", { expand: true })} /> : undefined} />
      {!prompt && <Chips label={t("Kind")} items={kinds} value={kind} onChange={setKind} />}
      <div className={cx("grid gap-3", prompt ? "grid-cols-1 @2xl:grid-cols-3" : "grid-cols-2 @3xl:grid-cols-4")}>
        {list.slice(0, prompt ? 3 : 24).map(([src, name, k]) => (
          <button key={src} type="button" onClick={() => setPick(src)} className={cx("group flex cursor-pointer flex-col gap-1.5 rounded-2xl border-2 p-1.5 text-start", pick === src ? "border-accent-500 bg-background-primary-default" : "border-transparent hover:bg-background-secondary-hover")}>
            <span className="block aspect-[3/4] overflow-hidden rounded-xl bg-background-secondary-default ring-1 ring-black/5">
              <PagePicture src={src} alt="" loading="lazy" decoding="async" className="w-full object-cover object-top" />
            </span>
            <span className="flex items-center gap-2 px-1"><span className="min-w-0 flex-1 truncate text-body-2-medium text-text-primary">{name}</span><span className="shrink-0 text-body-2-regular text-text-tertiary">{k}</span></span>
            <span className="px-1 pb-1 text-body-2-medium text-accent-600 opacity-0 group-hover:opacity-100 [@media(hover:none)]:opacity-100">{pick === src ? t("Picked") : t("Use this look")}</span>
          </button>
        ))}
      </div>
      {!prompt && kind === "All" && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Showing 24 of 135 ·")} <button type="button" className="text-accent-600 hover:underline">{t("Show more")}</button> {t("· or")} <button type="button" className="text-accent-600 hover:underline">{t("use a page you like")}</button></p>}
    </div>
  );
}

export function LpView({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const { rows: TAILORED } = useTailored();
  const [phone, setPhone] = useState(false);
  const live = variant === "live";
  const unpub = variant === "unpublished";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={"Brightwell page"} sub={live ? t("Live at try.fernway.io/brightwell") : unpub ? t("Unpublished · the link shows your homepage") : t("Draft · try.fernway.io/brightwell")} right={<span className="flex flex-wrap items-center gap-1"><Primary label={t("Open the editor")} variant="secondary" onClick={() => openArtifact("lp-editor", { expand: true })} />{live && <Primary label={t("Unpublish")} variant="ghost" onClick={() => openArtifact("lp:unpublished")} />}<button type="button" aria-label={t("Desktop")} onClick={() => setPhone(false)} className={cx("flex size-11 items-center justify-center rounded-lg lg:size-8", !phone ? "bg-background-secondary-hover text-text-primary" : "text-foreground-icon-secondary")}><RiComputerLine className="size-4" /></button><button type="button" aria-label={t("Phone")} onClick={() => setPhone(true)} className={cx("flex size-11 items-center justify-center rounded-lg lg:size-8", phone ? "bg-background-secondary-hover text-text-primary" : "text-foreground-icon-secondary")}><RiSmartphoneLine className="size-4" /></button></span>} />
      <button type="button" onClick={() => openArtifact("lp-editor", { expand: true })} className={cx("block cursor-pointer overflow-hidden rounded-xl text-start ring-1 ring-separator-border", phone && "mx-auto w-[240px]")}><MiniPage /></button>
      <Group title={t("What's tailored")}>{TAILORED.map(({ fact: textValue, source: s }) => <Row key={textValue} label={textValue} sub={s} />)}</Group>
      <Group title={t("Status and links")}>
        <Row label={t("Status")} value={live ? "Live" : unpub ? "Unpublished" : "Draft"} />
        <Row label={t("Views")} sub={live ? "2 from Brightwell (company) · Elena Ortiz once (HubSpot knows her)" : t("Counted by company; by person only when your tool knows them")} value={live ? "2" : "—"} />
        <Row label={t("Where leads go")} sub={t("HubSpot · form: Book 20 minutes")} />
        <Row label={t("Link")} sub={t("try.fernway.io/brightwell")}><CopyButton label={t("Copy link")} variant="ghost" text="https://try.fernway.io/brightwell" /></Row>
      </Group>
    </div>
  );
}

export function LpEditor({ variant }: { variant?: string }) {
  const [settings, setSettings] = useState(variant === "companies" || variant === "huge");
  const { openArtifact } = useFrame();
  const [asked, setAsked] = useState(variant === "asked");
  const [mergeDone, setMergeDone] = useState<string | null>(null);
  const fix: Record<string, string> = {
    blocked: "1 to fix: 'cut review time 63%' has no source. Add a source · Remove the number",
    oldfact: "'Brightwell's new CEO' is from 2023 (source date). Update or remove before publishing.",
    sample: "Still has sample text in the FAQ. Write it with your AI · Remove the FAQ",
    competitor: "Names DocuSign · needs your yes. Yes, OK to name DocuSign · Remove the name",
  };
  const blocked = !!fix[variant ?? ""];
  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2 px-1">
        <span className="text-body-medium text-text-secondary">{"Brightwell page"}</span>
        <span className="text-body-2-regular text-text-tertiary">{t("· Draft{value} · {value2}", { value: blocked ? " · 1 to fix" : "", value2: variant === "conflict" ? "Not saved" : "Saved" })}</span>
        <span className="ms-auto flex items-center gap-2">
          <span className="flex items-center gap-2 max-lg:hidden">
            {asked ? <span className="flex items-center text-body-2-regular text-text-tertiary">{t("Sent to Priya to review{value}", { value: variant === "asked" ? " · 2:40 pm" : "" })}</span> : <Primary label={t("Ask a teammate")} variant="ghost" onClick={() => setAsked(true)} />}
            <Primary label={t("Settings")} variant="secondary" onClick={() => setSettings(!settings)} />
          </span>
          <Primary compact label={t("Publish")} disabled={blocked} title={blocked ? t("Fix 1 thing first") : undefined} onClick={() => openArtifact("lp:live")} />
          <Dropdown>
            <DropdownTrigger aria-label={t("More")} className="flex size-11 items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-secondary-hover lg:hidden"><RiMoreFill className="size-5" aria-hidden /></DropdownTrigger>
            <DropdownPopover aria-label={t("More")} placement="bottom end" className="w-56">
              <DropdownItem onSelect={() => setAsked(true)}>{t("Ask a teammate")}</DropdownItem>
              <DropdownItem onSelect={() => setSettings(!settings)}>{t("Settings")}</DropdownItem>
            </DropdownPopover>
          </Dropdown>
        </span>
      </div>
      <BiggerScreen what={t("read and publish")} />
      {variant === "conflict" && (mergeDone ? <Done onUndo={() => setMergeDone(null)}>{mergeDone}</Done> : <Card title={"Priya changed this page 1 minute ago"} footer={<><Primary label={t("Load her version")} onClick={() => setMergeDone("Loaded Priya's version · yours is in Versions")} /><Primary label={t("Keep mine")} variant="secondary" onClick={() => setMergeDone("Kept your version · Priya's is in Versions")} /></>}><Line>{t("Your edits since then are kept in Versions either way.")}</Line></Card>)}
      {blocked && <Warn>{fix[variant!]}</Warn>}
      <div className="flex min-h-0 flex-1 gap-4">
        <div className="min-w-0 flex-1 overflow-hidden rounded-2xl bg-white ring-1 ring-separator-border">
          {variant === "empty" ? (
            <div className="flex flex-col gap-4 p-8 text-[#999]"><p className="text-[30px] font-semibold">{t("Headline")}</p><p className="text-[16px]">{"Say what Brightwell gets in one line."}</p><div className="h-24 rounded-xl border border-dashed border-[#ccc]" /><p className="text-[16px]">{"Proof · Talk to Marcus · FAQ"}</p></div>
          ) : <MiniPage big />}
          <div className="flex items-center justify-center py-3"><span className="rounded-full bg-[#f1f1f1] px-3 py-1 text-[12px] text-[#555]">{t("+ Add a section")}</span></div>
          {variant === "sample" && <div className="mx-8 mb-8 rounded-xl border border-dashed border-[#e0b450] p-4 text-[13px] text-[#8a5a00]">{t("FAQ · “Lorem ipsum: what does onboarding look like?” (sample text)")}</div>}
          {variant === "competitor" && <p className="mx-8 mb-8 text-[14px] text-[#333]">{t("“Unlike")} <span className="rounded bg-[#fff4d6] px-1">{t("DocuSign CLM")}</span>{", Fernway keeps renewals in one list.”"}</p>}
        </div>
        {settings && (
          <aside className="flex w-[300px] shrink-0 flex-col gap-3 max-lg:hidden">
            {variant === "companies" || variant === "huge" ? (
              <Group title={variant === "huge" ? t("Companies · 200 versions") : t("Companies · 19 versions")}>
                <div className="py-2 pe-3"><Chips label={t("Show")} items={[msg("All"), msg("Flagged"), msg("Approved"), msg("Not written")]} value="All" onChange={() => {}} /></div>
                <Row label={t("5 samples")} sub={t("Approved by you")} value="5" />
                <Row label={t("Without flags")} value={variant === "huge" ? "181" : "12"} />
                <Row label={t("Flagged")} sub={t("Old fact · no source")} value={variant === "huge" ? "14" : "2"} />
                <div className="py-2 pe-3"><Act label={variant === "huge" ? t("Approve 181 without flags") : t("Approve 17 without flags")} done={variant === "huge" ? t("Approved 181") : t("Approved 17")} /></div>
              </Group>
            ) : <>
              <Group title={t("Versions")}><Row label={t("By account")} sub={"Brightwell · Meridian · Willow Creek"} /><Row label={t("By industry")} sub={t("Hospitals · Banks")} /><Row label={t("Priority")} sub={t("Account › Industry › Everyone")} /></Group>
              <Group title={t("Preview as")}><Row label={"Brightwell Health"} sub={t("Gets the account version: matched by the page link")} /></Group>
              <Group title={t("Where leads go")}><Row label="HubSpot" sub={t("Form: Book 20 minutes")} /></Group>
              <Group title={t("Address")}><Row label={t("try.fernway.io/brightwell")} /></Group>
            </>}
          </aside>
        )}
      </div>
    </div>
  );
}

/* ================================================================ Hand-off brief, rep emails, gift */

export function HandoffView({ variant }: { variant?: string }) {
  if (variant === "loading") return <Skeleton rows={5} />;
  const noai = variant === "noai";
  return (
    <Doc kicker={<>{t("Hand-off brief · Draft · for Marcus Reed{value}", { value: noai ? " · facts only" : " · written by your AI (Claude)" })}</>} title={"Brightwell is ready for you"}>
      {noai && <Warn>{t("Connect your AI to write the brief. Or send the facts without a written brief.")}</Warn>}
      <button type="button" onClick={() => window.location.assign("/agent/abm/rep")} className="-mt-1 w-fit cursor-pointer text-body-2-medium text-accent-600 hover:underline">{t("See what reps see")}</button>
      <H2>{t("Why now")}</H2>
      <UL items={[<>{"New CFO, Elena Ortiz, started Nov 30"}<Src>LinkedIn</Src></>, <>{t("3 of 5 buying group engaged in 14 days; score 74 (Sales ready at 70)")}<Src>{"ABM score"}</Src></>, <>{"Someone at Brightwell visited pricing twice"}<Src>{"HubSpot tracking · Dec 4"}</Src></>]} />
      <H2>{t("Who")}</H2>
      <UL items={[<>{"Elena Ortiz, CFO: opened the Brightwell page Dec 5"}<Src>{"page link"}</Src></>, <>{"Owen Hart, Director of Legal Ops (champion): clicked an email Dec 3"}<Src>HubSpot</Src></>, <>{"Jo Rivera, Head of Legal Ops: replied to you Nov 28"}<Src>HubSpot</Src></>]} />
      {!noai && <><H2>{t("What to say")}</H2><P>{"Lead with the two new hospitals: vendor contracts just doubled and the legal team didn't. Three points: one review flow for both sites; renewals found for them; Pellam went from 9 days to 3."}</P></>}
      <H2>{t("Watch-outs")}</H2>
      <UL items={[<>{t("They use DocuSign CLM for signatures")}<Src>{"BuiltWith · Dec 1"}</Src></>, "Elena is new: expect a budget review in Q1"]} />
      <H2>{t("What marketing is running")}</H2>
      <UL items={["Tier 1 ads (61 clicks this month, company level)", "Landing page try.fernway.io/brightwell", "A book for Elena, waiting for her address"]} />
    </Doc>
  );
}

export function EmailsView({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Rep emails")} /><Skeleton rows={4} /></div>;
  if (variant === "huge") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Rep emails")} sub={t("60 ready · 52 without flags · 8 flagged")} right={<Act label={t("Approve 52 without flags")} done={"Approved 52 · they go from Marcus"} />} />
      <Group title={t("Flagged (8)")}>{[["Elena Ortiz · Brightwell", "[NEED: Elena's project name]"], ["Sam Lee · Ardent", "Contact limit: 2 this week"], ["Tom Becker · Orchard Lane", "No longer at Orchard Lane? (job check)"]].map(([textValue, s]) => <Row key={textValue} label={textValue} sub={s}><Primary label={t("Open")} variant="ghost" onClick={() => openArtifact(textValue.startsWith("Elena") ? "emails:blanks" : "emails")} /></Row>)}<Row label={t("+5 more")} /></Group>
      <Group title={t("Without flags (52)")}>{["Owen Hart · Brightwell", "Nina Park · Ardent", "Ivy Chen · Meridian"].map((textValue) => <Row key={textValue} label={textValue} sub={"From Marcus · ready"} />)}<Row label={t("+49 more")} /></Group>
    </div>
  );
  const blanks = variant === "blanks";
  const mails: [string, string, string, string, string][] = [
    ["Elena Ortiz", "CFO", "Cost per contract at two new hospitals", blanks ? "Hi Elena, congratulations on the new role. With [NEED: Elena's project name] underway, vendor contracts at Brightwell just doubled…" : "Hi Elena, congratulations on the new role. With two new hospitals opening, vendor contracts just doubled. Pellam cut review time from 9 days to 3…", "CFO: cost and risk"],
    ["Owen Hart", "Champion", variant === "talking" ? "(skipped)" : "The review flow we talked about", variant === "talking" ? "Skipped: he replied to Marcus yesterday (HubSpot). Already talking." : "Owen, here's the one-page version of the review flow for both new sites, with the renewal list…", "Champion: something to share"],
    ["Jo Rivera", "Technical evaluator", "How approvals map to your setup", "Jo, a short walk-through of how approvals and SSO fit Brightwell's setup…", "Evaluator: fit and setup"],
    ["Ken Alvarez", "User", "Renewal dates, found for you", "Ken, every renewal date from your current contracts, in one list…", "User: daily work"],
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Rep emails")} sub={"From Marcus Reed · Brightwell's buying group · written by your AI"} right={<Act label={t("Approve 4 emails")} disabled={blanks} title={blanks ? t("Fill 1 blank first") : undefined} done={"Approved 4 · they go from Marcus"} />} />
      {blanks && <Warn>{"1 email still has [NEED: Elena's project name]. Fill it before approving."}</Warn>}
      {mails.map(([n, r, s, textValue, why]) => (
        <Group key={n} title={<span className="flex items-center gap-2"><PersonAvatar name={n} size="xs" />{n} · {r}</span>}>
          <Row label={s} sub={why} />
          <div className="py-3 pe-3 text-body-regular text-text-secondary">{textValue.includes("[NEED") ? <>{textValue.split("[NEED")[0]}<span className="rounded bg-background-tertiary-hover px-1 font-medium text-text-primary">{t("[NEED{value}]", { value: textValue.split("[NEED")[1]!.split("]")[0] })}</span>{textValue.split("]")[1]}</> : textValue}</div>
        </Group>
      ))}
    </div>
  );
}

export function GiftView({ variant }: { variant?: string }) {
  const failed = variant === "failed";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={"Gift for Elena Ortiz"} sub={"Brightwell Health · Interested · gift play"} right={failed ? <Act label={"Ask Marcus for another address"} done={"Asked Marcus for another address"} /> : <Act label={"Send a book to Elena Ortiz"} price={t("$45 on your Goody account")} done={t("Sent · Goody ships in 3 days")} />} />
      <Group title={t("Gift")}>
        <Row label={t("The Contract Playbook (hardcover)")} sub={t("Goody · ships in 3 days")} value="$45" />
        <Row label={t("Paid on")} sub={t("Your Goody account, no markup")} value="Goody" />
      </Group>
      <Group title={t("Recipient")}>
        <Row label={"Elena Ortiz, CFO"} sub={"Brightwell Health"} />
        <Row label={t("Address")} sub={failed ? t("Goody: 'address undeliverable'") : "Confirmed by Marcus · Dec 4"} value={failed ? <span className="text-body-2-regular text-text-secondary">{t("Undeliverable")}</span> : <span className="flex items-center gap-1 text-body-2-regular text-text-secondary"><RiCheckLine className="size-4" />{t("Confirmed")}</span>} />
      </Group>
      <Group title={t("Note")}><div className="py-3 pe-3 text-body-regular text-text-secondary">{"“Elena, congratulations on joining Brightwell. A short read for the two new hospitals. Marcus”"}</div></Group>
    </div>
  );
}

