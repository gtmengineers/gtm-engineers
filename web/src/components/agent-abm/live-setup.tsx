"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// Set up ABM, in the new look. LinkedIn's set-up pattern (app/agent/linkedin/_ui/live.tsx LiveVoice): one panel, the steps down it as plain
// sections (the current one open, finished ones one line with Edit, later ones their title), ONE primary button in the
// title for the current step's next action. Same store, routes and rules as the old /abm/setup
// (components/abm-flow/setup.tsx, find-step.tsx, who-fits.tsx): the ICPs every agent reads (/api/outbound/icps), the goal,
// target accounts (ABM's suggestions, a priced ICP search into an Outbound table, or one of your tables), the list agreed
// with sales, then HubSpot / LinkedIn Ads / Slack / website visits and Start ABM. Mail and gifts stay out of the new
// version. Only for a signed-in company (live-resolve.tsx).
import { RiCheckLine } from "@remixicon/react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Logo, Status, runAction, useFrame, useView } from "@/components/agent-ui/kit";
import { ComboBox, ComboBoxItem } from "@/components/agent-ui/base/combobox/combobox";
import type { Key } from "react-aria-components";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { CopyButton, Group, LoadFailed, Primary, Row, Tabs, Warn } from "@/components/agent-frame/ui";
// The panel title LinkedIn, Newsletter and PR set-up use: its name isn't repeated under the panel's header.
import { PanelTitle, Toggle } from "@/app/agent/linkedin/_shared/panels";
import { VisitorTools } from "@/components/agent-frame/visitor-tools";
import { abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { FIT_SEARCH, FIT_SEARCH_USD, STAGES, STAGE_LABEL, fitWord, fitsSearched, hireSign, signalsForAll, type AbmFlow, type Stage } from "@/lib/abm-flow";
import { COUNTRIES, INDUSTRIES, TITLES } from "@/lib/outbound-filters";
import { NEVER, SIZES, bandsFor, fixIndustries, fromBrandKit, icpFilters, searchable, type Icp } from "@/components/outbound-setup";
import { useCompanyProfile, type CompanyProfile } from "@/components/agent-frame/suggest";
import { post } from "@/components/outbound-agent";
import { icpRows, usePlanIcps, type IcpRow } from "@/components/abm-flow/who-fits";
import { tableRows, type R } from "@/components/abm-flow/find-step";
import { isLive } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { cents, money } from "@/lib/money";
import { cx } from "@/components/agent-ui/utils/cx";
import { Loading, nf, plural } from "@/components/agent-outbound/live-bits";
import { tidyPrice } from "@/lib/job-price";

type N = 1 | 2 | 3 | 4 | 5;
const STEPS: Record<N, string> = { 1: msg("Your ICP"), 2: msg("Goal for the quarter"), 3: msg("Find target accounts"), 4: msg("Agree with sales"), 5: msg("Connect tools and start") };
export type Ctx = { company?: string; offerings?: string[]; buyers?: string; about?: string; pitch?: string; country?: string } | undefined;

// Calm pass: a picked pill is grey with a tick, never blue (blue is for the one action).
export const pill = (on: boolean) => `flex min-h-9 cursor-pointer items-center gap-1 rounded-full px-3 text-body-2-medium ${on ? "bg-background-secondary-hover text-text-primary ring-1 ring-border-button-default" : "bg-background-primary-default text-text-secondary ring-1 ring-border-button-default hover:bg-background-secondary-hover"}`;
export const sel = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
export const box = "h-10 min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
export const Hint = ({ children }: { children: ReactNode }) => <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>;
const grey = (textValue: ReactNode) => <span className="text-body-2-regular text-text-tertiary">{textValue}</span>;
const linkCls = "inline-flex min-h-11 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary lg:min-h-8";

/** Pick several (on/off pills). */
export function Pills({ label, options, value, onChange }: { label: string; options: string[]; value: string[]; onChange: (v: string[]) => void }) {
  return (
    <div role="group" aria-label={tx(label)} className="flex flex-wrap gap-1.5">
      {options.map((o) => { const on = value.includes(o); return <button key={o} type="button" aria-pressed={on} className={pill(on)} onClick={() => onChange(on ? value.filter((x) => x !== o) : [...value, o])}>{on && <RiCheckLine className="size-4" aria-hidden />}{tx(o)}</button>; })}
    </div>
  );
}
/** A labelled field, label above (LinkedIn's voice fields). */
export function Field({ label, hint, error, children }: { label: string; hint?: ReactNode; error?: ReactNode; children: ReactNode }) {
  return (
    <div role="group" aria-label={tx(label)} className="flex flex-col gap-1.5 px-1">
      <span className="text-body-2-medium text-text-secondary" title={typeof hint === "string" ? hint : undefined}>{tx(label)}</span>
      {children}
      {error ? <span role="alert" className="text-body-2-regular text-red-600">{typeof error === "string" ? tx(error) : error}</span> : hint ? grey(hint) : null}
    </div>
  );
}
/** Pick several from a list, searchable (BoardUI's ComboBox); the label is the Field's. */
export function Multi({ label, options, value, onChange, placeholder }: { label: string; options: string[]; value: string[]; onChange: (v: string[]) => void; placeholder: string }) {
  return <ComboBox aria-label={tx(label)} selectionMode="multiple" placeholder={placeholder} value={value} onChange={(v) => onChange((v as Key[]).map(String))}>{options.map((o) => <ComboBoxItem key={o} id={o} textValue={o}>{tx(o)}</ComboBoxItem>)}</ComboBox>;
}
/** Words typed one at a time (job titles, reps): removable chips plus a box; Enter adds. */
export function Words({ label, value, onChange, placeholder, options }: { label: string; value: string[]; onChange: (v: string[]) => void; placeholder: string; options?: string[] }) {
  const [textValue, setT] = useState(""); const id = `w-${label.replace(/\W/g, "")}`;
  const add = () => { const x = textValue.trim(); if (x && !value.includes(x)) onChange([...value, x]); setT(""); };
  return (
    <div className="flex flex-wrap gap-1.5">
      {value.map((p) => <button key={p} type="button" title={t("Remove")} onClick={() => onChange(value.filter((x) => x !== p))} className="flex min-h-9 cursor-pointer items-center gap-1 rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{p}<span className="text-text-tertiary">✕</span></button>)}
      <input aria-label={tx(label)} placeholder={placeholder} value={textValue} list={options ? id : undefined} onChange={(e) => setT(e.target.value)} onBlur={add} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(); } }}
        className="h-9 w-48 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500" />
      {options && <datalist id={id}>{options.filter((o) => !value.includes(o)).map((o) => <option key={o} value={o} />)}</datalist>}
    </div>
  );
}

/* ================================================================ the ICP */

export const validIcp = (v: Icp) => !!(v.titles?.length && v.countries?.length);   // industry optional: "Any"
export const nameFor = (v: Icp) => v.titles?.[0] ? `${v.titles[0]}${v.industries?.[0] ? `, ${v.industries[0].toLowerCase()}` : ""}` : msg("First ICP");
export const saveIcp = (row: { id?: string; name: string; fields: Icp }) => post("/api/outbound/icps", { action: "save", icp: row });

/** The first ICP from what's known: set-up's read of the site, then the company profile (what it sells, its first buyer's
 *  titles and size). Industries stay "Any". */
export function fromKnown(ctx: Ctx, p: CompanyProfile): Icp {
  const v = fromBrandKit(ctx);
  const b = p.buyers.find((x) => x.titles) ?? p.buyers[0];
  const titles = b?.titles ? b.titles.split(/[,;]/).map((x) => x.trim()).filter(Boolean) : [];
  const n = (b?.size ?? "").replace(/,/g, "").match(/\d+/g)?.map(Number) ?? [];
  const sized = n.length >= 2 ? SIZES.filter((x) => bandsFor(Math.min(n[0]!, n[1]!), Math.max(n[0]!, n[1]!)).includes(x[0])) : [];
  return {
    ...v,
    offer: v.offer || p.pitch,
    titles: v.titles?.length ? v.titles : titles,
    ...(sized.length && !ctx?.buyers ? { employees_min: sized[0]![1], employees_max: sized[sized.length - 1]![2] } : {}),
  };
}

/** The ICP's fields (the old IcpForm's): what you sell, job titles, industries, size bands, countries, never contact. */
function IcpFields({ v, set }: { v: Icp; set: (v: Icp) => void }) {
  const sizes = bandsFor(v.employees_min, v.employees_max);
  // Bands are picked like Find's; the range is from the smallest picked to the largest.
  const setSizes = (x: string[]) => { const on = SIZES.filter((y) => x.includes(y[0])); if (on.length) set({ ...v, employees_min: on[0]![1], employees_max: on[on.length - 1]![2] }); };
  return (
    <div className="flex flex-col gap-4">
      <Field label={t("What you sell")}><input className={box} aria-label={t("What you sell")} placeholder={t("What you sell, in a line")} value={v.offer ?? ""} onChange={(e) => set({ ...v, offer: e.target.value })} /></Field>
      <Field label={t("Job titles to reach")} hint={t("Similar titles are found too")}><Words label={t("Add a job title")} placeholder={t("Add a title")} value={v.titles ?? []} onChange={(x) => set({ ...v, titles: x })} options={TITLES} /></Field>
      <Field label={t("Industries")}><Multi label={t("Industries")} options={INDUSTRIES} value={v.industries ?? []} onChange={(x) => set({ ...v, industries: x })} placeholder={(v.industries ?? []).length ? t("Add an industry") : t("Any industry · search to narrow it")} /></Field>
      <Field label={t("Company size (employees)")} hint={t("Pick bands next to each other")}><Pills label={t("Company size")} options={SIZES.map((x) => x[0])} value={sizes} onChange={setSizes} /></Field>
      <Field label={t("Countries")}><Multi label={t("Countries")} options={COUNTRIES} value={v.countries ?? []} onChange={(x) => set({ ...v, countries: x })} placeholder={t("Search countries")} /></Field>
      <Field label={t("Never contact")}><Pills label={t("Never contact")} options={NEVER} value={v.never ?? []} onChange={(x) => set({ ...v, never: x })} /></Field>
    </div>
  );
}

/** One ICP: its rows, Edit in place (changes it for every agent). */
function IcpBlock({ row, onSaved }: { row: IcpRow; onSaved: () => Promise<void> }) {
  const [v, setV] = useState<Icp | null>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  if (v) return (
    <Group title={row.name} action={<span className="flex gap-1"><Primary label={t("Cancel")} variant="ghost" onClick={() => setV(null)} /><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save ICP")} variant="secondary" disabled={busy || !validIcp(v)} title={validIcp(v) ? undefined : t("Pick at least one job title and country")}
      onClick={async () => { setBusy(true); setErr(""); const { ok, j } = await saveIcp({ id: row.id, name: row.name, fields: { ...row.fields, ...v } }).catch(() => ({ ok: false, j: {} as any })); setBusy(false); if (!ok) { setErr(j?.error ?? t("Couldn't save · try again")); return; } setV(null); await onSaved(); }} /></span>}>
      <div className="py-3 pe-3"><IcpFields v={v} set={setV} />{err && <div className="px-1 pt-2"><Warn>{tx(err)}</Warn></div>}</div>
    </Group>
  );
  return (
    <Group title={row.name} action={<Primary label={t("Edit")} variant="ghost" onClick={() => setV({ ...row.fields, industries: fixIndustries(row.fields.industries) })} />}>
      {icpRows(row.fields).map(([k, x]) => <Row key={k} label={tx(k)}><span className="min-w-0 flex-1 text-end text-body-regular text-text-secondary">{x || grey(k === "Industries" ? t("Any industry") : t("Not set"))}</span></Row>)}
    </Group>
  );
}

/** "Add an ICP": a name and the fields, saved for every agent; it joins this plan (the plan covers all ICPs unless narrowed). */
function AddIcp({ ctx, onSaved }: { ctx: Ctx; onSaved: () => Promise<void> }) {
  const [v, setV] = useState<Icp | null>(null); const [name, setName] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const known = useCompanyProfile();
  if (!v) return <div className="px-1"><Primary label={t("Add an ICP")} variant="ghost" onClick={() => { setV(fromKnown(ctx, known)); setName(""); }} /></div>;
  return (
    <Group title={t("New ICP")} action={<span className="flex gap-1"><Primary label={t("Cancel")} variant="ghost" onClick={() => setV(null)} /><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save ICP")} variant="secondary" disabled={busy || !validIcp(v)} title={validIcp(v) ? undefined : t("Pick at least one job title and country")}
      onClick={async () => { setBusy(true); setErr(""); const { ok, j } = await saveIcp({ name: name.trim() || nameFor(v), fields: v }).catch(() => ({ ok: false, j: {} as any })); setBusy(false); if (!ok) { setErr(j?.error ?? t("Couldn't save · try again")); return; } setV(null); await onSaved(); }} /></span>}>
      <div className="flex flex-col gap-4 py-3 pe-3">
        <Field label={t("Name")}><input className={box} aria-label={t("ICP name")} placeholder={nameFor(v)} value={name} onChange={(e) => setName(e.target.value)} /></Field>
        <IcpFields v={v} set={setV} />
        {err && <div className="px-1"><Warn>{tx(err)}</Warn></div>}
      </div>
    </Group>
  );
}

/** The signals ticked at first: hiring for the buyer's roles and pricing visits for everyone, money raised for startups. */
export function signsFrom(ctx: Ctx, hire: string): string[] {
  const textValue = `${(ctx?.offerings ?? []).join(" ")} ${ctx?.buyers ?? ""} ${ctx?.about ?? ""}`.toLowerCase();
  return [hire, msg("Visited pricing"), ...(/startup|founder|funded|series|venture/.test(textValue) ? [msg("Raised money")] : [])];
}

export function IcpStep({ s, ctx, first, setFirst }: { s: AbmFlow; ctx: Ctx; first: Icp | null; setFirst: (v: Icp) => void }) {
  const { all, plan, reload } = usePlanIcps();
  const fields = (plan ?? []).map((r) => r.fields);
  const base = signalsForAll(fields); const options = [...base, ...s.setup.signs.filter((x) => !base.includes(x))];
  if (!all || !plan) return <Loading />;
  const ids = plan.map((r) => r.id);
  return (
    <div className="flex flex-col gap-4">
      {!all.length ? (first ? <IcpFields v={first} set={setFirst} /> : <Loading />) : <>
        {all.length > 1 && <Field label={t("ICPs in this plan")}><Pills label={t("ICPs in this plan")} options={all.map((r) => r.name)} value={plan.map((r) => r.name)}
          onChange={(names) => { const v = all.filter((r) => names.includes(r.name)).map((r) => r.id); if (v.length) flow.setPlanIcps(v.length === all.length ? [] : v); }} /></Field>}
        {plan.map((r) => <IcpBlock key={r.id} row={r} onSaved={reload} />)}
        <AddIcp ctx={ctx} onSaved={reload} />
        {ids.length > 0 && <Hint>{t("Every agent uses these{value}", { value: s.plan.icps?.length ? "" : t(" · new ICPs join this plan") })}</Hint>}
      </>}
      <Field label={t("Buying signals")} hint={t("Accounts showing these move up; research looks for them")}><Pills label={t("Buying signals")} options={options} value={s.setup.signs} onChange={(v) => flow.setSigns(v)} /></Field>
    </div>
  );
}

/* ================================================================ the goal */

function GoalStep({ s }: { s: AbmFlow }) {
  const { openArtifact } = useFrame();
  const g = s.plan.goal; const reps = s.plan.reps;
  const perRep = g.perRep || 10; const suggest = Math.max(10, (reps.length || 1) * perRep);
  const tooMany = !!g.accounts && g.opps > g.accounts;
  const num = (v: string) => Math.max(0, Math.round(+v || 0));   // goals start blank; empty = 0 = not set
  const [leftEmpty, setLeftEmpty] = useState(false);   // no red before the person has typed
  useEffect(() => { flow.fixQuarter(); }, []);
  return (
    <div className="flex flex-col gap-4">
      {<Hint>{t("{quarter} · {from} to {to}", { quarter: s.plan.quarter, from: s.plan.from, to: s.plan.to })}</Hint>}
      <Field label={t("Sales lead")} hint={t("Agrees the target accounts with you")} error={!s.plan.salesLead.trim() && leftEmpty ? msg("Add who agrees the list for sales") : undefined}>
        <input key={s.plan.salesLead} className={`${box} max-w-xs`} list="abm-people" placeholder={t("Name")} defaultValue={s.plan.salesLead} aria-label={t("Sales lead")}
          onBlur={(e) => { setLeftEmpty(!e.target.value.trim()); if (e.target.value.trim() !== s.plan.salesLead) flow.setSalesLead(e.target.value); }} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
        <datalist id="abm-people">{[...(s.team ?? []).map((m) => m.name), ...reps].filter((n, i, x) => n && x.indexOf(n) === i).map((n) => <option key={n} value={n} />)}</datalist>
      </Field>
      <Field label={t("Sales reps")} hint={s.setup.connected.hubspot ? t("From HubSpot's owners · add or remove") : t("Press Enter after each · HubSpot's owners fill this once it's connected")}>
        <Words label={t("Add a rep")} placeholder={t("Add a rep")} value={reps} onChange={(v) => flow.setReps(v)} />
      </Field>
      {reps.length > 0 && <Group title={t("Reps' work emails")} action={grey(t("Hand-offs reach each rep in Slack"))}>
        {reps.map((r) => { const e = s.team?.find((m) => m.name === r)?.email ?? "";
          return <Row key={r} label={r}><input spellCheck={false} autoCapitalize="none" autoCorrect="off" key={e} className={`${box} w-64`} type="email" placeholder={t("name@company.com")} defaultValue={e} aria-label={t("Work email for {r}", { r: r })} onBlur={(ev) => { if (ev.target.value.trim() !== e) flow.setRepEmail(r, ev.target.value); }} /></Row>; })}
      </Group>}
      <Group>
        <Row label={t("Target accounts")} sub={t("A rep works about {perRep} well · {value} → {suggest}", { perRep: perRep, value: tn(reps.length || 1, "{count} rep", "{count} reps"), suggest: suggest })}>
          <span className="flex items-center gap-1">{g.accounts !== suggest && <Primary label={t("Use {suggest}", { suggest: suggest })} variant="ghost" onClick={() => flow.setGoal({ accounts: suggest })} />}
            <input className={`${box} w-24 text-end`} type="number" min={1} value={g.accounts || ""} placeholder={t("Number")} onChange={(e) => flow.setGoal({ accounts: num(e.target.value) })} aria-label={t("Target accounts")} /></span>
        </Row>
        <Row label={t("Opportunities")} sub={tooMany ? <span className="text-red-600">{t("More than accounts ({accounts}): lower it or add accounts", { accounts: g.accounts })}</span> : t("About 1 in 4 accounts is a good aim{value}", { value: g.accounts ? ` (${Math.max(1, Math.round(g.accounts / 4))})` : "" })}>
          <input className={`${box} w-24 text-end`} type="number" min={1} value={g.opps || ""} placeholder={t("Number")} onChange={(e) => flow.setGoal({ opps: num(e.target.value) })} aria-label={t("Opportunities")} />
        </Row>
        <Row label={t("Budget")} sub={t("LinkedIn ads, direct mail and events{value}", { value: g.budget && g.accounts ? t(" · about ${value} per account", { value: Math.round(g.budget / g.accounts).toLocaleString("en-US") }) : "" })}>
          <span className="flex items-center gap-1"><span className="text-body-regular text-text-tertiary">$</span><input className={`${box} w-28 text-end`} type="number" min={0} step={500} value={g.budget || ""} placeholder={t("Amount")} onChange={(e) => flow.setGoal({ budget: num(e.target.value) })} aria-label={t("Budget for the quarter")} /></span>
        </Row>
        <Row label={t("Stages and hand-off")} sub={t("{value} · sales gets the account at {sales}", { value: STAGES.slice(0, 5).map((x) => STAGE_LABEL[x]).join(" → "), sales: STAGE_LABEL.sales })}>
          <Primary label={t("See the stages")} variant="ghost" onClick={() => openArtifact("abm-settings:stages")} />
        </Row>
      </Group>
    </div>
  );
}
const goalBlock = (s: AbmFlow) => {
  const g = s.plan.goal;
  return !s.plan.salesLead.trim() ? msg("Add the sales lead") : !g.accounts || !g.opps ? msg("Add target accounts and opportunities") : g.opps > g.accounts ? msg("Fix the opportunities") : "";
};

/* ================================================================ target accounts */

export type Src = "fit" | "table" | "suggested";
const FROM: Record<string, string> = { fit: msg("match your ICP"), site: msg("visiting your site"), like: msg("like your customers"), hubspot: msg("in HubSpot") };
const fromWords = (fs: { tab: string }[]) => { const textValue = [...new Set(fs.map((f) => tx(FROM[f.tab] ?? "")).filter(Boolean))]; return textValue.length ? textValue.join(", ") : msg("match your ICP"); };
const FIT = { keep: ["good", msg("Strong fit")], unsure: ["amber", msg("Maybe")], drop: ["neutral", msg("Poor fit")] } as const;

/** The old Find accounts step's state (find-step.tsx), held by the panel so its title button can use the picks. */
/** `propose` (Plan your accounts): proposes more to sales, skipping companies already on the list or proposed
 *  and poor fits; set-up fills the first list instead. */
export function useFind(s: AbmFlow, active: boolean, propose = false) {
  const { all: allIcps, plan } = usePlanIcps();
  const [icpId, setIcpId] = useState("");
  const icpRow = plan?.find((r) => r.id === icpId) ?? plan?.[0]; const icp = icpRow?.fields;
  const [builtFor, setBuiltFor] = useState<Record<string, string>>({});
  const want = propose ? Math.max(5, (s.plan.goal.accounts || 10) - s.accounts.length) : s.plan.goal.accounts;
  const nm = (v: string) => v.toLowerCase().replace(/[^a-z0-9]/g, "");
  const host = (v: string) => v.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").replace(/[/?#:].*$/, "");
  const skip = useMemo(() => new Set(propose ? [...s.accounts.flatMap((a) => [host(a.domain ?? ""), nm(a.name)]), ...s.candidates.flatMap((c) => [host(c.domain), nm(c.name)])] : []), [propose, s.accounts, s.candidates]);
  const fresh = (r: R) => !skip.has(r.domain) && !skip.has(nm(r.name));
  const [src, setSrc] = useState<Src | null>(null);
  const [tables, setTables] = useState<{ id: string; name: string; row_count: number }[] | null>(null);
  const [tableId, setTableId] = useState("");
  const [rows, setRows] = useState<R[] | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [est, setEst] = useState<{ about: number; credits: number } | null>(null); const [counting, setCounting] = useState(false);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const size = Math.max(25, want * 2);
  // A failed read says so, never "No lists yet".
  const [tablesErr, setTablesErr] = useState(false); const [tablesTry, setTablesTry] = useState(0);
  useEffect(() => { if (!active) return; setTablesErr(false); fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setTables((j.own ?? []).filter((textValue: { row_count: number }) => textValue.row_count > 0))).catch(() => { setTables([]); setTablesErr(true); }); }, [active, tablesTry]);
  const reloadTables = () => setTablesTry((n) => n + 1);
  useEffect(() => {
    setEst(null); setCounting(false); if (!active || !searchable(icp)) return;
    let gone = false; setCounting(true);
    void post("/api/outbound/search", { action: t("count"), filters: icpFilters(icp) }).then(({ ok, j }) => { if (ok && !gone) setEst({ about: j.about, credits: j.estimate?.[size >= 100 ? 100 : 25] ?? 0 }); }).catch(() => {}).finally(() => { if (!gone) setCounting(false); });
    return () => { gone = true; };
  }, [active, icp, size]);
  // ABM's own suggestions (site visits, lookalikes, HubSpot): shown straight away, strong fits first.
  const left = useMemo<R[]>(() => s.finds.map((f) => ({ key: f.id, name: f.name, domain: f.domain, employees: f.employees || undefined, industry: f.industry, why: [f.why, f.signal !== "–" ? f.signal : ""].filter(Boolean).join(" · "), fit: f.fit, signal: f.signal, icps: f.icps }))
    .filter((r) => !propose || (fresh(r) && (r.fit === undefined || fitWord(r.fit) !== "drop"))).sort((a, b) => (b.fit ?? 0) - (a.fit ?? 0)), [s.finds, skip]);   // eslint-disable-line react-hooks/exhaustive-deps
  const way: Src = src ?? (left.length ? "suggested" : "fit");
  const shown = useMemo(() => (way === "suggested" ? left : rows?.filter(fresh).map((r) => (builtFor[tableId] ? { ...r, icps: [builtFor[tableId]!] } : r))) ?? null, [way, left, rows, builtFor, tableId, skip]);   // eslint-disable-line react-hooks/exhaustive-deps
  // Nothing is ticked for you.
  useEffect(() => { setPicked([]); }, [way, tableId]);
  // An Outbound list remembers its ICP: its rows carry that label into ABM.
  const open = async (id: string) => { setTableId(id); setRows(null);
    void post("/api/outbound/tableops", { action: t("icp"), table_id: id }).then(({ ok, j }) => { if (ok && j.icp && j.chosen) setBuiltFor((b) => (b[id] ? b : { ...b, [id]: j.icp.id })); }).catch(() => {});
    setRows(await tableRows(id)); };
  const build = async () => {
    if (!icp || !icpRow) return; setBusy(true); setErr("");
    const name = (plan?.length ?? 0) > 1 ? t("ABM · {name}", { name: icpRow.name }) : msg("ABM · target accounts");
    const { ok, j } = await post("/api/outbound/search", { action: t("import"), filters: icpFilters(icp), limit: size, name }).catch(() => ({ ok: false, j: {} as any }));
    setBusy(false);
    if (!ok || !j.table_id) { setErr(j?.error ?? t("That didn't work · try again")); return; }
    setTables((textValue) => [{ id: j.table_id, name, row_count: j.added }, ...(textValue ?? [])]); setBuiltFor((b) => ({ ...b, [j.table_id]: icpRow.id }));
    setSrc("table"); await open(j.table_id);
  };
  // ABM's own suggestions for the plan's ICPs not searched yet: priced first, searched only when asked.
  const unsearched = useMemo(() => { const done = fitsSearched(s.sync); return (plan ?? []).filter((r) => !done.has(r.id) && (r.fields.industries?.length || r.fields.offer?.trim())); }, [plan, s.sync]);
  const asking = !!s.sync?.fitsAsked;
  useEffect(() => { if (!asking || !active) return; return everyVisible(() => void flow.refresh(), 5000); }, [asking, active]);
  const askFits = async () => { setSrc(null); await flow.askFits(unsearched.map((r) => r.id)); };
  const use = () => { const out = (shown ?? []).filter((r) => picked.includes(r.key)).map((r) => ({ key: r.key, name: r.name, domain: r.domain, employees: r.employees, industry: r.industry, why: r.why, fit: r.fit, signal: r.signal, icps: r.icps }));
    if (propose) { flow.proposeAccounts(out); setPicked([]); } else flow.useAccounts(out); };
  return { allIcps, plan, icpRow, setIcpId, want, size, way, setSrc, left, tables, tablesErr, reloadTables, tableId, open, rows, setRows, setTableId, shown, picked, setPicked, est, counting, busy, err, build, unsearched, asking, askFits, use };
}
export type Find = ReturnType<typeof useFind>;

export function AccountsStep({ s, f, extra }: { s: AbmFlow; f: Find; /** Plan your accounts: add one by website */ extra?: ReactNode }) {
  const live = isLive();
  const ways: [string, string][] = [...(f.left.length ? [["suggested", t("Suggested · {value}", { value: nf(f.left.length) })] as [string, string]] : []), ["fit", msg("Fit your ICP")], ["table", msg("From a table")]];
  const toggle = (k: string) => f.setPicked((p) => (p.includes(k) ? p.filter((x) => x !== k) : [...p, k]));
  const all = !!f.shown?.length && f.shown.every((r) => f.picked.includes(r.key));
  const icpTag = (ids?: string[]) => (f.plan?.length ?? 0) > 1 ? (ids ?? []).map((id) => f.allIcps?.find((r) => r.id === id)?.name).filter(Boolean).join(", ") : "";
  return (
    <div className="flex flex-col gap-3">
      <Tabs items={ways} value={f.way} onChange={(v) => f.setSrc(v as Src)} />
      {extra}
      {f.way === "suggested" && <Hint>{t("{value} compan{value2}: {value3}", { value: nf(f.left.length), value2: f.left.length === 1 ? "y" : "ies", value3: fromWords(s.finds) })}</Hint>}
      {live && (f.asking || f.unsearched.length > 0 || s.sync?.fitsErr) && <Group>
        <Row label={f.asking ? t("Finding companies that fit…") : t("{value} suggested companies for your ICPs", { value: FIT_SEARCH * f.unsearched.length })}
          sub={f.asking ? t("They show under Suggested when done") : s.sync?.fitsErr && !f.unsearched.length ? t("Didn't work: {fitsErr}", { fitsErr: s.sync.fitsErr }) : t("{value} · each checked for fit{value2}", { value: f.unsearched.map((r) => r.name).join(" · "), value2: s.sync?.fitsErr ? t(" · last try didn't work: {fitsErr}", { fitsErr: s.sync.fitsErr }) : "" })}
          value={!f.asking && f.unsearched.length > 0 ? <Primary label={t("Find {value} companies", { value: FIT_SEARCH * f.unsearched.length })} price={tidyPrice(t("about {value}", { value: money(FIT_SEARCH_USD * f.unsearched.length) }))} variant="secondary" onClick={() => void f.askFits()} /> : undefined} />
      </Group>}
      {f.way === "fit" && !f.rows && (f.plan?.length ?? 0) > 1 && <Pills label="ICP" options={f.plan!.map((r) => r.name)} value={f.icpRow ? [f.icpRow.name] : []} onChange={(v) => { const n = v.find((x) => x !== f.icpRow?.name); const r = f.plan!.find((x) => x.name === n); if (r) f.setIcpId(r.id); }} />}
      {f.way === "fit" && !f.rows && <Group>
        <Row label={f.est && !f.est.about ? t("No companies match yet") : t("{size} companies that fit", { size: f.size })}
          sub={f.est ? (f.est.about ? t("About {value} match · they land in a list you can open in Outbound", { value: nf(f.est.about) }) : msg("Fewer job titles, industries or countries find more")) : f.counting ? t("Counting who fits…") : undefined}
          value={f.est && f.est.about === 0 ? <Primary label={t("Widen your ICP")} variant="secondary" onClick={() => flow.setupStep(1)} />
            : <Primary label={f.busy ? t("Building…") : t("Build the list")} price={tidyPrice(f.est?.credits ? t("about {value}", { value: cents(f.est.credits) }) : undefined)} variant="secondary" disabled={f.busy || !searchable(f.icpRow?.fields)} onClick={() => void f.build()} />} />
      </Group>}
      {f.way === "table" && <div className="flex flex-wrap items-center gap-2 px-1">
        <select className={`${sel} w-72`} value={f.tableId} onChange={(e) => e.target.value && void f.open(e.target.value)} aria-label={t("Your lists")}>
          <option value="">{f.tablesErr ? t("Couldn't load your lists") : f.tables === null ? "…" : f.tables.length ? t("Pick a list") : t("No lists yet")}</option>
          {(f.tables ?? []).map((textValue) => <option key={textValue.id} value={textValue.id}>{t("{name} · {value} rows", { name: textValue.name, value: nf(textValue.row_count) })}</option>)}</select>
        {f.tablesErr && <Primary label={t("Try again")} variant="ghost" onClick={f.reloadTables} />}
      </div>}
      {f.way === "table" && <div className="flex flex-wrap items-center gap-1 px-1">
        <span className="pe-1 text-body-2-regular text-text-tertiary">{t("Or make one in Outbound:")}</span>
        <a className={linkCls} href="/agent/outbound?open=plan" target="_blank" rel="noreferrer">{t("Plan a list")}</a>
        <a className={linkCls} href="/agent/outbound?open=find" target="_blank" rel="noreferrer">{t("Find companies")}</a>
        <a className={linkCls} href="/agent/outbound?open=import" target="_blank" rel="noreferrer">{t("Bring a list")}</a>
      </div>}
      {f.err && <Warn>{f.err}</Warn>}

      {(f.way === "suggested" || f.rows) && f.shown && (f.shown.length === 0
        ? <Group><Row label={f.rows?.length ? t("Every company here is already on your list") : t("No companies with a website in this list")} sub={t("ABM needs each company's website")} value={<Primary label={t("Build from my ICP")} variant="secondary" onClick={() => { f.setRows(null); f.setTableId(""); f.setSrc("fit"); }} />} /></Group>
        : <Group title={<span className="flex items-center gap-2"><Checkbox aria-label={t("Pick all")} isSelected={all} onChange={(v) => f.setPicked(v ? f.shown!.map((r) => r.key) : [])} />{t("{value} picked · aim for {value2}", { value: nf(f.picked.length), value2: nf(f.want) })}</span>}
            action={f.tableId && f.way === "table" ? <a className={linkCls} href={`/agent/outbound?open=table:${f.tableId}`} target="_blank" rel="noreferrer">{t("Open the list")}</a> : undefined}>
          <div className="max-h-[26rem] overflow-y-auto">
            {f.shown.map((r) => { const w = r.fit === undefined ? null : FIT[fitWord(r.fit)]; const tag = icpTag(r.icps); return (
              <Row key={r.key} className={w && w[1] === "Poor fit" ? "opacity-60" : undefined}
                label={<Checkbox aria-label={t("Pick {name}", { name: r.name })} isSelected={f.picked.includes(r.key)} onChange={() => toggle(r.key)}><span className="flex min-w-0 items-center gap-2"><Logo name={r.name} domain={r.domain} size="xs" /><span className="truncate">{r.name}</span></span></Checkbox>}
                sub={[r.domain, r.employees ? t("{value} people", { value: nf(r.employees) }) : "", r.industry, tag, r.why].filter(Boolean).join(" · ")}
                value={w ? <Status size="sm" tone={w[0]}>{w[1]}</Status> : undefined} />); })}
          </div>
        </Group>)}
    </div>
  );
}

/* ================================================================ agree with sales */

type Agree = { ok: boolean; setOk: (v: boolean) => void; lead: string; setLead: (v: string) => void; note: string; setNote: (v: string) => void };
function AgreeStep({ s, a }: { s: AbmFlow; a: Agree }) {
  const kept = s.candidates.filter((c) => c.decision !== "dropped");
  const text = t("{quarter} ABM accounts\n{value}", { quarter: s.plan.quarter, value: kept.map((c) => [c.name, c.domain, c.owner !== "–" ? c.owner : "", c.why].filter(Boolean).join(" · ")).join("\n") });
  return (
    <div className="flex flex-col gap-4">
      {<Hint>{t("Drop any sales don't want. Confirming locks the ICP, goal and accounts for {quarter}.", { quarter: s.plan.quarter })}</Hint>}
      <Group title={t("{value}", { value: tn(kept.length, "{count} target account", "{count} target accounts") })} action={<CopyButton text={text} label={t("Copy the list for sales")} />}>
        <div className="max-h-[26rem] overflow-y-auto">{s.candidates.map((c) => { const out = c.decision === "dropped"; return (
          <Row key={c.id} className={out ? "opacity-50" : undefined} label={<span className="flex min-w-0 items-center gap-2"><Logo name={c.name} domain={c.domain} size="xs" /><span className="truncate">{c.name}</span></span>}
            sub={[c.why, t("Starts at {value}", { value: tx(STAGE_LABEL[c.starts as Stage]) })].filter(Boolean).join(" · ")}>
            <span className="flex items-center gap-1">
              {s.plan.reps.length > 0 && <select className={sel} value={c.owner} onChange={(e) => flow.setOwner(c.id, e.target.value)} aria-label={t("Owner for {name}", { name: c.name })}>{s.plan.reps.map((r) => <option key={r}>{r}</option>)}</select>}
              {out ? <Primary label={t("Put back")} variant="ghost" onClick={() => flow.decide(c.id, "agreed")} /> : <Primary label={t("Drop")} variant="ghost" onClick={() => flow.decide(c.id, "dropped")} />}
            </span>
          </Row>); })}</div>
      </Group>
      <Group title={t("Sign-off")}>
        <Row label={<Checkbox isSelected={a.ok} onChange={a.setOk}>{t("I agreed these {value} accounts with sales", { value: nf(kept.length) })}</Checkbox>} sub={t("Shown as marked agreed by you until sales confirms")} />
        <Row label={t("Sales lead")}><input className={`${box} w-56`} placeholder={t("Name")} value={a.lead} onChange={(e) => a.setLead(e.target.value)} aria-label={t("Sales lead who agreed")} /></Row>
        <Row label={t("Note")} sub={t("Optional")}><input className={`${box} min-w-[14rem] flex-1`} placeholder={t("What you agreed")} value={a.note} onChange={(e) => a.setNote(e.target.value)} aria-label={t("Note")} /></Row>
      </Group>
    </div>
  );
}
const agreeBlock = (s: AbmFlow, a: Agree) => { const kept = s.candidates.filter((c) => c.decision !== "dropped").length; return !kept ? msg("Keep at least one account") : !a.ok ? msg("Tick once you agreed them with sales") : !a.lead.trim() ? msg("Add the sales lead") : ""; };

/* ================================================================ tools and start */

type LiStatus = { configured: boolean; state: "not_connected" | "reconnect" | "pick_account" | "ready"; adAccount: { id: string; name: string | null; currency: string | null } | null; error: string | null; accounts?: { id: string; name: string; role: string; canWrite: boolean; currency: string; test: boolean }[] };
export function useLinkedInAds() {
  const [st, setSt] = useState<LiStatus | null>(null); const [busy, setBusy] = useState(false);
  useEffect(() => { if (isLive()) void fetch("/api/abm/linkedin?accounts=1", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then(setSt).catch(() => setSt(null)); }, []);
  const post2 = (body: object) => { setBusy(true); return fetch("/api/abm/linkedin", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).then((r) => r.json()).then(setSt).catch(() => toast(t("LinkedIn didn't answer · try again"))).finally(() => setBusy(false)); };
  return { st, busy, post: post2 };
}
export function useTag() {
  const [textValue, setT] = useState<{ lastSeenAt: string | null; lastSeenUrl: string | null } | null>(null);
  useEffect(() => { if (isLive()) void fetch("/api/abm/tag", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j?.tag && setT(j.tag)).catch(() => {}); }, []);
  return textValue;
}

/** May the app write to the CRM on its own? Off: each write asks in Work first. Only an owner can switch it. */
function CrmWrites() {
  const [on, setOn] = useState<boolean | null>(null); const [err, setErr] = useState("");
  useEffect(() => { runAction("effects.rules", {}).then((r) => setOn(!!r.rules["crm.write"])).catch(() => setOn(null)); }, []);
  if (on === null) return null;
  const flip = (x: boolean) => { setErr(""); setOn(x); runAction("effects.setRule", { rule: "crm.write", on: x }).catch((e) => { setOn(!x); setErr(String((e as Error)?.message ?? e)); }); };
  return <Row label={t("Update HubSpot without asking")} sub={err || t("Off: each change waits for your yes in Work")} value={<Toggle label={t("Update HubSpot without asking")} on={on} onChange={flip} />} />;
}

function ToolsStep({ s, done }: { s: AbmFlow; done: boolean }) {
  const { openArtifact } = useFrame();
  const c = s.setup.connected; const li = useLinkedInAds(); const tag = useTag(); const [visits, setVisits] = useState(false);
  const agreed = s.candidates.filter((x) => x.decision === "agreed").length;
  const connect = (name: string, on: boolean, need: boolean) => on ? <Status size="sm" tone="good">{t("Connected")}</Status> : <Primary label={t("Connect {name}", { name: name })} variant={need ? "secondary" : "ghost"} onClick={() => openArtifact("connections")} />;
  const liOn = li.st?.state === "ready" || (!li.st && c.linkedin);
  const seen = tag?.lastSeenAt;
  return (
    <div className="flex flex-col gap-4">
      {!done && <Hint>{tn(agreed, "{count} account", "{count} accounts")} · {s.plan.signed.sales && !s.plan.signed.sales.markedBy ? t("agreed by {who}", { who: s.plan.signed.sales.who }) : t("marked agreed with {value} by you", { value: s.plan.salesLead || "sales" })}</Hint>}
      <Group title={t("Tools")}>
        <Row label="HubSpot" sub={t("Owners, deals and the ABM card on each company")} value={connect("HubSpot", c.hubspot, true)} />
        {c.hubspot && <CrmWrites />}
        <Row label="LinkedIn Ads" sub={li.st?.state === "reconnect" ? (li.st.error ?? msg("LinkedIn signed us out")) : li.st?.state === "ready" ? [li.st.adAccount?.name, li.st.adAccount?.currency].filter(Boolean).join(" · ") : li.st && !li.st.configured ? t("Not ready to connect yet") : t("Optional · ads to each buying group")}
          value={liOn ? <span className="flex items-center gap-1"><Status size="sm" tone="good">{t("Connected")}</Status>{li.st?.state === "ready" && <Primary label={t("Disconnect")} variant="ghost" disabled={li.busy} onClick={() => void li.post({ disconnect: true })} />}</span>
            : li.st && !li.st.configured ? undefined
            : li.st?.state === "pick_account" ? grey(t("Pick an ad account below"))
            : <Primary label={li.st?.state === "reconnect" ? t("Reconnect LinkedIn") : t("Connect LinkedIn Ads")} variant="ghost" href="/api/abm/linkedin/start" />} />
        {li.st?.state === "pick_account" && (li.st.accounts ?? []).map((x) => <Row key={x.id} label={t("{name}{value}", { name: x.name, value: x.test ? msg(" · test account") : "" })} sub={t("{currency} · {value}", { currency: x.currency, value: x.role.toLowerCase().replace(/_/g, " ") })}
          value={<Primary label={t("Use this account")} variant="secondary" disabled={li.busy || !x.canWrite} title={x.canWrite ? undefined : t("Your role on this account can't create campaigns")} onClick={() => void li.post({ adAccount: x.id })} />} />)}
        <Row label="Slack" sub={t("Optional · hand-offs and the Monday summary")} value={connect("Slack", c.slack, false)} />
        <Row label={t("Website visits")} sub={seen ? t("Tag seen {value}{value2}", { value: new Date(seen).toLocaleDateString("en-US", { month: "short", day: "numeric" }), value2: tag?.lastSeenUrl ? t(" on {value}", { value: tag.lastSeenUrl.replace(/^https?:\/\//, "").slice(0, 40) }) : "" }) : t("Optional · Leadfeeder, Snitcher, RB2B or Warmly")}
          value={<Primary label={visits ? t("Done") : t("Connect your visitor tool")} variant="ghost" onClick={() => setVisits(!visits)} />} />
      </Group>
      {visits && <VisitorTools />}
      {done ? <div className="px-1"><Primary label={t("All connections")} variant="ghost" onClick={() => openArtifact("connections")} /></div> : <>
        <Group title={t("When you start")}>
          <Row label={t("Buying groups found: 3–5 people per account")} />
          <Row label={t("First research check on every account")} />
          <Row label={t("Each account gets its stage, and that stage's play starts")} />
          <Row label={t("Nothing goes to a buyer without your yes")} />
        </Group>
        {(!c.hubspot || !c.slack) && <Hint>{!c.hubspot ? t("No HubSpot yet: owners are the reps you typed; deals and owners come in once it's connected") : t("No Slack: hand-offs show on the Hand-offs page and the HubSpot card")}</Hint>}
      </>}
    </div>
  );
}

/* ================================================================ the panel */

/** One step: open (its fields), done (one line with Edit), or later (its title). */
export function Step({ title, state, summary, onEdit, editLabel = msg("Edit"), children }: { title: string; state: "open" | "done" | "later"; summary?: ReactNode; onEdit?: () => void; editLabel?: string; children?: ReactNode }) {
  if (state === "open") return (
    <section aria-label={title} className="flex flex-col gap-3">
      <div className="flex min-h-7 items-center gap-2 px-1"><h3 className="text-body-medium text-text-primary">{title}</h3><span className="flex-1" />{onEdit && <Primary label={t("Close")} variant="ghost" onClick={onEdit} />}</div>
      {children}
    </section>
  );
  if (state === "done") return <Group><Row icon={RiCheckLine} label={title} sub={summary} value={onEdit ? <Primary label={tx(editLabel)} variant="ghost" onClick={onEdit} /> : undefined} /></Group>;
  return <p className="flex min-h-8 items-center px-1 text-body-medium text-text-tertiary">{title}</p>;
}

/** Set up ABM for a signed-in company: the five steps in one panel, saved to the company's ABM as you go. */
export function LiveAbmSetup() {
  const s = useLiveAbmFlow((textValue) => toast(tx(textValue))); const ready = abmLiveReady();
  const { openArtifact } = useFrame();
  const ctx = useView("search.workspace").data?.summary.context as Ctx;
  const { all, plan, reload } = usePlanIcps();
  const at = s.setup.step as N; const live = s.setup.done;
  const [view, setView] = useState<N | null>(null);
  // Step 1 with no ICP yet: the first ICP's fields, started from what set-up read about the company.
  const [first, setFirst] = useState<Icp | null>(null);
  const known = useCompanyProfile();
  const firstTouched = useRef(false);
  useEffect(() => { if (all && !all.length && (!first || !firstTouched.current)) setFirst(fromKnown(ctx, known)); }, [all, ctx, known.ready]); // eslint-disable-line react-hooks/exhaustive-deps
  const [saving, setSaving] = useState(false);
  // The buying signals ticked at first (once, while none are picked).
  const [auto] = useState(() => !s.setup.signs.length);
  const hire = hireSign([...new Set((plan ?? []).flatMap((r) => r.fields.titles ?? []))]);
  useEffect(() => { if (ready && auto && !s.setup.signs.length && ctx && plan) flow.setSigns(signsFrom(ctx, hire)); }, [ready, auto, ctx, plan, hire]); // eslint-disable-line react-hooks/exhaustive-deps
  const f = useFind(s, ready && !live && at === 3);
  const [ok, setOk] = useState(false); const [lead, setLead] = useState(""); const [note, setNote] = useState("");
  useEffect(() => { if (at === 4) setLead((l) => l || s.plan.salesLead); }, [at, s.plan.salesLead]);
  const agree: Agree = { ok, setOk, lead, setLead, note, setNote };

  if (!ready) return abmLiveFailed() ? <LoadFailed what="ABM" onRetry={retryAbm} /> : <Loading />;

  const saveFirst = async () => {
    if (!first) return; setSaving(true);
    const { ok: good, j } = await saveIcp({ name: nameFor(first), fields: first }).catch(() => ({ ok: false, j: {} as any }));
    setSaving(false);
    if (!good) { toast(j?.error ?? t("Couldn't save the ICP · try again")); return; }
    await reload(); flow.setupStep(2);
  };
  const g = s.plan.goal;
  const summary: Record<N, string> = {
    1: [plan?.length ? (plan.length > 1 ? plan.map((r) => r.name).join(" · ") : plan[0]!.name) : "", s.setup.signs.length ? tn(s.setup.signs.length, "{count} buying signal", "{count} buying signals") : ""].filter(Boolean).join(" · "),
    2: g.accounts ? `${tn(g.accounts, "{count} account", "{count} accounts")} · ${tn(g.opps, "{count} opportunity", "{count} opportunities")}${g.budget ? ` · $${g.budget.toLocaleString("en-US")}` : ""}` : "",
    3: live ? tn(s.accounts.length, "{count} target account", "{count} target accounts") : s.setup.picked.length ? t("{value} picked", { value: nf(s.setup.picked.length) }) : "",
    4: live ? (s.plan.signed.sales?.markedBy ? t("Marked agreed by you") : t("Agreed with sales")) : s.candidates.length ? tn(s.candidates.filter((c) => c.decision !== "dropped").length, "{count} account", "{count} accounts") : "",
    5: [c(s.setup.connected.hubspot, "HubSpot"), c(s.setup.connected.slack, "Slack"), c(s.setup.connected.linkedin, "LinkedIn Ads")].filter(Boolean).join(" · ") || t("Nothing connected yet"),
  };
  // Before ABM starts: one step open, done ones reopen (back to that step). Once running: every step done; the ICP, goal
  // and tools open here to change; the accounts and the sign-off open their own panels.
  const stateOf = (n: N): "open" | "done" | "later" => live ? (view === n ? "open" : "done") : n === at ? "open" : n < at ? "done" : "later";
  const editOf = (n: N) => live ? (n === 3 ? () => openArtifact("accounts") : n === 4 ? () => openArtifact("plan") : () => setView(view === n ? null : n)) : n < at ? () => flow.setupStep(n) : undefined;
  const editLabel = (n: N) => (live && n === 3 ? msg("Open accounts") : live && n === 4 ? msg("See the plan") : msg("Edit"));

  const noIcp = !!all && !all.length;
  const goalWhy = goalBlock(s), agreeWhy = agreeBlock(s, agree);
  const agreedN = s.candidates.filter((x) => x.decision === "agreed").length;
  const action: ReactNode = live ? undefined
    : at === 1 ? (noIcp ? <Primary busy={!!saving} label={saving ? t("Saving…") : t("Save ICP")} disabled={saving || !first || !validIcp(first)} title={first && !validIcp(first) ? t("Pick at least one job title and country") : undefined} onClick={() => void saveFirst()} />
      : <Primary label={t("Save and continue")} disabled={!all} onClick={() => flow.setupStep(2)} />)
    : at === 2 ? <Primary label={t("Save the goal")} disabled={!!goalWhy} title={goalWhy || undefined} onClick={() => flow.setupStep(3)} />
    : at === 3 ? <Primary label={f.picked.length ? t("Use {value} as target accounts", { value: nf(f.picked.length) }) : t("Use as target accounts")} disabled={!f.picked.length} title={f.picked.length ? undefined : t("Tick the accounts you want")} onClick={f.use} />
    : at === 4 ? <Primary label={t("Confirm with sales")} disabled={!!agreeWhy} title={agreeWhy || undefined} onClick={() => flow.confirmSales(agree.lead, agree.note)} />
    : <Primary label={t("Start ABM")} disabled={!agreedN} title={agreedN ? undefined : t("Agree at least one account with sales")} onClick={() => { flow.startAbm(); openArtifact("accounts"); }} />;
  const sub = live ? msg("ABM is running · saved as you type") : t("Step {at} of 5 · nothing costs money until you approve it", { at: at });
  const body = (n: N) => n === 1 ? <IcpStep s={s} ctx={ctx} first={first} setFirst={(x) => { firstTouched.current = true; setFirst(x); }} /> : n === 2 ? <GoalStep s={s} /> : n === 3 ? <AccountsStep s={s} f={f} /> : n === 4 ? <AgreeStep s={s} a={agree} /> : <ToolsStep s={s} done={live} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Set up ABM")} sub={tx(sub)} right={action} />
      {([1, 2, 3, 4, 5] as N[]).map((n) => { const st = stateOf(n); return (
        <Step key={n} title={tx(STEPS[n])} state={st} summary={summary[n] || undefined} editLabel={editLabel(n)} onEdit={st === "open" ? (live ? () => setView(null) : undefined) : editOf(n)}>
          {st === "open" && body(n)}
        </Step>); })}
    </div>
  );
}
const c = (on: boolean, name: string) => (on ? name : "");
