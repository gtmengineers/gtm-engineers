"use client";
// Budgets (the mock agreed 19 Nov): Settings › Plan & usage › Budgets (the wallet, one row per budget, Make a
// budget in the side panel), the "from <budget> · $X left" line on paid buttons with Pay from, and Ask for more when a
// budget is used up. Dollars everywhere.
import { useCallback, useEffect, useState } from "react";
import { Drawer } from "@/components/shell";
import { Icon } from "@/components/icons";
import { AgentMark } from "@/components/agent-mark";
import { Empty, ErrorLine, Status } from "@/components/ui";
import { sharedJson } from "@/lib/poll";
import { WalletCard } from "@/components/wallet";
import { walletOn } from "@/lib/mode";
import { post, usd } from "@/components/budget-ask";
export { AskForMore, usd } from "@/components/budget-ask";

type Budget = { id: string; name: string; limitUsd: number | null; alertPct: number; everyone: boolean; people: string[]; areas: string[]; isDefault: boolean; adCapUsd: number | null; paused: boolean; catchAll: boolean; spentUsd: number; extraUsd: number; leftUsd: number | null; pct: number | null };
type Req = { id: string; name: string; email: string; budget_name: string; amount_usd: string; why: string };
type Data = { admin: boolean; wallet: { usd: number; spentUsd: number }; resets: string; budgets: Budget[]; requests: Req[]; team: { email: string; name: string; role: string }[] };
export const AREAS: [string, string][] = [["creatives", "Creatives"], ["search", "Search & AI"], ["social", "LinkedIn"], ["outbound", "Outbound"], ["pr", "PR & Media"], ["abm", "ABM"], ["newsletter", "Newsletter"]];
const AREA_NAME = Object.fromEntries(AREAS) as Record<string, string>;
const CREDIT_USD = 0.01;


/** Settings › Plan & usage › Budgets. */
export function BudgetsPanel() {
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState(""); const [edit, setEdit] = useState<Budget | "new" | null>(null); const [menu, setMenu] = useState<string | null>(null);
  const [declining, setDeclining] = useState<string | null>(null); const [note, setNote] = useState("");
  const load = useCallback(() => fetch("/api/budgets", { cache: "no-store" }).then((r) => r.json()).then((j) => j.error ? setErr(j.error) : setD(j)).catch(() => setErr("Couldn't load budgets")), []);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => { if (!menu) return; const c = () => setMenu(null); addEventListener("click", c); return () => removeEventListener("click", c); }, [menu]);
  const act = async (body: object) => { setErr(""); try { await post(body); await load(); } catch (e) { setErr((e as Error).message); } };
  if (!d) return err ? <ErrorLine>{err}</ErrorLine> : <p className="small dim">Loading…</p>;
  const who = (b: Budget) => b.everyone ? "Everyone" : b.people.map((e) => d.team.find((t) => t.email === e)?.name || e.split("@")[0]).join(", ");
  return (
    <div className="col" style={{ gap: 18 }}>
      {err && <ErrorLine>{err}</ErrorLine>}
      <WalletCard />

      {d.requests.length > 0 && d.admin && <div className="col" style={{ gap: 8 }} id="requests">
        <b className="small">Asking for more</b>
        {d.requests.map((r) => <div key={r.id} className="bud-req">
          <span className="grow small"><b>{r.name || r.email}</b> asks for {usd(Number(r.amount_usd))} more in <b>{r.budget_name}</b>{r.why ? <span className="dim"> · “{r.why}”</span> : null}</span>
          <span className="row" style={{ gap: 6 }}>
            <button className="btn small primary" onClick={() => act({ action: "decide", id: r.id, choice: "give" })} title="More for this month only">Give {usd(Number(r.amount_usd))} once</button>
            <button className="btn small" onClick={() => act({ action: "decide", id: r.id, choice: "raise" })} title={`Adds ${usd(Number(r.amount_usd))} to the monthly limit`}>Raise the limit</button>
            <button className="btn small ghost" onClick={() => { setDeclining(declining === r.id ? null : r.id); setNote(""); }}>Decline</button>
          </span>
          {declining === r.id && <span className="row" style={{ gap: 6, width: "100%" }}><input className="input" style={{ flex: 1 }} autoFocus aria-label="A note for them" placeholder="A note for them (optional)" value={note} onChange={(e) => setNote(e.target.value)} /><button className="btn small" onClick={() => { setDeclining(null); void act({ action: "decide", id: r.id, choice: "decline", note }); }}>Decline</button></span>}
        </div>)}
      </div>}

      <div className="spread"><b>Budgets</b>{d.admin && <button className="btn small primary" onClick={() => setEdit("new")}><Icon name="plus" size={13} />Make a budget</button>}</div>
      {d.budgets.length === 0 ? <Empty icon="bars" title="No budgets yet" text={walletOn() ? "Give a team or a person a monthly limit from the wallet." : "Give a team or a person a monthly limit."} /> : (
        <div className="tcard"><table className="dt bud-table">
          <thead><tr><th>Budget</th><th>Who can use it</th><th>For</th><th className="num">Monthly limit</th><th className="num">Spent</th><th className="num">Left</th>{d.admin && <th />}</tr></thead>
          <tbody>{d.budgets.map((b) => {
            const warn = b.pct !== null && b.pct >= b.alertPct;
            return <tr key={b.id} className={b.paused ? "muted" : ""}>
              <td><b>{b.name}</b>{b.catchAll && <span className="tiny dim" title="Made for every company; it pays for anything no other budget covers"> · default</span>}{b.paused && <Status tone="mute">Paused</Status>}{b.isDefault && !b.catchAll && <span className="tiny dim"> · first choice</span>}</td>
              <td className="small">{who(b)}</td>
              <td><span className="row" style={{ gap: 6, flexWrap: "wrap" }}>{b.areas.length ? b.areas.map((a) => <span key={a} className="row tiny" style={{ gap: 4 }}><AgentMark agent={a} size={14} />{AREA_NAME[a] ?? a}</span>) : <span className="small">Everything</span>}</span></td>
              <td className="num">{b.limitUsd === null ? <span className="dim">No limit</span> : <span title={b.extraUsd ? `Plus ${usd(b.extraUsd)} given this month` : undefined}>{usd(b.limitUsd)}{b.extraUsd ? <span className="tiny dim"> +{usd(b.extraUsd)}</span> : null}</span>}</td>
              <td className="num">{usd(b.spentUsd)}</td>
              <td className="num" style={{ color: warn ? "var(--wa, #b4530a)" : undefined }}>{b.leftUsd === null ? <span className="dim">{walletOn() ? "From the wallet" : "No limit"}</span> : `${usd(b.leftUsd)} left${warn ? ` · ${b.pct}%` : ""}`}</td>
              {d.admin && <td style={{ width: 36, position: "relative" }}><button className="btn ghost small" aria-label={`More for ${b.name}`} onClick={(e) => { e.stopPropagation(); setMenu(menu === b.id ? null : b.id); }}><Icon name="dots" size={14} /></button>
                {menu === b.id && <div className="bud-menu" onClick={(e) => e.stopPropagation()}>
                  <button onClick={() => { setEdit(b); setMenu(null); }}>Edit</button>
                  {!b.catchAll && <button onClick={() => { setMenu(null); void act({ action: "pause", id: b.id, paused: !b.paused }); }}>{b.paused ? "Resume" : "Pause"}</button>}
                  {!b.catchAll && <button className="bad" onClick={() => { setMenu(null); void act({ action: "delete", id: b.id }); }}>Delete</button>}
                </div>}</td>}
            </tr>;
          })}</tbody></table></div>)}
      <OldLimit />
      <p className="tiny dim" style={{ margin: 0 }} title="Ad spend on LinkedIn and Meta stays on your card; budgets cover our work only">Limits reset on {d.resets}. {walletOn() ? <>What a budget doesn&apos;t spend stays in your wallet. </> : null}Ad spend stays on your card.</p>
      {edit && <BudgetEditor b={edit === "new" ? null : edit} team={d.team} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); void load(); }} />}
    </div>
  );
}

/** Make a budget / Edit: name, monthly limit, alert, who, areas, first choice. */
function BudgetEditor({ b, team, onClose, onSaved }: { b: Budget | null; team: Data["team"]; onClose: () => void; onSaved: () => void }) {
  const [name, setName] = useState(b?.name ?? ""); const [limit, setLimit] = useState(b?.limitUsd === null || b?.limitUsd === undefined ? "" : String(b.limitUsd));
  const [alert, setAlert] = useState(b?.alertPct ?? 80); const [everyone, setEveryone] = useState(b?.everyone ?? false); const [people, setPeople] = useState<string[]>(b?.people ?? []);
  const [areas, setAreas] = useState<string[]>(b?.areas ?? []); const [def, setDef] = useState(b?.isDefault ?? false);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const catchAll = !!b?.catchAll;
  const toggle = (xs: string[], x: string) => xs.includes(x) ? xs.filter((y) => y !== x) : [...xs, x];
  const save = async () => {
    setBusy(true); setErr("");
    try { await post({ action: "save", budget: { id: b?.id, name, limitUsd: limit.trim() === "" ? null : Number(limit), alertPct: alert, everyone, people, areas, adCapUsd: b?.adCapUsd ?? null, isDefault: def } }); onSaved(); }
    catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  return (
    <Drawer onClose={onClose}>
      <div className="spread"><b>{b ? `Edit ${b.name}` : "Make a budget"}</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      {!catchAll && <label className="small col" style={{ gap: 4 }}>Name<input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="Q1 launch" /></label>}
      {catchAll && <span className="small dim">Everything else pays for anything no other budget covers. Give it a limit to make people use a named budget.</span>}
      <label className="small col" style={{ gap: 4 }} title={limit ? "Resets on the 1st, New York time" : "Empty: no limit, it draws on the wallet"}>Monthly limit
        <span className="row" style={{ gap: 6 }}>$<input className="input" inputMode="decimal" value={limit} onChange={(e) => setLimit(e.target.value.replace(/[^0-9.]/g, ""))} placeholder="No limit" style={{ flex: 1 }} /></span></label>
      <label className="small col" style={{ gap: 4 }} title="The people on the budget and the admins see it on Home, and Work shows a card">Alert me at
        <select className="input" value={alert} onChange={(e) => setAlert(Number(e.target.value))}>{[50, 70, 80, 90, 100].map((n) => <option key={n} value={n}>{n}%</option>)}</select></label>
      {!catchAll && <>
        <div className="small col" style={{ gap: 6 }}>Who can use it
          <div className="chips apchips" style={{ flexWrap: "wrap" }}>
            <button className={everyone ? "on" : ""} onClick={() => setEveryone(!everyone)} title="Also covers people who join later">Everyone</button>
            {!everyone && team.map((t) => <button key={t.email} className={people.includes(t.email) ? "on" : ""} onClick={() => setPeople(toggle(people, t.email))}>{people.includes(t.email) ? "✓ " : ""}{t.name || t.email}</button>)}
          </div></div>
        <div className="small col" style={{ gap: 6 }}>For
          <div className="chips apchips" style={{ flexWrap: "wrap" }}>
            <button className={areas.length === 0 ? "on" : ""} onClick={() => setAreas([])}>Everything</button>
            {AREAS.map(([k, l]) => <button key={k} className={areas.includes(k) ? "on" : ""} onClick={() => setAreas(toggle(areas, k))}><span className="row" style={{ gap: 5 }}><AgentMark agent={k} size={14} />{l}</span></button>)}
          </div></div>
        <label className="row small" style={{ gap: 8 }} title="When two budgets fit a person and an area, this one pays first"><input type="checkbox" checked={def} onChange={(e) => setDef(e.target.checked)} />First choice for these people in these areas</label>
      </>}
      {err && <p className="small" role="alert" style={{ color: "var(--er)", margin: 0 }}>{err}</p>}
      <span className="row" style={{ gap: 8 }}><button className="btn primary" disabled={busy} onClick={save}>{busy ? "Saving…" : b ? "Save" : "Make budget"}</button><button className="btn ghost" onClick={onClose}>Cancel</button></span>
    </Drawer>
  );
}

/** On a paid button: "from Ads · $130 left ▾"; the menu switches which budget this area pays from. Only shows once the
 *  company has a named budget (with just Everything else there is nothing to say). */
export function PayFrom({ area }: { area: string }) {
  const [d, setD] = useState<{ budget: { id: string; name: string; leftUsd: number | null } | null; options: { id: string; name: string; leftUsd: number | null }[]; named: boolean } | null>(null);
  const [open, setOpen] = useState(false);
  const load = useCallback(() => sharedJson(`/api/budgets?area=${area}`, 20_000).then(setD).catch(() => {}), [area]);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => { if (!open) return; const c = () => setOpen(false); addEventListener("click", c); return () => removeEventListener("click", c); }, [open]);
  if (!d?.named || !d.budget) return null;
  // "Everything else" is the catch-all: it reads as the wallet, not a budget name.
  const say = (x: { name: string; leftUsd: number | null }) => x.name === "Everything else" ? "the wallet" : `${x.name} budget`;
  const left = (x: { leftUsd: number | null }) => x.leftUsd === null ? "no limit" : `${usd(x.leftUsd)} left`;
  return (
    <span className="bud-pay" onClick={(e) => e.stopPropagation()}>
      <button type="button" className="linkbtn tiny" onClick={() => setOpen(!open)} title="Which budget pays">from {say(d.budget)}{d.budget.leftUsd !== null ? ` · ${left(d.budget)}` : ""} ▾</button>
      {open && <span className="bud-menu" role="menu">{d.options.map((o) => <button key={o.id} role="menuitemradio" aria-checked={o.id === d.budget!.id} onClick={async () => { setOpen(false); try { await post({ action: "pay_from", area, budget_id: o.id }); } catch { /* shown on the next run */ } await fetch(`/api/budgets?area=${area}`, { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => {}); }}>
        {o.id === d.budget!.id ? "✓ " : ""}{say(o)}<span className="dim"> · {left(o)}</span></button>)}</span>}
    </span>
  );
}

/** A whole-company spend limit set before budgets: still applies, so it's shown here with Remove (budgets replace it). */
function OldLimit() {
  const [l, setL] = useState<{ limit: number | null; can_set: boolean } | null>(null);
  useEffect(() => { fetch("/api/credits/limit", { cache: "no-store" }).then((r) => r.json()).then(setL).catch(() => {}); }, []);
  if (!l?.limit) return null;
  return <div className="bud-req"><span className="grow small">A company-wide limit of <b>{usd(l.limit * CREDIT_USD)}</b> a month, set before budgets, still applies.</span>
    {l.can_set && <button className="btn small" onClick={async () => { await fetch("/api/credits/limit", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ credits: null }) }).catch(() => {}); setL({ ...l, limit: null }); }}>Remove it</button>}</div>;
}
