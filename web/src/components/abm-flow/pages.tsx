"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM's other screens: Plan (signed by marketing and sales), Accounts (pick the list with sales), Plays
// (one per stage; each a grid of accounts × steps), Weekly review, Results, and Settings › What sales gets.
import Link from "next/link";
import { useState } from "react";
import { Favicon } from "@/components/datatable";
import { Field } from "@/components/panels";
import { Empty, List, Row, Section, Stat, Stats, Status } from "@/components/ui";
import {
  SCHEDULES, STAGES, STAGE_LABEL, STAGE_OWNER, STAGE_RULE, STUCK_DAYS, daysInStage, fmtDay, movedFrom, scheduleKey, scheduleLabel, signOffWord,
} from "@/lib/abm-flow";
import { flow, unseen, useAbmFlow } from "@/lib/abm-flow-store";
import { Av, Frame, StagePill } from "./ui";
import { KV } from "./account";
import { FindAccountsStep } from "./find-step";
import { WhoFits } from "./who-fits";

// ---- Plan (Settings › Plan and sign-off) ---------------------------------------------------------------------------
export function AbmPlan() {
  const s = useAbmFlow(); const p = s.plan;
  const both = p.signed.marketing && p.signed.sales;
  const Sched = ({ k, label }: { k: "hot" | "interested" | "cold"; label: string }) => (
    <Field label={label}><select className="input" value={scheduleKey(p.checks[k])} onChange={(e) => { const x = SCHEDULES.find((y) => y.key === e.target.value); if (x) flow.setPlanCheck(k, x.s); }} disabled={!!both}>
      {SCHEDULES.map((x) => <option key={x.key} value={x.key}>{scheduleLabel(x.s)}</option>)}</select></Field>
  );
  return (
    <Frame title={t("Plan")} sub={t("{quarter} · {from} to {to} · {value4}", { quarter: p.quarter, from: p.from, to: p.to, value4: both ? signOffWord(p) : "needs both sign-offs" })}>
      <div className="acctgrid" style={{ gridTemplateColumns: "minmax(0,1fr) 300px" }}>
        <div className="col" style={{ gap: 24 }}>
          <Section title={t("Goal")}><Stats>
            <Stat label={t("Opportunities")} value={p.goal.opps || "–"} note={t("by {to}", { to: p.to })} /><Stat label={t("Accounts")} value={p.goal.accounts || "–"} note={t("on the list")} />
            <Stat label={t("Budget")} value={p.goal.budget ? `$${p.goal.budget.toLocaleString("en-US")}` : "–"} note={t("ads, mail, one roundtable")} /><Stat label={t("Per rep")} value={p.goal.perRep || "–"} note={t("accounts with sales, at most")} /></Stats></Section>
          <Section title={<>ICP <span className="dim" style={{ fontWeight: 400 }}>{p.fitFrom}</span></>}>
            <div className="grid2"><div className="card"><b className="small" style={{ color: "var(--ok)" }}>{t("Yes if")}</b>{p.yes.map((x) => <div key={x} className="small" style={{ marginTop: 6 }}>✓ {tx(x)}</div>)}</div>
              <div className="card"><b className="small" style={{ color: "var(--er)" }}>{t("No if")}</b>{p.no.map((x) => <div key={x} className="small" style={{ marginTop: 6 }}>✕ {tx(x)}</div>)}</div></div></Section>
          <Section title={<>{t("Stages")} <span className="dim" style={{ fontWeight: 400 }}>{tn(STUCK_DAYS, "{count} day in Aware or Interested without moving is stuck", "{count} days in Aware or Interested without moving is stuck")}</span></>} action={<Link className="btn ghost small" href="/abm/settings?tab=stages">{t("The rules")}</Link>}>
            <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Stage")}</th><th>{t("When")}</th><th>{t("Who")}</th></tr></thead>
              <tbody>{STAGES.map((st) => <tr key={st}><td><StagePill s={st} /></td><td className="wrap">{tx(STAGE_RULE[st])}</td><td className="sub">{tx(STAGE_OWNER[st])}</td></tr>)}</tbody></table></div></Section>
          <Section title={t("Hand-off to sales")} action={<Link className="btn ghost small" href="/abm/settings?tab=handoff">{t("Hand-off settings")}</Link>}>
            <div className="card"><KV rows={[[msg("Right away"), msg("An account reaches Sales working: a Slack message to its owner")], [msg("Monday 8:00"), msg("Each rep gets a copy of their accounts")], [msg("1 working day"), msg("For the owner to accept; otherwise the weekly review picks it up")], ["HubSpot", msg("Stage, buying group and research on the company record")]]} /></div></Section>
          <Section title={<>{t("Research checks")} <span className="dim" style={{ fontWeight: 400 }}>{t("change one account on its Research tab")}</span></>}>
            <div className="card"><div className="grid3"><Sched k="hot" label={t("Sales working and Opportunity")} /><Sched k="interested" label={t("Interested")} /><Sched k="cold" label={t("Target and Aware")} /></div>
              <div className="small dim" style={{ marginTop: 12 }}>{t("Website · LinkedIn page · people’s LinkedIn · Instagram · jobs · news · ad libraries · reviews · YouTube, blog, podcast")}</div></div></Section>
        </div>
        <aside className="acctside">
          <div className="card" style={{ padding: 16 }}>
            <b className="small">{both ? (p.signed.sales?.markedBy ? t("Marked agreed by you") : t("Signed off")) : t("Needs both sign-offs")}</b>
            <List>{([["marketing", p.lead], ["sales", p.salesLead]] as const).map(([side, who]) => { const sg = p.signed[side];
              return <Row key={side} icon={<Av name={who} />} title={who} meta={`${side} · ${sg ? fmtDay(sg.at) : t("not yet")}`} right={sg ? ("markedBy" in sg && sg.markedBy ? <Status tone="warn">{t("Marked by you")}</Status> : <Status tone="good">{t("Signed")}</Status>) : side === "sales" ? <button className="btn small" onClick={() => flow.signPlan(side, who)} title={t("You confirm sales agreed")}>{t("Mark agreed by {value}", { value: who.split(" ")[0] })}</button> : <button className="btn small" onClick={() => flow.signPlan(side, who)}>{t("Sign as {value}", { value: who.split(" ")[0] })}</button>} />; })}</List>
            <div className="small dim" style={{ margin: "10px 0" }}>{both ? t("Any change needs both again.") : t("Research schedules can change now. Sign when both of you agree.")}</div>
            {both && <button className="btn small" onClick={() => flow.changePlan()}>{t("Change plan")}</button>}
          </div>
          <div className="card" style={{ padding: 16 }}><b className="small">{t("People")}</b><KV rows={[[msg("Runs it"), p.lead], [msg("Signs off"), p.salesLead], [msg("Reps"), p.reps.join(", ")]]} /></div>
        </aside>
      </div>
    </Frame>
  );
}

// ---- Accounts: the list, picked with sales ----------------------------------------------------------------------
/** Plan your accounts. What waits on sales comes first (Agree / Drop, then add the agreed ones, which
 *  start at once); finding more is one compact row, folded while there's something to answer or the list is full.
 * on the first version: "Welcome to the visual overload". */
export function AbmAccounts() {
  const s = useAbmFlow();
  const [site, setSite] = useState(""); const [ver, setVer] = useState(0); const [listOpen, setListOpen] = useState(false);
  const open = s.candidates.filter((c) => !c.decision).length;
  const agreed = s.candidates.filter((c) => c.decision === "agreed").length;
  const goal = s.plan.goal.accounts; const full = !!goal && s.accounts.length >= goal;
  const [finding, setFinding] = useState<boolean | null>(null);
  const showFind = finding ?? (!s.candidates.length && !full);
  const add = () => { if (flow.proposeAccounts([{ name: "", domain: site }])) setSite(""); };
  const website = <span className="row" style={{ gap: 6 }}>
    <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" className="input" style={{ width: 240 }} placeholder={t("Add by website: acme.com")} aria-label={t("Company website")} value={site} onChange={(e) => setSite(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && site.trim()) add(); }} />
    <button className="btn small" disabled={!site.trim()} onClick={add}>{t("Propose")}</button></span>;
  return (
    <Frame title={t("Plan your accounts")} back={["/abm/accounts", t("Target accounts")]}
      sub={t("{length} on the list{value2}{value3}", { length: s.accounts.length, value2: goal ? t(" · goal {goal}", { goal }) : "", value3: s.plan.salesLead ? t(" · with {salesLead}", { salesLead: s.plan.salesLead }) : "" })}
      actions={!showFind ? <button className="btn" onClick={() => setFinding(true)}>{t("Find more companies")}</button> : undefined}>
      <WhoFits onSaved={() => setVer((v) => v + 1)} />
      {s.candidates.length > 0 && <section className="abmplan-sec">
        <div className="abmplan-hd"><b>{t("Waiting for sales")}</b><span className="dim small">{open ? t("{open} to answer", { open }) : t("All answered")}{agreed ? t(" · {agreed} agreed", { agreed }) : ""}</span>
          <span className="grow" />{open > 1 && <button className="btn ghost small" onClick={() => flow.agreeAll()}>{t("Agree all")}</button>}</div>
        <div className="tcard"><table className="dt ah">
          <tbody>{s.candidates.map((c) => (
            <tr key={c.id} className={c.decision === "dropped" ? "muted" : ""}>
              <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={c.domain} name={c.name} size={16} /><b>{c.name}</b></span><div className="tiny dim" style={{ paddingLeft: 24 }}>{c.why}</div></td>
              <td style={{ width: 150 }}>{s.plan.reps.length > 0 && <select className="input ob-select" style={{ width: "auto", padding: "3px 8px" }} title={t("Owner")} aria-label={t("Owner of {name}", { name: c.name })} value={c.owner} onChange={(e) => flow.setOwner(c.id, e.target.value)}>{["–", ...s.plan.reps].map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select>}</td>
              <td style={{ width: 170, textAlign: "right" }}>{c.decision ? <span className="row" style={{ gap: 6, justifyContent: "flex-end" }}><Status tone={c.decision === "agreed" ? "good" : "bad"}>{c.decision === "agreed" ? t("Agreed") : t("Dropped")}</Status><button className="btn ghost small" onClick={() => flow.decide(c.id, c.decision === "agreed" ? "dropped" : "agreed")}>{t("Undo")}</button></span>
                : <span className="row" style={{ gap: 6, justifyContent: "flex-end" }}><button className="btn small" onClick={() => flow.decide(c.id, "agreed")}>{t("Agree")}</button><button className="btn ghost small" onClick={() => flow.decide(c.id, "dropped")}>{t("Drop")}</button></span>}</td>
            </tr>))}</tbody>
        </table></div>
        {agreed > 0 && <div className="row" style={{ justifyContent: "flex-end", marginTop: 12 }}><button className="btn primary" onClick={() => flow.addAgreed()}>{t("Add {agreed} to the list", { agreed })}</button></div>}
      </section>}
      {showFind ? <section className="abmplan-sec">
        <div className="abmplan-hd"><b>{t("Find companies")}</b>{full && <span className="dim small">{t("The list is at its goal")}</span>}<span className="grow" />{finding && <button className="btn ghost small" onClick={() => setFinding(false)}>{t("Close")}</button>}</div>
        <FindAccountsStep key={ver} onUse={(rows) => flow.proposeAccounts(rows)} extra={website} />
      </section> : null}
      {/* Who's on the list already, and how each got there. */}
      <section className="abmplan-sec">
        <button type="button" className="abmfits-hd" aria-expanded={listOpen} onClick={() => setListOpen(!listOpen)}>
          <b>{t("On the list")}</b><span className="small dim grow">{tn(s.accounts.length, "{count} account", "{count} accounts")}</span><span className="small" style={{ color: "var(--acc)" }}>{listOpen ? t("Hide") : t("Show")}</span></button>
        {listOpen && <div className="tcard" style={{ marginTop: 10 }}><table className="dt ah"><tbody>{s.accounts.map((a) => <tr key={a.id}>
          <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Favicon domain={a.domain ?? ""} name={a.name} size={16} /><Link className="lnk" href={`/abm/accounts/${a.id}`}><b>{a.name}</b></Link></span>
            <div className="tiny dim" style={{ paddingLeft: 24 }}>{a.picked?.why || a.history[0]?.why || t("On the list")}{a.picked?.by ? t(" · picked by {by}", { by: a.picked.by }) : a.history[0]?.by ? ` · ${a.history[0].by}` : ""} · {fmtDay(a.history[0]?.at)}</div></td>
          <td style={{ width: 150 }}><StagePill s={a.stage} /></td><td style={{ width: 120 }} className="small dim">{a.owner}</td></tr>)}</tbody></table></div>}
      </section>
    </Frame>
  );
}

// ---- Settings › What sales gets -------------------------------------------------------------------------------------
/** Examples of what the rep gets (Settings › Hand-off to sales › See examples). */
export function HandoffExamples() {
  const s = useAbmFlow();
  const a = s.accounts.find((x) => x.stage === "sales") ?? s.accounts[0];
  const mine = a ? s.accounts.filter((x) => x.owner === a.owner) : [];
  return (
    <>
      {!a ? <Empty icon="send" title={t("Nothing to show yet")} text={t("Sales gets a message when an account reaches Sales working.")} /> : (<>
        <section className="sec"><div className="sechead"><h2>{t("Right away · a Slack message to the owner")}</h2><Link className="small" href="/abm/connections">{t("Slack in Connections")}</Link></div>
          <div className="card"><b>{t("{name} is ready for you.", { name: a.name })}</b> {a.latest}.
            <div className="card" style={{ marginTop: 10, padding: 16, boxShadow: "inset 3px 0 0 var(--acc), var(--ring)" }}><div><b>{t("Stage")}</b> {movedFrom(a) ? tx(STAGE_LABEL[movedFrom(a)!]) : ""} → <b>{tx(STAGE_LABEL[a.stage])}</b></div>
              <div style={{ marginTop: 6 }}><b>{t("Research")}</b>{a.findings.slice(0, 2).map((f) => <div key={f.id}>• {f.title}</div>)}</div>
              <div style={{ marginTop: 6 }}><b>{t("Buying group")}</b> {tn(a.people.length, "{count} person ·", "{count} people ·")} {a.people.filter((p) => p.engagement === "engaged").map((p) => p.name).join(", ") || t("none engaged yet")}</div>
              <div style={{ marginTop: 6 }}><b>{t("How we can help")}</b> {a.report?.angle?.text ?? a.research.help[0]?.fit}</div>
              <div className="row" style={{ gap: 8, marginTop: 10 }}><span className="btn small">{t("Accept")}</span><span className="btn small">{t("Not now")}</span><span className="btn ghost small">{t("Open in HubSpot")}</span></div></div>
            <div className="small dim" style={{ marginTop: 8 }}>{t("Reply within 1 working day · Not now asks for a reason and goes back to marketing")}</div></div></section>
        <section className="sec"><div className="sechead"><h2>{t("Weekly · email to {owner}, Monday 8:00", { owner: a.owner })}</h2></div>
          <div className="card"><b>{t("Your ABM accounts this week")}</b><div className="small dim">{t("{length} accounts · review {at}", { length: mine.length, at: s.weekly.at })}</div>
            <table className="dt" style={{ marginTop: 10 }}><tbody>{mine.map((x) => <tr key={x.id}><td style={{ width: 220 }}><b>{x.name}</b><div><StagePill s={x.stage} days={daysInStage(x)} /></div></td><td>{x.latest === "–" ? t("No signal yet. Nothing for you.") : x.latest}{unseen(x) ? t(" · New: {title}", { title: x.findings[0]?.title }) : ""}</td></tr>)}</tbody></table>
            <div className="small dim" style={{ marginTop: 8 }}>{t("Everything is also on each HubSpot record.")}</div></div></section>
        <section className="sec"><div className="sechead"><h2>{t("On the HubSpot company record")}</h2></div>
          <div className="card" style={{ maxWidth: 460 }}><KV rows={[[msg("Stage"), <><b>{tx(STAGE_LABEL[a.stage])}</b> {t("· {value} d", { value: daysInStage(a) })}</>], [msg("Moved because"), a.history.at(-1)?.why ?? "–"], [msg("Buying group"), t("{length} of 5", { length: a.people.length })], [msg("Research"), a.findings[0]?.title ?? "–"], [msg("How we can help"), a.report?.angle?.text ?? a.research.help[0]?.fit ?? "–"]]} /></div></section>
      </>)}
    </>
  );
}
