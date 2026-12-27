"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM › Campaigns › New campaign in 3 steps: 1 Who (type, then accounts; look-alikes as one line), 2 Ad and budget,
// 3 Review (one summary with Edit links). It fills LiSetup and saves a LinkedIn draft; nothing starts or spends from
// here. The same flow edits a draft.
import { useEffect, useMemo, useState, type ReactNode } from "react";
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import { MultiPick } from "@/components/pick";
import { useGtm } from "@/lib/gtm";
import { CONVERSIONS, LOCATIONS } from "@/lib/li-options";
import { MIN_AUDIENCE, MIN_DAILY, OBJECTIVES, POLITICAL_NOTICE, notYet, type LiSetup, type Objective } from "@/lib/li-spec";
import { STAGES, STAGE_LABEL, STAGE_TINT, members, usDate, type AbmFlow, type Account, type Campaign, type Creative, type Lookalike, type Stage } from "@/lib/abm-flow";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { adIntro, adPicture, campaignIcps, groupTitles, liChecks, useSite } from "./li-setup";
import { useIcps } from "./who-fits";
import { LandsOn, landingChoices } from "@/components/lands-on";
import { readLanding, type LandChoice, type LandTarget } from "@/lib/lp-ads";
import { Status as Say } from "@/components/agent-frame/ui";

type Kind = "one" | "few" | "stage";
export const BY_STAGE: Record<Stage, Objective> = { target: "awareness", aware: "awareness", interested: "visits", sales: "visits", opportunity: "visits", won: "visits" };
const day = (n = 0) => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
/** The plan quarter's last day (minor 15): a new campaign never runs past the plan. At least a week out. */
const quarterEnd = () => { const d = new Date(); const e = new Date(d.getFullYear(), Math.floor(d.getMonth() / 3) * 3 + 3, 0); const iso = `${e.getFullYear()}-${String(e.getMonth() + 1).padStart(2, "0")}-${String(e.getDate()).padStart(2, "0")}`; return e.getTime() - d.getTime() < 7 * 864e5 ? day(31) : iso; };
const days = (a: string, b?: string) => (b ? Math.max(1, Math.round((new Date(b).getTime() - new Date(a).getTime()) / 864e5)) : 30);
const noQ = (itemText: string) => itemText.replace(/[“”]/g, "");
const MAKE = "__make__";

/** A date field that reads the US way ("Nov 16, 2026"); the browser's own calendar opens on click. */
function DateField({ value, min, onChange, label }: { value: string; min?: string; onChange: (v: string) => void; label: string }) {
  return (
    <label className="ncdate">
      <span>{value ? usDate(value) : t("Pick a date")}</span><Icon name="calendar" size={15} />
      <input type="date" aria-label={tx(label)} value={value} min={min} onChange={(e) => e.target.value && onChange(e.target.value)} onClick={(e) => { try { e.currentTarget.showPicker(); } catch { /* older browsers open it on focus */ } }} />
    </label>
  );
}

/** "Ridge Systems · their company page" for a landing link (the picker's own page list; one load per screen). */
export function useLandingName(url: string): string {
  const [pages, setPages] = useState<LandChoice[] | null>(null);
  useEffect(() => { let on = true; void landingChoices().then((p) => { if (on) setPages(p); }); return () => { on = false; }; }, []);
  if (!url) return "";
  const l = readLanding(url, pages ?? []);
  if (l.kind === "company" || l.kind === "page") { const p = pages?.find((x) => x.id === l.pageId); if (p) return `${p.name} · ${l.kind === "company" ? t("their company page") : l.versionId === "base" ? t("Base") : p.versions.find((v) => v.id === l.versionId)?.name ?? t("a version")}`; }
  return url.replace(/^https?:\/\//, "").replace(/\?.*$/, "");
}

export type Draft = { kind: Kind; acc: string; stage: Stage; ind: string; looks: Lookalike[]; cr: string; li: LiSetup };
/** One line per thing, with Edit (Review, and the campaign page after). */
export function CampaignSummary({ s, d, onEdit }: { s: AbmFlow; d: Draft; onEdit: (step: number) => void }) {
  const pageName = useLandingName(String(d.li.ad.url ?? ""));
  const a = s.accounts.find((x) => x.id === d.acc);
  const cr = s.creatives.find((x) => x.id === d.cr);
  const accs = d.kind === "one" ? [] : s.accounts.filter((x) => x.stage === d.stage && (d.kind !== "few" || x.industry === d.ind));
  const reach = reachOf(d, s);
  const li = d.li; const o = OBJECTIVES.find((x) => x.key === li.objective)!;
  const n = days(li.budget.start, li.budget.end);
  const edit = (i: number) => <button type="button" className="linkbtn" onClick={() => onEdit(i)}>{t("Edit")}</button>;
  const rows: [string, ReactNode, ReactNode, number][] = [
    [t("Who"), d.kind === "one" ? <>{a?.name ?? "—"}</> : d.kind === "few" ? `${d.ind} · ${STAGE_LABEL[d.stage]}` : t("Every {value1} account", { value1: tx(STAGE_LABEL[d.stage]) }),
      d.kind === "one" ? <>{t("about {value} people", { value: reach.toLocaleString() })}</> : t("{length} accounts · about {value2} people", { length: accs.length, value2: reach.toLocaleString() }), 0],
    [t("Who sees it"), li.audience.titles.length ? li.audience.titles.join(", ") : t("People in {value1}", { value1: li.audience.functions.join(", ") }), li.audience.locations.length ? li.audience.locations.join(", ") : <span className="ert">{t("Add a location in Advanced")}</span>, 0],
    [t("Ad"), cr ? <span className="row" style={{ gap: 10, flexWrap: "nowrap" }}><AdThumb cr={cr} />{noQ(cr.headline)}</span> : <span className="ert">{t("Pick an ad")}</span>, cr ? (cr.status === "waiting" ? t("Waiting for your yes in Creatives") : t("Picture, headline and text from the ad")) : null, 1],
    [t("Budget"), t("${daily} a day", { daily: li.budget.daily }), t("${value1} over {n} days", { value1: (li.budget.daily * n).toLocaleString(), n }), 1],
    [t("Dates"), `${usDate(li.budget.start)}${li.budget.end ? ` – ${usDate(li.budget.end)}` : ""}`, d.kind === "one" ? t("Stops early if it moves to Won") : t("Accounts leave it when they move on"), 1],
    [t("Landing page"), pageName || <span className="ert">{t("Pick a page")}</span>, null, 1],
    [t("Goal"), o.label, li.objective === BY_STAGE[d.stage] ? t("Set from the stage") : null, 1],
  ];
  return <div className="ncsum">{rows.map(([k, v, sub, step]) => <div key={k} className="ncsumr"><span className="ncsumk">{tx(k)}</span><span className="ncsumv"><span>{v}</span>{sub ? <small>{sub}</small> : null}</span>{edit(step)}</div>)}</div>;
}

export const AdThumb = ({ cr, size = 34 }: { cr: Creative; size?: number }) => cr.img
  ? <img src={cr.img} alt="" width={size} height={size} className="ncthumb" style={{ width: size, height: size }} />
  : <span className="ncthumb" style={{ width: size, height: size, background: cr.tint }}><i /><i /></span>;

export function reachOf(d: Pick<Draft, "kind" | "acc" | "stage" | "ind" | "looks">, s: AbmFlow) {
  const group = d.kind === "one" ? s.accounts.filter((x) => x.id === d.acc) : s.accounts.filter((x) => x.stage === d.stage && (d.kind !== "few" || x.industry === d.ind));
  return group.reduce((n, x) => n + members(x.employees), 0);
}

/** Campaign as a draft for the flow (edit), or a fresh one. */
export function draftOf(s: AbmFlow, c?: Campaign): Draft | null {
  if (!c) return null;
  const kind: Kind = c.accountId ? "one" : c.industry ? "few" : "stage";
  return { kind, acc: c.accountId ?? "", stage: c.stage, ind: c.industry ?? "", looks: c.lookalikes ?? [], cr: c.creativeId ?? "", li: c.li ?? baseLi(s, c.stage, c.accountId, c.industry, s.creatives.find((x) => x.id === c.creativeId), c.daily) };
}
function baseLi(s: AbmFlow, stage: Stage, accountId?: string, industry?: string, cr?: Creative, daily = 30): LiSetup {
  const obj = BY_STAGE[stage]; const o = OBJECTIVES.find((x) => x.key === obj)!;
  return {
    objective: obj, optimise: o.optimise[0], format: "image",
    ad: { headline: cr ? noQ(cr.headline) : "", intro: adIntro(cr), cta: msg("Learn more"), url: "", ...(cr ? { image: adPicture(cr) } : {}) },
    audience: { titles: groupTitles(s, { accountId, stage, industry }, 6), functions: [msg("Operations"), msg("Finance"), msg("Legal")], seniority: ["CXO", "VP", msg("Director")], locations: [msg("United States")], language: msg("English"), expansion: false, network: false },
    budget: { kind: "daily", daily: Math.max(MIN_DAILY, daily), start: day(1), end: quarterEnd() }, bid: { kind: "max" }, freqCap: 3, notPolitical: false,
  };
}

const TYPES: [Kind, string, string, string, string][] = [
  ["one", "user", msg("One company"), "1:1", msg("Ads for a single big account")],
  ["few", "users", msg("A small group"), "1:few", msg("A few accounts that share an industry")],
  ["stage", "grid", msg("A stage"), "1:many", msg("Every account in one stage")],
];
const STEPS = [msg("Who"), msg("Ad and budget"), msg("Review")];

export function NewCampaign({ close, done, editId, startStep = 0 }: { close: () => void; done: (id: string) => void; editId?: string; startStep?: number }) {
  const s = useAbmFlow(); const g = useGtm(); const brand = g.creatives.brand;
  const editing = editId ? s.campaigns.find((x) => x.id === editId) : undefined;
  const init = useMemo(() => draftOf(s, editing), []);   // eslint-disable-line react-hooks/exhaustive-deps
  const [step, setStep] = useState(init ? startStep : 0);
  const [kind, setKind] = useState<Kind>(init?.kind ?? "stage");
  const free = s.accounts.filter((a) => a.stage !== "won" && (a.id === init?.acc || !s.campaigns.some((c) => c.accountId === a.id)));
  const [acc, setAcc] = useState(init?.acc || (free.find((a) => a.priority === "1:1")?.id ?? free[0]?.id ?? ""));
  const a = s.accounts.find((x) => x.id === acc);
  const stagesOpen = STAGES.filter((x) => x !== "won");
  // Default stage: the earliest one with accounts and no live stage campaign yet, else the first with accounts.
  const firstStage = stagesOpen.find((x) => s.accounts.some((y) => y.stage === x) && !s.campaigns.some((c) => !c.accountId && c.stage === x && c.status === "live")) ?? stagesOpen.find((x) => s.accounts.some((y) => y.stage === x)) ?? "target";
  const [stage, setStage] = useState<Stage>(init && init.kind !== "one" ? init.stage : firstStage);
  // 1:few: industry groups at a stage, with their reach; the default is one LinkedIn can actually run (300+).
  const groups = useMemo(() => {
    const m = new Map<string, Account[]>(); for (const x of s.accounts) if (x.stage !== "won") { const k = `${x.stage}|${x.industry}`; m.set(k, [...(m.get(k) ?? []), x]); }
    return [...m.entries()].map(([k, xs]) => ({ stage: k.split("|")[0] as Stage, ind: k.split("|")[1]!, n: xs.length, reach: xs.reduce((itemText, x) => itemText + members(x.employees), 0) })).sort((x, y) => y.reach - x.reach);
  }, [s.accounts]);
  const bestFew = groups.find((x) => x.reach >= MIN_AUDIENCE && x.n > 1) ?? groups[0];
  const [few, setFew] = useState(init?.kind === "few" ? `${init.stage}|${init.ind}` : bestFew ? `${bestFew.stage}|${bestFew.ind}` : "");
  const fewG = groups.find((x) => `${x.stage}|${x.ind}` === few);
  const st: Stage = kind === "one" ? (a?.stage ?? "target") : kind === "few" ? (fewG?.stage ?? "target") : stage;
  const ind = kind === "few" ? fewG?.ind ?? "" : "";

  // LinkedIn needs 300 members. A small 1:1 account gets real companies like it: same industry, half to twice its
  // size, by fit; customers and companies in another campaign left out. One line + chips; "Change" opens the list.
  // companies added to reach LinkedIn's 300 are found when the draft is built, never shown here.
  const cands: Lookalike[] = [];
  const [extra, setExtra] = useState<Lookalike[]>([]);
  const [picked, setPicked] = useState<string[]>(init?.looks.map((l) => l.domain) ?? []);
  const [seeded, setSeeded] = useState(init?.kind === "one" ? init.acc : "");
  useEffect(() => { if (kind !== "one" || !a || seeded === a.id) return; let n = members(a.employees); const p: string[] = []; for (const l of cands) { if (n >= MIN_AUDIENCE) break; p.push(l.domain); n += members(l.employees); } setPicked(p); setExtra([]); setSeeded(a.id); }, [cands, kind, a?.id]);   // eslint-disable-line react-hooks/exhaustive-deps
  const [lookOpen, setLookOpen] = useState(false); const [add, setAdd] = useState("");
  // Kept as they are (the server fills them when it builds the draft) but never counted or shown on screen.
  const looks = kind === "one" && init?.kind === "one" && init.acc === acc ? init.looks : [];
  const d0 = { kind, acc, stage: st, ind, looks: [] as Lookalike[] };
  const reach = reachOf(d0, s);
  const accs = kind === "one" ? [] : s.accounts.filter((x) => x.stage === st && (kind !== "few" || x.industry === ind));

  // The ad: approved ones for this stage first, the one made for it picked; a 1:1 ad when it's one company.
  const crs = s.creatives.filter((c) => (c.status === "approved" || c.id === init?.cr || (kind === "one" && c.accountId === acc)) && (c.accountId ? kind === "one" && c.accountId === acc : true))
    .sort((x, y) => Number(!!y.accountId) - Number(!!x.accountId) || Number(y.stage === st) - Number(x.stage === st));
  const pickFor = () => (crs.find((c) => c.accountId === acc && kind === "one") ?? crs.find((c) => c.stage === st))?.id ?? crs[0]?.id ?? "";
  const [cr, setCr] = useState(init?.cr ?? "");
  const [crTouched, setCrTouched] = useState(!!init);
  useEffect(() => { if (!crTouched || (cr !== MAKE && !crs.some((c) => c.id === cr))) setCr(pickFor()); }, [st, acc, kind, crs.map((c) => c.id).join()]);   // eslint-disable-line react-hooks/exhaustive-deps
  const crObj = s.creatives.find((x) => x.id === cr);

  // Everything LinkedIn asks for, prefilled; the Advanced fold holds the expert parts.
  const [li, setLi] = useState<LiSetup>(() => init?.li ?? baseLi(s, st, kind === "one" ? acc : undefined, ind || undefined, crObj));
  const up = (fn: (x: LiSetup) => void) => setLi((p) => { const x = structuredClone(p); fn(x); return x; });
  const [titlesOpen, setTitlesOpen] = useState(false);
  // Who changed: titles and the goal follow it (unless edited); the ad's words and picture follow the ad.
  const [titlesTouched, setTitlesTouched] = useState(!!init); const [objTouched, setObjTouched] = useState(!!init);
  // Who sees it follows the ICPs of the campaign's accounts: their job titles, and their countries (live).
  const { icps: allIcps } = useIcps(); const icpRows = allIcps ?? [];
  const who = { accountId: kind === "one" ? acc : undefined, stage: st, industry: ind || undefined };
  const icpKey = campaignIcps(s, who, icpRows).map((r) => r.id).join("|");
  useEffect(() => { if (!titlesTouched) up((x) => { x.audience.titles = groupTitles(s, who, 6, icpRows); }); if (!objTouched) up((x) => { const o = OBJECTIVES.find((y) => y.key === BY_STAGE[st])!; x.objective = o.key; x.optimise = o.optimise[0]; }); }, [kind, acc, st, ind, icpKey, allIcps]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (crObj) up((x) => { x.ad.headline = noQ(crObj.headline); x.ad.intro = adIntro(crObj); x.ad.image = adPicture(crObj); }); }, [cr]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!isLive() || init || !allIcps) return; const c = [...new Set(campaignIcps(s, who, allIcps).flatMap((r) => r.fields.countries ?? []))].filter((x) => LOCATIONS.includes(x)).slice(0, 5); if (c.length) up((x) => { x.audience.locations = c; }); }, [icpKey, allIcps]);   // eslint-disable-line react-hooks/exhaustive-deps

  // Lands on: the default page for who it's for (a 1:1 → their company page, a group → its industry's version),
  // picked again while you haven't chosen one yourself. The tracked link carries this campaign's id, made up front.
  const site = useSite();
  const [cid] = useState(() => editId ?? `ca-${Math.random().toString(36).slice(2, 10)}`);
  const [landTouched, setLandTouched] = useState(!!init && !!String(init.li.ad.url ?? ""));
  const [landing, setLanding] = useState(false);
  const landName = editing?.name ?? (kind === "one" ? `${a?.name ?? ""} · 1:1` : kind === "few" ? `${STAGE_LABEL[st]} · ${ind}` : t("{value1} · all industries", { value1: tx(STAGE_LABEL[st]) }));
  useEffect(() => {
    if (landTouched) return; let on = true;
    fetch("/api/abm/lp/landing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ default: { name: landName, id: cid, accountId: kind === "one" ? acc : null, industry: ind || null } }) })
      .then((r) => (r.ok ? r.json() : null)).then((d) => { if (on) up((x) => { x.ad.url = d?.url || (!isLive() && site.domain ? `https://${site.domain}/` : ""); /* demo with no pages yet: the site itself */ }); }).catch(() => {});
    return () => { on = false; };
  }, [kind, acc, ind, st]);   // eslint-disable-line react-hooks/exhaustive-deps
  const pickLanding = async (target: LandTarget) => {
    setLandTouched(true);
    if (!target || "url" in target) { up((x) => { x.ad.url = target ? target.url : ""; }); return; }
    setLanding(true);
    try {
      const r = await fetch("/api/abm/lp/landing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ link: { target, name: landName, id: cid, accountId: kind === "one" ? acc : null } }) });
      const j = await r.json().catch(() => ({})); if (r.ok && j.url) up((x) => { x.ad.url = j.url; });
    } finally { setLanding(false); }
  };

  const o = OBJECTIVES.find((x) => x.key === li.objective)!;
  const liOn = !isLive() || s.setup.connected.linkedin;
  const left = s.plan.goal.budget - s.campaigns.reduce((n, c) => n + c.spend, 0);
  const n = days(li.budget.start, li.budget.end);
  const okWho = (kind === "one" ? !!a : reach >= MIN_AUDIENCE) && (kind !== "few" || !!fewG);
  const okAd = (!!crObj || cr === MAKE) && li.budget.daily >= MIN_DAILY && !!li.budget.start && li.budget.start >= day(0) && (!li.budget.end || li.budget.end > li.budget.start) && !!String(li.ad.url ?? "");
  const whyNotWho = kind === "one" && !a ? t("Pick a company") : kind === "few" && !fewG ? t("Pick a group") : kind !== "one" && reach < MIN_AUDIENCE
    ? (kind === "few" ? t("About {reach} people · LinkedIn needs {MIN_AUDIENCE}: pick a bigger group, or “A stage”", { reach, MIN_AUDIENCE }) : t("About {reach} people · LinkedIn needs {MIN_AUDIENCE}: pick another stage", { reach, MIN_AUDIENCE })) : "";
  const whyNotAd = !crObj && cr !== MAKE ? t("Pick an ad") : li.budget.daily < MIN_DAILY ? t("At least ${MIN_DAILY} a day", { MIN_DAILY }) : !li.budget.start || li.budget.start < day(0) ? t("Start today or later") : li.budget.end && li.budget.end <= li.budget.start ? t("End after the start") : !String(li.ad.url ?? "") ? t("Pick a landing page") : "";
  const name = editing?.name ?? (kind === "one" ? `${a?.name ?? ""} · 1:1` : kind === "few" ? `${STAGE_LABEL[st]} · ${ind}` : t("{value1} · all industries", { value1: tx(STAGE_LABEL[st]) }));

  // Review: what LinkedIn would still refuse (the political confirmation is the last line here).
  const draftC: Campaign = { id: editId ?? "new", name, stage: st, accountId: kind === "one" ? acc : undefined, lookalikes: looks.length ? looks : undefined, industry: ind || undefined, creativeId: cr === MAKE ? undefined : cr, daily: li.budget.daily, status: "ready", impressions: 0, clicks: 0, spend: 0, li };
  const blocking = liChecks(s, draftC, li).filter((k) => !k.ok && !/LinkedIn Ads connected|political/i.test(k.text) && !(cr === MAKE && /^Ad:/.test(k.text)));
  const later = isLive() ? notYet(li) : [];
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");

  const save = async () => {
    setBusy(true); setErr("");
    try {
      const creativeId = cr === MAKE && a ? flow.makeAdFor(a.id) : cr;
      const body = { name, stage: st, accountId: kind === "one" ? acc : undefined, lookalikes: looks.length ? looks : undefined, industry: ind || undefined, creativeId, daily: li.budget.daily, li };
      let id = editId ?? "";
      if (editing) flow.updateCampaign(editing.id, body); else id = flow.createCampaign(body, cid);
      // Saves as a draft on LinkedIn (a draft never starts or spends). Its state and any error show on the campaign page.
      if (isLive() && liOn && !later.length) {
        await flow.saveNow();
        await fetch(`/api/abm/flow/campaigns/${encodeURIComponent(id)}/linkedin`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "draft" }) }).catch(() => null);
        await flow.reload();
      }
      done(id);
    } catch (e) { setErr(e instanceof Error ? e.message : t("Something went wrong")); } finally { setBusy(false); }
  };

  const typeCard = ([k, ic, label, tier, line]: (typeof TYPES)[number]) => (
    <button key={k} type="button" role="radio" aria-checked={kind === k} className={`nctype${kind === k ? " on" : ""}`} onClick={() => setKind(k)}>
      <span className="nctype-top"><span className="nctype-ic"><Icon name={ic} size={16} /></span>{k === "stage" && <span className="tag good">{t("Most used")}</span>}<i className="ncradio" /></span>
      <b>{tx(label)} <span className="dim" style={{ fontWeight: 400 }}>{tier}</span></b><small>{tx(line)}</small>
    </button>);

  const footLine = step === 0
    ? (okWho ? <span className="ncok"><Icon name="check2" size={14} /> {t("Reaches about {value} people", { value: reach.toLocaleString() })}</span> : <span className="warnt small">{whyNotWho}</span>)
    : step === 1 ? (whyNotAd ? <span className="warnt small">{whyNotAd}</span> : <span className="small dim"><i className="ncdot" style={{ background: STAGE_TINT[st] }} />{t("{value} · about {value2} people", { value: kind === "one" ? `${a?.name ?? ""}${looks.length ? t(" + {length} similar", { length: looks.length }) : ""}` : kind === "few" ? `${ind} · ${STAGE_LABEL[st]}` : t("{length} {value2} accounts", { length: accs.length, value2: STAGE_LABEL[st] }), value2: reach.toLocaleString() })}</span>)
    : blocking.length ? <span className="warnt small">{blocking[0]!.text.replace(/^Ad: /, "Ad: ")}</span>
    : !li.notPolitical ? <span className="warnt small">{t("Tick “Not political advertising” to create it · LinkedIn asks every advertiser")}</span>
    : <span className="small dim"><Icon name="lock" size={13} /> {liOn ? t("Saves as a draft in LinkedIn. Nothing spends until you start it.") : t("Saves as a draft. It goes to LinkedIn once you connect it; nothing spends until you start it.")}</span>;

  return (
    <Modal wide onClose={close}>
      <div className="abmnc">
        <div className="abmnc-h">
          <div className="spread"><h2>{editing ? t("Edit {name}", { name: editing.name }) : t("New campaign")}</h2>
            <span className="row" style={{ gap: 12 }}>{liOn ? <span className="small dim">{t("LinkedIn Ads{value}", { value: isLive() ? "" : t(" · Fernway ad account") })}</span> : <span className="small warnt">{t("LinkedIn Ads isn’t connected ·")} <Link href="/abm/connections">{t("Connect it")}</Link></span>}
              <button type="button" className="iconbtn" aria-label={t("Close")} onClick={close}><Icon name="x" size={16} /></button></span></div>
          <ol className="ncsteps">{STEPS.map((itemText, i) => <li key={itemText} className={i === step ? "on" : i < step ? "done" : ""}><button type="button" disabled={i > step && !(i === 1 ? okWho : okWho && okAd)} onClick={() => setStep(i)}><i>{i < step ? <Icon name="check2" size={11} /> : i + 1}</i>{tx(itemText)}</button></li>)}</ol>
        </div>

        <div className="abmnc-b">
          {step === 0 && <div className="col" style={{ gap: 20 }}>
            <section><h3 className="nclab">{t("Who it’s for")}</h3><div className="nctypes" role="radiogroup" aria-label={t("Who it’s for")}>{TYPES.map(typeCard)}</div></section>
            {kind === "one" && <section>
              <h3 className="nclab">{t("Company")}</h3>
              <select className="input" style={{ maxWidth: 380 }} value={acc} onChange={(e) => setAcc(e.target.value)} aria-label={t("Company")}>{free.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select>
              {a && <div className="small dim" style={{ marginTop: 6 }}><i className="ncdot" style={{ background: STAGE_TINT[a.stage] }} />{t("{value} · {value2} people on LinkedIn", { value: tx(STAGE_LABEL[a.stage]), value2: members(a.employees) })}</div>}
              {a && (cands.length > 0 || extra.length > 0) && <div className="nclooks">
                <div className="spread"><span className="small">{looks.length ? tn(looks.length, "Too small for LinkedIn alone, so we added {count} similar company", "Too small for LinkedIn alone, so we added {count} similar companies") : t("Too small for LinkedIn alone: add similar companies")}</span><button type="button" className="linkbtn small" onClick={() => setLookOpen(!lookOpen)}>{lookOpen ? t("Done") : t("Change")}</button></div>
                {!lookOpen ? <div className="row" style={{ gap: 6, flexWrap: "wrap", marginTop: 8 }}>{looks.map((l) => <span key={l.domain} className="ncchip">{l.name} <span className="dim">{t("adds {value} people", { value: members(l.employees) })}</span></span>)}</div>
                  : <div className="ncltable">
                    <div className="ncltr head"><span /><span>{t("Company")}</span><span>{t("Adds")}</span></div>
                    {[...cands, ...extra].map((l) => <label key={l.domain} className="ncltr"><input type="checkbox" checked={picked.includes(l.domain)} onChange={(e) => setPicked((p) => (e.target.checked ? [...p, l.domain] : p.filter((x) => x !== l.domain)))} /><span title={t("{industry} · {employees} employees{value3}", { industry: l.industry, employees: l.employees, value3: l.fit ? t(" · fit {fit}", { fit: l.fit }) : " · added by you" })}>{l.name}</span><span>{tn(members(l.employees), "{count} person", "{count} people")}</span></label>)}
                    <form className="row" style={{ gap: 6, padding: "8px 0 2px" }} onSubmit={(e) => { e.preventDefault(); const v = add.trim(); if (!v) return; const dm = v.toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, ""); const nm = dm.split(".")[0]!; setExtra((x) => [...x, { name: nm.charAt(0).toUpperCase() + nm.slice(1), domain: dm, industry: a.industry, employees: a.employees, fit: 0 }]); setPicked((p) => [...p, dm]); setAdd(""); }}>
                      <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" className="input" style={{ height: 32, maxWidth: 280 }} placeholder={t("Add a company: website")} value={add} onChange={(e) => setAdd(e.target.value)} aria-label={t("Add a company")} /><button className="btn small" disabled={!add.trim()}>{t("Add company")}</button></form>
                  </div>}
              </div>}
            </section>}
            {kind === "few" && <section>
              <h3 className="nclab">{t("Group")}</h3>
              <select className="input" style={{ maxWidth: 460 }} value={few} onChange={(e) => setFew(e.target.value)} aria-label={t("Group")}>
                {groups.map((x) => <option key={`${x.stage}|${x.ind}`} value={`${x.stage}|${x.ind}`} disabled={x.reach < MIN_AUDIENCE}>{tn(x.n, "{ind} · {value} · {count} account · {value3}", "{ind} · {value} · {count} accounts · {value3}", { ind: x.ind, value: tx(STAGE_LABEL[x.stage]), value3: x.reach < MIN_AUDIENCE ? t("too small") : t("about {reach} people", { reach: x.reach }) })}</option>)}</select>
              {fewG && <div className="small dim" style={{ marginTop: 6 }}>{accs.map((x) => x.name).slice(0, 6).join(", ")}{accs.length > 6 ? ` +${accs.length - 6}` : ""}</div>}
              {!groups.some((x) => x.reach >= MIN_AUDIENCE) && <div className="nclooks spread"><span className="small">{t("No industry group is big enough for LinkedIn yet ({MIN_AUDIENCE} people). Add accounts to one, or use a stage.", { MIN_AUDIENCE })}</span><button type="button" className="btn small" onClick={() => setKind("stage")}>{t("Use a stage")}</button></div>}
            </section>}
            {kind === "stage" && <section>
              <h3 className="nclab">{t("Stage")}</h3>
              <select className="input" style={{ maxWidth: 380 }} value={stage} onChange={(e) => setStage(e.target.value as Stage)} aria-label={t("Stage")}>{stagesOpen.map((x) => { const k = s.accounts.filter((y) => y.stage === x).length; return <option key={x} value={x}>{t("{value} · {k} account{value2}", { value: tx(STAGE_LABEL[x]), k: k, value2: k === 1 ? "" : "s" })}</option>; })}</select>
              <div className="small dim" style={{ marginTop: 6 }}>{accs.length ? t("{value1}{value2} · new ones join when they reach {value3}", { value1: accs.map((x) => x.name).slice(0, 6).join(", "), value2: accs.length > 6 ? ` +${accs.length - 6}` : "", value3: tx(STAGE_LABEL[st]) }) : t("No accounts here yet · they join when they reach it")}</div>
            </section>}
            <section>
              <div className="spread"><h3 className="nclab">{t("Who sees it")}</h3><button type="button" className="linkbtn small" onClick={() => setTitlesOpen(!titlesOpen)}>{titlesOpen ? t("Done") : t("Edit titles")}</button></div>
              {titlesOpen ? <MultiPick label={t("Job titles")} value={li.audience.titles} onChange={(v) => { setTitlesTouched(true); up((x) => { x.audience.titles = v; }); }} options={[...new Set([...groupTitles(s, who, 20, icpRows), msg("Head of Operations"), msg("Chief Financial Officer"), msg("General Counsel"), msg("IT Director"), msg("Procurement Manager")])]} allowCustom placeholder={t("Search titles")} max={100} />
                : <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>{li.audience.titles.length ? li.audience.titles.map((itemText) => <span key={itemText} className="ncchip">{itemText}</span>) : <span className="small dim">{t("People in {value} · add titles to narrow it", { value: li.audience.functions.join(", ") })}</span>}</div>}
            </section>
          </div>}

          {step === 1 && <div className="ncad">
            <div className="col" style={{ gap: 18, minWidth: 0 }}>
              <section><h3 className="nclab">{t("Ad")}</h3>
                {crs.length === 0 && cr !== MAKE && <div className="small"><span className="warnt">{t("No approved ads yet.")}</span> <Link href="/abm/creatives?write=1" onClick={close}>{t("Write an ad")}</Link></div>}
                <div className="col" style={{ gap: 8 }} role="radiogroup" aria-label={t("Ad")}>
                  {crs.slice(0, 4).map((c) => <button key={c.id} type="button" role="radio" aria-checked={cr === c.id} className={`ncadopt${cr === c.id ? " on" : ""}`} onClick={() => { setCrTouched(true); setCr(c.id); }}>
                    <AdThumb cr={c} /><span className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><b>{noQ(c.headline)}</b><small>{c.accountId ? t("Made for {value1}", { value1: a?.name ?? "this company" }) : t("Made for {value1}", { value1: tx(STAGE_LABEL[c.stage]) })}{c.status === "waiting" ? t(" · waiting for your yes") : c.id === pickFor() ? t(" · picked for you") : ""}</small></span><i className="ncradio" /></button>)}
                  {kind === "one" && a && !crs.some((c) => c.accountId === a.id) && <button type="button" role="radio" aria-checked={cr === MAKE} className={`ncadopt make${cr === MAKE ? " on" : ""}`} onClick={() => { setCrTouched(true); setCr(MAKE); }}>
                    <span className="ncthumb plus"><Icon name="plus" size={16} /></span><span className="col" style={{ gap: 1, flex: 1 }}><b>{t("Make an ad just for {name}", { name: a.name })}</b><small>{t("Creatives drafts it, you approve")}</small></span><i className="ncradio" /></button>}
                </div>
              </section>
              <div className="ncrow3">
                <label className="col" style={{ gap: 6 }}><span className="nclab">{t("Daily budget")}</span><span className="fxgroup"><span>$</span><input type="number" inputMode="decimal" min={MIN_DAILY} step={5} value={li.budget.daily} onChange={(e) => { const v = Math.max(0, Number(e.target.value) || 0); up((x) => { x.budget.daily = v; }); }} aria-label={t("Daily budget")} /><span className="ncsuf">{t("a day")}</span></span>
                  <small className="dim" title={s.plan.goal.budget ? t("${value1} left of this quarter’s ${value2}", { value1: left.toLocaleString(), value2: s.plan.goal.budget.toLocaleString() }) : undefined}>{t("${value} over {n} days", { value: (li.budget.daily * n).toLocaleString(), n })}</small></label>
                <div className="col" style={{ gap: 6 }}><span className="nclab">{t("Start")}</span><DateField label={t("Start date")} value={li.budget.start} min={day(0)} onChange={(v) => up((x) => { x.budget.start = v; if (x.budget.end && x.budget.end <= v) x.budget.end = new Date(new Date(v).getTime() + 30 * 864e5).toISOString().slice(0, 10); })} /></div>
                <div className="col" style={{ gap: 6 }}><span className="nclab">{t("End")}</span><DateField label={t("End date")} value={li.budget.end ?? ""} min={li.budget.start} onChange={(v) => up((x) => { x.budget.end = v; })} />
                  <small className="dim">{kind === "one" ? t("Or when it moves to Won") : t("Accounts leave when they move on")}</small></div>
              </div>
              <div className="col" style={{ gap: 6 }}><span className="nclab">{t("Landing page")}</span>
                <LandsOn value={String(li.ad.url ?? "")} accountId={kind === "one" ? acc : null} industry={ind || null} busy={landing} onPick={pickLanding} /></div>
              <details className="ncadv">
                <summary><Icon name="chevron" size={14} /><b>{t("Advanced")}</b><span className="small dim">{t("Goal, bidding, frequency, tracking, places · set for you")}</span></summary>
                <div className="ncadvgrid">
                  <label><span>{t("Goal")}</span><select className="input" value={li.objective} onChange={(e) => { setObjTouched(true); up((x) => { const k = OBJECTIVES.find((y) => y.key === e.target.value)!; x.objective = k.key; x.optimise = k.optimise[0]; if (!k.formats.includes(x.format)) x.format = k.formats[0]!; }); }} aria-label={t("Goal")}>{OBJECTIVES.map((x) => <option key={x.key} value={x.key}>{tx(x.label)}</option>)}</select><small>{li.objective === BY_STAGE[st] ? t("Set from the stage · {value1}", { value1: o.hint.split(";")[0] }) : o.hint.split(";")[0]}</small></label>
                  <label><span>{t("Optimize for")}</span><select className="input" value={li.optimise ?? o.optimise[0]} onChange={(e) => up((x) => { x.optimise = e.target.value; })} aria-label={t("Optimize for")}>{o.optimise.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select></label>
                  <label><span>{t("Bidding")}</span><span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><select className="input" value={li.bid.kind} onChange={(e) => up((x) => { x.bid.kind = e.target.value as "max" | "cap" | "manual"; })} aria-label={t("Bidding")}><option value="max">{t("Most results for the budget")}</option><option value="cap">{t("Cost cap")}</option><option value="manual">{t("Manual bid")}</option></select>
                    {li.bid.kind !== "max" && <span className="fxgroup"><span>$</span><input type="number" min={0.5} step={0.5} value={li.bid.amount ?? ""} onChange={(e) => up((x) => { x.bid.amount = Math.max(0, Number(e.target.value) || 0); })} aria-label={t("Bid amount")} /></span>}</span></label>
                  {li.objective === "awareness" && <label><span>{t("Frequency")}</span><select className="input" value={li.freqCap ?? 3} onChange={(e) => up((x) => { x.freqCap = +e.target.value; })} aria-label={t("Frequency")}>{[1, 2, 3, 4, 5, 7, 10, 14].map((k) => <option key={k} value={k}>{t("{k} times a week per person", { k: k })}</option>)}</select></label>}
                  <label><span>{t("Tracking")}</span><select className="input" value={li.conversion || "None"} onChange={(e) => up((x) => { x.conversion = e.target.value === "None" ? "" : e.target.value; })} aria-label={t("Tracking")}>{CONVERSIONS.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select><small>{t("Counted by your website tag")}</small></label>
                  <label className="wide"><span>{t("Places")}</span><MultiPick label={t("Locations")} value={li.audience.locations} onChange={(v) => up((x) => { x.audience.locations = v; })} options={LOCATIONS} placeholder={t("Search countries or regions")} max={50} /></label>
                </div>
              </details>
            </div>
            <aside className="ncprev">
              <span className="nclab">{t("Preview")}</span>
              <div className="card ncfeed">
                <div className="row" style={{ gap: 10, padding: "12px 14px" }}>
                  {brand?.logoUrl ? <img src={brand.logoUrl} alt="" referrerPolicy="no-referrer" className="nclogo" /> : <span className="nclogo" style={{ background: brand?.colors?.[0] ?? "var(--acc)" }}>{(brand?.logoText || "Y")[0]!.toUpperCase()}</span>}
                  <span className="col"><b className="small">{brand?.logoText || t("Your company")}</b><span className="tiny dim">{t("Promoted")}</span></span></div>
                {cr === MAKE ? <div className="ncmake small dim">{t("Creatives drafts an ad that names {name}. You approve it before anything runs.", { name: a?.name })}</div> : <>
                  <div className="small" style={{ padding: "0 14px 12px", whiteSpace: "pre-line" }}>{String(li.ad.intro ?? "") || <span className="dim">{t("Your text shows here.")}</span>}</div>
                  {crObj?.img ? <img src={crObj.img} alt="" width={1200} height={627} style={{ width: "100%", height: "auto", display: "block" }} /> : <div className="ncpic" style={{ background: crObj?.tint ?? "var(--n150)" }}>{crObj ? noQ(crObj.headline) : ""}</div>}
                  <div className="spread" style={{ padding: "10px 14px", background: "var(--n25)", gap: 10 }}><b className="small" style={{ minWidth: 0 }}>{String(li.ad.headline ?? "")}</b><span className="btn small" style={{ pointerEvents: "none", flex: "none" }}>{String(li.ad.cta ?? msg("Learn more"))}</span></div></>}
              </div>
            </aside>
          </div>}

          {step === 2 && <div className="col" style={{ gap: 12 }}>
            <h3 className="ncrevt">{kind === "one" ? a?.name : kind === "few" ? ind : t("{stage} accounts", { stage: tx(STAGE_LABEL[st]) })} · {tx(STAGE_LABEL[st])}</h3>
            <CampaignSummary s={s} d={{ ...d0, cr: cr === MAKE ? "" : cr, li }} onEdit={setStep} />
            {cr === MAKE && <div className="small dim">{t("Ad: Creatives drafts one for {name}; the campaign waits for your yes on it.", { name: a?.name })}</div>}
            <label className={`ncpol box${li.notPolitical ? " ok" : ""}`}><input type="checkbox" checked={li.notPolitical} onChange={(e) => up((x) => { x.notPolitical = e.target.checked; })} /><span>{t("Not political advertising")} <span className="dim" title={POLITICAL_NOTICE}>{t("· LinkedIn asks every advertiser")}</span></span></label>
            {blocking.length > 0 && <div className="col" style={{ gap: 4 }}>{blocking.map((k) => <div key={k.text} className="fxtodo bad"><i>!</i><span>{k.text.replace(/^Ad: /, "Ad: ")}</span></div>)}</div>}
            {later.length > 0 && <div className="col" style={{ gap: 4 }}>{later.map((itemText) => <div key={itemText} className="fxtodo bad"><i>!</i><span>{tx(itemText)}</span></div>)}</div>}
            <Say assertive className="block">{err && <span className="fxtodo bad"><i>!</i><span>{tx(err)}</span></span>}</Say>
          </div>}
        </div>

        <div className="abmnc-f">
          <span className="grow" style={{ minWidth: 0 }}>{footLine}</span>
          {step === 0 ? <button type="button" className="btn" onClick={close}>{t("Cancel")}</button> : <button type="button" className="btn" onClick={() => setStep(step - 1)}>{t("Back")}</button>}
          {step === 0 && <button type="button" className="btn primary" disabled={!okWho} title={whyNotWho || undefined} onClick={() => setStep(1)}>{t("Next: Ad and budget")}</button>}
          {step === 1 && <button type="button" className="btn primary" disabled={!okAd} title={whyNotAd || undefined} onClick={() => setStep(2)}>{t("Next: Review")}</button>}
          {step === 2 && <button type="button" className="btn primary" disabled={busy || !okWho || !okAd || !li.notPolitical || blocking.length > 0} title={!li.notPolitical ? t("Tick “Not political advertising” first") : blocking[0]?.text}
            onClick={save}>{busy ? t("Saving…") : editing ? t("Save changes") : t("Create campaign")}</button>}
        </div>
      </div>
    </Modal>
  );
}
