"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM setup, start to end, in the Outbound setup shape (outbound-setup.tsx): the page header with the
// agent's mark, then numbered steps that fold once done (step · stephd · stepno · stepbd). 1 Who you sell to
// (Outbound's ICP form, shared) · 2 Goal · 3 Find accounts · 4 Agree with sales (and sign together) · 5 Go live.
import Link from "next/link";
import { useEffect, useState, type ReactNode } from "react";
import { CheckChips, List, Row, Status } from "@/components/ui";
import { Favicon } from "@/components/datatable";
import { Field } from "@/components/panels";
import { FxRow } from "@/components/form-grid";
import { useStore } from "@/lib/store";
import { Tags } from "./li-setup";
import { FindAccountsStep } from "./find-step";
import { MailTools } from "./mail";
import { STAGES, STAGE_LABEL, hireSign, signalsForAll } from "@/lib/abm-flow";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { StagePill } from "./ui";
import { agoLabel, useAbm } from "@/lib/abm";
import { isLive } from "@/lib/mode";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { PlanIcps, usePlanIcps } from "./who-fits";
import { Status as Say } from "@/components/agent-frame/ui";

const HOW = msg("About 15 minutes. You pick about 10 accounts with sales, ABM warms them (you approve each ad, page and message), hot accounts go to the rep.");
const STEPS = [msg("Your ICP"), msg("Goal for the quarter"), msg("Find accounts"), msg("Agree with sales"), msg("Connect tools and go live")] as const;
type N = 1 | 2 | 3 | 4 | 5;

function Step({ n, open, done, hint, onOpen, children }: { n: N; open: boolean; done: boolean; hint?: ReactNode; onOpen?: () => void; children: ReactNode }) {
  return (
    <section className={`step ${!open && !done ? "off" : ""}`}>
      {onOpen
        ? <button type="button" className="stephd w-full cursor-pointer text-start" aria-expanded={open} onClick={onOpen}><span className={`stepno ${done ? "done" : ""}`}>{done ? "✓" : n}</span><b className="grow">{tx(STEPS[n - 1])}</b>{hint && <span className="small dim">{typeof hint === "string" ? tx(hint) : hint}</span>}{!open && <span className="small dim">{done ? t("Edit") : t("Open")}</span>}</button>
        : <div className="stephd"><span className={`stepno ${done ? "done" : ""}`}>{done ? "✓" : n}</span><b className="grow">{tx(STEPS[n - 1])}</b>{hint && <span className="small dim">{typeof hint === "string" ? tx(hint) : hint}</span>}</div>}
      {open && <div className="stepbd">{children}</div>}
    </section>
  );
}
const Next = ({ children, note }: { children: ReactNode; note?: ReactNode }) => <div className="row" style={{ justifyContent: "flex-end", gap: 12 }}>{note && <span className="small dim">{note}</span>}{children}</div>;

// Before ABM starts, one step is open at a time and done steps can be reopened. Once it runs (Setup is in the menu),
// every step shows a tick; Who you sell to, the goal and Connect tools open to change; the list and sign-off link out.
export function AbmSetup() {
  const s = useAbmFlow(); const at = s.setup.step as N; const live = s.setup.done;
  const [view, setView] = useState<N | null>(null);
  const st = (n: N, editable = true) => live
    ? { open: view === n, done: true, onOpen: editable ? () => setView(view === n ? null : n) : undefined }
    : { open: n === at, done: n < at, onOpen: n < at ? () => flow.setupStep(n) : undefined };
  return (
    <div className="setup">
      {/* Named once (the header already says Set up ABM); the how-it-works line is a hover on the step line. */}
      <PanelTitle title={t("Set up ABM")} sub={live ? t("ABM is running · open a step to change it") : undefined}
        right={!live && !isLive() ? <button className="btn" title={t("A made-up company with ABM running, to look around first")} onClick={() => { flow.sample(); location.assign("/abm"); }}>{t("See a sample")}</button> : undefined} />
      {!live && <div className="abmsetbar" title={tx(HOW)} role="progressbar" aria-valuemin={1} aria-valuemax={5} aria-valuenow={at} aria-label={t("Step {at} of 5", { at })}>{[1, 2, 3, 4, 5].map((n) => <i key={n} className={n < at ? "done" : n === at ? "on" : ""} />)}<span className="small dim">{t("Step {at} of 5", { at })}</span></div>}
      <Step n={1} {...st(1)} hint={s.setup.signs.length ? tn(s.setup.signs.length, "{count} buying signal", "{count} buying signals") : undefined}><Step1 /></Step>
      <Step n={2} {...st(2)} hint={(at > 2 || live) && s.plan.goal.accounts ? t("{accounts} accounts · {opps} opportunities{value3}", { accounts: s.plan.goal.accounts, opps: s.plan.goal.opps, value3: s.plan.goal.budget ? ` · $${s.plan.goal.budget.toLocaleString("en-US")}` : "" }) : undefined}><Step2 /></Step>
      <Step n={3} {...st(3, false)} hint={live ? <Link href="/abm/accounts">{t("{length} target accounts", { length: s.accounts.length })}</Link> : s.setup.picked.length ? t("{length} picked", { length: s.setup.picked.length }) : undefined}><Step3 /></Step>
      <Step n={4} {...st(4, false)} hint={live ? <Link href="/abm/settings?tab=plan">{t("{value} · see the plan", { value: s.plan.signed.sales?.markedBy ? t("Marked agreed by you") : t("Agreed") })}</Link> : s.candidates.length ? tn(s.candidates.filter((c) => c.decision !== "dropped").length, "{count} account", "{count} accounts") : undefined}><Step4 /></Step>
      <Step n={5} {...st(5)} hint={live ? <ConnHint /> : undefined}><Step5 /></Step>
    </div>
  );
}

/** The signals ticked at first: hiring for the buyer's roles and pricing visits for everyone, money raised for startups. */
function signsFrom(ctx: any, hire: string): string[] {
  const itemText = `${(ctx?.offerings ?? []).join(" ")} ${ctx?.buyers ?? ""} ${ctx?.about ?? ""}`.toLowerCase();
  return [hire, t("Visited pricing"), ...(/startup|founder|funded|series|venture/.test(itemText) ? [t("Raised money")] : [])];
}
function Step1() {
  const s = useAbmFlow(); const st = useStore(); const { all, plan } = usePlanIcps();
  const fields = (plan ?? []).map((r) => r.fields);
  const hire = hireSign([...new Set(fields.flatMap((f) => f.titles ?? []))]);
  const [auto] = useState(() => !s.setup.signs.length);
  useEffect(() => { if (auto && !s.setup.signs.length && st.context && plan) flow.setSigns(signsFrom(st.context, hire)); }, [auto, st.context, plan, hire]);   // eslint-disable-line react-hooks/exhaustive-deps
  const base = signalsForAll(fields); const options = [...base, ...s.setup.signs.filter((x) => !base.includes(x))];
  // The ICPs every agent reads: this plan covers all of them unless you untick some; each edits in place.
  const saved = !!all?.length;
  return (
    <div className="col" style={{ gap: 20 }}>
      <Field group label={t("Buying signals")}><CheckChips value={s.setup.signs} onChange={(v) => flow.setSigns(v)} options={options.map((x) => ({ value: x, label: x }))} /></Field>
      <div className="col" style={{ gap: 6 }}>
        <b className="small">{all && all.length > 1 ? "ICPs" : "ICP"}</b>
        <PlanIcps onFirst={() => flow.setupStep(2)} />
      </div>
      {saved && <Next><button className="btn primary" onClick={() => flow.setupStep(2)}>{t("Save and continue")}</button></Next>}
    </div>
  );
}

function Step2() {
  const s = useAbmFlow(); const g = s.plan.goal; const reps = s.plan.reps;
  const perRep = g.perRep || 10; const suggest = Math.max(10, (reps.length || 1) * perRep);
  const tooMany = !!g.accounts && g.opps > g.accounts;
  const noLead = !s.plan.salesLead.trim();
  // Goals start blank and the user fills them; 0 means not set. Empty field = 0.
  const num = (v: string) => Math.max(0, Math.round(+v || 0));
  const noGoal = !g.accounts || !g.opps;
  const [leftEmpty, setLeftEmpty] = useState(false);   // no red before the person has typed
  useEffect(() => { flow.fixQuarter(); }, []);   // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="col" style={{ gap: 20 }}>
      <div className="small dim">{t("{quarter} · {from} to {to}", { quarter: s.plan.quarter, from: s.plan.from, to: s.plan.to })}</div>
      <FxRow label={t("Sales lead")} error={noLead && leftEmpty ? t("Add who agrees the list for sales") : undefined} hint={t("Agrees the list with you in step 4")}>
        <input key={s.plan.salesLead} className="input" style={{ maxWidth: 320 }} list="abm-people" placeholder={t("Name")} defaultValue={s.plan.salesLead} aria-label={t("Sales lead")}
          onBlur={(e) => { setLeftEmpty(!e.target.value.trim()); if (e.target.value.trim() !== s.plan.salesLead) flow.setSalesLead(e.target.value); }} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />
        <datalist id="abm-people">{[...(s.team ?? []).map((m) => m.name), ...reps].filter((n, i, x) => n && x.indexOf(n) === i).map((n) => <option key={n} value={n} />)}</datalist>
      </FxRow>
      <FxRow label={t("Sales reps")} hint={s.setup.connected.hubspot ? t("From HubSpot's owners · add or remove") : t("Type a name and press Enter · HubSpot's owners fill this once it's connected")}>
        <Tags value={reps} on={(v) => flow.setReps(v)} placeholder={t("Add a rep")} />
      </FxRow>
      {reps.length > 0 && <FxRow label={t("Reps’ work emails")} hint={t("Hand-offs reach each rep directly in Slack · without one, they go to your channel")}>
        <span className="col" style={{ gap: 6 }}>{reps.map((r) => { const e = s.team?.find((m) => m.name === r)?.email ?? "";
          return <span key={r} className="row" style={{ gap: 8 }}><span className="small" style={{ width: 120 }}>{tx(r)}</span><input spellCheck={false} autoCapitalize="none" autoCorrect="off" key={e} className="input" type="email" style={{ maxWidth: 260 }} placeholder={t("name@company.com")} defaultValue={e} aria-label={t("Work email for {r}", { r })}
            onBlur={(ev) => { if (ev.target.value.trim() !== e) flow.setRepEmail(r, ev.target.value); }} /></span>; })}</span>
      </FxRow>}
      <FxRow label={t("Accounts on the list")} hint={t("A rep can work about {perRep} accounts well · {value2} rep{value3} → {suggest}", { perRep, value2: reps.length || 1, value3: reps.length === 1 || !reps.length ? "" : "s", suggest })}>
        <span className="row" style={{ gap: 8 }}><input className="input" type="number" min={1} style={{ width: 110 }} value={g.accounts || ""} placeholder={t("Number")} onChange={(e) => flow.setGoal({ accounts: num(e.target.value) })} aria-label={t("Accounts on the list")} />
          {g.accounts !== suggest && <button type="button" className="btn ghost small" onClick={() => flow.setGoal({ accounts: suggest })}>{t("Use {suggest}", { suggest: suggest })}</button>}</span>
      </FxRow>
      <FxRow label={t("Opportunities")} error={tooMany ? t("More opportunities than accounts ({accounts}): lower it or add accounts", { accounts: g.accounts }) : undefined} hint={t("Deals you expect from the list this quarter · about 1 in 4 accounts is a good aim{value1}", { value1: g.accounts ? ` (${Math.max(1, Math.round(g.accounts / 4))})` : "" })}>
        <input className="input" type="number" min={1} style={{ width: 110 }} value={g.opps || ""} placeholder={t("Number")} onChange={(e) => flow.setGoal({ opps: num(e.target.value) })} aria-label={t("Opportunities")} />
      </FxRow>
      <FxRow label={t("Budget")} hint={t("For the quarter: LinkedIn ads, direct mail and events{value1}", { value1: g.budget && g.accounts ? t(" · about ${value1} per account", { value1: Math.round(g.budget / g.accounts).toLocaleString("en-US") }) : "" })}>
        <span className="fxgroup" style={{ width: 200 }}><span>$</span><input type="number" min={0} step={500} value={g.budget || ""} placeholder={t("Amount")} onChange={(e) => flow.setGoal({ budget: num(e.target.value) })} aria-label={t("Budget for the quarter")} /></span>
      </FxRow>
      <FxRow label={t("Stages and hand-off")} hint={t("Our defaults · change them later in Settings")}>
        <span className="row" style={{ gap: 8, flexWrap: "wrap" }}>{STAGES.slice(0, 5).map((st) => <StagePill key={st} s={st} />)}<span className="small dim">{t("· sales gets the account at Sales working")}</span><Link className="btn ghost small" href="/abm/settings?tab=plan" target="_blank">{t("See them")}</Link></span>
      </FxRow>
      <Next note={noLead ? t("Add the sales lead") : noGoal ? t("Add accounts and opportunities") : tooMany ? t("Fix the opportunities") : undefined}><button className="btn primary" disabled={noLead || noGoal || tooMany} onClick={() => flow.setupStep(3)}>{t("Continue")}</button></Next>
    </div>
  );
}

function Step3() { return <FindAccountsStep />; }

function Step4() {
  const s = useAbmFlow();
  const kept = s.candidates.filter((c) => c.decision !== "dropped").length;
  const anyWhy = s.candidates.some((c) => c.why);
  const [ok, setOk] = useState(false); const [lead, setLead] = useState(s.plan.salesLead); const [note, setNote] = useState(""); const [copied, setCopied] = useState(false);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="small dim">{t("Go through the list with sales and drop any they don't want. Then confirm: this locks the ICP, the goal and the {kept} accounts for {quarter}.", { kept, quarter: s.plan.quarter })}</div>
      <div className="tcard"><table className="dt ah">
        <thead><tr><th>{t("Company")}</th>{anyWhy && <th>{t("Why")}</th>}<th>{t("Starts in")}</th>{s.plan.reps.length > 0 && <th>{t("Owner")}</th>}<th style={{ width: 110 }} /></tr></thead>
        <tbody>{s.candidates.map((c) => { const out = c.decision === "dropped"; return (
          <tr key={c.id} className={out ? "muted" : ""}>
            <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={c.domain} name={c.name} size={16} /><b>{c.name}</b></span></td>{anyWhy && <td className="wrap">{c.why || <span className="dim">–</span>}</td>}<td title={c.starts === "target" ? t("No signal yet: starts at Target") : t("A visit to your site: starts at {value1}", { value1: tx(STAGE_LABEL[c.starts]) })}><StagePill s={c.starts} /></td>
            {s.plan.reps.length > 0 && <td><select className="input acctsel" value={c.owner} onChange={(e) => flow.setOwner(c.id, e.target.value)} aria-label={t("Owner for {name}", { name: c.name })}>{s.plan.reps.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select></td>}
            <td style={{ textAlign: "right" }}>{out ? <button className="btn ghost small" onClick={() => flow.decide(c.id, "agreed")}>{t("Put back")}</button> : <button className="btn ghost small" onClick={() => flow.decide(c.id, "dropped")}>{t("Drop")}</button>}</td>
          </tr>); })}</tbody>
      </table></div>
      <div className="ob-next ob-card col" style={{ alignItems: "stretch", gap: 12 }}>
        <span className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          <label className="row grow" style={{ gap: 10, cursor: "pointer" }} title={t("Shown as “marked agreed by you” until sales confirms")}><input type="checkbox" checked={ok} onChange={(e) => setOk(e.target.checked)} /><b className="small">{t("I agreed these {kept} accounts with sales", { kept })}</b></label>
          <button type="button" className="btn ghost small" onClick={() => { const itemText = s.candidates.filter((c) => c.decision !== "dropped").map((c) => [c.name, c.domain, c.owner !== "–" ? c.owner : "", c.why].filter(Boolean).join(" · ")).join("\n"); void navigator.clipboard?.writeText(t("{quarter} ABM accounts\n{itemText}", { quarter: s.plan.quarter, itemText: itemText })).catch(() => {}); setCopied(true); }}>{copied ? t("Copied") : t("Copy the list for sales")}</button>
        </span>
        <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
          <input className="input" style={{ width: 240 }} placeholder={t("Sales lead")} value={lead} onChange={(e) => setLead(e.target.value)} aria-label={t("Sales lead who agreed")} />
          <input className="input grow" style={{ minWidth: 240 }} placeholder={t("Note (optional)")} value={note} onChange={(e) => setNote(e.target.value)} aria-label={t("Note")} />
        </div>
      </div>
      <Next note={!kept ? t("Keep at least one account") : !ok ? t("Tick once you agreed them with sales") : !lead.trim() ? t("Add the sales lead") : undefined}>
        <button className="btn primary" disabled={!ok || !kept || !lead.trim()} onClick={() => flow.confirmSales(lead, note)}>{t("Confirm and continue")}</button></Next>
    </div>
  );
}

type ConnKey = "hubspot" | "slack" | "tag" | "linkedin";
const TOOLS: [ConnKey, string, string, boolean][] = [
  ["hubspot", "HubSpot", msg("Owners, deals and the ABM card on each company"), true], ["slack", "Slack", msg("Hand-offs to the owner, the Monday summary in #abm · without it, hand-offs show on the Hand-offs page and the HubSpot card"), false],
  ["tag", msg("Website tag"), msg("Which companies visit, and which pages · your own visitor identification"), false], ["linkedin", "LinkedIn Ads", msg("Ads to each buying group · optional: ad steps wait until it’s on"), false],
];
// The website tag's state is the workspace's (Connections › Website), so ABM shows and links to that page.
function useTools() {
  const s = useAbmFlow(); const ab = useAbm(); const c = s.setup.connected;
  // Live: the tag's real state from the server (the browser copy is the demo's).
  const [liveTag, setLiveTag] = useState<{ lastSeenAt: string | null; lastSeenUrl: string | null } | null>(null);
  useEffect(() => { if (isLive()) void fetch("/api/abm/tag", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j?.tag && setLiveTag(j.tag)).catch(() => {}); }, []);
  if (isLive()) {
    const seen = liveTag?.lastSeenAt;
    return { on: (k: ConnKey) => (k === "tag" ? !!seen : c[k]), meta: (k: ConnKey, d: string) => k !== "tag" ? d : seen ? t("Seen {value1}{value2}", { value1: agoLabel(seen).toLowerCase(), value2: liveTag?.lastSeenUrl ? t(" on {value1}", { value1: liveTag.lastSeenUrl.replace(/^https?:\/\//, "").slice(0, 40) }) : "" }) : t("Not installed yet") };
  }
  const tagOn = !!ab.tag.seenAt && !!ab.tag.provider;
  const on = (k: ConnKey) => (k === "tag" ? tagOn : c[k]);
  const meta = (k: ConnKey, d: string) => k !== "tag" ? d
    : !ab.tag.seenAt ? t("Not installed yet") : !ab.tag.provider ? t("Seen on {site} {value2} · connect your visitor identification", { site: ab.tag.site, value2: agoLabel(ab.tag.seenAt).toLowerCase() }) : t("Seen on {site} {value2} · companies from {name}", { site: ab.tag.site, value2: agoLabel(ab.tag.seenAt).toLowerCase(), name: ab.tag.provider.name });
  return { on, meta };
}
function ConnHint() { const { on } = useTools(); const n = TOOLS.filter(([k]) => on(k)).length; return <>{t("{n} of {length} connected", { n, length: TOOLS.length })}</>; }

export function ToolRows({ only }: { only?: ConnKey[] } = {}) {
  const { on, meta } = useTools();
  return <List>{TOOLS.filter(([k]) => !only || only.includes(k)).map(([k, n, d, need]) => <Row key={k} icon={<Status tone={on(k) ? "good" : need ? "warn" : "mute"}>{""}</Status>} title={<>{n}{!need && <span className="dim" style={{ fontWeight: 400 }}> {t("· optional")}</span>}</>} meta={meta(k, d)}
    right={k === "tag" ? <Link className={`btn small ${on(k) ? "ghost" : ""}`} href="/connections/website">{on(k) ? t("Open") : t("Set up the tag")}</Link>
      : on(k) ? <Status tone="good">{t("Connected")}</Status>
      : isLive() && k === "linkedin" ? <a className={`btn small ${need ? "" : "ghost"}`} href="/api/abm/linkedin/start">{t("Connect {n}", { n })}</a>
      : isLive() ? <Link className={`btn small ${need ? "" : "ghost"}`} href={`/connections#${k}`}>{t("Connect {n}", { n })}</Link>
      : <button className={`btn small ${need ? "" : "ghost"}`} onClick={() => flow.connect(k)}>{t("Connect {n}", { n })}</button>} />)}</List>;
}

/** LinkedIn Ads, live: our own LinkedIn app, not Composio. Connect → LinkedIn's consent page → back here to
 *  pick the ad account ABM may use (one per company). Never a token on screen. */
type LiStatus = { configured: boolean; connected: boolean; state: "not_connected" | "reconnect" | "pick_account" | "ready"; adAccount: { id: string; name: string | null; currency: string | null } | null; error: string | null; accounts?: { id: string; name: string; role: string; canWrite: boolean; currency: string; test: boolean }[]; tier: { name: string; limit: number | null } };
const LI_BACK: Record<string, string> = { connected: msg("LinkedIn Ads connected"), pick: msg("Signed in. Pick the ad account ABM may use"), denied: msg("You said no on LinkedIn: nothing was connected"), expired: msg("That sign-in took too long · connect again"), signin: msg("Sign in to GTM Engineers again, then connect"), failed: msg("LinkedIn didn’t connect · try again") };
export function LinkedInLive() {
  const [st, setSt] = useState<LiStatus | null>(null); const [busy, setBusy] = useState(false);
  // Back from LinkedIn's sign-in (?linkedin=…): say what happened.
  const [back, setBack] = useState("");
  useEffect(() => { const r = new URLSearchParams(window.location.search).get("linkedin") ?? ""; setBack(LI_BACK[r] ?? ""); }, []);
  const load = (accounts = true) => fetch(`/api/abm/linkedin${accounts ? t("?accounts=1") : ""}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then(setSt).catch(() => setSt(null));
  useEffect(() => { if (isLive()) void load(); }, []);
  if (!isLive() || !st) return null;
  const post = (body: object) => { setBusy(true); return fetch("/api/abm/linkedin", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).then((r) => r.json()).then(setSt).finally(() => setBusy(false)); };
  return (
    <div className="card col" id="linkedin" style={{ gap: 10, padding: 16, marginTop: 16 }}>
      <div className="spread"><b className="small">{"LinkedIn Ads"}</b><span className="tiny dim">{t("Sign in with your LinkedIn")}</span></div>
      <Say className={`small ${/connected|Pick/.test(back) ? "" : "warnt"}`}>{tx(back)}</Say>
      {!st.configured ? <span className="small dim">{t("LinkedIn Ads isn’t ready to connect yet.")}</span>
        : st.state === "not_connected" ? <span className="row" style={{ gap: 8 }}><span className="small dim grow">{t("Ads to each stage and per-company results.")}</span><a className="btn small primary" href="/api/abm/linkedin/start">{t("Connect LinkedIn Ads")}</a></span>
        : st.state === "reconnect" ? <span className="row" style={{ gap: 8 }}><span className="small warnt grow">{tx(st.error ?? "") ?? t("LinkedIn signed us out")}</span><a className="btn small primary" href="/api/abm/linkedin/start">{t("Reconnect LinkedIn")}</a></span>
        : st.state === "pick_account" ? <div className="col" style={{ gap: 6 }}>
            <span className="small">{t("Pick the ad account ABM may use")}</span>
            {st.error && <span className="small warnt">{tx(st.error)}</span>}
            <List>{(st.accounts ?? []).map((x) => <Row key={x.id} title={`${x.name}${x.test ? t(" · test account") : ""}`} meta={`${x.currency} · ${x.role.toLowerCase().replace(/_/g, " ")}`} right={<button className="btn small" disabled={busy || !x.canWrite} title={x.canWrite ? undefined : t("Your role on this account can't create campaigns")} onClick={() => post({ adAccount: x.id })}>{t("Use this account")}</button>} />)}</List></div>
        : <span className="row" style={{ gap: 8 }}><Status tone="good">{st.adAccount?.name ?? t("Connected")}</Status><span className="small dim grow">{st.adAccount?.currency}</span><button className="btn ghost small" disabled={busy} onClick={() => post({ disconnect: true })}>{t("Disconnect")}</button></span>}
    </div>
  );
}

/** What the worker did with HubSpot and Slack, newest first: live only. */
export function SyncLog() {
  const s = useAbmFlow(); const log = s.sync?.log ?? [];
  if (!isLive()) return null;
  return (
    <div className="col" style={{ gap: 8, marginTop: 20 }}>
      <b className="small">{t("What ABM did with your tools")}</b>
      {!log.length ? <span className="small dim">{t("Nothing yet. HubSpot is read every 15 minutes once it’s connected.")}</span>
        : <List>{log.slice(0, 12).map((x, i) => <Row key={i} icon={<Status tone={x.ok ? "good" : "warn"}>{""}</Status>} title={x.text} meta={new Date(x.at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })} />)}</List>}
    </div>
  );
}

function Step5() {
  const s = useAbmFlow(); const c = s.setup.connected;
  const agreed = s.candidates.filter((x) => x.decision === "agreed").length;
  if (s.setup.done) return <div className="col" style={{ gap: 12 }}><ToolRows /><Next><Link className="btn ghost small" href="/connections">{t("All workspace connections")}</Link></Next></div>;
  return (
    <div className="col" style={{ gap: 16 }}>
      {/* Only sales' own yes reads "agreed with"; the marketer's tick says so. */}
      <div className="small dim">{t("{agreed} accounts · {value}", { agreed, value: s.plan.signed.sales && !s.plan.signed.sales.markedBy ? t("agreed by {who}", { who: s.plan.signed.sales.who }) : t("marked agreed with {value1} by you", { value1: s.plan.salesLead || "sales" }) })}</div>
      <ToolRows only={["hubspot", "linkedin"]} />
      <details className="abmmore"><summary className="small">{t("More, all optional: Slack, website tag, mail and gifts, sending tool")}</summary><div className="col" style={{ gap: 12, marginTop: 12 }}><ToolRows only={["slack", "tag"]} /><MailTools /></div></details>
      <List>
        <Row icon={<span className="stepno">1</span>} title={t("The agent finds 3–5 people per account for the buying group")} />
        <Row icon={<span className="stepno">2</span>} title={t("The first research check runs on every account")} />
        <Row icon={<span className="stepno">3</span>} title={t("Each account’s stage is set from what it already did, and that stage’s play starts")} />
        <Row icon={<span className="stepno">4</span>} title={t("Reps get their first Monday copy. Nothing goes to a buyer without your approval")} />
      </List>
      <Next note={!c.hubspot ? t("No HubSpot yet: owners are the reps you typed; deals and owners come in once it's connected") : !c.slack ? t("No Slack: hand-offs show on the Hand-offs page and the HubSpot card") : ""}><button className="btn primary" disabled={!agreed} onClick={() => flow.startAbm()}>{t("Start ABM")}</button></Next>
    </div>
  );
}
