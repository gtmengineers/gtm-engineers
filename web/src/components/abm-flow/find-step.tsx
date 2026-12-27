"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM setup › Find accounts, with Outbound's Find inside the step: companies that fit your ICP (count and credits first,
// then a table), one of your Outbound tables, or ABM's own suggestions (site visits, lookalikes, HubSpot). Tick the rows,
// then "Use N as target accounts".
import Link from "next/link";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { Status } from "@/components/ui";
import { post } from "@/components/outbound-agent";
import { icpFilters, searchable } from "@/components/outbound-setup";
import { IcpTags, usePlanIcps } from "./who-fits";
import { FIT_SEARCH, FIT_SEARCH_USD, fitWord, fitsSearched } from "@/lib/abm-flow";
import { isLive } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { money } from "@/lib/money";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { cents } from "@/lib/money";

type Src = "fit" | "table" | "suggested";
// Where the suggestions really came from.
const FROM: Record<string, string> = { fit: msg("match your ICP"), site: msg("visiting your site"), like: msg("like your customers"), hubspot: msg("in HubSpot") };
const from = (fs: { tab: string }[]) => { const itemText = [...new Set(fs.map((f) => FROM[f.tab]).filter(Boolean))]; return itemText.length ? itemText.join(", ") : t("match your ICP"); };
export type R = { key: string; name: string; domain: string; employees?: number; industry?: string; country?: string; why?: string; fit?: number; signal?: string; icps?: string[] };
const FIT = { keep: ["good", msg("Strong fit")], unsure: ["warn", msg("Maybe")], drop: ["mute", msg("Poor fit")] } as const;
const host = (v: string) => v.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").replace(/[/?#:].*$/, "");

/** An Outbound table's rows as companies: the company, website, size, industry and country columns, whatever they're called. */
export async function tableRows(id: string): Promise<R[]> {
  const j = await fetch(`/api/outbound/tables/${id}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  if (!j) return [];
  const cols: { key: string; name: string }[] = j.columns ?? [];
  const find = (re: RegExp) => cols.find((c) => re.test(c.key) || re.test(c.name))?.key;
  const kName = find(/^(company|name|company_name)$/i), kDom = find(/^(domain|website|company_domain)$/i), kEmp = find(/employ/i), kInd = find(/industry/i), kCty = find(/^country|location/i), kFit = find(/^fit/i);
  const v = (r: any, k?: string) => (k ? String(r.cells?.[k]?.display ?? r.cells?.[k]?.data ?? "").trim() : "");
  return (j.rows ?? []).map((r: any) => {
    const domain = host(v(r, kDom)); const fit = Number.parseFloat(v(r, kFit));
    return { key: r.id, name: v(r, kName) || domain, domain, employees: Number(v(r, kEmp).replace(/\D/g, "")) || undefined, industry: v(r, kInd), country: v(r, kCty), fit: Number.isFinite(fit) && fit <= 1 ? fit : undefined, why: (v(r, find(/^why|reason/i)) || "") };
  }).filter((r: R) => r.domain.includes("."));
}

/** In setup it fills the list to agree with sales; on Plan your accounts (onUse) it proposes more, skipping
 *  companies already on the list or proposed. */
export function FindAccountsStep({ onUse, extra }: { onUse?: (rows: R[]) => void; extra?: ReactNode } = {}) {
  const s = useAbmFlow(); const { all: allIcps, plan } = usePlanIcps();
  // "Companies that fit" searches one ICP of the plan at a time; nothing is picked for you.
  const [icpId, setIcpId] = useState("");
  const icpRow = plan?.find((r) => r.id === icpId) ?? plan?.[0]; const icp = icpRow?.fields;
  const [builtFor, setBuiltFor] = useState<Record<string, string>>({});
  const want = onUse ? Math.max(5, (s.plan.goal.accounts || 10) - s.accounts.length) : s.plan.goal.accounts;
  const nm = (v: string) => v.toLowerCase().replace(/[^a-z0-9]/g, "");
  const skip = useMemo(() => new Set(onUse ? [...s.accounts.flatMap((a) => [host(a.domain ?? ""), nm(a.name)]), ...s.candidates.flatMap((c) => [host(c.domain), nm(c.name)])] : []), [onUse, s.accounts, s.candidates]);
  const [src, setSrc] = useState<Src | null>(null);
  const [tables, setTables] = useState<{ id: string; name: string; row_count: number }[] | null>(null);
  const [tableId, setTableId] = useState("");
  const [rows, setRows] = useState<R[] | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [est, setEst] = useState<{ about: number; credits: number } | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const size = Math.max(25, want * 2);

  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).filter((itemText: { row_count: number }) => itemText.row_count > 0))).catch(() => setTables([])); }, []);
  useEffect(() => {
    setEst(null); if (!searchable(icp)) return;
    void post("/api/outbound/search", { action: "count", filters: icpFilters(icp) }).then(({ ok, j }) => { if (ok) setEst({ about: j.about, credits: j.estimate?.[size >= 100 ? 100 : 25] ?? 0 }); });
  }, [icp, size]);
  // The suggestions are ABM's own (site visits, lookalikes, HubSpot): shown straight away.
  const suggested = useMemo<R[]>(() => s.finds.map((f) => ({ key: f.id, name: f.name, domain: f.domain, employees: f.employees || undefined, industry: f.industry, why: [f.why, f.signal !== "–" ? f.signal : ""].filter(Boolean).join(" · "), fit: f.fit, signal: f.signal, icps: f.icps })).sort((a, b) => (b.fit ?? 0) - (a.fit ?? 0)), [s.finds]);
  const fresh = (r: R) => !skip.has(r.domain) && !skip.has(nm(r.name));
  // Suggestions not on the list or proposed yet: only those count, and the card shows only while some are left.
  // On Plan your accounts poor fits aren't suggested at all.
  const good = (r: R) => r.fit === undefined || fitWord(r.fit) !== "drop";
  const left = useMemo(() => suggested.filter((r) => fresh(r) && (!onUse || good(r))), [suggested, skip, onUse]);   // eslint-disable-line react-hooks/exhaustive-deps
  const way: Src = src ?? (left.length ? "suggested" : "fit");
  const shown = useMemo(() => (way === "suggested" ? left : rows?.filter(fresh).map((r) => (builtFor[tableId] ? { ...r, icps: [builtFor[tableId]!] } : r))) ?? null, [way, left, rows, skip, builtFor, tableId]);   // eslint-disable-line react-hooks/exhaustive-deps
  // Nothing is ticked for you: strong fits sort first.
  useEffect(() => { setPicked([]); }, [way, tableId]);

  // An Outbound list remembers its ICP: its rows carry that label into ABM; a "No ICP" list carries none.
  const open = async (id: string) => { setTableId(id); setRows(null);
    void post("/api/outbound/tableops", { action: "icp", table_id: id }).then(({ ok, j }) => { if (ok && j.icp && j.chosen) setBuiltFor((b) => (b[id] ? b : { ...b, [id]: j.icp.id })); });
    setRows(await tableRows(id)); };
  const build = async () => {
    if (!icp || !icpRow) return; setBusy(true); setErr("");
    const name = (plan?.length ?? 0) > 1 ? t("ABM · {name}", { name: icpRow.name }) : t("ABM · target accounts");
    const { ok, j } = await post("/api/outbound/search", { action: "import", filters: icpFilters(icp), limit: size, name });
    setBusy(false);
    if (!ok || !j.table_id) { setErr(j.error ?? t("That didn't work · try again")); return; }
    setTables((itemText) => [{ id: j.table_id, name, row_count: j.added }, ...(itemText ?? [])]); setBuiltFor((b) => ({ ...b, [j.table_id]: icpRow.id }));
    setSrc("table"); await open(j.table_id);
  };
  // ABM's own suggestions for the plan's ICPs not searched yet: priced first, searched only when asked.
  const unsearched = useMemo(() => { const done = fitsSearched(s.sync); return (plan ?? []).filter((r) => !done.has(r.id) && (r.fields.industries?.length || r.fields.offer?.trim())); }, [plan, s.sync]);
  const asking = !!s.sync?.fitsAsked;
  useEffect(() => { if (!asking) return; return everyVisible(() => void flow.refresh(), 5000); }, [asking]);
  const askFits = async () => { setSrc(null); await flow.askFits(unsearched.map((r) => r.id)); };
  const toggle = (k: string) => setPicked((p) => (p.includes(k) ? p.filter((x) => x !== k) : [...p, k]));
  const hasFit = !!shown?.some((r) => r.fit !== undefined);
  const all = !!shown?.length && shown.every((r) => picked.includes(r.key));

  return (
    <div className="col" style={{ gap: 16 }}>
      {/* Plan your accounts: one compact row of ways in; setup keeps the picture cards. */}
      {onUse ? <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
        <div className="chips" role="tablist" aria-label={t("Find companies")}>
          {left.length > 0 && <button role="tab" aria-selected={way === "suggested"} className={way === "suggested" ? "on" : ""} onClick={() => setSrc("suggested")}>{t("Suggested")} <span className="dim">{left.length}</span></button>}
          <button role="tab" aria-selected={way === "fit"} className={way === "fit" ? "on" : ""} onClick={() => setSrc("fit")}>{t("Fit your ICP")}</button>
          <button role="tab" aria-selected={way === "table"} className={way === "table" ? "on" : ""} onClick={() => setSrc("table")}>{t("From a table")}</button>
        </div>
        <span className="grow" />{extra}
      </div> : <div className="ob-ways ob-ways3">
        <button type="button" className={`ob-way ${way === "fit" ? "on" : ""}`} onClick={() => setSrc("fit")}><Icon name="building" size={18} /><b>{t("Companies that fit")}</b>{!left.length && <span className="tiny" style={{ color: "var(--acc)", fontWeight: 500 }}>{t("Recommended")}</span>}
          <span className="small dim">{est ? (est.about ? t("About {value1} match your ICP", { value1: est.about.toLocaleString("en-US") }) : t("None match yet: widen your ICP")) : t("From your ICP")}</span></button>
        <button type="button" className={`ob-way ${way === "table" ? "on" : ""}`} onClick={() => setSrc("table")}><Icon name="layers" size={18} /><b>{t("One of your tables")}</b>
          <span className="small dim">{tables?.length ? t("{length} in Outbound: Plan a list, Find companies or a list you brought", { length: tables.length }) : t("Lists you build or bring in Outbound")}</span></button>
        {left.length > 0 && <button type="button" className={`ob-way ${way === "suggested" ? "on" : ""}`} onClick={() => setSrc("suggested")}><Icon name="radar" size={18} /><b>{t("Suggested by ABM")}</b><span className="tiny" style={{ color: "var(--acc)", fontWeight: 500 }}>{t("Recommended")}</span>
          <span className="small dim">{tn(left.length, "{count} company:", "{count} companies:")} {from(s.finds.filter((f) => left.some((r) => r.key === f.id)))}</span></button>}
      </div>}

      {isLive() && (asking || unsearched.length > 0 || s.sync?.fitsErr) && <div className="ob-next ob-card">
        <span className="grow col" style={{ gap: 2 }}><b>{asking ? t("Finding companies that fit…") : tn(FIT_SEARCH * unsearched.length, "{count} company that fit, checked for you", "{count} companies that fit, checked for you")}</b>
          <span className="small dim">{asking ? t("They show under Suggested when done") : s.sync?.fitsErr && !unsearched.length ? t("Didn't work: {fitsErr}", { fitsErr: s.sync.fitsErr }) : t("{value1} · each checked for fit · nothing picked for you{value2}", { value1: unsearched.map((r) => r.name).join(" · "), value2: s.sync?.fitsErr ? t(" · last try didn't work: {fitsErr}", { fitsErr: s.sync.fitsErr }) : "" })}</span></span>
        {!asking && unsearched.length > 0 && <button className="btn" onClick={() => void askFits()}>{t("Find {value} companies · about {value2}", { value: FIT_SEARCH * unsearched.length, value2: money(FIT_SEARCH_USD * unsearched.length) })}</button>}</div>}
      {way === "fit" && !rows && (plan?.length ?? 0) > 1 && <div className="chips" role="tablist" aria-label="ICP">
        {plan!.map((r) => <button key={r.id} role="tab" aria-selected={icpRow?.id === r.id} className={icpRow?.id === r.id ? "on" : ""} onClick={() => setIcpId(r.id)}>{r.name}</button>)}</div>}
      {way === "fit" && !rows && <div className="ob-next ob-card">
        <span className="grow col" style={{ gap: 2 }}><b>{est && !est.about ? t("No companies match yet") : tn(size, "{count} company that fit", "{count} companies that fit")}</b><span className="small dim">{est ? (est.about ? t("About {value1} match · about {value2} · they land in a table you can open in Outbound", { value1: est.about.toLocaleString("en-US"), value2: cents(est.credits) }) : t("Fewer job titles, industries or countries find more")) : t("Counting who fits…")}</span></span>
        {est && est.about === 0 ? <Link className="btn primary" href="/company/icp">{t("Widen your ICP")}</Link>
          : <button className="btn primary" disabled={busy || !searchable(icp)} onClick={build}>{busy ? t("Building…") : t("Build the list")}</button>}</div>}
      {way === "table" && <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <select className="input" style={{ width: 320 }} value={tableId} onChange={(e) => e.target.value && open(e.target.value)} aria-label={t("Your tables")}>
          <option value="">{tables === null ? t("Loading…") : tables.length ? t("Pick a table") : t("No tables yet")}</option>
          {(tables ?? []).map((itemText) => <option key={itemText.id} value={itemText.id}>{t("{name} · {row_count} rows", { name: itemText.name, row_count: itemText.row_count })}</option>)}</select>
        <span className="small dim">{t("or build one in Outbound, then pick it here:")}</span>
        <Link className="btn small ghost" href="/outbound/plan" target="_blank">{t("Plan a list")}</Link><Link className="btn small ghost" href="/outbound/search?kind=companies" target="_blank">{t("Find companies")}</Link><Link className="btn small ghost" href="/outbound/find?tab=list" target="_blank">{t("Bring a list")}</Link>
      </div>}
      {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{tx(err)}</span>}

      {(way === "suggested" || (rows && way !== "fit") || (rows && way === "fit")) && shown && (shown.length === 0 ? <div className="ob-next ob-card"><span className="grow col" style={{ gap: 2 }}><b>{rows?.length ? t("Every company here is already on your list or proposed") : t("No companies with a website in this table")}</b><span className="small dim">{rows?.length ? t("Pick another table, or find new ones from your ICP.") : t("ABM needs each company’s website. Pick another table, or build the list from your ICP.")}</span></span><button className="btn primary" onClick={() => { setRows(null); setTableId(""); setSrc("fit"); }}>{t("Build from my ICP")}</button></div> : <>
        <div className="tcard" style={{ maxHeight: 520, overflowY: "auto" }}><table className="dt ah">
          <thead><tr><th style={{ width: 28 }}><input type="checkbox" aria-label={t("Pick all")} checked={all} onChange={(e) => setPicked(e.target.checked ? shown.map((r) => r.key) : [])} /></th><th>{t("Company")}</th><th className="num" style={{ width: 100 }}>{t("Employees")}</th><th style={{ width: 200 }}>{t("Industry")}</th>{hasFit && <th style={{ width: 120 }} title={t("How well it matches who you sell to")}>{t("Fit")}</th>}</tr></thead>
          <tbody>{shown.map((r) => { const w = r.fit === undefined ? null : FIT[fitWord(r.fit)]; return (
            <tr key={r.key} className={w && w[1] === "Poor fit" ? "muted" : ""}>
              <td><input type="checkbox" aria-label={t("Pick {name}", { name: r.name })} checked={picked.includes(r.key)} onChange={() => toggle(r.key)} /></td>
              <td className="wrap"><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={r.domain} name={r.name} size={16} /><b>{r.name}</b><span className="tiny dim">{r.domain}</span>{(plan?.length ?? 0) > 1 && <IcpTags ids={r.icps} all={allIcps} />}</span>
                {r.why && <div className="tiny dim clamp2" style={{ marginTop: 2, paddingLeft: 24 }}>{r.why}</div>}</td>
              <td className="num">{r.employees ? r.employees.toLocaleString("en-US") : <span className="dim">–</span>}</td>
              <td>{r.industry || <span className="dim">–</span>}</td>
              {hasFit && <td>{w ? <Status tone={w[0]}>{tx(w[1])}</Status> : <span className="dim">–</span>}</td>}
            </tr>); })}</tbody>
        </table></div>
        <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>
          <span className={`small ${!onUse && picked.length && picked.length !== want ? "" : "dim"}`}>{t("{length} picked{value}", { length: picked.length, value: onUse ? "" : t(" · aim for {want}", { want }) })}{tableId && way === "table" ? <> · <Link href={`/outbound/t/${tableId}`} target="_blank">{t("Open the table")}</Link></> : null}</span>
          <button className={`btn ${onUse ? "" : "primary"}`} disabled={!picked.length} onClick={() => { const out = shown.filter((r) => picked.includes(r.key)).map((r) => ({ key: r.key, name: r.name, domain: r.domain, employees: r.employees, industry: r.industry, why: r.why, fit: r.fit, signal: r.signal, icps: r.icps })); if (onUse) { onUse(out); setPicked([]); } else flow.useAccounts(out); }}>{onUse ? t("Propose {length} to sales", { length: picked.length }) : t("Use {length} as target accounts", { length: picked.length })}</button>
        </div>
      </>)}
    </div>
  );
}
