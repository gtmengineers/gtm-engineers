"use client";
import { msg, t, tx } from "@/lib/i18n";

// Ads: the Keyword plan, copying Google Keyword Planner. One step line (Ideas · Organize · Forecast · Ads and
// pages · Create), never a row of pills. Ideas: To review / In your plan / Discarded / Check these, "competitors bid on"
// filter, find, Add all good fits. Organize: campaign accordions (one per competitor + generic), ad groups, loose keywords
// beside them at full width, "too broad" flag, Negatives. Forecast: Google's numbers and a daily budget per campaign.
import { RiAddLine, RiArrowDownSLine, RiArrowRightSLine, RiCheckLine, RiDownload2Line, RiLoader4Line, RiSearchLine } from "@remixicon/react";
import { useState } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, StepLine, Tabs } from "../../linkedin/_shared/panels";
import { Line, Warn } from "../../linkedin/_shared/cards";
import { Grid } from "./campaigns";
import { CreateCard } from "./cards";
import { num, usd } from "./format";
import { useView } from "@/components/agent-ui/kit";
import type { AdsIdea as Idea, AdsPlannerView } from "@/contracts/ads";
import { runFlow } from "../../linkedin/_shared/patterns";

/** The plan as a CSV Google Ads Editor imports (Campaign, Ad group, Keyword, Criterion Type), plus the negatives. */
function downloadPlan(p: P) {
  const q = (v: string) => `"${v.replace(/"/g, '""')}"`;
  const lines = [["Campaign", "Ad group", "Keyword", "Criterion Type"].join(",")];
  for (const c of p.plan) for (const g of c.groups) for (const k of g.kws) lines.push([c.name, g.name, k, "Phrase"].map(q).join(","));
  for (const n of p.negatives) for (const c of p.plan) lines.push([c.name, "", n, "Negative Phrase"].map(q).join(","));
  const url = URL.createObjectURL(new Blob([lines.join("\n")], { type: "text/csv" }));
  const a = document.createElement("a");
  a.href = url; a.download = "keyword-plan-google-ads-editor.csv"; a.click();
  URL.revokeObjectURL(url);
}

type P = AdsPlannerView["summary"];

const STEPS = [msg("Ideas"), msg("Organize"), msg("Forecast"), msg("Ads and pages"), msg("Create")];
const AT: Record<string, number> = { organize: 1, negatives: 1, forecast: 2, "forecast-nogads": 2, ads: 3, "ads-writing": 3, create: 4, "create-pages": 4 };

function Logo({ d }: { d: string }) {
  return <span title={d} className="flex size-5 items-center justify-center rounded-md bg-background-primary-default text-[10px] font-semibold text-text-secondary shadow-xs ring-1 ring-black/5">{d[0]!.toUpperCase()}</span>;
}

export function PlannerView({ variant = "ideas" }: { variant?: string }) {
  const { state, openArtifact } = useFrame();
  const big = state.expanded;
  const [step, setStep] = useState(AT[variant] ?? 0);
  const [negatives, setNegatives] = useState(variant === "negatives");
  const p = useView("ads.planner").data?.summary;
  if (variant === "loading") return <><PanelTitle title={t("Keyword plan")} sub={t("Opening the planner…")} /><Skeleton rows={6} /></>;
  if (variant === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword plan")} sub={t("Google Ads keywords from what competitors bid on")} />
      <Empty agent="ads" title={t("No plan yet")} line={t("Tell me your competitors, or use ironclad.com, linksquares.com and spotdraft.com from Company › Competitors.")} action={<Primary label={t("Use these 3 competitors")} price="$0.90" onClick={() => openArtifact("planner:running")} />} />
    </div>
  );
  if (variant === "running") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Building your keyword list")} sub="fernway.io vs 3 competitors · United States · about 2 min · you can leave" />
      <Group>
        {([["Competitors' bids", "SpyFu · 3 sites · $0.90", "done"], ["Search volumes", "DataForSEO · 1,240 keywords", "now"], ["Keyword ideas", "Google Keyword Planner · free with your account", "todo"], ["Autocomplete", "Google · free", "todo"]] as const).map(([l, s, st]) => (
          <Row key={l} label={tx(l)} sub={s} value={st === "done" ? <RiCheckLine className="size-4 text-text-secondary" aria-label={t("Done")} /> : st === "now" ? <RiLoader4Line className="size-4 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-label={t("Running")} /> : <span className="text-body-2-regular text-text-tertiary">{t("Next")}</span>} />
        ))}
      </Group>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Then junk is cut by rules and each keyword gets a fit check: kept at 0.7 and up, dropped at 0.3 and below, the rest in Check these.")}</p>
    </div>
  );

  if (!p) return <Skeleton rows={6} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Keyword plan · Competitor keywords")} sub="fernway.io vs ironclad.com, linksquares.com, spotdraft.com · United States" right={<Quiet title={t("A file Google Ads Editor opens")} onClick={() => downloadPlan(p)}><RiDownload2Line className="me-1 size-4" aria-hidden />{t("Download for Google Ads Editor")}</Quiet>} />
      <StepLine steps={STEPS} at={step} onPick={setStep} />
      {variant === "source-failed" && <Warn>{t("SpyFu didn't answer for spotdraft.com ($0 charged for it). Others done.")} <b className="font-medium">{t("Try spotdraft.com again · $0.30")}</b></Warn>}
      {variant === "organize-failed" && <Warn>{t("Your AI didn't finish naming groups.")} <b className="font-medium">{t("Organize again")}</b> {t("(keeps your moves)")}</Warn>}
      {step === 0 && <IdeasStep p={p} variant={variant} big={big} />}
      {step === 1 && (negatives ? <NegativesStep p={p} onBack={() => setNegatives(false)} /> : <OrganizeStep p={p} big={big} warn={variant === "organize-warning"} onNext={() => setStep(2)} />)}
      {step === 2 && <ForecastStep p={p} noGads={variant === "forecast-nogads"} onNext={() => setStep(3)} />}
      {step === 3 && <AdsStep p={p} writing={variant === "ads-writing"} onNext={() => setStep(4)} />}
      {step === 4 && <CreateCard st={variant === "create-pages" ? "pages" : "ready"} />}
    </div>
  );
}

const MODS = ["", " pricing", " reviews", " for law firms", " for startups", " comparison", " features", " demo", " for small teams", " alternatives"];
const huge = (IDEAS: Idea[], n = 30): Idea[] => Array.from({ length: n }, (_, i) => { const b = IDEAS[i % 7]!; const m = MODS[Math.floor(i / 7) + 1] ?? MODS[i % 10]!; return { ...b, kw: i < 7 ? b.kw : `${b.kw.replace(/ software$/, "")}${m}`, vol: Math.max(20, Math.round(b.vol / (1 + Math.floor(i / 7)) / 10) * 10), fit: Math.max(0.71, b.fit - Math.floor(i / 7) * 0.03) }; });

function IdeasStep({ p, variant, big }: { p: P; variant: string; big: boolean }) {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState(variant === "plan" ? "plan" : variant === "discarded" ? "discarded" : variant === "check" ? "check" : "review");
  const [bid, setBid] = useState(false);
  const [q, setQ] = useState("");
  const [added, setAdded] = useState(false);
  const [shown, setShown] = useState(30);
  const rows = p.ideas.filter((i) => (tab === "check" ? i.fit > 0.3 && i.fit < 0.7 && i.state !== "discarded" : tab === "review" ? i.state === "review" && (i.fit >= 0.7) : i.state === tab) && (!bid || i.by.length > 0) && i.kw.includes(q.toLowerCase()));
  return (
    <>
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3.5 sm:flex-row sm:items-center sm:gap-3">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("{value1} keywords to review · {value2} good fits · {value3} to check", { value1: num(p.toReview), value2: p.goodFits, value3: p.toCheck })}</span><span className="text-body-2-regular text-text-tertiary">{t("Built {value1} · {value2}", { value1: p.built, value2: p.buildCost })}</span></span>
        {added ? <Done onUndo={() => setAdded(false)}>{t("Added {value1} to your plan", { value1: p.goodFits })}</Done> : <Primary label={t("Add {goodFits} good fits", { goodFits: p.goodFits })} onClick={() => setAdded(true)} />}
      </div>
      <Tabs items={[["review", `To review · ${p.toReview}`], ["plan", `In your plan · ${p.inPlan}`], ["discarded", `Discarded · ${p.discarded}`], ["check", `Check these · ${p.toCheck}`]]} value={tab} onChange={setTab} />
      <div className="flex flex-wrap items-center gap-2 px-1">
        <label className="flex h-11 min-w-48 flex-1 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-9">
          <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          <input aria-label={t("Find a keyword")} placeholder={t("Find a keyword")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
        </label>
        <button type="button" aria-pressed={bid} onClick={() => setBid(!bid)} className={cx("flex h-11 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-2-medium ring-1 ring-inset lg:h-9", bid ? "bg-accent-500/12 text-accent-600 ring-accent-500" : "bg-background-primary-default text-text-primary ring-border-button-default")}>{bid && <RiCheckLine className="size-4" aria-hidden />}{t("Competitors bid on")}</button>
      </div>
      {tab === "check" && <p className="px-1 text-body-2-regular text-text-tertiary">{t("The fit check wasn't sure (between 0.3 and 0.7). Add the ones that fit what you sell.")}</p>}
      <Grid<Idea> rows={variant === "huge" ? huge(p.ideas, shown) : rows}
        cols={[
          { key: "k", label: t("Keyword"), cell: (r) => r.kw },
          { key: "v", label: t("Avg. monthly searches"), right: true, cell: (r) => num(r.vol) },
          { key: "c", label: t("Competition"), wide: true, cell: (r) => r.comp },
          { key: "l", label: t("Top of page bid (low)"), right: true, wide: true, cell: (r) => usd(r.low) },
          { key: "h", label: t("Top of page bid (high)"), right: true, wide: true, cell: (r) => usd(r.high) },
          { key: "f", label: t("Fit"), right: true, cell: (r) => <Status size="sm">{r.fit.toFixed(2)}</Status> },
          { key: "b", label: t("Bid on by"), wide: true, cell: (r) => <span className="flex gap-1">{r.by.length ? r.by.map((d) => <Logo key={d} d={d} />) : <span className="text-text-tertiary">—</span>}</span> },
        ]} />
      {!rows.length /* not-a-count: empty state of the filtered list */ && <p className="px-1 text-body-2-regular text-text-tertiary">{t("No keyword matches.")}</p>}
      {variant === "huge" && shown < 330 && <div className="px-1"><Primary label={t("Show 300 more")} variant="secondary" onClick={() => setShown(330)} /></div>}
      {!big && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Bids, competition and who bids on each show at full width.")} <button type="button" onClick={() => openArtifact("planner", { expand: true })} className="cursor-pointer text-accent-600 hover:underline">{t("Open the planner")}</button></p>}
    </>
  );
}

function OrganizeStep({ p, big, warn: warnAtStart, onNext }: { p: P; big: boolean; warn?: boolean; onNext: () => void }) {
  const [open, setOpen] = useState<Set<string>>(new Set(["Ironclad alternatives"]));
  const [broad, setBroad] = useState(false);
  const [warn, setWarn] = useState(!!warnAtStart);
  const [again, setAgain] = useState(false);
  const toggle = (n: string) => { const s = new Set(open); if (s.has(n)) s.delete(n); else s.add(n); setOpen(s); };
  return (
    <>
      {warn && <Warn>{t("This replaces your moves and names.")} <button type="button" className="cursor-pointer font-medium underline" onClick={() => { setWarn(false); setAgain(true); }}>{t("Organize again")}</button> · <button type="button" className="cursor-pointer underline" onClick={() => setWarn(false)}>{t("Cancel")}</button></Warn>}
      {again && <Done onUndo={() => setAgain(false)}>{t("Your AI is organizing again · your groups stay until it's done")}</Done>}
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3.5 sm:flex-row sm:items-center sm:gap-3">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("{value1} campaigns · {value2} ad groups · {value3} keywords · {value4} negatives", { value1: p.organized.campaigns, value2: p.organized.groups, value3: p.organized.keywords, value4: p.organized.negatives })}</span><span className="text-body-2-regular text-text-tertiary">{t("Organized by your AI (Claude) · drag keywords to move them")}</span></span>
        <Primary label={t("Go on to forecast")} onClick={onNext} />
      </div>
      <div className="flex flex-wrap items-center gap-2 px-1">
        <button type="button" aria-pressed={broad} onClick={() => setBroad(!broad)} className={cx("flex h-11 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-2-medium ring-1 ring-inset lg:h-9", broad ? "bg-accent-500/12 text-accent-600 ring-accent-500" : "bg-background-primary-default text-text-primary ring-border-button-default")}>{t("Too broad only")}</button>
        <Quiet onClick={() => setOpen(new Set(p.plan.map((c) => c.name)))}>{t("Open all")}</Quiet>
        <Quiet onClick={() => setOpen(new Set())}>{t("Close all")}</Quiet>
        <Quiet className="ms-auto" onClick={() => setWarn(true)}>{t("Organize again")}</Quiet>
      </div>
      <div className="flex min-w-0 gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-2">
          {p.plan.map((c) => {
            const groups = c.groups.filter((g) => !broad || g.broad);
            if (!groups.length) return null;
            const on = open.has(c.name);
            return (
              <section key={c.name} className="overflow-hidden rounded-2xl bg-background-secondary-default">
                <button type="button" onClick={() => toggle(c.name)} aria-expanded={on} className="flex min-h-14 w-full cursor-pointer items-center gap-2 px-3 text-start hover:bg-background-secondary-hover/60">
                  {on ? <RiArrowDownSLine className="size-5 text-foreground-icon-tertiary" aria-hidden /> : <RiArrowRightSLine className="size-5 text-foreground-icon-tertiary" aria-hidden />}
                  <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{c.name}</span><span className="text-body-2-regular text-text-tertiary">{c.kind} · {c.groups.length} {t("ad groups ·")} {c.groups.reduce((a, g) => a + g.kws.length, 0)} {t("keywords")}</span></span>
                </button>
                {on && <div className="flex flex-col gap-2 px-3 pb-3">
                  {groups.map((g) => (
                    <div key={g.name} className="rounded-xl bg-background-primary-default p-3 ring-1 ring-separator-border">
                      <GroupName name={g.name} count={g.kws.length} broad={g.broad} />
                      <div className="flex flex-wrap gap-1.5">{g.kws.map((k) => <span key={k} className="cursor-grab rounded-lg bg-background-secondary-default px-2 py-1 text-body-2-regular text-text-primary">{k}</span>)}</div>
                    </div>
                  ))}
                </div>}
              </section>
            );
          })}
        </div>
        {big && (
          <aside className="hidden w-64 shrink-0 flex-col @3xl:flex gap-2 rounded-2xl bg-background-secondary-default p-3">
            <p className="text-body-2-medium text-text-secondary">{t("Loose keywords")} <span className="text-text-tertiary">{p.looseTotal}</span></p>
            {p.loose.map((k) => (
              <div key={k} className="flex items-center gap-2 rounded-lg bg-background-primary-default px-2 py-1.5 text-body-2-regular text-text-primary ring-1 ring-separator-border"><span className="min-w-0 flex-1 truncate">{k}</span><button type="button" aria-label={t("Add {k} to an ad group", { k })} className="cursor-pointer text-accent-600"><RiAddLine className="size-4" aria-hidden /></button></div>
            ))}
            <p className="text-body-2-regular text-text-tertiary">{t("+{value1} more · drag onto an ad group", { value1: p.looseTotal - p.loose.length })}</p>
          </aside>
        )}
      </div>
    </>
  );
}

/** An ad group's name, renamed in place. */
function GroupName({ name: first, count, broad }: { name: string; count: number; broad?: boolean }) {
  const [name, setName] = useState(first);
  const [editing, setEditing] = useState(false);
  if (editing) return (
    <form className="flex items-center gap-2 pb-2" onSubmit={(e) => { e.preventDefault(); setName(name.trim() || first); setEditing(false); }}>
      <input aria-label={t("Ad group name")} autoFocus value={name} onChange={(e) => setName(e.target.value)} className="h-9 min-w-0 flex-1 rounded-lg bg-background-primary-default px-2 text-body-2-medium text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
      <Primary label={t("Save name")} variant="secondary" onClick={() => { setName(name.trim() || first); setEditing(false); }} />
    </form>
  );
  return <p className="flex items-center gap-2 pb-2 text-body-2-medium text-text-primary">{name}<span className="text-text-tertiary">{count}</span>{broad && <Status size="sm">{t("Too broad")}</Status>}<Quiet className="ms-auto" onClick={() => setEditing(true)}>{t("Rename")}</Quiet></p>;
}

function NegativesStep({ p, onBack }: { p: P; onBack: () => void }) {
  return (
    <Group title={t("Negative keywords · {negativesTotal}", { negativesTotal: p.negativesTotal })} action={<Quiet onClick={onBack}>{t("Back to ad groups")}</Quiet>}>
      <div className="flex flex-col gap-3 py-3 pe-3">
        <p className="text-body-2-regular text-text-tertiary">{t("Your ads never show for searches with these words, in every campaign.")}</p>
        <div className="flex flex-wrap gap-1.5">{p.negatives.map((n) => <span key={n} className="rounded-lg bg-background-primary-default px-2 py-1 text-body-2-regular text-text-primary ring-1 ring-separator-border">−{n}</span>)}<span className="px-2 py-1 text-body-2-regular text-text-tertiary">{t("+{value1} more", { value1: p.negativesTotal - p.negatives.length })}</span></div>
        <input aria-label={t("Add a negative keyword")} placeholder={t("Add a negative keyword")} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-9" />
      </div>
    </Group>
  );
}

function ForecastStep({ p, noGads, onNext }: { p: P; noGads?: boolean; onNext: () => void }) {
  if (noGads) return (
    <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
      <p className="text-headline-medium text-text-primary">{t("Connect Google Ads to see Google's forecast")}</p>
      <Line>{t("Clicks, cost and conversions for each daily budget, from Google. Read-only until you create campaigns.")}</Line>
      <Primary label={t("Connect Google Ads")} onClick={runFlow("ads", "gads")} />
    </div>
  );
  const T = p.forecastTotal;
  return (
    <>
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3.5 sm:flex-row sm:items-center sm:gap-3">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("Suggested: $40/day for each campaign ($120/day)")}</span><span className="text-body-2-regular text-text-tertiary">{"Google's forecast for the next 30 days · Fernway US · the budget is still your decision at Create"}</span></span>
        <Primary label={t("Use these budgets")} onClick={onNext} />
      </div>
      <Grid rows={p.forecast} total={["Total", `$${T.budget}/day`, num(T.clicks), usd(T.cost, 0), String(T.conv), usd(T.cost / T.conv)]}
        cols={[
          { key: "c", label: t("Campaign"), cell: (r) => r.c },
          { key: "b", label: t("Daily budget"), right: true, cell: (r) => <span className="inline-flex h-8 items-center rounded-lg bg-background-primary-default px-2 ring-1 ring-border-button-default">${r.budget}</span> },
          { key: "k", label: t("Clicks"), right: true, cell: (r) => num(r.clicks) },
          { key: "co", label: t("Cost"), right: true, wide: true, cell: (r) => usd(r.cost, 0) },
          { key: "cv", label: t("Conv."), right: true, wide: true, cell: (r) => r.conv },
          { key: "cpa", label: t("Cost/conv."), right: true, wide: true, cell: (r) => usd(r.cost / r.conv) },
        ]} />
    </>
  );
}

function AdsStep({ p, writing, onNext }: { p: P; writing?: boolean; onNext: () => void }) {
  const { openArtifact } = useFrame();
  const groups = p.adGroups;
  return (
    <>
      <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3.5 sm:flex-row sm:items-center sm:gap-3">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{writing ? t("Writing ads · 4 of {length}", { length: groups.length }) : t("{length} ad groups have ads · {livePages} pages live, {draftPages} drafts", { length: groups.length, livePages: p.livePages, draftPages: p.draftPages })}</span><span className="text-body-2-regular text-text-tertiary">{writing ? t("Your AI (Claude) · free · you can leave") : t("Publish the {draftPages} drafts before creating campaigns. Pages are kept off search.", { draftPages: p.draftPages })}</span></span>
        {writing ? <RiLoader4Line className="size-5 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden /> : <Primary label={t("Publish {draftPages} draft pages", { draftPages: p.draftPages })} onClick={onNext} />}
      </div>
      <Group>
        {groups.map((g, i) => (
          <Row key={g.name} label={g.name} sub={`${g.campaign} · ${writing && i > 3 ? "Ads not written yet" : "15 headlines · 4 descriptions"}`}>
            <Status size="sm">{g.page === "live" ? t("Page live") : t("Page draft")}</Status>
            {(!writing || i <= 3) && <Quiet onClick={() => openArtifact("variants")}>{t("Preview")}</Quiet>}
          </Row>
        ))}
      </Group>
    </>
  );
}
