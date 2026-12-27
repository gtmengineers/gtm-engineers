"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// ABM's ad maker and a campaign, in the new look. LinkedIn's set-up pattern (live-setup.tsx): plain labelled groups, ONE primary button in the title.
//  · Ad maker (admaker): what's spent and reached, the ads (write one, approve one), the campaigns.
//  · Campaign (ad:<id>, ad:new): a draft is the old New campaign's three steps (who · ad and budget · review) as
//    sections with the ad's preview, then LinkedIn's draft → start → pause / resume; a running one shows its numbers,
//    its ads and the daily budget.
// Same store, rules and routes as the old /abm/ads and /abm/ads/<id> (components/abm-flow/ads.tsx, campaign.tsx,
// campaign-setup.tsx, phase2.tsx CampaignResults): flow.createCampaign / updateCampaign / setDaily / setCampaign /
// approveCreative / addCreative, POST /api/abm/lp/landing for the landing link, POST
// /api/abm/flow/campaigns/<id>/linkedin for LinkedIn. Nothing starts or spends without a person pressing Start.
// Left out on purpose: "Who saw it" by job function (the old page split views by fixed made-up shares).
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { EmptyState, Status, useFrame } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { Group, LoadFailed, Primary, Row, Tabs, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { STAGES, STAGE_LABEL, members, usDate, type AbmFlow, type Account, type Campaign, type Creative, type Stage } from "@/lib/abm-flow";
import { MIN_AUDIENCE, MIN_DAILY, OBJECTIVES, POLITICAL_NOTICE, notYet, type LiSetup } from "@/lib/li-spec";
import { CONVERSIONS, LOCATIONS } from "@/lib/li-options";
import { BY_STAGE, draftOf, reachOf } from "@/components/abm-flow/campaign";
import { campaignIcps, groupTitles, liChecks, targets } from "@/components/abm-flow/li-setup";
import { useIcps } from "@/components/abm-flow/who-fits";
import { spendPace } from "@/components/abm-flow/ads";
import { readLanding, versionForIndustry, type LandChoice, type LandTarget } from "@/lib/lp-ads";
import { useGtm } from "@/lib/gtm";
import { isLive } from "@/lib/mode";
import { Field, Hint, Step, Words, box, sel } from "./live-setup";
import { Loading, nf, plural } from "@/components/agent-outbound/live-bits";
import { RiAdvertisementLine } from "@remixicon/react";

const grey = (textValue: ReactNode) => <span className="text-body-2-regular text-text-tertiary">{textValue}</span>;
const usd = (n: number) => `$${Math.round(n).toLocaleString("en-US")}`;
const noQ = (textValue: string) => textValue.replace(/[“”]/g, "");
function useAbm(): AbmFlow | null { const s = useLiveAbmFlow((textValue) => toast(tx(textValue))); return abmLiveReady() ? s : null; }
const Failed = () => <LoadFailed what="ABM" onRetry={retryAbm} />;
const waiting = () => (abmLiveFailed() ? <Failed /> : <Loading />);
const STATUS: Record<Campaign["status"], [string, "good" | "amber" | "neutral"]> = { live: [msg("Live"), "good"], ready: [msg("Draft"), "neutral"], off: [msg("Draft"), "neutral"], waiting: [msg("Waiting for you"), "amber"] };
const LI_STATE: Record<string, string> = { draft: msg("On LinkedIn as a draft"), on_hold: msg("On hold"), active: msg("Running on LinkedIn"), paused: msg("Paused on LinkedIn"), error: msg("Not on LinkedIn yet") };
const connectLi = (s: AbmFlow, variant: "primary" | "secondary" | "ghost" = "primary") => isLive()
  ? <Primary label={t("Connect LinkedIn Ads")} variant={variant} href="/api/abm/linkedin/start" />
  : <Primary label={t("Connect LinkedIn Ads")} variant={variant} onClick={() => flow.connect("linkedin")} />;

/** The ad as it shows in the LinkedIn feed: brand, text, picture, headline and button. */
function AdPreview({ cr, li }: { cr?: Creative; li: LiSetup }) {
  const brand = useGtm().creatives?.brand;
  return (
    <div className="flex min-w-0 flex-col overflow-hidden rounded-2xl bg-background-primary-default ring-1 ring-separator-border">
      <div className="flex items-center gap-2 px-3 py-2.5">
        {brand?.logoUrl ? <img src={brand.logoUrl} alt="" width={32} height={32} referrerPolicy="no-referrer" className="size-8 rounded-md object-contain" />
          : <span className="flex size-8 items-center justify-center rounded-md bg-background-tertiary-default text-body-2-medium text-text-secondary">{(brand?.logoText || t("Y"))[0]!.toUpperCase()}</span>}
        <span className="flex flex-col"><span className="text-body-2-medium text-text-primary">{brand?.logoText || t("Your company")}</span>{grey(t("Promoted"))}</span>
      </div>
      <p className="px-3 pb-2.5 text-body-2-regular whitespace-pre-line text-text-primary">{String(li.ad.intro ?? "") || grey(t("Your text shows here"))}</p>
      {cr?.img ? <img src={cr.img} alt="" width={1200} height={627} className="block h-auto w-full" />
        : <div className="flex aspect-[1200/627] items-end p-4 text-body-medium text-white" style={{ background: cr?.tint ?? "var(--color-background-tertiary-default, #e5e5e5)" }}>{cr ? noQ(cr.headline) : ""}</div>}
      <div className="flex items-center gap-2 bg-background-secondary-default px-3 py-2.5">
        <span className="min-w-0 flex-1 truncate text-body-2-medium text-text-primary">{String(li.ad.headline ?? "")}</span>
        <span className="rounded-full px-3 py-1 text-body-2-medium text-text-primary ring-1 ring-border-button-default">{String(li.ad.cta ?? t("Learn more"))}</span>
      </div>
    </div>
  );
}

/* ================================================================ Ad maker */

/** Write an ad: stage, headline and the line under it. You wrote it, so it's approved and ready for a campaign. */
function WriteAd({ close }: { close: () => void }) {
  const [stage, setStage] = useState<Stage>("target"); const [headline, setHeadline] = useState(""); const [line, setLine] = useState("");
  const ok = headline.trim().length > 2;
  return (
    <Group title={t("New ad")} action={<span className="flex gap-1"><Primary label={t("Cancel")} variant="ghost" onClick={close} /><Primary label={t("Add the ad")} variant="secondary" disabled={!ok} title={ok ? undefined : t("Write a headline")} onClick={() => { flow.addCreative({ stage, headline, sub: line }); toast(t("Ad added · ready to pick in a campaign")); close(); }} /></span>}>
      <div className="flex flex-col gap-3 py-3 pe-3">
        <Field label={t("For stage")}><select className={`${sel} w-52`} value={stage} onChange={(e) => setStage(e.target.value as Stage)} aria-label={t("For stage")}>{STAGES.filter((x) => x !== "won").map((x) => <option key={x} value={x}>{tx(STAGE_LABEL[x])}</option>)}</select></Field>
        <Field label={t("Headline")} hint={t("{length} of 70", { length: headline.length })}><input className={box} maxLength={70} placeholder={t("Headline")} value={headline} onChange={(e) => setHeadline(e.target.value)} aria-label={t("Headline")} /></Field>
        <Field label={t("Line under it")} hint={t("Optional")}><input className={box} maxLength={90} placeholder={t("Line under it")} value={line} onChange={(e) => setLine(e.target.value)} aria-label={t("Line under it")} /></Field>
      </div>
    </Group>
  );
}

export function LiveAdMaker() {
  const s = useAbm(); const { openArtifact } = useFrame(); const [writing, setWriting] = useState(false);
  if (!s) return waiting();
  const on = s.setup.connected.linkedin;
  const spend = s.campaigns.reduce((n, c) => n + c.spend, 0), clicks = s.campaigns.reduce((n, c) => n + c.clicks, 0), imp = s.campaigns.reduce((n, c) => n + c.impressions, 0);
  const live = new Set(s.campaigns.filter((c) => c.status === "live" && !c.accountId).map((c) => c.stage));
  const reached = s.accounts.filter((a) => live.has(a.stage) || s.campaigns.some((c) => c.accountId === a.id && c.status === "live")).length;
  const afterAd = s.accounts.filter((a) => { const ad = (a.signals ?? []).filter((x) => x.kind === "ad" && !x.ignored).map((x) => new Date(x.at).getTime()).sort()[0];
    return ad !== undefined && a.history.some((m) => { const textValue = new Date(m.at).getTime(); return textValue >= ad && textValue - ad <= 14 * 864e5 && Date.now() - textValue < 30 * 864e5; }); }).length;
  const pace = spendPace(s);
  const toApprove = s.creatives.filter((c) => c.status === "waiting");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Ad maker")} sub={on ? t("LinkedIn Ads · one campaign per stage, 1:1 for big accounts") : t("LinkedIn Ads isn't connected: ad steps wait")}
        right={on || !isLive() ? <Primary label={t("New campaign")} onClick={() => openArtifact("ad:new")} /> : connectLi(s)} />
      <Group title={t("So far")}>
        <Row label={t("Spend")} sub={pace.note} value={usd(spend)} />
        <Row label={t("Accounts reached")} sub={t("By a live campaign")} value={t("{value} of {value2}", { value: nf(reached), value2: nf(s.accounts.length) })} />
        <Row label={t("Clicks")} sub={imp ? t("{value}% of {value2} views", { value: ((clicks / imp) * 100).toFixed(2), value2: nf(imp) }) : t("No views yet")} value={nf(clicks)} />
        <Row label={t("Moved a stage after an ad")} sub={t("Last 30 days")} value={nf(afterAd)} />
      </Group>
      {writing ? <WriteAd close={() => setWriting(false)} /> : null}
      <Group title={t("Ads · {value}{value2}", { value: nf(s.creatives.length), value2: toApprove.length ? t(" · {value} to approve", { value: nf(toApprove.length) }) : "" })} action={!writing ? <Primary label={t("Write an ad")} variant="ghost" onClick={() => setWriting(true)} /> : undefined}>
        {!s.creatives.length ? <Row label={grey(t("No ads yet · write one per stage; campaigns pick from these"))} />
          : s.creatives.map((c) => { const used = s.campaigns.filter((x) => x.creativeId === c.id).length;
            return <Row key={c.id} label={noQ(c.headline) || c.name} sub={[c.accountId ? t("Made for {value}", { value: s.accounts.find((a) => a.id === c.accountId)?.name ?? msg("one account") }) : t("Made for {value}", { value: tx(STAGE_LABEL[c.stage]) }), c.sub, used ? t("in {value}", { value: tn(used, "{count} campaign", "{count} campaigns") }) : msg("not in a campaign")].filter(Boolean).join(" · ")}
              value={c.status === "waiting" ? <Primary label={t("Approve ad")} variant="secondary" compact onClick={() => flow.approveCreative(c.id)} /> : <Status size="sm" tone="good">{t("Approved")}</Status>} />; })}
      </Group>
      <Group title={t("Campaigns · {value}", { value: nf(s.campaigns.length) })} action={<Primary label={t("Results by account")} variant="ghost" onClick={() => openArtifact("ads-by-account")} />}>
        {!s.campaigns.length ? <Row label={grey(t("No campaigns yet · one per stage, plus 1:1 for your biggest accounts"))} />
          : s.campaigns.map((c) => <Row key={c.id} label={c.name} onClick={() => openArtifact(`ad:${c.id}`)}
            sub={t("{value} · ${value2} a day{value3}{value4}", { value: tx(STAGE_LABEL[c.stage]), value2: nf(c.daily), value3: c.clicks ? ` · ${tn(c.clicks, "{count} click", "{count} clicks")}` : "", value4: c.linkedin ? ` · ${tx(LI_STATE[c.linkedin.state] ?? c.linkedin.state)}` : "" })}
            value={<Status size="sm" tone={STATUS[c.status][1]}>{tx(STATUS[c.status][0])}</Status>} />)}
      </Group>
      <Hint>{t("Drafts only from here: nothing starts or spends until someone starts it")}</Hint>
    </div>
  );
}

/* ================================================================ Campaign */

type Kind = "one" | "few" | "stage";
const KINDS: [Kind, string][] = [["stage", msg("A stage · 1:many")], ["few", msg("A small group · 1:few")], ["one", msg("One company · 1:1")]];
const day0 = (n = 0) => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
const days = (a: string, b?: string) => (b ? Math.max(1, Math.round((new Date(b).getTime() - new Date(a).getTime()) / 864e5)) : 30);

/** A campaign for a signed-in company: a new one or a draft is edited here; a running one shows how it's doing. */
export function LiveCampaign({ id }: { id: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  if (!s) return waiting();
  if (id === "new") return <CampaignEditor s={s} />;
  const c = s.campaigns.find((x) => x.id === id);
  if (!c) return <EmptyState icon={RiAdvertisementLine} title={t("That campaign isn't here")} action={<Primary label={t("See the campaigns")} variant="secondary" onClick={() => openArtifact("admaker")} />} />;
  const running = c.status === "live" || c.linkedin?.state === "active" || c.linkedin?.state === "paused";
  return running ? <CampaignResults s={s} c={c} /> : <CampaignEditor key={c.id} s={s} editing={c} />;
}

/** Sends the campaign to LinkedIn or changes it there (draft, start, pause, resume, add the companies new to its stage). */
function useLinkedIn(c?: Campaign) {
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const act = async (action: "draft" | "start" | "pause" | "resume" | "companies") => {
    if (!c) return; setBusy(action); setErr("");
    try {
      await flow.saveNow();
      const r = await fetch(`/api/abm/flow/campaigns/${encodeURIComponent(c.id)}/linkedin`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action }) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) setErr(j.error ?? t("LinkedIn didn't take it · try again"));
    } finally { await flow.reload(); setBusy(""); }
  };
  return { busy, err, act };
}

function CampaignEditor({ s, editing }: { s: AbmFlow; editing?: Campaign }) {
  const { openArtifact } = useFrame();
  const init = useMemo(() => draftOf(s, editing), []);   // eslint-disable-line react-hooks/exhaustive-deps
  const [step, setStep] = useState<0 | 1 | 2 | null>(init ? null : 0);
  const [kind, setKind] = useState<Kind>(init?.kind ?? "stage");
  const free = s.accounts.filter((a) => a.stage !== "won" && (a.id === init?.acc || !s.campaigns.some((c) => c.accountId === a.id)));
  const [acc, setAcc] = useState(init?.acc || (free.find((a) => a.priority === "1:1")?.id ?? free[0]?.id ?? ""));
  const a = s.accounts.find((x) => x.id === acc);
  const stagesOpen = STAGES.filter((x) => x !== "won");
  const firstStage = stagesOpen.find((x) => s.accounts.some((y) => y.stage === x) && !s.campaigns.some((c) => !c.accountId && c.stage === x && c.status === "live")) ?? stagesOpen.find((x) => s.accounts.some((y) => y.stage === x)) ?? "target";
  const [stage, setStage] = useState<Stage>(init && init.kind !== "one" ? init.stage : firstStage);
  const groups = useMemo(() => {
    const m = new Map<string, Account[]>(); for (const x of s.accounts) if (x.stage !== "won" && x.industry) { const k = `${x.stage}|${x.industry}`; m.set(k, [...(m.get(k) ?? []), x]); }
    return [...m.entries()].map(([k, xs]) => ({ stage: k.split("|")[0] as Stage, ind: k.split("|")[1]!, n: xs.length, unknown: xs.some((x) => !x.employees), reach: xs.reduce((textValue, x) => textValue + members(x.employees), 0) })).sort((x, y) => y.reach - x.reach);
  }, [s.accounts]);
  const bestFew = groups.find((x) => x.reach >= MIN_AUDIENCE && x.n > 1) ?? groups[0];
  const [few, setFew] = useState(init?.kind === "few" ? `${init.stage}|${init.ind}` : bestFew ? `${bestFew.stage}|${bestFew.ind}` : "");
  const fewG = groups.find((x) => `${x.stage}|${x.ind}` === few);
  const st: Stage = kind === "one" ? (a?.stage ?? "target") : kind === "few" ? (fewG?.stage ?? "target") : stage;
  const ind = kind === "few" ? fewG?.ind ?? "" : "";
  const looks = kind === "one" && init?.kind === "one" && init.acc === acc ? init.looks : [];
  const d0 = { kind, acc, stage: st, ind, looks: [] };
  const reach = reachOf(d0, s);
  const accs = kind === "one" ? [] : s.accounts.filter((x) => x.stage === st && (kind !== "few" || x.industry === ind));

  // The ad: approved ones for this stage first; a 1:1 ad when it's one company.
  const crs = s.creatives.filter((c) => (c.status === "approved" || c.id === init?.cr || (kind === "one" && c.accountId === acc)) && (c.accountId ? kind === "one" && c.accountId === acc : true))
    .sort((x, y) => Number(!!y.accountId) - Number(!!x.accountId) || Number(y.stage === st) - Number(x.stage === st));
  const MAKE = "__make__";
  const pickFor = () => (crs.find((c) => c.accountId === acc && kind === "one") ?? crs.find((c) => c.stage === st))?.id ?? crs[0]?.id ?? "";
  const [cr, setCr] = useState(init?.cr ?? ""); const [crTouched, setCrTouched] = useState(!!init);
  useEffect(() => { if (!crTouched || (cr !== MAKE && !crs.some((c) => c.id === cr))) setCr(pickFor()); }, [st, acc, kind, crs.map((c) => c.id).join()]);   // eslint-disable-line react-hooks/exhaustive-deps
  const crObj = s.creatives.find((x) => x.id === cr);

  const fresh = () => draftOf(s, { id: "new", name: "", stage: st, accountId: kind === "one" ? acc : undefined, industry: ind || undefined, creativeId: crObj?.id, daily: 30, status: "ready", impressions: 0, clicks: 0, spend: 0 })!.li;
  const [li, setLi] = useState<LiSetup>(() => init?.li ?? fresh());
  const up = (fn: (x: LiSetup) => void) => setLi((p) => { const x = structuredClone(p); fn(x); return x; });
  const [titlesTouched, setTitlesTouched] = useState(!!init); const [objTouched, setObjTouched] = useState(!!init);
  const { icps: allIcps } = useIcps(); const icpRows = allIcps ?? [];
  const who = { accountId: kind === "one" ? acc : undefined, stage: st, industry: ind || undefined };
  const icpKey = campaignIcps(s, who, icpRows).map((r) => r.id).join("|");
  useEffect(() => { if (!titlesTouched) up((x) => { x.audience.titles = groupTitles(s, who, 6, icpRows); }); if (!objTouched) up((x) => { const o = OBJECTIVES.find((y) => y.key === BY_STAGE[st])!; x.objective = o.key; x.optimise = o.optimise[0]; }); }, [kind, acc, st, ind, icpKey, allIcps]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (crObj) up((x) => { x.ad.headline = noQ(crObj.headline); x.ad.intro = crObj.intro ?? noQ(crObj.headline); x.ad.image = crObj.img ? { name: t("{name} picture", { name: crObj.name }), size: 0, preview: crObj.img } : { name: t("{name} picture", { name: crObj.name }), size: 0 }; }); }, [cr]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!isLive() || init || !allIcps) return; const c = [...new Set(campaignIcps(s, who, allIcps).flatMap((r) => r.fields.countries ?? []))].filter((x) => LOCATIONS.includes(x)).slice(0, 5); if (c.length) up((x) => { x.audience.locations = c; }); }, [icpKey, allIcps]);   // eslint-disable-line react-hooks/exhaustive-deps

  // Lands on: the default page for who it's for, picked again while you haven't chosen one yourself.
  const [cid] = useState(() => editing?.id ?? `ca-${Math.random().toString(36).slice(2, 10)}`);
  const [pages, setPages] = useState<LandChoice[] | null>(null);
  // A failed read says so, never "No pages yet".
  const [pagesErr, setPagesErr] = useState(false); const [pagesTry, setPagesTry] = useState(0);
  useEffect(() => {
    let on = true;
    void fetch("/api/abm/lp/landing", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => (j?.pages ?? []) as LandChoice[]).then((p) => { if (on) { setPages(p); setPagesErr(false); } }).catch(() => { if (on) { setPages([]); setPagesErr(true); } });
    return () => { on = false; };
  }, [pagesTry]);
  const [landTouched, setLandTouched] = useState(!!init && !!String(init.li.ad.url ?? ""));
  const [landing, setLanding] = useState(false); const [other, setOther] = useState(false);
  const name = editing?.name ?? (kind === "one" ? `${a?.name ?? ""} · 1:1` : kind === "few" ? `${STAGE_LABEL[st]} · ${ind}` : t("{value} · all industries", { value: tx(STAGE_LABEL[st]) }));
  useEffect(() => {
    if (landTouched) return; let on = true;
    fetch("/api/abm/lp/landing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ default: { name, id: cid, accountId: kind === "one" ? acc : null, industry: ind || null } }) })
      .then((r) => (r.ok ? r.json() : null)).then((d) => { if (on) up((x) => { x.ad.url = d?.url || ""; }); }).catch(() => {});
    return () => { on = false; };
  }, [kind, acc, ind, st]);   // eslint-disable-line react-hooks/exhaustive-deps
  const pickLanding = async (target: LandTarget) => {
    setLandTouched(true);
    if (!target || "url" in target) { up((x) => { x.ad.url = target ? target.url : ""; }); return; }
    setLanding(true);
    try {
      const r = await fetch("/api/abm/lp/landing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ link: { target, name, id: cid, accountId: kind === "one" ? acc : null } }) });
      const j = await r.json().catch(() => ({})); if (r.ok && j.url) up((x) => { x.ad.url = j.url; });
    } finally { setLanding(false); }
  };
  const url = String(li.ad.url ?? "");
  const land = readLanding(url, pages ?? []);
  const landPage = land.kind === "page" || land.kind === "company" ? pages?.find((x) => x.id === land.pageId) : undefined;
  const landVersion = land.kind === "company" ? "company" : land.kind === "page" ? land.versionId : "base";
  const showOther = other || (!!pages && land.kind === "url");
  const landName = landPage ? `${landPage.name} · ${landVersion === "company" ? t("their company page") : landVersion === "base" ? t("Base") : landPage.versions.find((v) => v.id === landVersion)?.name ?? t("a version")}` : url.replace(/^https?:\/\//, "").replace(/\?.*$/, "");

  const o = OBJECTIVES.find((x) => x.key === li.objective)!;
  const liOn = !isLive() || s.setup.connected.linkedin;
  const n = days(li.budget.start, li.budget.end);
  // A company whose size isn't known can't be counted, so it never stops the ad: LinkedIn has the real number.
  const unsized = (kind === "one" ? [a] : accs).filter((x) => x && !x.employees).length;
  const okWho = (kind === "one" ? !!a : reach >= MIN_AUDIENCE || unsized > 0) && (kind !== "few" || !!fewG);
  const okAd = (!!crObj || cr === MAKE) && li.budget.daily >= MIN_DAILY && !!li.budget.start && li.budget.start >= day0(0) && (!li.budget.end || li.budget.end > li.budget.start) && !!url;
  const whyNotWho = kind === "one" && !a ? msg("Pick a company") : kind === "few" && !fewG ? msg("Pick a group") : kind !== "one" && reach < MIN_AUDIENCE && !unsized ? t("About {value} people · LinkedIn needs {MIN_AUDIENCE}: pick a bigger group or another stage", { value: nf(reach), MIN_AUDIENCE: MIN_AUDIENCE }) : "";
  const whyNotAd = !crObj && cr !== MAKE ? msg("Pick an ad") : li.budget.daily < MIN_DAILY ? t("At least ${MIN_DAILY} a day", { MIN_DAILY: MIN_DAILY }) : !li.budget.start || li.budget.start < day0(0) ? msg("Start today or later") : li.budget.end && li.budget.end <= li.budget.start ? msg("End after the start") : !url ? msg("Pick a landing page") : "";
  const draftC: Campaign = { id: editing?.id ?? "new", name, stage: st, accountId: kind === "one" ? acc : undefined, lookalikes: looks.length ? looks : undefined, industry: ind || undefined, creativeId: cr === MAKE ? undefined : cr, daily: li.budget.daily, status: "ready", impressions: 0, clicks: 0, spend: 0, li };
  const blocking = liChecks(s, draftC, li).filter((k) => !k.ok && !/LinkedIn Ads connected|political/i.test(k.text) && !(cr === MAKE && /^Ad:/.test(k.text)));
  const later = isLive() ? notYet(li) : [];
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [advanced, setAdvanced] = useState(false);
  const ready = okWho && okAd && li.notPolitical && !blocking.length;
  const why = whyNotWho || whyNotAd || (!li.notPolitical ? msg("Tick “Not political advertising” first") : blocking[0]?.text);

  const save = async () => {
    setBusy(true); setErr("");
    try {
      const creativeId = cr === MAKE && a ? flow.makeAdFor(a.id) : cr;
      const body = { name, stage: st, accountId: kind === "one" ? acc : undefined, lookalikes: looks.length ? looks : undefined, industry: ind || undefined, creativeId, daily: li.budget.daily, li };
      let id = editing?.id ?? "";
      if (editing) flow.updateCampaign(editing.id, body); else id = flow.createCampaign(body, cid);
      // Saved as a draft on LinkedIn (a draft never starts or spends); its state and any error show on the campaign.
      if (isLive() && liOn && !later.length) {
        await flow.saveNow();
        await fetch(`/api/abm/flow/campaigns/${encodeURIComponent(id)}/linkedin`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: t("draft") }) }).catch(() => null);
        await flow.reload();
      }
      toast(editing ? t("Campaign saved") : t("Campaign created as a draft"));
      if (editing) setStep(null); else openArtifact(`ad:${id}`);
    } catch (e) { setErr(e instanceof Error ? e.message : t("Something went wrong")); } finally { setBusy(false); }
  };

  // LinkedIn, once it's a saved draft: send it, start it.
  const L = useLinkedIn(editing);
  const p = editing?.linkedin;
  const waitAd = crObj?.status === "waiting";
  const blocked = !!editing && (blocking.length > 0 || later.length > 0 || !li.notPolitical || waitAd);
  const dirty = !!editing && JSON.stringify(draftC.li) !== JSON.stringify(editing.li ?? init?.li);

  const title = !editing ? msg("New campaign") : (editing.accountId ? `${s.accounts.find((x) => x.id === editing.accountId)?.name ?? editing.name} · ${STAGE_LABEL[editing.stage]}` : editing.name);
  const sub = !editing ? t("Step {value} of 3 · {value2}", { value: (step ?? 0) + 1, value2: liOn ? msg("saves as a draft on LinkedIn; nothing spends until you start it") : msg("LinkedIn Ads isn't connected yet") })
    : t("{value} · ${value2} a day · nothing spends until you start it", { value: p ? tx(LI_STATE[p.state] ?? p.state) : msg("Draft"), value2: nf(li.budget.daily) });
  const action: ReactNode = !editing
    ? step === 0 ? <Primary label={t("Choose the ad")} disabled={!okWho} title={whyNotWho || undefined} onClick={() => setStep(1)} />
      : step === 1 ? <Primary label={t("Review the campaign")} disabled={!okAd} title={whyNotAd || undefined} onClick={() => setStep(2)} />
      : <Primary busy={!!busy} label={busy ? t("Saving…") : t("Create campaign")} disabled={busy || !ready} title={tx(why)} onClick={() => void save()} />
    : dirty || step !== null ? <Primary busy={!!busy} label={busy ? t("Saving…") : t("Save changes")} disabled={busy || !okWho || !okAd} title={whyNotWho || whyNotAd || undefined} onClick={() => void save()} />
    : !liOn ? connectLi(s)
    : !isLive() ? <Primary label={t("Start campaign")} disabled={blocked} title={blocked ? why : t("Starts spending on your ad account")} onClick={() => flow.approveCampaign(editing.id)} />
    : p?.state === "draft" ? <Primary label={L.busy === "start" ? t("Starting…") : t("Start campaign")} disabled={blocked || !!L.busy || !p.creativeUrn} title={t("Starts spending on your ad account")} onClick={() => void L.act("start")} />
    : <Primary label={L.busy === "draft" ? t("Sending to LinkedIn…") : p?.state === "on_hold" ? t("Check the audience again") : t("Create on LinkedIn as a draft")} disabled={blocked || !!L.busy} title={blocked ? why : t("Nothing runs or spends until you start it")} onClick={() => void L.act("draft")} />;

  const stateOf = (i: 0 | 1 | 2): "open" | "done" | "later" => step === i ? "open" : editing || (step ?? 0) > i ? "done" : "later";
  const onEdit = (i: 0 | 1 | 2) => (step === i ? (editing ? () => setStep(null) : undefined) : stateOf(i) === "done" ? () => setStep(i) : undefined);
  const whoLine = unsized ? [kind === "one" ? a?.name : ind, kind === "one" ? "" : tx(STAGE_LABEL[st]), kind === "one" ? "" : tn(accs.length, "{count} account", "{count} accounts")].filter(Boolean).join(" · ") : kind === "one" ? t("{value} · about {value2} people", { value: a?.name ?? msg("No company"), value2: nf(reach) }) : kind === "few" ? t("{ind} · {value} · {value2} · about {value3} people", { ind: ind, value: tx(STAGE_LABEL[st]), value2: tn(accs.length, "{count} account", "{count} accounts"), value3: nf(reach) }) : t("Every {value} account · {value2} · about {value3} people", { value: tx(STAGE_LABEL[st]), value2: tn(accs.length, "{count} account", "{count} accounts"), value3: nf(reach) });
  const adLine = t("{value} · ${value2} a day · {value3}{value4}", { value: crObj ? noQ(crObj.headline) : cr === MAKE ? t("A new ad for {value}", { value: a?.name ?? msg("this company") }) : msg("No ad yet"), value2: nf(li.budget.daily), value3: usDate(li.budget.start), value4: li.budget.end ? ` – ${usDate(li.budget.end)}` : "" });

  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={title} sub={tx(sub)} right={action} />
      {editing && <Group title={t("Before it can start")}>
        {!liOn && <Row label={t("LinkedIn Ads isn't connected")} sub={t("It goes to LinkedIn as a draft once it is")} />}
        {waitAd && <Row label={t("Approve the ad “{name}”", { name: crObj?.name })} value={<Primary label={t("Approve ad")} variant="secondary" compact onClick={() => flow.approveCreative(crObj!.id)} />} />}
        {blocking.map((k) => <Row key={k.text} label={k.text} value={<Primary label={t("Fix it")} variant="ghost" onClick={() => setStep(/compan|members|accounts/i.test(k.text) ? 0 : 1)} />} />)}
        {later.map((textValue) => <Row key={textValue} label={tx(textValue)} />)}
        {p?.state === "on_hold" && <Row label={editing.accountId ? t("LinkedIn can't run this audience yet") : t("LinkedIn needs 300+ members")} sub={t("Add companies, titles or seniority, then check again")} />}
        {!!p?.notFound?.length && <Row label={t("Not found on LinkedIn by name, left out")} sub={t("{value}{value2}", { value: p.notFound.slice(0, 6).join(", "), value2: p.notFound.length > 6 ? ` +${p.notFound.length - 6}` : "" })} />}
        {(L.err || p?.error) && <div className="py-2 pe-3"><Warn>{L.err || p?.error}</Warn></div>}
        <Row label={<Checkbox isSelected={li.notPolitical} onChange={(v) => { up((x) => { x.notPolitical = v; }); flow.setLi(editing.id, { ...li, notPolitical: v }); }}>{t("Not political advertising")}</Checkbox>} sub={POLITICAL_NOTICE} />
        {!blocked && liOn && <Row label={t("Ready to start")} sub={p?.state === "draft" ? t("On LinkedIn as a draft") : t("Saves as a draft on LinkedIn first")} />}
        {p?.campaignUrn && <Row label={t("On LinkedIn")} value={<Primary label={t("Open in Campaign Manager")} variant="ghost" href={`https://www.linkedin.com/campaignmanager/accounts/${p.account}/campaigns/${p.campaignUrn.split(":").pop()}/details`} />} />}
        {p?.state === "draft" && <Row label={t("Update the LinkedIn draft")} value={<Primary label={L.busy === "draft" ? t("Sending…") : t("Update draft")} variant="ghost" disabled={blocked || !!L.busy} onClick={() => void L.act("draft")} />} />}
      </Group>}

      <Step title={t("Who it's for")} state={stateOf(0)} summary={whoLine} onEdit={onEdit(0)}>
        <div className="flex flex-col gap-4">
          <Field label={t("Who it's for")}><Tabs items={KINDS} value={kind} onChange={(v) => setKind(v as Kind)} /></Field>
          {kind === "one" && <Field label={t("Company")} hint={!a ? undefined : a.employees ? t("{value} · {value2} people on LinkedIn", { value: STAGE_LABEL[a.stage], value2: nf(members(a.employees)) }) : tx(STAGE_LABEL[a.stage])}>
            <select className={`${sel} max-w-sm`} value={acc} onChange={(e) => setAcc(e.target.value)} aria-label={t("Company")}>{free.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></Field>}
          {kind === "few" && <Field label={t("Group")} hint={fewG ? accs.map((x) => x.name).slice(0, 6).join(", ") + (accs.length > 6 ? ` +${accs.length - 6}` : "") : undefined}>
            <select className={`${sel} max-w-md`} value={few} onChange={(e) => setFew(e.target.value)} aria-label={t("Group")}>
              {groups.map((x) => <option key={`${x.stage}|${x.ind}`} value={`${x.stage}|${x.ind}`} disabled={x.reach < MIN_AUDIENCE && !x.unknown}>{x.ind} · {tx(STAGE_LABEL[x.stage])} · {tn(x.n, "{count} account", "{count} accounts")} · {x.unknown ? t("size not known yet") : x.reach < MIN_AUDIENCE ? t("too small") : t("about {value} people", { value: nf(x.reach) })}</option>)}</select></Field>}
          {kind === "stage" && <Field label={t("Stage")} hint={accs.length ? t("{value}{value2} · new ones join when they reach {value3}", { value: accs.map((x) => x.name).slice(0, 6).join(", "), value2: accs.length > 6 ? ` +${accs.length - 6}` : "", value3: STAGE_LABEL[st] }) : t("No accounts here yet · they join when they reach it")}>
            <select className={`${sel} max-w-sm`} value={stage} onChange={(e) => setStage(e.target.value as Stage)} aria-label={t("Stage")}>{stagesOpen.map((x) => <option key={x} value={x}>{tx(STAGE_LABEL[x])} · {tn(s.accounts.filter((y) => y.stage === x).length, "{count} account", "{count} accounts")}</option>)}</select></Field>}
          <Field label={t("Who sees it")} hint={li.audience.titles.length ? t("Job titles · press Enter after each") : t("People in {value} · add titles to narrow it", { value: li.audience.functions.join(", ") })}>
            <Words label={t("Add a job title")} placeholder={t("Add a title")} value={li.audience.titles} onChange={(v) => { setTitlesTouched(true); up((x) => { x.audience.titles = v; }); }} options={groupTitles(s, who, 20, icpRows)} />
          </Field>
          {whyNotWho ? <Warn>{tx(whyNotWho)}</Warn> : <Hint>{unsized ? tn(unsized, "{count} account's size isn't known yet · LinkedIn needs {min} people in all", "{count} accounts' sizes aren't known yet · LinkedIn needs {min} people in all", { min: MIN_AUDIENCE }) : t("Reaches about {value} people", { value: nf(reach) })}</Hint>}
        </div>
      </Step>

      <Step title={t("Ad and budget")} state={stateOf(1)} summary={adLine} onEdit={onEdit(1)}>
        <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,20rem)]">
          <div className="flex min-w-0 flex-col gap-4">
            <Field label={t("Ad")}>
              {!crs.length && cr !== MAKE ? <span className="flex flex-wrap items-center gap-2">{grey(t("No approved ads yet"))}<Primary label={t("Write an ad")} variant="ghost" onClick={() => openArtifact("admaker")} /></span>
                : <Group>{crs.slice(0, 6).map((c) => <Row key={c.id} label={<Checkbox isSelected={cr === c.id} onChange={() => { setCrTouched(true); setCr(c.id); }}>{noQ(c.headline)}</Checkbox>}
                    sub={t("{value}{value2}", { value: c.accountId ? t("Made for {value}", { value: a?.name ?? msg("this company") }) : t("Made for {value}", { value: tx(STAGE_LABEL[c.stage]) }), value2: c.status === "waiting" ? msg(" · waiting for your yes") : c.id === pickFor() ? msg(" · picked for you") : "" })} />)}
                  {kind === "one" && a && !crs.some((c) => c.accountId === a.id) && <Row label={<Checkbox isSelected={cr === MAKE} onChange={() => { setCrTouched(true); setCr(MAKE); }}>{t("Make an ad just for {name}", { name: a.name })}</Checkbox>} sub={t("Creatives drafts it, you approve")} />}
                </Group>}
            </Field>
            <div className="flex flex-wrap gap-4">
              <Field label={t("Daily budget")} hint={t("${value} over {n} days", { value: nf(li.budget.daily * n), n: n })}>
                <span className="flex items-center gap-1">{grey("$")}<input className={`${box} w-24 text-end`} type="number" inputMode="decimal" min={MIN_DAILY} step={5} value={li.budget.daily} onChange={(e) => { const v = Math.max(0, Number(e.target.value) || 0); up((x) => { x.budget.daily = v; }); }} aria-label={t("Daily budget")} /></span>
              </Field>
              <Field label={t("Start")}><input className={`${box} w-40`} type="date" min={day0(0)} value={li.budget.start} aria-label={t("Start date")} onChange={(e) => { const v = e.target.value; if (v) up((x) => { x.budget.start = v; if (x.budget.end && x.budget.end <= v) x.budget.end = new Date(new Date(v).getTime() + 30 * 864e5).toISOString().slice(0, 10); }); }} /></Field>
              <Field label={t("End")} hint={kind === "one" ? t("Or when it moves to Won") : t("Accounts leave when they move on")}><input className={`${box} w-40`} type="date" min={li.budget.start} value={li.budget.end ?? ""} aria-label={t("End date")} onChange={(e) => { const v = e.target.value; if (v) up((x) => { x.budget.end = v; }); }} /></Field>
            </div>
            <Field label={t("Landing page")} hint={landing ? t("Making the link…") : landName || undefined}>
              <span className="flex flex-wrap items-center gap-2">
                <select className={`${sel} max-w-xs`} aria-label={t("Landing page")} disabled={!pages || landing} value={showOther ? "other" : landPage?.id ?? ""}
                  onChange={(e) => { const v = e.target.value; if (v === "other") { setOther(true); return; } setOther(false); if (!v) return void pickLanding(null); const to = pages!.find((x) => x.id === v)!; void pickLanding({ pageId: v, versionId: kind === "one" ? "company" : versionForIndustry(to, ind) }); }}>
                  {!landPage && !showOther && <option value="">{pagesErr ? t("Couldn't load your pages") : pages ? (pages.length ? t("Pick a page") : t("No pages yet")) : "…"}</option>}
                  {(pages ?? []).map((x) => <option key={x.id} value={x.id}>{x.name}{x.status === "live" ? "" : t(" (not published)")}</option>)}
                  <option value="other">{t("Any other page (link)")}</option>
                </select>
                {pagesErr && <Primary label={t("Try again")} variant="ghost" onClick={() => setPagesTry((n) => n + 1)} />}
                {landPage && !showOther && <select className={`${sel} max-w-xs`} aria-label={t("Version")} disabled={landing} value={landVersion} onChange={(e) => void pickLanding({ pageId: landPage.id, versionId: e.target.value })}>
                  {kind === "one" && <option value="company">{t("Their company page")}</option>}
                  <option value="base">{t("Base")}</option>
                  {landPage.versions.map((v) => <option key={v.id} value={v.id}>{v.name}{v.status === "ready" ? "" : t(" (draft)")}</option>)}
                </select>}
                {showOther && <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" className={`${box} w-72`} type="url" placeholder="https://" aria-label={t("Page link")} defaultValue={land.kind === "url" ? land.url : ""} onBlur={(e) => { const v = e.target.value.trim(); if (/^https?:\/\/\S+\.\S+/.test(v)) void pickLanding({ url: v }); }} />}
              </span>
            </Field>
            <Group title={t("Advanced")} action={<Primary label={advanced ? t("Hide") : t("Show")} variant="ghost" onClick={() => setAdvanced(!advanced)} />}>
              {!advanced ? <Row label={t("{label} · {value}", { label: o.label, value: li.bid.kind === "max" ? msg("most results for the budget") : li.bid.kind === "cap" ? msg("cost cap") : msg("manual bid") })} sub={t("{value}{value2}", { value: li.audience.locations.join(", ") || msg("No location yet"), value2: li.conversion ? t(" · tracks {value}", { value: li.conversion.toLowerCase() }) : "" })} />
                : <div className="flex flex-col gap-4 py-3 pe-3">
                  <Field label={t("Goal")} hint={li.objective === BY_STAGE[st] ? t("Set from the stage") : o.hint.split(";")[0]}>
                    <select className={`${sel} max-w-xs`} value={li.objective} aria-label={t("Goal")} onChange={(e) => { setObjTouched(true); up((x) => { const k = OBJECTIVES.find((y) => y.key === e.target.value)!; x.objective = k.key; x.optimise = k.optimise[0]; if (!k.formats.includes(x.format)) x.format = k.formats[0]!; }); }}>{OBJECTIVES.map((x) => <option key={x.key} value={x.key}>{tx(x.label)}</option>)}</select></Field>
                  <Field label={t("Optimize for")}><select className={`${sel} max-w-xs`} value={li.optimise ?? o.optimise[0]} aria-label={t("Optimize for")} onChange={(e) => up((x) => { x.optimise = e.target.value; })}>{o.optimise.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select></Field>
                  <Field label={t("Bidding")}>
                    <span className="flex flex-wrap items-center gap-2"><select className={`${sel} max-w-xs`} value={li.bid.kind} aria-label={t("Bidding")} onChange={(e) => up((x) => { x.bid.kind = e.target.value as "max" | "cap" | "manual"; })}><option value="max">{t("Most results for the budget")}</option><option value="cap">{t("Cost cap")}</option><option value="manual">{t("Manual bid")}</option></select>
                      {li.bid.kind !== "max" && <span className="flex items-center gap-1">{grey("$")}<input className={`${box} w-24 text-end`} type="number" min={0.5} step={0.5} value={li.bid.amount ?? ""} placeholder={t("Amount")} aria-label={t("Bid amount")} onChange={(e) => up((x) => { x.bid.amount = Math.max(0, Number(e.target.value) || 0); })} /></span>}</span></Field>
                  {li.objective === "awareness" && <Field label={t("Frequency")}><select className={`${sel} max-w-xs`} value={li.freqCap ?? 3} aria-label={t("Frequency")} onChange={(e) => up((x) => { x.freqCap = +e.target.value; })}>{[1, 2, 3, 4, 5, 7, 10, 14].map((k) => <option key={k} value={k}>{t("{k} times a week per person", { k: k })}</option>)}</select></Field>}
                  <Field label={t("Tracking")} hint={t("Counted by your website tag")}><select className={`${sel} max-w-xs`} value={li.conversion || msg("None")} aria-label={t("Tracking")} onChange={(e) => up((x) => { x.conversion = e.target.value === "None" ? "" : e.target.value; })}>{CONVERSIONS.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select></Field>
                  <Field label={t("Places")} hint={t("Press Enter after each")}><Words label={t("Add a place")} placeholder={t("Add a country or region")} value={li.audience.locations} options={LOCATIONS} onChange={(v) => up((x) => { x.audience.locations = v; })} /></Field>
                </div>}
            </Group>
            {whyNotAd && <Warn>{tx(whyNotAd)}</Warn>}
          </div>
          <div className="flex min-w-0 flex-col gap-1.5"><span className="px-1 text-body-2-medium text-text-secondary">{t("Preview")}</span>
            {cr === MAKE ? <Hint>{t("Creatives drafts an ad that names {name}. You approve it before anything runs.", { name: a?.name })}</Hint> : <AdPreview cr={crObj} li={li} />}</div>
        </div>
      </Step>

      {!editing && <Step title={t("Review")} state={stateOf(2)} onEdit={onEdit(2)}>
        <div className="flex flex-col gap-3">
          <Group>
            <Row label={t("Who")} sub={whoLine} value={<Primary label={t("Edit")} variant="ghost" onClick={() => setStep(0)} />} />
            <Row label={t("Who sees it")} sub={t("{value} · {value2}", { value: li.audience.titles.join(", ") || t("People in {value}", { value: li.audience.functions.join(", ") }), value2: li.audience.locations.join(", ") || msg("no location yet") })} value={<Primary label={t("Edit")} variant="ghost" onClick={() => setStep(0)} />} />
            <Row label={t("Ad")} sub={crObj ? t("{value}{value2}", { value: noQ(crObj.headline), value2: crObj.status === "waiting" ? msg(" · waiting for your yes") : "" }) : cr === MAKE ? t("Creatives drafts one for {name}; the campaign waits for your yes on it", { name: a?.name }) : t("Pick an ad")} value={<Primary label={t("Edit")} variant="ghost" onClick={() => setStep(1)} />} />
            <Row label={t("Budget")} sub={t("${value} a day · ${value2} over {n} days · {value3}{value4}", { value: nf(li.budget.daily), value2: nf(li.budget.daily * n), n: n, value3: usDate(li.budget.start), value4: li.budget.end ? ` – ${usDate(li.budget.end)}` : "" })} value={<Primary label={t("Edit")} variant="ghost" onClick={() => setStep(1)} />} />
            <Row label={t("Landing page")} sub={landName || t("Pick a page")} value={<Primary label={t("Edit")} variant="ghost" onClick={() => setStep(1)} />} />
            <Row label={t("Goal")} sub={t("{label}{value}", { label: o.label, value: li.objective === BY_STAGE[st] ? msg(" · set from the stage") : "" })} />
          </Group>
          <Group><Row label={<Checkbox isSelected={li.notPolitical} onChange={(v) => up((x) => { x.notPolitical = v; })}>{t("Not political advertising")}</Checkbox>} sub={POLITICAL_NOTICE} /></Group>
          {[...blocking.map((k) => k.text), ...later].map((textValue) => <Warn key={textValue}>{tx(textValue)}</Warn>)}
          {err && <Warn>{tx(err)}</Warn>}
        </div>
      </Step>}
    </div>
  );
}

/** A running campaign: its numbers, its ads (the better one gets the budget), the daily budget and pause / resume. */
function CampaignResults({ s, c }: { s: AbmFlow; c: Campaign }) {
  const { openArtifact } = useFrame(); const L = useLinkedIn(c);
  const a = c.accountId ? s.accounts.find((x) => x.id === c.accountId) : undefined;
  const cur = s.creatives.find((x) => x.id === c.creativeId);
  const runId = cur?.status === "approved" ? cur.id : s.creatives.find((x) => x.status === "approved" && !x.accountId && /proof/i.test(x.name))?.id;
  const crs = s.creatives.filter((x) => x.id === runId || x.id === c.creativeId || (c.accountId ? x.accountId === c.accountId : !x.accountId && x.stage === c.stage));
  const planned = c.daily * 30;
  const moves = a ? a.history.filter((m) => Date.now() - new Date(m.at).getTime() <= 30 * 864e5).length : s.accounts.filter((x) => x.stage !== c.stage && x.history.some((m) => m.to === c.stage) && x.history.at(-1)!.to !== c.stage).length;
  const p = c.linkedin;
  const fresh = p?.companies ? targets(s, c).names.filter((n) => !p.companies!.includes(n)) : [];
  const paused = p?.state === "paused" || (!p && c.status !== "live");
  const pause = () => (p ? void L.act("pause") : flow.setCampaign(c.id, "ready"));
  const resume = () => (p ? void L.act("resume") : flow.setCampaign(c.id, "live"));
  const action = paused ? <Primary label={L.busy === "resume" ? t("Resuming…") : t("Resume campaign")} disabled={!!L.busy} onClick={resume} />
    : <Primary label={L.busy === "pause" ? t("Pausing…") : t("Pause campaign")} variant="secondary" disabled={!!L.busy} onClick={pause} />;
  const ctr = c.impressions ? `${((c.clicks / c.impressions) * 100).toFixed(2)}%` : "–";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={c.name} sub={t("{value} · ${value2} a day{value3}", { value: paused ? msg("Paused") : t("Live{value}", { value: c.since ? t(" since {value}", { value: usDate(c.since) }) : "" }), value2: nf(c.daily), value3: p ? ` · ${tx(LI_STATE[p.state] ?? p.state)}` : "" })} right={action} />
      {(L.err || p?.error) && <Warn>{L.err || p?.error}</Warn>}
      <Group title={t("So far")}>
        <Row label={t("Spend")} sub={t("of {value} planned for 30 days", { value: usd(planned) })} value={usd(c.spend)} />
        <Row label={t("Views")} sub={c.impressions ? t("about {value} people", { value: nf(Math.round(c.impressions / 2.5)) }) : t("Numbers arrive a day after it goes live")} value={nf(c.impressions)} />
        <Row label={t("Clicks")} sub={t("Click rate {ctr}", { ctr: ctr })} value={nf(c.clicks)} />
        <Row label={a ? t("Stage now") : t("Moved on while it ran")} sub={a ? (moves > 1 ? t("moved {value} times while it ran", { value: moves - 1 }) : undefined) : t("accounts")} value={a ? STAGE_LABEL[a.stage] : nf(moves)} />
      </Group>
      <Group title={t("Daily budget")}>
        <Row label={t("A day")} sub={t("LinkedIn spreads it over the day")}>
          <select className={`${sel} w-36`} value={c.daily} aria-label={t("Daily budget")} onChange={(e) => flow.setDaily(c.id, +e.target.value)}>{[...new Set([15, 20, 25, 30, 40, 50, c.daily])].sort((x, y) => x - y).map((d) => <option key={d} value={d}>{t("${d} a day", { d: d })}</option>)}</select>
        </Row>
      </Group>
      <Group title={t("Ads · the better one gets the budget")}>
        {crs.length ? crs.map((x) => { const on = x.id === runId && c.impressions > 0;
          return <Row key={x.id} label={noQ(x.headline)} sub={[x.sub, on ? t("{value} views · {value2} clicks · {ctr}", { value: nf(c.impressions), value2: nf(c.clicks), ctr: ctr }) : ""].filter(Boolean).join(" · ")}
            value={x.status === "waiting" ? <Primary label={t("Approve ad")} variant="secondary" compact onClick={() => flow.approveCreative(x.id)} /> : <Status size="sm" tone={on ? "good" : "neutral"}>{on ? t("Live") : t("Approved")}</Status>} />; })
          : <Row label={grey(t("No ads on it"))} />}
        {c.impressions > 1000 && crs.some((x) => x.status === "waiting") && <Row label={grey(t("People see the current ad about {value} times a week, the limit. Approve the new version to give them something fresh.", { value: s.limits?.adsPerWeek ?? 3 }))} />}
      </Group>
      {p && <Group title={t("On LinkedIn")}>
        {fresh.length > 0 && <Row label={t("{value} new to its stage", { value: tn(fresh.length, "{count} company", "{count} companies") })} sub={t("{value}{value2} · budget and ad stay the same", { value: fresh.slice(0, 6).join(", "), value2: fresh.length > 6 ? ` +${fresh.length - 6}` : "" })}
          value={<Primary label={L.busy === "companies" ? t("Updating…") : t("Add {value} on LinkedIn", { value: nf(fresh.length) })} variant="secondary" disabled={!!L.busy} onClick={() => void L.act("companies")} />} />}
        {p.campaignUrn && <Row label={t("Campaign Manager")} value={<Primary label={t("Open in Campaign Manager")} variant="ghost" href={`https://www.linkedin.com/campaignmanager/accounts/${p.account}/campaigns/${p.campaignUrn.split(":").pop()}/details`} />} />}
      </Group>}
      {a && <div className="px-1"><Primary label={t("Open {name}", { name: a.name })} variant="ghost" onClick={() => openArtifact(`account:${a.id}`)} /></div>}
    </div>
  );
}
