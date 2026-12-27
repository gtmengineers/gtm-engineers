"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Settings › Spend & budgets (Wallet & budgets with WALLET=on) and Settings › Developers for a real company. Wallet: balance, this month, asks to answer, budgets (make, edit, pause,
// delete). Developers: API keys, each naming the budget its runs pay from. Reads /api/budgets, /api/wallet/topup and
// /api/outbound/apikeys; nothing here is demo data.
import { keepRead, lastRead } from "@/lib/last-read";
import { useCallback, useEffect, useState } from "react";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Bar, Card, Done, Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";

type Budget = { id: string; name: string; limitUsd: number | null; alertPct: number; everyone: boolean; people: string[]; areas: string[]; isDefault?: boolean; adCapUsd?: number | null; paused: boolean; catchAll: boolean; spentUsd: number; extraUsd: number; leftUsd: number | null; pct: number | null };
type Ask = { id: string; name: string; email: string; budget_name: string; amount_usd: string; why: string };
type Data = { admin: boolean; walletOn?: boolean; lastMonthUsd?: number; byAgent?: { agent: string; usd: number; runs: number }[]; wallet: { usd: number; spentUsd: number }; resets: string; budgets: Budget[]; requests: Ask[]; team: { email: string; name: string; role: string }[] };

const AREAS: [string, string][] = [["search", msg("Search & AI answers")], ["abm", "ABM"], ["outbound", msg("Outbound")], ["linkedin", "LinkedIn"], ["newsletter", msg("Newsletter")], ["creatives", msg("Creatives")], ["pr", msg("PR & Media")], ["ads", msg("Ads")], ["chief", msg("Chief of staff")]];
const usd = (n: number) => `$${n.toLocaleString("en-US", { minimumFractionDigits: n % 1 ? 2 : 0, maximumFractionDigits: 2 })}`;
const input = "h-10 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring";
async function post(url: string, body: object) {
  const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok) throw new Error(j.error ?? t("That didn't work · try again"));
  return j;
}
function useJson<T>(url: string) {
  const [d, setD] = useState<T | null>(() => lastRead<T>(url)); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(url, { cache: "no-store" }).then(async (r) => { const j = await r.json(); if (!r.ok) throw new Error(j.error ?? t("Couldn't load your wallet. Refresh to try again.")); keepRead(url, j); setD(j); setErr(""); }).catch((e) => setErr(e.message)), [url]);
  useEffect(() => { void load(); }, [load]);
  return { d, err, load };
}

export function LiveWallet() {
  const { d, err, load } = useJson<Data>("/api/budgets");
  const [edit, setEdit] = useState<Partial<Budget> | null>(null);
  const [msg, setMsg] = useState(""); const [fail, setFail] = useState("");
  const act = async (body: object, done: string) => { setFail(""); try { await post("/api/budgets", body); setMsg(done); await load(); window.dispatchEvent(new Event("wallet:changed")); } catch (e) { setFail((e as Error).message); } };
  if (!d) return err ? <LoadFailed what={t("your wallet")} onRetry={() => void load()} /> : <Skeleton rows={4} />;
  if (err) return <Warn>{tx(err)}</Warn>;
  const named = d.budgets.filter((b) => !b.catchAll);
  return (
    <>
      {d.walletOn ? (
        <Group title={t("Wallet")}>
          <Row label={t("Balance")} value={usd(d.wallet.usd)} sub={d.wallet.usd <= 0.05 ? t("Add money to keep paid work going") : t("Budgets reset {value1} · the wallet carries over", { value1: d.resets })} />
          <Row label={t("Spent this month")} value={usd(d.wallet.spentUsd)} sub={t("Every run with its cost is in Activity")} />
          <Row label={t("Add money")} sub={t("Need more? Ask us to top up.")} />
        </Group>
      ) : (
        // Spend: what runs cost on your own accounts and keys; nothing is paid to us.
        <Group title={t("Spend")}>
          <Row label={t("This month")} value={usd(d.wallet.spentUsd)} sub={t("Billed by each provider to your own account · budgets reset {value1}", { value1: d.resets })} />
          <Row label={t("Last month")} value={usd(d.lastMonthUsd ?? 0)} />
          {(d.byAgent ?? []).map((a) => a.agent === "ai-machines"
            ? <Row key={a.agent} label={t("AI machines")} value={usd(a.usd)} sub={t("{value1} hours this month · Settings › Your AI", { value1: a.runs })} />
            : <Row key={a.agent} label={tx(AREAS.find((x) => x[0] === a.agent)?.[1] ?? a.agent)} value={usd(a.usd)} sub={tn(a.runs, "{count} run this month", "{count} runs this month")} />)}
          <Row label={t("Every run")} sub={t("Each run with what it cost is in Activity")} />
        </Group>
      )}
      {fail && <Warn>{tx(fail)}</Warn>}
      {msg && <Done>{msg}</Done>}
      {d.admin && d.requests.map((r) => (
        <Card key={r.id} title={t("{value1} asks {value2} more on {value3}", { value1: r.name || r.email, value2: usd(Number(r.amount_usd)), value3: r.budget_name })}
          footer={<><Primary label={t("Give {value1} once", { value1: usd(Number(r.amount_usd)) })} onClick={() => void act({ action: "decide", id: r.id, choice: "give" }, t("Gave {value1} for this month", { value1: usd(Number(r.amount_usd)) }))} />
            <Primary label={t("Raise the limit")} variant="secondary" onClick={() => void act({ action: "decide", id: r.id, choice: "raise" }, t("Raised {value1} by {value2} a month", { value1: r.budget_name, value2: usd(Number(r.amount_usd)) }))} />
            <Primary label={t("Decline")} variant="ghost" onClick={() => void act({ action: "decide", id: r.id, choice: "decline" }, t("Declined"))} /></>}>
          {r.why ? <Line>“{r.why}”</Line> : <Line>{t("No reason given.")}</Line>}
        </Card>
      ))}
      {edit && <BudgetForm b={edit} team={d.team} onCancel={() => setEdit(null)} onSave={async (b) => { await post("/api/budgets", { action: "save", budget: b }); setEdit(null); setMsg(t("Saved {value1}", { value1: b.name || t("the budget") })); await load(); }} />}
      <Group title={t("Budgets")} action={d.admin && !edit ? <Primary label={t("New budget")} variant="ghost" onClick={() => setEdit({ alertPct: 80, everyone: true, areas: [] })} /> : undefined}>
        {d.budgets.map((b) => {
          const cap = b.limitUsd === null ? null : b.limitUsd + b.extraUsd;
          const state = b.pct !== null && b.pct >= 100 ? t("Used up · ") : b.pct !== null && b.pct >= b.alertPct ? t("At {value1}% · ", { value1: b.pct }) : "";
          const who = b.everyone ? t("Everyone") : b.people.join(", ");
          const where = b.areas.length ? b.areas.map((a) => tx(AREAS.find((x) => x[0] === a)?.[1] ?? a)).join(", ") : t("Every agent");
          return (
            <Row key={b.id} label={b.catchAll ? (d.walletOn ? t("Everything else (the wallet)") : t("Everything else")) : `${b.name}${b.paused ? t(" · paused") : ""}`} sub={`${state}${who} · ${where}`}>
              <span className="flex w-full items-center gap-3 sm:w-56">
                {cap !== null ? <Bar value={b.spentUsd} max={Math.max(cap, 0.01)} tone={b.pct !== null && b.pct >= 100 ? "red" : b.pct !== null && b.pct >= b.alertPct ? "amber" : "blue"} /> : <span className="flex-1" />}
                <span className="shrink-0 text-body-2-medium text-text-primary tabular-nums">{usd(b.spentUsd)}{cap !== null ? t(" of {value1}", { value1: usd(cap) }) : t(" · no limit")}</span>
              </span>
              {d.admin && <span className="flex gap-1">
                <Primary label={t("Edit budget")} variant="ghost" onClick={() => setEdit(b)} />
                {!b.catchAll && <Primary label={b.paused ? t("Resume") : t("Pause")} variant="ghost" onClick={() => void act({ action: "pause", id: b.id, paused: !b.paused }, b.paused ? t("{value1} is on again", { value1: b.name }) : t("{value1} paused · what pays from it stops until you turn it on again", { value1: b.name }))} />}
                {!b.catchAll && <ConfirmButton label={t("Delete budget")} question={t("Delete {value1}?", { value1: b.name })} onConfirm={() => void act({ action: "delete", id: b.id }, t("Deleted {value1} · its runs pay from the next budget that fits, or Everything else", { value1: b.name }))} />}
              </span>}
            </Row>
          );
        })}
      </Group>
      {!named.length && d.admin && <Line className="text-text-tertiary">{t("Make a budget to give a person or an agent its own monthly limit. Work shows a card at the alert level and when it's used up.")}</Line>}
    </>
  );
}

function BudgetForm({ b, team, onSave, onCancel }: { b: Partial<Budget>; team: Data["team"]; onSave: (b: { name: string } & Record<string, unknown>) => Promise<void>; onCancel: () => void }) {
  const [name, setName] = useState(b.catchAll ? msg("Everything else") : b.name ?? "");
  const [limit, setLimit] = useState(b.limitUsd === null || b.limitUsd === undefined ? "" : String(b.limitUsd));
  const [alert, setAlert] = useState(String(b.alertPct ?? 80));
  const [everyone, setEveryone] = useState(b.everyone ?? true);
  const [people, setPeople] = useState<string[]>(b.people ?? []);
  const [areas, setAreas] = useState<string[]>(b.areas ?? []);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const flip = (list: string[], x: string) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);
  const chip = (on: boolean) => `h-8 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ${on ? "bg-accent-500 text-white ring-accent-500" : "bg-background-secondary-default text-text-secondary ring-border-button-default"}`;
  return (
    <Card title={b.id ? t("Edit {value1}", { value1: b.catchAll ? t("Everything else") : b.name }) : t("New budget")} footer={<>
      <Primary label={t("Save budget")} busy={busy} disabled={busy || (!b.catchAll && !name.trim())} onClick={async () => { setBusy(true); setErr(""); try { await onSave({ id: b.id, name, limitUsd: limit === "" ? null : Number(limit), alertPct: Number(alert), everyone, people, areas, isDefault: b.isDefault, adCapUsd: b.adCapUsd }); } catch (e) { setErr((e as Error).message); } setBusy(false); }} />
      <Primary label={t("Cancel")} variant="ghost" onClick={onCancel} /></>}>
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Name")}</span><input className={input} value={name} disabled={b.catchAll} onChange={(e) => setName(e.target.value)} placeholder={t("e.g. Events")} /></label>
        <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Per month ($)")}</span><input className={input} inputMode="decimal" value={limit} onChange={(e) => setLimit(e.target.value.replace(/[^0-9.]/g, ""))} placeholder={t("No limit")} /></label>
        <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Alert at (%)")}</span><input className={input} inputMode="numeric" value={alert} onChange={(e) => setAlert(e.target.value.replace(/[^0-9]/g, ""))} /></label>
      </div>
      {!b.catchAll && <>
        <div className="flex flex-col gap-1.5 pt-3"><span className="text-body-2-medium text-text-secondary">{t("Who can use it")}</span>
          <div className="flex flex-wrap gap-1.5"><button type="button" className={chip(everyone)} onClick={() => setEveryone(true)}>{t("Everyone")}</button>
            {team.map((m) => <button key={m.email} type="button" className={chip(!everyone && people.includes(m.email))} onClick={() => { setEveryone(false); setPeople(flip(people, m.email)); }}>{m.name || m.email}</button>)}</div></div>
        <div className="flex flex-col gap-1.5 pt-3"><span className="text-body-2-medium text-text-secondary">{t("Which agents")}</span>
          <div className="flex flex-wrap gap-1.5"><button type="button" className={chip(!areas.length)} onClick={() => setAreas([])}>{t("All")}</button>
            {AREAS.map(([k, n]) => <button key={k} type="button" className={chip(areas.includes(k))} onClick={() => setAreas(flip(areas, k))}>{tx(n)}</button>)}</div></div>
      </>}
      {err && <div className="pt-3"><Warn>{tx(err)}</Warn></div>}
    </Card>
  );
}

type Key = { id: string; name: string; role: string; prefix: string; expires_at: string | null; revoked_at: string | null; last_used_at: string | null; created_by: string | null; budget_id: string | null; budget_name: string | null };
const day = (s: string | null) => (s ? new Date(s).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : null);

export function LiveDevelopers() {
  const keys = useJson<{ keys: Key[] }>("/api/outbound/apikeys");
  const bud = useJson<Data>("/api/budgets");
  const [name, setName] = useState(""); const [role, setRole] = useState("read"); const [pays, setPays] = useState("");
  const [token, setToken] = useState(""); const [copied, setCopied] = useState(false);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false); const [making, setMaking] = useState(false);
  const choices = (bud.d?.budgets ?? []).filter((b) => !b.paused);
  const named = choices.some((b) => !b.catchAll);
  const say = (b: { name: string; catchAll?: boolean }) => (b.catchAll || b.name === "Everything else" ? t("The wallet") : `${b.name} budget`);
  const act = async (body: object) => { setErr(""); try { const j = await post("/api/outbound/apikeys", body); await keys.load(); return j; } catch (e) { setErr((e as Error).message); return null; } };
  if (keys.err) return <Warn>{tx(keys.err)}</Warn>;
  const live = (keys.d?.keys ?? []).filter((k) => !k.revoked_at);
  return (
    <>
      {token && <Card title={t("Your new API key")} footer={<Primary label={copied ? t("Copied") : t("Copy key")} onClick={() => { void navigator.clipboard.writeText(token).then(() => setCopied(true)); }} />}>
        <div className="flex flex-col gap-2"><code className="rounded-xl bg-background-secondary-default px-3 py-2 font-mono text-body-2-regular text-text-primary">{token.slice(0, 10)}{"•".repeat(16)}</code><Warn>{t("Copy it now. You won't see it again.")}</Warn></div>
      </Card>}
      {err && <Warn>{tx(err)}</Warn>}
      {making && <Card title={t("New API key")} footer={<>
        <Primary label={t("Make key")} busy={busy} disabled={busy || !name.trim()} onClick={async () => { setBusy(true); const j = await act({ action: "create", name, role, budget_id: pays || null }); if (j?.token) { setToken(j.token); setCopied(false); setMaking(false); setName(""); } setBusy(false); }} />
        <Primary label={t("Cancel")} variant="ghost" onClick={() => setMaking(false)} /></>}>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Name")}</span><input className={input} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("e.g. Zapier")} /></label>
          <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Can")}</span><select className={input} value={role} onChange={(e) => setRole(e.target.value)}><option value="read">{t("Read")}</option><option value="edit">{t("Read and edit")}</option></select></label>
          {named && <label className="flex flex-col gap-1.5"><span className="text-body-2-medium text-text-secondary">{t("Pays from")}</span><select className={input} value={pays} onChange={(e) => setPays(e.target.value)}><option value="">{t("Whoever made it")}</option>{choices.map((b) => <option key={b.id} value={b.id}>{say(b)}</option>)}</select></label>}
        </div>
      </Card>}
      <Group title={t("API keys")} action={!making ? <Primary label={t("New key")} variant="ghost" onClick={() => { setMaking(true); setToken(""); }} /> : undefined}>
        {live.map((k) => (
          <Row key={k.id} label={k.name} sub={`${k.role === "edit" ? t("Read and edit") : t("Read only")} · ${k.expires_at ? t("expires {when}", { when: day(k.expires_at) }) : t("never expires")} · ${k.last_used_at ? t("last used {when}", { when: day(k.last_used_at) }) : t("not used yet")}${k.created_by ? t(" · made by {name}", { name: k.created_by }) : ""}`}>
            {named && <select aria-label={t("{value1} pays from", { value1: k.name })} className="h-9 rounded-lg bg-background-secondary-default px-2 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default" value={k.budget_id ?? ""} onChange={(e) => void act({ action: "budget", id: k.id, budget_id: e.target.value || null })}>
              <option value="">{t("Pays: whoever made it")}</option>{choices.map((b) => <option key={b.id} value={b.id}>{t("Pays: {value1}", { value1: say(b) })}</option>)}</select>}
            <ConfirmButton label={t("Revoke key")} question={t("Revoke {value1}? Apps using it stop working.", { value1: k.name })} onConfirm={() => void act({ action: "revoke", id: k.id })} />
          </Row>
        ))}
        {keys.d && !live.length && <Row label={t("None yet. Make one to connect a spreadsheet or another app.")} />}
      </Group>
    </>
  );
}
