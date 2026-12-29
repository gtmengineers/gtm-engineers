"use client";
import { fitPicture } from "@/lib/fit-picture";
import { t, tn, tx, msg } from "@/lib/i18n";
// A campaign's LinkedIn details: everything Campaign Manager asks for, from lib/li-spec — objective,
// ad format (all of LinkedIn's, thought leader included), the format's fields with LinkedIn's limits, lead form, audience,
// budget and schedule, bidding, tracking and the political-ads confirmation — and the "Ready to go live" checklist.
import Link from "next/link";
import { useEffect, useState, type ReactNode } from "react";
import { Field } from "@/components/panels";
import { Section, Status } from "@/components/ui";
import { STAGE_LABEL, members, type AbmFlow, type Campaign, type Creative } from "@/lib/abm-flow";
import { fmtDate } from "@/lib/dates";
const ymd = (s: string) => fmtDate(s, { utc: true });
import { flow } from "@/lib/abm-flow-store";
import { isLive } from "@/lib/mode";
import { accountIcpIds, planIcpsOf, type IcpRow } from "./who-fits";
import {
  FORMATS, FUNCTIONS, LEAD_QUESTIONS, MIN_AUDIENCE, MIN_DAILY, OBJECTIVES, POLITICAL_NOTICE, SENIORITY, filled,
  type Fld, type LiFile, type LiSetup,
} from "@/lib/li-spec";

const tomorrow = () => new Date(Date.now() + 864e5).toISOString().slice(0, 10);

/** What a new campaign starts with: its creative's words, the buying group's titles, the stage's page, tomorrow. */
export function liDefaults(s: AbmFlow, c: Campaign): LiSetup {
  const cr = s.creatives.find((x) => x.id === c.creativeId);
  const a = c.accountId ? s.accounts.find((x) => x.id === c.accountId) : undefined;
  return {
    objective: "visits", optimise: msg("Landing page clicks"), format: "image",
    ad: { headline: cr?.headline.replace(/[“”]/g, "") ?? "", intro: adIntro(cr), cta: msg("Learn more"), url: "", ...(cr ? { image: adPicture(cr) } : {}) },
    audience: { titles: a ? [...new Set(a.people.map((p) => p.title).filter((itemText) => itemText && !GONE.test(itemText)))] : groupTitles(s, c), functions: [msg("Operations"), msg("Finance"), msg("Legal")], seniority: ["CXO", "VP", msg("Director")], locations: [], language: msg("English"), expansion: false, network: false },
    budget: { kind: "daily", daily: Math.max(MIN_DAILY, c.daily), start: tomorrow() }, bid: { kind: "max" }, notPolitical: false,
  };
}

/** The ad's intro text: its real copy, never the creative's label. */
export const adIntro = (cr?: Creative) => cr?.intro ?? cr?.headline.replace(/[“”]/g, "") ?? "";
/** The ad's picture: the creative's own, so nobody uploads it again. A creative without a file is its rendered card. */
export const adPicture = (cr: Creative): LiFile => (cr.img ? { name: `${cr.name} picture`, size: 0, preview: cr.img } : { name: `${cr.name} picture`, size: 0 });
/** Who sees it: the buying group's titles at these accounts, most common first. */
const accountsIn = (s: AbmFlow, c: Pick<Campaign, "accountId" | "stage" | "industry">) =>
  c.accountId ? s.accounts.filter((a) => a.id === c.accountId) : s.accounts.filter((a) => a.stage === c.stage && (!c.industry || a.industry === c.industry));
/** The ICPs of a campaign's accounts: each account's own, else the plan's first; the plan's with no accounts. */
export function campaignIcps(s: AbmFlow, c: Pick<Campaign, "accountId" | "stage" | "industry">, all: IcpRow[]): IcpRow[] {
  const plan = planIcpsOf(all, s.plan.icps); const accs = accountsIn(s, c);
  if (!accs.length) return plan;
  return [...new Set(accs.flatMap((a) => accountIcpIds(a, plan)))].map((id) => all.find((r) => r.id === id)).filter((r): r is IcpRow => !!r);
}
/** Who sees the ads: the "Job titles to reach" of the accounts' ICPs first (taken in turn, so two ICPs both show), then
 *  titles of the people found, never someone who left. */
export function groupTitles(s: AbmFlow, c: Pick<Campaign, "accountId" | "stage" | "industry">, max = 6, icps: IcpRow[] = []): string[] {
  const accs = accountsIn(s, c);
  const n = new Map<string, number>(); for (const a of accs) for (const p of a.people) if (p.title && !GONE.test(p.title)) n.set(p.title, (n.get(p.title) ?? 0) + 1);
  const lists = campaignIcps(s, c, icps).map((r) => (r.fields.titles ?? []).filter((itemText) => itemText.trim() && !GONE.test(itemText)));
  const icp: string[] = []; for (let k = 0; k < Math.max(0, ...lists.map((l) => l.length)); k++) for (const l of lists) if (l[k]) icp.push(l[k]!);
  return [...new Set([...icp, ...[...n.entries()].sort((x, y) => y[1] - x[1]).map(([itemText]) => itemText)])].slice(0, max);
}
const GONE = /\b(retired|former|ex-|previously|formerly)\b/i;

/** Accounts the campaign targets: its account (and look-alikes), its industry group, or its stage. */
export function targets(s: AbmFlow, c: Campaign) {
  if (c.accountId) { const a = s.accounts.find((x) => x.id === c.accountId); return { names: a ? [a.name, ...(c.lookalikes ?? []).map((l) => l.name)] : [], reach: (a ? members(a.employees) : 0) + (c.lookalikes ?? []).reduce((n, l) => n + members(l.employees), 0) }; }
  const accs = s.accounts.filter((a) => a.stage === c.stage && (!c.industry || a.industry === c.industry));
  return { names: accs.map((a) => a.name), reach: accs.reduce((n, a) => n + members(a.employees), 0) };
}

export type Check = { ok: boolean; text: string; fix?: string };
export function liChecks(s: AbmFlow, c: Campaign, li: LiSetup): Check[] {
  const o = OBJECTIVES.find((x) => x.key === li.objective)!; const f = FORMATS[li.format];
  const tooLong = f.fields.filter((x) => x.max && String(li.ad[x.key] ?? "").length > x.max).map((x) => x.label);
  const missing = f.fields.filter((x) => x.need && !filled(x, li.ad[x.key]) && !tooLong.includes(x.label)).map((x) => x.label);
  const itemText = targets(s, c);
  const needsForm = li.objective === "leads" || (li.format === "document" && li.ad.gate === "Ask for details first (lead form)");
  const out: Check[] = [
    { ok: !isLive() || s.setup.connected.linkedin, text: msg("LinkedIn Ads connected, with an ad account you let us run campaigns on"), fix: t("Setup › Connect LinkedIn Ads") },
    { ok: o.formats.includes(li.format), text: t("{label} works with {labelValue}", { label: tx(f.label), labelValue: o.label }), fix: t("Pick a format this objective allows") },
    { ok: !missing.length && !tooLong.length, text: [missing.length ? t("add {value1}", { value1: missing.join(", ").toLowerCase() }) : "", tooLong.length ? t("{fields} too long", { fields: tooLong.map((label) => tx(label)).join(", ").toLowerCase() }) : ""].filter(Boolean).join("; ").replace(/^/, "Ad: ") .replace(/^Ad: $/, t("Ad: {format} complete", { format: tx(f.label).toLowerCase() })) },
    ...(needsForm ? [{ ok: !!li.form?.name && (li.form?.questions.includes("Email") ?? false) && /^https:\/\//.test(li.form?.privacy ?? ""), text: t("Lead form: a name, an email question and your privacy policy link") }] : []),
    { ok: itemText.names.length > 0, text: itemText.names.length ? tn(itemText.names.length, "{count} company targeted", "{count} companies targeted") : msg("No companies in this campaign yet") },
    { ok: itemText.reach >= MIN_AUDIENCE, text: t("About {value1} members · LinkedIn needs {MIN_AUDIENCE}+", { value1: itemText.reach.toLocaleString("en-US"), MIN_AUDIENCE }), fix: c.accountId ? t("Add companies like it") : undefined },
    { ok: li.audience.locations.length > 0, text: li.audience.locations.length ? t("Location: {value1}", { value1: li.audience.locations.join(", ") }) : t("Add at least one location (LinkedIn requires it)") },
    { ok: li.budget.kind === "daily" ? li.budget.daily >= MIN_DAILY : (li.budget.total ?? 0) >= MIN_DAILY, text: li.budget.kind === "daily" ? t("${daily} a day · LinkedIn’s minimum is ${MIN_DAILY}", { daily: li.budget.daily, MIN_DAILY }) : t("${value1} in total", { value1: li.budget.total ?? 0 }) },
    { ok: !!li.budget.start && li.budget.start >= new Date().toISOString().slice(0, 10) && (!li.budget.end || li.budget.end > li.budget.start), text: li.budget.end ? t("Runs {value1} to {value2}", { value1: ymd(li.budget.start), value2: ymd(li.budget.end) }) : li.budget.start ? t("Starts {value1}, no end date", { value1: ymd(li.budget.start) }) : t("Pick a start date") },
    { ok: li.bid.kind === "max" || (li.bid.amount ?? 0) > 0, text: li.bid.kind === "max" ? t("Bidding: maximum delivery") : t("Bidding: {value1} {value2}", { value1: li.bid.kind === "cap" ? "cost cap" : "manual", value2: li.bid.amount ? `$${li.bid.amount}` : "· set the amount" }) },
    ...(li.objective === "conversions" ? [{ ok: s.setup.connected.tag && !!li.conversion, text: t("Conversion picked, counted by the website tag"), fix: t("Install the website tag") }] : []),
    { ok: li.notPolitical, text: msg("Not political advertising (LinkedIn asks every advertiser)") },
  ];
  return out;
}

export const Chips = ({ opts, value, on, multi }: { opts: string[]; value: string[]; on: (v: string[]) => void; multi?: boolean }) =>
  <span className="chips" style={{ flexWrap: "wrap" }}>{opts.map((o) => <button key={o} type="button" className={value.includes(o) ? "on" : ""}
    onClick={() => on(multi ? (value.includes(o) ? value.filter((x) => x !== o) : [...value, o]) : [o])}>{tx(o)}</button>)}</span>;
export const Tags = ({ value, on, placeholder }: { value: string[]; on: (v: string[]) => void; placeholder: string }) => (
  <span className="col" style={{ gap: 6 }}>
    {value.length > 0 && <span className="row" style={{ gap: 6, flexWrap: "wrap" }}>{value.map((itemText) => <button key={itemText} type="button" className="tag mute" title={t("Remove")} onClick={() => on(value.filter((x) => x !== itemText))}>{itemText} ×</button>)}</span>}
    <input className="input" aria-label={tx(placeholder)} style={{ maxWidth: 360 }} placeholder={tx(placeholder)} onKeyDown={(e) => { const v = e.currentTarget.value.trim(); if (e.key === "Enter" && v) { e.preventDefault(); if (!value.includes(v)) on([...value, v]); e.currentTarget.value = ""; } }} />
  </span>);
const Count = ({ v, max }: { v: string; max?: number }) => max ? <span className={`tiny ${v.length > max ? "warnt" : "dim"}`}>{v.length}/{max}</span> : null;

/** Pictures are kept as a small preview; videos and PDFs by name until they go to LinkedIn at launch. */
/** LinkedIn's file limits by kind: images 5 MB (1.91:1 or 1:1, at least 1200 px wide for 1.91:1), video 200 MB MP4, PDF 100 MB. */
const LIMIT_MB = (accept = "") => (accept.includes("video") ? 200 : accept.includes("pdf") ? 100 : 5);
async function pickFile(picked: File, accept?: string): Promise<{ v?: LiFile; err?: string; warn?: string }> {
  const max = LIMIT_MB(accept);
  let file = picked;
  try { if (max === 5) file = await fitPicture(picked, 4_800_000); } catch (e) { return { err: (e as Error).message }; }
  if (file.size > max * 1e6) return { err: t("Too big: {value1} MB (LinkedIn allows {max} MB)", { value1: (file.size / 1e6).toFixed(1), max }) };
  if (accept && !accept.split(",").some((itemText) => file.type === itemText.trim() || (itemText.trim().endsWith("/*") && file.type.startsWith(itemText.trim().slice(0, -1))))) return { err: t("That file type isn’t allowed here") };
  if (!file.type.startsWith("image/")) return { v: { name: file.name, size: file.size } };
  const img = await createImageBitmap(file); const r = img.width / img.height;
  const shape = Math.abs(r - 1.91) < 0.06 ? "wide" : Math.abs(r - 1) < 0.03 ? "square" : "";
  const warn = !shape ? t("Shape {width}×{height}: LinkedIn shows 1.91:1 (1200×627) or 1:1 (1080×1080) best; this one will be cropped", { width: img.width, height: img.height }) : shape === "wide" && img.width < 1200 ? t("Only {width} px wide: 1200 px or more looks sharp", { width: img.width }) : "";
  const w = Math.min(600, img.width), h = Math.round((img.height / img.width) * w);
  const cv = document.createElement("canvas"); cv.width = w; cv.height = h; cv.getContext("2d")!.drawImage(img, 0, 0, w, h);
  // Live: the original goes to storage so LinkedIn gets the full-size file; the screen shows it from there.
  if (isLive() && /^image\/(png|jpeg|webp)$/.test(file.type)) {
    const r = await fetch("/api/abm/flow/upload", { method: "POST", headers: { "content-type": file.type }, body: file }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    if (!r?.ok || !j.url) return { err: j.error ?? t("Couldn’t upload the picture · try again") };
    return { v: { name: file.name, size: file.size, preview: j.url }, warn };
  }
  return { v: { name: file.name, size: file.size, preview: cv.toDataURL("image/jpeg", 0.7) }, warn };
}
function FileIn({ f, v, on }: { f: Fld; v?: LiFile; on: (v?: LiFile) => void }) {
  const [msg, setMsg] = useState<{ err?: string; warn?: string }>({}); const id = `f-${f.key}`;
  return <span className="col" style={{ gap: 4 }}>
    <span className="row" style={{ gap: 8, flexWrap: "wrap" }}>
      {v?.preview && <img src={v.preview} alt="" style={{ height: 56, borderRadius: 6, boxShadow: "var(--ring)" }} />}
      {v ? <span className="small">{v.name}{v.size ? <span className="dim"> {t("· {value} MB", { value: (v.size / 1e6).toFixed(1) })}</span> : null} <label htmlFor={id} className="btn ghost small" style={{ cursor: "pointer" }}>{t("Replace")}</label> <button type="button" className="btn ghost small" onClick={() => { on(undefined); setMsg({}); }}>{t("Remove")}</button></span>
        : <label htmlFor={id} className="btn small" style={{ cursor: "pointer" }}>{t("Upload {value}", { value: f.label.toLowerCase() })}</label>}
      <input id={id} type="file" accept={f.accept} aria-label={tx(f.label)} style={{ display: "none" }} onChange={async (e) => { const x = e.target.files?.[0]; e.target.value = ""; if (!x) return; const r = await pickFile(x, f.accept); setMsg(r); if (r.v) on(r.v); }} />
    </span>
    {msg.err && <span className="tiny warnt">{tx(msg.err)}</span>}{!msg.err && msg.warn && <span className="tiny" style={{ color: "var(--wn)" }}>{tx(msg.warn)}</span>}
  </span>;
}

export function AdField({ f, v, on, bare }: { f: Fld; v: any; on: (v: any) => void; bare?: boolean }) {
  const label = `${f.label}${f.need ? "" : t(" · optional")}`;
  // bare: the control and its hint only, for a form grid that shows the label itself.
  const wrap = (children: ReactNode) => (bare ? <>{children}</> : <Field group label={label} hint={tx(f.hint ?? "")}>{children}</Field>);
  if (f.kind === "file") return wrap(<><span className="col" style={{ gap: 4 }}><FileIn f={f} v={v} on={on} />{f.hint && <span className="tiny dim">{tx(f.hint)}</span>}</span></>);
  if (f.kind === "select") return wrap(<><select className="input" aria-label={tx(f.label)} style={{ width: bare ? 240 : "auto", maxWidth: "100%" }} value={tx(v) ?? f.opts![0]} onChange={(e) => on(e.target.value)}>{f.opts!.map((o) => <option key={o} value={o}>{tx(o)}</option>)}</select></>);
  if (f.kind === "cards") {
    const cards: any[] = Array.isArray(v) ? v : [];
    return wrap(<><span className="col" style={{ gap: 8 }}>
      {cards.map((c, i) => <span key={i} className="card col" style={{ padding: 10, gap: 6 }}>
        <span className="spread"><b className="small">{t("Card {value}", { value: i + 1 })}</b><button type="button" className="btn ghost small" onClick={() => on(cards.filter((_, j) => j !== i))}>{t("Remove")}</button></span>
        <FileIn f={{ ...f, accept: "image/png,image/jpeg" }} v={c.image} on={(x) => on(cards.map((y, j) => (j === i ? { ...y, image: x } : y)))} />
        <input className="input" aria-label={t("Card {value1} headline", { value1: i + 1 })} placeholder={t("Headline (45)")} maxLength={45} value={c.headline ?? ""} onChange={(e) => on(cards.map((y, j) => (j === i ? { ...y, headline: e.target.value } : y)))} />
        <input className="input" type="url" inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Card {value1} page", { value1: i + 1 })} placeholder={t("https://… page for this card")} value={c.url ?? ""} onChange={(e) => on(cards.map((y, j) => (j === i ? { ...y, url: e.target.value } : y)))} />
      </span>)}
      {cards.length < (f.maxItems ?? 10) && <button type="button" className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => on([...cards, {}])}>{t("Add card")}</button>}
      <span className="tiny dim">{t("{hint} · {length} of {min}–{maxItems}", { hint: tx(f.hint ?? ""), length: cards.length, min: f.min, maxItems: f.maxItems })}</span></span></>);
  }
  if (f.kind === "replies") {
    const rs: any[] = Array.isArray(v) ? v : [];
    return wrap(<><span className="col" style={{ gap: 6 }}>
      {rs.map((r, i) => <span key={i} className="row" style={{ gap: 6 }}>
        <input className="input" aria-label={t("Reply button {value1}", { value1: i + 1 })} style={{ width: 200 }} placeholder={t("Button (25)")} maxLength={25} value={r.text ?? ""} onChange={(e) => on(rs.map((y, j) => (j === i ? { ...y, text: e.target.value } : y)))} />
        <input className="input" inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Reply button {value1} opens", { value1: i + 1 })} style={{ flex: 1 }} placeholder={t("Opens: https://… or the next message")} value={r.url ?? ""} onChange={(e) => on(rs.map((y, j) => (j === i ? { ...y, url: e.target.value } : y)))} />
        <button type="button" className="btn ghost small" onClick={() => on(rs.filter((_, j) => j !== i))}>{t("Remove")}</button></span>)}
      {rs.length < (f.maxItems ?? 5) && <button type="button" className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => on([...rs, { text: "" }])}>{t("Add reply button")}</button>}</span></>);
  }
  const s = String(v ?? "");
  return wrap(<><span className="col" style={{ gap: 4 }}>
    {f.kind === "long" ? <textarea className="input" aria-label={tx(f.label)} rows={3} value={s} onChange={(e) => on(e.target.value)} /> : <input className="input" aria-label={tx(f.label)} type={f.kind === "url" ? "url" : "text"} {...(f.kind === "url" ? { inputMode: "url" as const, spellCheck: false, autoCapitalize: "none", autoCorrect: "off" } : {})} placeholder={f.kind === "url" ? "https://" : undefined} value={s} onChange={(e) => on(e.target.value)} />}
    <span className="row tiny dim" style={{ gap: 8, justifyContent: "space-between" }}><span>{tx(f.hint ?? "") ?? ""}</span><Count v={s} max={f.max} /></span></span></>);
}

const Part = ({ n, title, children }: { n: number; title: ReactNode; children: ReactNode }) =>
  <div className="card col" style={{ gap: 14 }}><b>{n} · {title}</b>{children}</div>;

export function LinkedInSetup({ s, c }: { s: AbmFlow; c: Campaign }) {
  const li = c.li ?? liDefaults(s, c);
  const up = (fn: (x: LiSetup) => void) => { const x = structuredClone(li); fn(x); flow.setLi(c.id, x); };
  const o = OBJECTIVES.find((x) => x.key === li.objective)!; const f = FORMATS[li.format];
  const itemText = targets(s, c);
  const needsForm = li.objective === "leads" || (li.format === "document" && li.ad.gate === "Ask for details first (lead form)");
  const pages = s.pages.filter((p) => p.status === "live" && (!p.accountId || p.accountId === c.accountId));
  const site = useSite();
  let n = 0;
  return (
    <Section title={<>{t("LinkedIn details")} <span className="dim" style={{ fontWeight: 400 }}>{t("everything Campaign Manager asks for · saved as you go")}</span></>}>
      <div className="col" style={{ gap: 12 }}>
        <Part n={++n} title={t("Objective")}>
          <Field group label={t("What you want")}><span className="col" style={{ gap: 4 }}><Chips opts={OBJECTIVES.map((x) => x.label)} value={[o.label]} on={([v]) => up((x) => { const k = OBJECTIVES.find((y) => y.label === v)!; x.objective = k.key; x.optimise = k.optimise[0]; if (!k.formats.includes(x.format)) x.format = k.formats[0]!; })} /><span className="tiny dim">{tx(o.hint)}</span></span></Field>
          <Field group label={t("Optimize for")}><select className="input" aria-label={t("Optimize for")} style={{ width: "auto" }} value={li.optimise ?? o.optimise[0]} onChange={(e) => up((x) => { x.optimise = e.target.value; })}>{o.optimise.map((v) => <option key={v} value={v}>{tx(v)}</option>)}</select></Field>
        </Part>
        <Part n={++n} title={t("Ad format")}>
          <span className="chips" style={{ flexWrap: "wrap" }}>{o.formats.map((k) => <button key={k} type="button" className={li.format === k ? "on" : ""} title={FORMATS[k].hint} onClick={() => up((x) => { x.format = k; })}>{tx(FORMATS[k].label)}</button>)}</span>
          <span className="tiny dim">{tx(f.hint)}{o.formats.length < 11 ? t(" · {label} allows these {length}", { label: o.label, length: o.formats.length }) : ""}</span>
        </Part>
        <Part n={++n} title={t("The ad · {value1}", { value1: f.label.toLowerCase() })}>
          {f.fields.map((fl) => fl.key === "url" && pages.length ? (
            <Field group key={fl.key} label={fl.label} hint={tx(fl.hint ?? "")}><span className="col" style={{ gap: 4 }}>
              <input className="input" type="url" inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={fl.label} placeholder="https://" value={String(li.ad.url ?? "")} onChange={(e) => up((x) => { x.ad.url = e.target.value; })} />
              <span className="tiny dim">{t("Your personalized pages:")} {pages.map((p) => <button key={p.id} type="button" className="btn ghost small" title={t("The same address; the website tag shows each account its version")} onClick={() => up((x) => { x.ad.url = `https://${site.domain || "yoursite.com"}/`; })}>{p.name}</button>)} · {tx(fl.hint ?? "")}</span></span></Field>
          ) : <AdField key={fl.key} f={fl} v={li.ad[fl.key]} on={(v) => up((x) => { x.ad[fl.key] = v; })} />)}
          {li.format === "thought" && <span className="tiny dim">{t("Thought leader ads boost a post as it is: its words and picture can’t be changed here.")}</span>}
        </Part>
        {needsForm && <Part n={++n} title={t("Lead form")}>
          <Field group label={t("Form name")}><input className="input" aria-label={t("Form name")} value={li.form?.name ?? ""} onChange={(e) => up((x) => { x.form = { ...(x.form ?? { name: "", questions: [msg("First name"), msg("Last name"), msg("Email"), msg("Company name"), msg("Job title")], privacy: "", thanks: "" }), name: e.target.value }; })} /></Field>
          <Field group label={t("Questions")} hint={t("Filled in from their LinkedIn profile")}><Chips multi opts={LEAD_QUESTIONS} value={li.form?.questions ?? ["First name", "Last name", "Email", "Company name", "Job title"]} on={(v) => up((x) => { x.form = { ...(x.form ?? { name: "", questions: [], privacy: "", thanks: "" }), questions: v }; })} /></Field>
          <Field group label={t("Privacy policy")}><input className="input" type="url" inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Privacy policy")} placeholder="https://yoursite.com/privacy" value={li.form?.privacy ?? ""} onChange={(e) => up((x) => { x.form = { ...(x.form ?? { name: "", questions: [msg("Email")], privacy: "", thanks: "" }), privacy: e.target.value }; })} /></Field>
          <Field group label={t("Thank-you message")}><input className="input" aria-label={t("Thank-you message")} value={li.form?.thanks ?? ""} placeholder={t("Thanks, we’ll be in touch")} onChange={(e) => up((x) => { x.form = { ...(x.form ?? { name: "", questions: [msg("Email")], privacy: "", thanks: "" }), thanks: e.target.value }; })} /></Field>
        </Part>}
        <Part n={++n} title={t("Audience")}>
          <Field group label={t("Companies")}><span className="small">{itemText.names.slice(0, 8).join(", ")}{itemText.names.length > 8 ? t(" and {value1} more", { value1: itemText.names.length - 8 }) : ""}{!itemText.names.length && <span className="warnt">{t("none yet")}</span>} <span className="dim">{t("· {value} · sent to LinkedIn as company names (up to 200)", { value: c.accountId ? "1:1" : c.industry ? t("1:few · {industry}", { industry: c.industry }) : t("everyone in {value1}", { value1: STAGE_LABEL[c.stage] }) })}</span></span></Field>
          <Field group label={t("Job titles")}><Tags value={li.audience.titles} on={(v) => up((x) => { x.audience.titles = v; })} placeholder={t("Add a title, press Enter")} /></Field>
          <Field group label={t("Job functions")}><Chips multi opts={FUNCTIONS} value={li.audience.functions} on={(v) => up((x) => { x.audience.functions = v; })} /></Field>
          <Field group label={t("Seniority")}><Chips multi opts={SENIORITY} value={li.audience.seniority} on={(v) => up((x) => { x.audience.seniority = v; })} /></Field>
          <Field group label={t("Locations")}><Tags value={li.audience.locations} on={(v) => up((x) => { x.audience.locations = v; })} placeholder={t("Country, press Enter")} /></Field>
          <Field group label={t("Ad language")}><select className="input" aria-label={t("Ad language")} style={{ width: "auto" }} value={li.audience.language} onChange={(e) => up((x) => { x.audience.language = e.target.value; })}>{[msg("English"), msg("French"), msg("German"), msg("Spanish"), msg("Portuguese"), msg("Dutch"), msg("Italian"), msg("Japanese")].map((l) => <option key={l} value={l}>{tx(l)}</option>)}</select></Field>
          <Field group label={t("Reach more")}><span className="col" style={{ gap: 4 }}>
            <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={li.audience.expansion} onChange={(e) => up((x) => { x.audience.expansion = e.target.checked; })} />{t("Audience expansion")} <span className="dim">{t("· shows ads to people like your audience, outside your list (off for ABM)")}</span></label>
            {f.network && <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={li.audience.network} onChange={(e) => up((x) => { x.audience.network = e.target.checked; })} />{t("LinkedIn Audience Network")} <span className="dim">{t("· partner apps and sites (off for ABM)")}</span></label>}</span></Field>
          <span className={`small ${itemText.reach >= MIN_AUDIENCE ? "" : "warnt"}`}>{t("{value} About {value2} members · LinkedIn needs {MIN_AUDIENCE}+ · checked with LinkedIn again at launch", { value: itemText.reach >= MIN_AUDIENCE ? "✓" : "✕", value2: itemText.reach.toLocaleString("en-US"), MIN_AUDIENCE })}</span>
        </Part>
        <Part n={++n} title={t("Budget and schedule")}>
          <Field group label={t("Budget")}><span className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            <Chips opts={[msg("Daily"), msg("Total")]} value={[li.budget.kind === "daily" ? "Daily" : "Total"]} on={([v]) => up((x) => { x.budget.kind = v === "Daily" ? "daily" : "total"; })} />
            {li.budget.kind === "daily" ? <span className="row small" style={{ gap: 4 }}>$<input className="input" aria-label={t("Daily budget in dollars")} type="number" min={MIN_DAILY} style={{ width: 90 }} value={li.budget.daily} onChange={(e) => up((x) => { x.budget.daily = +e.target.value; })} /> {t("a day")}</span>
              : <span className="row small" style={{ gap: 4 }}>$<input className="input" aria-label={t("Total budget in dollars")} type="number" min={MIN_DAILY} style={{ width: 110 }} value={li.budget.total ?? ""} onChange={(e) => up((x) => { x.budget.total = +e.target.value; })} /> {t("in total")}</span>}</span></Field>
          <Field group label={t("Runs")}><span className="row small" style={{ gap: 6 }}><input className="input" aria-label={t("Start date")} type="date" style={{ width: "auto" }} value={li.budget.start} onChange={(e) => up((x) => { x.budget.start = e.target.value; })} /> {t("to")} <input className="input" aria-label={t("End date")} type="date" style={{ width: "auto" }} value={li.budget.end ?? ""} onChange={(e) => up((x) => { x.budget.end = e.target.value || undefined; })} /><span className="dim">{t("leave the end empty to run until it moves stage")}</span></span></Field>
          <Field group label={t("Bidding")}><span className="row" style={{ gap: 8, flexWrap: "wrap" }}>
            <Chips opts={[msg("Maximum delivery"), msg("Cost cap"), msg("Manual")]} value={[li.bid.kind === "max" ? "Maximum delivery" : li.bid.kind === "cap" ? "Cost cap" : "Manual"]} on={([v]) => up((x) => { x.bid.kind = v === "Cost cap" ? "cap" : v === "Manual" ? "manual" : "max"; })} />
            {li.bid.kind !== "max" && <span className="row small" style={{ gap: 4 }}>$<input className="input" aria-label={t("Bid in dollars")} type="number" min={0} step={0.5} style={{ width: 90 }} value={li.bid.amount ?? ""} onChange={(e) => up((x) => { x.bid.amount = +e.target.value; })} /> {t("per {value}", { value: li.objective === "awareness" ? t("1,000 views") : li.objective === "leads" ? "lead" : "click" })}</span>}</span></Field>
          {li.objective === "awareness" && <Field group label={t("How often")} hint={t("LinkedIn caps frequency only for Brand awareness with Reach")}><span className="row small" style={{ gap: 4 }}>{t("At most")} <input className="input" aria-label={t("Times a week per person")} type="number" min={1} max={30} style={{ width: 70 }} value={li.freqCap ?? s.limits?.adsPerWeek ?? 3} onChange={(e) => up((x) => { x.freqCap = +e.target.value; })} /> {t("times a week per person")}</span></Field>}
        </Part>
        <Part n={++n} title={t("Tracking")}>
          <Field group label={t("Website tag")}><span className="small">{s.setup.connected.tag ? <Status tone="good">{t("Installed")}</Status> : <><Status tone="warn">{t("Not installed")}</Status> <Link className="lnk" href="/connections/website">{t("Install the website tag")}</Link></>}</span></Field>
          <Field group label={t("Conversion{value1}", { value1: li.objective === "conversions" ? "" : " · optional" })}><input className="input" aria-label={t("Conversion name")} style={{ maxWidth: 360 }} placeholder={t("Name")} value={li.conversion ?? ""} onChange={(e) => up((x) => { x.conversion = e.target.value; })} /></Field>
        </Part>
        <Part n={++n} title={t("Confirm")}>
          <label className="row small" style={{ gap: 8, alignItems: "flex-start" }}><input type="checkbox" checked={li.notPolitical} onChange={(e) => up((x) => { x.notPolitical = e.target.checked; })} />{tx(POLITICAL_NOTICE)}</label>
        </Part>
      </div>
    </Section>
  );
}

/** Your site and whether the tag is seen, from the website tag (live); the demo's made-up company otherwise. */
let siteCache: { domain: string; installed: boolean } | null = null;
export function useSite(): { domain: string; installed: boolean } {
  const [v, setV] = useState(siteCache ?? { domain: isLive() ? "" : "fernway.io", installed: !isLive() });
  useEffect(() => {
    if (!isLive() || siteCache) return;
    fetch("/api/abm/tag").then((r) => (r.ok ? r.json() : null)).then((x) => { if (!x?.tag) return; siteCache = { domain: x.tag.domains?.[0] ?? "", installed: !!(x.tag.installedAt || x.tag.lastSeenAt) }; setV(siteCache); }).catch(() => {});
  }, []);
  return v;
}

export function GoLive({ s, c }: { s: AbmFlow; c: Campaign }) {
  const li = c.li ?? liDefaults(s, c); const cks = liChecks(s, c, li); const left = cks.filter((x) => !x.ok).length;
  return (
    <div className="card col" style={{ gap: 8 }}>
      <div className="spread"><b>{t("Ready to go live")} {left ? <span className="warnt" style={{ fontWeight: 400 }}>{t("· {left} to do", { left })}</span> : <span style={{ color: "var(--ok)", fontWeight: 400 }}>{t("· all set")}</span>}</b>
        {c.status === "live" ? <Status tone="good">{t("Live")}</Status> : <button className="btn primary" disabled={!!left} title={left ? t("Finish the list first") : undefined} onClick={() => flow.approveCampaign(c.id)}>{t("Go live")}</button>}</div>
      {cks.map((k) => <div key={k.text} className="row small" style={{ gap: 8 }}><span style={{ color: k.ok ? "var(--ok)" : "var(--bad, #c0392b)", width: 14 }}>{k.ok ? "✓" : "✕"}</span><span className={k.ok ? "" : ""}>{tx(k.text)}</span>{!k.ok && k.fix && <span className="dim">· {tx(k.fix)}</span>}</div>)}
    </div>
  );
}
