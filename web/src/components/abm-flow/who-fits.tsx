"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Who fits, where you plan.
// One ABM plan covers several ICPs: pick which, read each in a few rows, edit it in place (the ICP itself,
// shared with every agent), and ABM's buying signals from all of them.
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { CheckChips } from "@/components/ui";
import { IcpForm, type Icp } from "@/components/outbound-setup";
import { post } from "@/components/outbound-agent";
import { signalsForAll } from "@/lib/abm-flow";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";

export type IcpRow = { id: string; name: string; fields: Icp & Record<string, unknown>; archived?: boolean };

const sizeOf = (icp?: Icp) => icp && (icp.employees_min || icp.employees_max) ? (!icp.employees_max || icp.employees_max >= 100000 ? t("{value1}+ people", { value1: (icp.employees_min ?? 1).toLocaleString("en-US") }) : t("{value1}–{value2} people", { value1: (icp.employees_min ?? 1).toLocaleString("en-US"), value2: icp.employees_max.toLocaleString("en-US") })) : "";

export const icpRows = (icp?: Icp): [string, string][] => icp ? [[t("What you sell"), icp.offer ?? ""], [t("Job titles"), (icp.titles ?? []).join(", ")], [t("Industries"), (icp.industries ?? []).join(", ")], [t("Company size"), sizeOf(icp)], [t("Countries"), (icp.countries ?? []).join(", ")]] : [];
const lineOf = (icp: Icp) => [(icp.titles ?? []).slice(0, 2).join(", "), (icp.industries ?? []).slice(0, 2).join(", "), sizeOf(icp), (icp.countries ?? []).slice(0, 2).join(", ")].filter(Boolean).join(" · ");

// The workspace's active ICPs, read once and shared by every ABM screen on the page.
let cache: IcpRow[] | null = null; const subs = new Set<() => void>();
async function fetchIcps() {
  const j = await fetch("/api/outbound/icps", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  cache = ((j?.icps ?? []) as IcpRow[]).filter((r) => !r.archived); subs.forEach((f) => f());
}
export function useIcps() {
  const [icps, setIcps] = useState<IcpRow[] | null>(cache);
  useEffect(() => { const f = () => setIcps(cache); subs.add(f); if (!cache) void fetchIcps(); return () => { subs.delete(f); }; }, []);
  return { icps, reload: useCallback(() => fetchIcps(), []) };
}
/** The ICPs a plan covers: those it names (still active), else every active one. */
export const planIcpsOf = (all: IcpRow[], ids?: string[]) => { const p = (ids ?? []).map((id) => all.find((r) => r.id === id)).filter((r): r is IcpRow => !!r); return p.length ? p : all; };
/** An account's ICP ids: its own, else the plan's first. */
export const accountIcpIds = (a: { icps?: string[] }, plan: IcpRow[]) => a.icps?.length ? a.icps : plan[0] ? [plan[0].id] : [];
/** The plan's ICPs as one: job titles and countries together (signals, "Who sees it"). */
export function usePlanIcps() {
  const s = useAbmFlow(); const { icps, reload } = useIcps();
  return { all: icps, plan: icps ? planIcpsOf(icps, s.plan.icps) : null, reload };
}

/** An account's ICP labels: one chip each, two for a company in both. */
export function IcpTags({ ids, all }: { ids?: string[]; all: IcpRow[] | null }) {
  const names = (ids ?? []).map((id) => all?.find((r) => r.id === id)?.name).filter(Boolean) as string[];
  if (!names.length) return null;
  return <span className="row" style={{ gap: 4, flexWrap: "wrap" }}>{names.map((n) => <span key={n} className="tag" style={{ background: "var(--acc-bg)", color: "var(--acc-ink)" }}>{n}</span>)}</span>;
}

const nameFor = (v: Icp) => v.titles?.[0] ? `${v.titles[0]}${v.industries?.[0] ? `, ${v.industries[0].toLowerCase()}` : ""}` : t("First ICP");
const saveRow = (row: { id?: string; name: string; fields: Icp }) => post("/api/outbound/icps", { action: "save", icp: row });

/** One ICP's rows with Edit in place; saving changes that ICP for every agent. */
export function IcpCard({ row, onSaved }: { row: IcpRow; onSaved: () => void }) {
  const [edit, setEdit] = useState(false); const [err, setErr] = useState("");
  if (edit) return <div className="card" style={{ padding: 14 }}>
    <div className="spread" style={{ marginBottom: 8 }}><b className="small">{row.name}</b><button className="btn ghost small" onClick={() => setEdit(false)}>{t("Cancel")}</button></div>
    <IcpForm icp={row.fields} saveLabel={t("Save")} onSave={async (v) => { const { ok, j } = await saveRow({ id: row.id, name: row.name, fields: { ...row.fields, ...v } }); if (!ok) { setErr(j.error ?? msg("Couldn't save")); return; } setEdit(false); onSaved(); }} />
    {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{tx(err)}</span>}</div>;
  return (
    <div className="card" style={{ padding: "4px 14px" }}>
      <div className="row" style={{ justifyContent: "space-between", padding: "8px 0 2px" }}><b className="small">{row.name}</b><button className="btn small" onClick={() => setEdit(true)}>{t("Edit")}</button></div>
      {icpRows(row.fields).map(([k, v]) => <div key={k} className="fxsum"><span>{tx(k)}</span><span>{v || <span className="dim">{t("Not set")}</span>}</span></div>)}
    </div>
  );
}

/** Which ICPs the plan covers (all at first), each ICP's card, and "Add an ICP". The first ICP is made here when
 *  there's none yet. */
export function PlanIcps({ onSaved, onFirst }: { onSaved?: () => void; onFirst?: () => void }) {
  const s = useAbmFlow(); const { all, plan, reload } = usePlanIcps();
  const done = async () => { await reload(); onSaved?.(); };
  if (!all || !plan) return <div className="small dim">{t("Loading…")}</div>;
  if (!all.length) return <IcpForm icp={{}} saveLabel={t("Save and continue")} onSave={async (v) => { await saveRow({ name: nameFor(v), fields: v }); await done(); onFirst?.(); }} />;
  const ids = plan.map((r) => r.id);
  return (
    <div className="col" style={{ gap: 10 }}>
      {all.length > 1 && <div className="col" style={{ gap: 6 }}><span className="tiny dim">{t("In this plan")}</span>
        <CheckChips label={t("ICPs in this plan")} value={ids} onChange={(v) => { if (v.length) flow.setPlanIcps(v.length === all.length ? [] : all.filter((r) => v.includes(r.id)).map((r) => r.id)); }} options={all.map((r) => ({ value: r.id, label: r.name, hint: lineOf(r.fields) }))} /></div>}
      {plan.map((r) => <IcpCard key={r.id} row={r} onSaved={() => void done()} />)}
      <div className="row" style={{ justifyContent: "space-between" }}><span className="tiny dim">{t("Every agent uses these{value}", { value: s.plan.icps?.length ? "" : t(" · new ICPs join this plan") })}</span><Link className="btn ghost small" href="/company/icp" target="_blank">{t("Add an ICP")}</Link></div>
    </div>
  );
}

/** Plan your accounts: who fits in one line; open it to change the ICPs or the buying signals right here. */
export function WhoFits({ onSaved }: { onSaved: () => void }) {
  const s = useAbmFlow(); const [open, setOpen] = useState(false); const { plan } = usePlanIcps();
  const base = signalsForAll((plan ?? []).map((r) => r.fields)); const options = [...base, ...s.setup.signs.filter((x) => !base.includes(x))];
  const line = !plan ? t("Loading…") : plan.length > 1 ? plan.map((r) => r.name).join(" · ") : plan[0] ? lineOf(plan[0].fields) : t("Not set");
  return (
    <section className="abmfits">
      <button type="button" className="abmfits-hd" aria-expanded={open} onClick={() => setOpen(!open)}>
        <b>{plan && plan.length > 1 ? tn(plan.length, "{count} ICP", "{count} ICPs") : "ICP"}</b><span className="small dim grow">{line}{s.setup.signs.length ? tn(s.setup.signs.length, " · {count} buying signal", " · {count} buying signals") : ""}</span>
        <span className="small" style={{ color: "var(--acc)" }}>{open ? t("Done") : t("See and change")}</span>
      </button>
      {open && <div className="col" style={{ gap: 16, marginTop: 12 }}>
        <PlanIcps onSaved={onSaved} />
        <div className="col" style={{ gap: 6 }}><b className="small">{t("Buying signals")}</b><span className="tiny dim">{t("Accounts showing these move up; research looks for them")}</span>
          <CheckChips value={s.setup.signs} onChange={(v) => flow.setSigns(v)} options={options.map((x) => ({ value: x, label: tx(x) }))} /></div>
      </div>}
    </section>
  );
}
