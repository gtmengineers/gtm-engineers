"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM: Results (metric strip, tables in the table card), the weekly review as
// a timed agenda (Sections of List rows), Settings › Hand-off to sales, Contact limits, Team (cards of labeled
// fields), a person's page (the account page's shape) and campaign results.
import Link from "next/link";
import { useState, type ReactNode } from "react";
import { Favicon, MetricStrip } from "@/components/datatable";
import { Field } from "@/components/panels";
import { Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { ROLES, STAGES, STAGE_LABEL, TEAM_ROLES, WEEKS, counts, daysInStage, daysSince, fmtDay, isStuck, movedFrom, movedThisWeek, pipeline, quarterWeek, reached, type Account, type Role, type Stage, type TeamRole } from "@/lib/abm-flow";
import { heat, heatWord, lines } from "@/lib/abm-engine";
import { DIGEST } from "@/lib/abm-flow";
import { isLive } from "@/lib/mode";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";
import { pace } from "./engine-ui";
import { CampaignDraft } from "./campaign-setup";
import { HandoffExamples } from "./pages";
import { KV } from "./account";
import { Av, Frame, Logo, Src, StagePill } from "./ui";
import { fmtClock } from "@/lib/dates";

const NEXT: Partial<Record<Stage, Stage>> = { target: "aware", aware: "interested", interested: "sales", sales: "opportunity", opportunity: "won" };
const money = (n: number) => (n >= 1000 ? `$${Math.round(n / 1000)}k` : `$${n}`);
const Sel = ({ value, opts, on, label, w = 130 }: { value: number | string; opts: [number | string, string][]; on: (v: string) => void; label: string; w?: number }) =>
  <select className="input acctsel" style={{ width: w, display: "inline-block", margin: "0 4px" }} value={value} onChange={(e) => on(e.target.value)} aria-label={label}>{opts.map(([v, l]) => <option key={String(v)} value={v}>{tx(l)}</option>)}</select>;

// ---- Results: one line, the journey by stage, what moved this week, plays -----------------------------------------------
export function AbmResults() {
  const s = useAbmFlow(); const c = counts(s); const week = quarterWeek(s);
  const n = s.accounts.length || 1; const pipe = pipeline(s);
  const [pick, setPick] = useState<Stage | null>(null);
  const spendOf = (st: Stage) => s.campaigns.filter((x) => x.stage === st).reduce((k, x) => k + x.spend, 0);
  const mail = s.plays.some((p) => Object.values(p.cells).some((r) => r.mail?.v === "Delivered")) ? 90 : 0;
  const ads = s.campaigns.reduce((k, x) => k + x.spend, 0), spend = ads + mail;
  const opps = c.opportunity + c.won;
  const moves = s.accounts.reduce((k, a) => k + Math.max(0, a.history.length - 1), 0);
  if (!s.accounts.length || (week === 1 && !moves)) return (
    <Frame tabs="results" title={t("Results")} sub={t("{quarter} · week {week} of {WEEKS}", { quarter: s.plan.quarter, week, WEEKS })}>
      <Empty icon="bars" title={t("First results after week 1")} text={t("{length} accounts in the program. You’ll see accounts moving after a week, and pipeline once sales opens deals.{value2}", { length: s.accounts.length, value2: s.plan.goal.opps ? t(" Goal: {opps} opportunities by {to}.", { opps: s.plan.goal.opps, to: s.plan.to }) : "" })} action={<Link className="btn" href="/abm/command">{t("Open Command Center")}</Link>} />
    </Frame>
  );
  const pc = pace(s);
  const created = s.accounts.filter((a) => a.deal && a.history.some((m) => m.to === "sales" && m.by !== "HubSpot")).reduce((k, a) => k + a.deal!.amount, 0);
  // The journey: accounts in each stage now, how many arrived this week, and the share that moved on to the next stage.
  const fresh = s.accounts.filter(movedThisWeek);
  const journey = STAGES.map((st) => { const nx = NEXT[st]; const got = reached(s, st); return { st, now: c[st], plus: fresh.filter((a) => a.stage === st).length, on: nx && got ? Math.round((reached(s, nx) / got) * 100) : null }; });
  const inPick = pick ? s.accounts.filter((a) => a.stage === pick).sort((x, y) => daysInStage(y) - daysInStage(x)) : [];
  const playOf = (st?: Stage) => (st ? s.plays.find((p) => p.stage === st) : undefined);
  const moved = [...fresh].sort((x, y) => daysInStage(x) - daysInStage(y));
  const plays = s.plays.map((p) => {
    const nx = NEXT[p.stage];
    const been = s.accounts.filter((a) => a.history.some((m) => m.to === p.stage));
    const movedOn = nx ? been.filter((a) => a.history.some((m) => STAGES.indexOf(m.to) > STAGES.indexOf(p.stage))) : [];
    const days = movedOn.map((a) => { const i = a.history.findIndex((m) => m.to === p.stage); const j = a.history.findIndex((m, k) => k > i && STAGES.indexOf(m.to) > STAGES.indexOf(p.stage)); return j > i ? (new Date(a.history[j]!.at).getTime() - new Date(a.history[i]!.at).getTime()) / 864e5 : 0; });
    const deals = p.stage === "sales" ? movedOn.filter((a) => a.deal) : [];
    return { p, now: c[p.stage], been: been.length, moved: movedOn.length, avg: days.length ? Math.round(days.reduce((a, b) => a + b, 0) / days.length) : 0, spend: spendOf(p.stage) + (p.stage === "sales" ? mail : 0), pipe: deals.reduce((k, a) => k + (a.deal?.amount ?? 0), 0) };
  });
  const showSpend = plays.some((x) => x.spend), showPipe = plays.some((x) => x.pipe);
  const owners = s.plan.reps.map((r) => { const mine = s.accounts.filter((a) => a.handoff?.to === r); return { r, h: mine.length, fast: mine.filter((a) => a.handoff?.accepted && new Date(a.handoff.accepted).getTime() - new Date(a.handoff.at).getTime() < 864e5).length, deals: mine.filter((a) => a.deal).length }; });
  const demo = !isLive();
  return (
    <Frame tabs="results" title={t("Results")} sub={t("{quarter} · week {week} of {WEEKS}", { quarter: s.plan.quarter, week, WEEKS })}
      actions={<button className="btn primary" title={t("Opportunities, pipeline, spend and what moved, to marketing and sales leads")} onClick={() => flow.sendReport()}>{s.reportSent ? t("Report sent {value1}", { value1: fmtDay(s.reportSent) }) : t("Share this month’s report")}</button>}>
      <div className="col" style={{ gap: 28 }}>
        <MetricStrip items={[
          { label: t("In the program"), value: String(s.accounts.length), sub: t("{length} moved this week", { length: fresh.length }) },
          { label: t("Opportunities"), value: t("{have} of {goal}", { have: pc.have, goal: pc.goal }), sub: pc.word.toLowerCase() },
          { label: t("Pipeline"), value: pipe ? money(pipe) : "—", sub: pipe ? t("created {value1} · helped {value2}", { value1: money(created), value2: money(pipe - created) }) : t("once sales opens deals") },
          { label: t("Spend"), value: spend ? `$${spend.toLocaleString("en-US")}` : "—", sub: spend ? t("ads ${value1}{value2}", { value1: ads.toLocaleString("en-US"), value2: mail ? t(" · mail ${mail}", { mail }) : "" }) : t("nothing spent yet") },
        ]} />
        <Section title={<>{t("Where the accounts are")} <span className="dim" style={{ fontWeight: 400 }}>{t("click a stage to see its accounts")}</span></>}>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(120px, 1fr))", gap: 8 }}>
            {journey.map(({ st, now, plus, on }) => (
              <button key={st} type="button" className="card" onClick={() => setPick(pick === st ? null : st)} aria-pressed={pick === st}
                style={{ padding: "12px 14px", textAlign: "left", cursor: "pointer", outline: pick === st ? "2px solid var(--acc)" : undefined }}>
                <StagePill s={st} />
                <div style={{ fontSize: 26, fontWeight: 600, lineHeight: "34px", marginTop: 6 }}>{now}</div>
                <div className="tiny" style={plus ? { color: "var(--ok)" } : undefined}>{plus ? t("+{plus} this week", { plus }) : <span className="dim">{t("none new this week")}</span>}</div>
                <div className="tiny dim" style={{ marginTop: 4 }} title={on === null ? undefined : t("Of every account that reached {value1}, the share that went on to {value2}", { value1: tx(STAGE_LABEL[st]), value2: tx(STAGE_LABEL[NEXT[st]!]) })}>{on === null ? "\u00a0" : t("{on}% moved on →", { on })}</div>
              </button>))}
          </div>
          {pick && <div style={{ marginTop: 12 }}>
            {inPick.length ? <List>{inPick.map((a) => <Row key={a.id} icon={<Logo a={a} />} title={a.name} href={`/abm/accounts/${a.id}`}
              meta={t("{value1} days in {value2}{value3}", { value1: daysInStage(a), value2: tx(STAGE_LABEL[a.stage]), value3: a.history.at(-1)?.why ? ` · ${a.history.at(-1)!.why}` : "" })} right={<span className="small dim">{a.owner}</span>} />)}</List>
              : <p className="small dim">{t("No accounts in {value} right now.", { value: tx(STAGE_LABEL[pick]) })}</p>}
          </div>}
        </Section>
        <Section title={<>{t("What moved this week")} <span className="dim" style={{ fontWeight: 400 }}>{tn(moved.length, "{count} account", "{count} accounts")}</span></>}>
          {moved.length ? <List>{moved.map((a) => { const from = movedFrom(a); const pl = playOf(from); const m = a.history.at(-1)!; return (
            <Row key={a.id} icon={<Logo a={a} />} href={`/abm/accounts/${a.id}`}
              title={<>{a.name} <span className="dim" style={{ fontWeight: 400 }}>{from ? tx(STAGE_LABEL[from]) : ""} → {tx(STAGE_LABEL[a.stage])}</span></>}
              meta={`${m.why}${pl ? ` · ${pl.name}` : ""}`} right={<span className="small dim">{fmtDay(m.at)}</span>} />); })}</List>
            : <p className="small dim">{t("Nothing moved this week.")}</p>}
        </Section>
        <Section title={<>{t("Plays")} <span className="dim" style={{ fontWeight: 400 }}>{t("which plays move accounts on")}</span></>}>
          <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Play")}</th><th>{t("Stage")}</th><th className="num" title={t("Accounts in this play's stage right now")}>{t("In it now")}</th><th className="num" title={t("Of every account that was in this play, how many went on to the next stage")}>{t("Moved on")}</th><th className="num">{t("Avg days")}</th>{showSpend && <th className="num">{t("Spend")}</th>}{showPipe && <th className="num">{t("Pipeline")}</th>}</tr></thead>
            <tbody>{plays.map(({ p, now, been, moved: mv, avg, spend: sp, pipe: pp }) => <tr key={p.id}><td><Link className="lnk" href={`/abm/plays/${p.id}`}>{p.name}</Link>{!p.on && <span className="sub"> {t("· paused")}</span>}</td><td><StagePill s={p.stage} /></td><td className="num">{now}</td>
              <td className="num">{p.stage === "won" || !been ? <span className="sub">—</span> : t("{mv} of {been}", { mv, been })}</td>
              <td className="num">{avg ? `${avg} d` : <span className="sub">—</span>}</td>{showSpend && <td className="num">{sp ? `$${sp}` : <span className="sub">—</span>}</td>}{showPipe && <td className="num">{pp ? money(pp) : <span className="sub">—</span>}</td>}</tr>)}</tbody></table></div></Section>
        {owners.some((o) => o.h) && <Section title={t("Hand-offs")} action={<Link className="btn ghost small" href="/abm/handoffs">{t("All hand-offs")}</Link>}>
          <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Owner")}</th><th className="num">{t("Handed off")}</th><th className="num">{t("Accepted in 1 day")}</th><th className="num">{t("Deals")}</th></tr></thead>
            <tbody>{owners.map((o) => <tr key={o.r}><td>{o.r}</td><td className="num">{o.h}</td><td className="num">{o.h ? o.fast : <span className="sub">—</span>}</td><td className="num">{o.deals}</td></tr>)}</tbody></table></div></Section>}
        {demo && <Section title={<>{t("The list vs everyone else")} <span className="dim" style={{ fontWeight: 400 }}>{t("same fit, not on the list · 412 companies")}</span></>}>
          <div className="tcard"><table className="dt ah"><thead><tr><th /><th className="num">{t("Interested or later")}</th><th className="num">{t("Opportunity")}</th></tr></thead>
            <tbody><tr><td><b>{t("On the list")}</b> <span className="sub">{s.accounts.length}</span></td><td className="num">{Math.round((reached(s, "interested") / n) * 100)}%</td><td className="num">{Math.round((opps / n) * 100)}%</td></tr>
              <tr><td>{t("Same fit, not on the list")} <span className="sub">412</span></td><td className="num">6%</td><td className="num">1%</td></tr></tbody></table></div></Section>}
      </div>
    </Frame>
  );
}

// ---- Weekly review: a timed agenda with tasks ----------------------------------------------------------------------
const DUES = [msg("Today"), msg("Tomorrow"), msg("Mon"), msg("Tue"), msg("Wed"), msg("Thu"), msg("Fri"), msg("Next week")];
const Ag = ({ n, title, meta, mins, children }: { n: number; title: string; meta: ReactNode; mins: number; children: ReactNode }) =>
  <Section title={<>{n} · {tx(title)} <span className="dim" style={{ fontWeight: 400 }}>{meta}</span></>} action={<span className="small dim">{t("{mins} min", { mins })}</span>}>{children}</Section>;
export function AbmWeekly() {
  const s = useAbmFlow();
  const people = [s.plan.lead, s.plan.salesLead, ...s.plan.reps];
  const last = (s.tasks ?? []).filter((itemText) => itemText.week === "last"), now = (s.tasks ?? []).filter((itemText) => itemText.week === "this");
  const moved = s.accounts.filter(movedThisWeek); const stuck = s.accounts.filter(isStuck);
  const sendBack = s.accounts.filter((a) => a.handoff?.notNow && a.next.text === "Decide at the weekly review");
  const withSales = s.accounts.filter((a) => a.stage === "sales" || a.stage === "opportunity");
  const lastTouch = (a: Account) => daysSince(a.sales.find((itemText) => new Date(itemText.at).getTime() <= Date.now())?.at ?? a.history.at(-1)!.at);
  const quiet = (a: Account) => a.stage === "sales" && lastTouch(a) >= 10;
  const research = s.accounts.flatMap((a) => a.findings.filter((f) => f.at > a.seenAt && !f.used).map((f) => ({ a, f })));
  const [text, setText] = useState(""); const [owner, setOwner] = useState(s.plan.lead); const [due, setDue] = useState<string>(msg("Fri"));
  const pageFor = (a: Account) => s.pages.find((p) => p.accountId === a.id && p.status === "waiting");
  const wd = [t("Sun"), t("Mon"), t("Tue"), t("Wed"), t("Thu"), t("Fri"), t("Sat")].indexOf(s.weekly.at); const d = new Date(); d.setDate(d.getDate() + ((wd - d.getDay() + 7) % 7));
  const when = d.toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
  const pc = pace(s);
  if (!s.accounts.length) return <Frame title={t("Weekly review")} sub={t("30 min with sales")}><Empty icon="calendar" title={t("The first review is after week 1")} text={t("The agenda fills itself from what moved, what’s stuck and what sales did.")} /></Frame>;
  const who = [...people, t("Agent")].map((p) => [p, p] as [string, string]);
  return (
    <Frame title={t("Weekly review")} sub={t("{when}, 10:00 · 30 min · {value2} · {have} of {goal} opportunities, {value5}", { when, value2: people.filter(Boolean).join(", "), have: pc.have, goal: pc.goal, value5: pc.word.toLowerCase() })}
      actions={<button className="btn primary" disabled={!!s.weekly.sent} title={t("Notes to everyone and onto each HubSpot record; each owner gets their tasks in Slack")} onClick={() => flow.sendNotes()}>{s.weekly.sent ? t("Notes and tasks sent") : t("Send notes and tasks")}</button>}>
      <div className="col" style={{ gap: 24 }}>
        <Ag n={1} title={t("Last week’s tasks")} meta={t("{done} of {total} done", { done: last.filter((itemText) => itemText.done).length, total: last.length })} mins={5}>
          {!last.length ? <div className="small dim">{t("No tasks from last week.")}</div> : <List>{last.map((itemText) => { const carried = now.some((x) => x.text === itemText.text);
            return <Row key={itemText.id} muted={itemText.done} icon={<input type="checkbox" checked={!!itemText.done} onChange={(e) => flow.setTask(itemText.id, { done: e.target.checked })} aria-label={t("Done: {text}", { text: itemText.text })} />} title={itemText.text} meta={t("{owner} · due {due}{value3}", { owner: itemText.owner, due: itemText.due, value3: itemText.note ? ` · ${itemText.note}` : "" })}
              right={!itemText.done ? <button className="btn ghost small" disabled={carried} onClick={() => flow.carryOver(itemText.id)}>{carried ? t("Carried over") : t("Carry over")}</button> : <Status tone="good">{t("Done")}</Status>} />; })}</List>}
        </Ag>
        <Ag n={2} title={t("What moved")} meta={t("{length} this week", { length: moved.length })} mins={5}>
          {!moved.length ? <div className="small dim">{t("Nothing moved this week.")}</div> : <List>{moved.map((a) => <Row key={a.id} icon={<Logo a={a} size={20} />} title={a.name} meta={a.history.at(-1)!.why} href={`/abm/accounts/${a.id}?tab=journey`}
            right={<span className="row nowrap" style={{ gap: 6 }}>{movedFrom(a) && <StagePill s={movedFrom(a)!} />}<span className="dim">→</span><StagePill s={a.stage} /></span>} />)}</List>}
        </Ag>
        <Ag n={3} title={t("Decide: stuck accounts")} meta={`${stuck.length + sendBack.length}`} mins={5}>
          {!stuck.length && !sendBack.length ? <div className="small dim">{t("Nothing stuck.")}</div> : <List>
            {stuck.map((a) => { const pg = pageFor(a); const drop = a.next.text === "Drop next quarter";
              return <Row key={a.id} icon={<Logo a={a} size={20} />} title={a.name} meta={t("{value1} {value2} days (stuck) · {latest}", { value1: tx(STAGE_LABEL[a.stage]), value2: daysInStage(a), latest: a.latest })}
                right={<>{pg ? <Link className="btn small" href={`/abm/pages?p=${pg.id}`}>{t("Approve the new page")}</Link> : <button className="btn small" disabled={now.some((x) => x.accountId === a.id)} onClick={() => flow.newAngle(a.id)}>{t("New angle")}</button>}
                  <button className="btn ghost small" disabled={drop} onClick={() => flow.dropAtRepick(a.id)}>{drop ? t("Drops next quarter") : t("Drop next quarter")}</button></>} />; })}
            {sendBack.map((a) => <Row key={a.id} icon={<Logo a={a} size={20} />} title={a.name} meta={t("{owner} said not now: “{notNow}”", { owner: a.owner, notNow: a.handoff!.notNow })} right={<><button className="btn small" onClick={() => flow.newAngle(a.id)}>{t("Keep, new angle")}</button><button className="btn ghost small" onClick={() => flow.dropAtRepick(a.id)}>{t("Drop at re-pick")}</button></>} />)}</List>}
        </Ag>
        <Ag n={4} title={t("With sales")} meta={t("all {total} · {quiet} going quiet", { total: withSales.length, quiet: withSales.filter(quiet).length })} mins={10}>
          <List>{withSales.map((a) => <Row key={a.id} icon={<Logo a={a} size={20} />} title={a.name} meta={`${a.owner} · ${a.deal ? t("deal ${value1}k", { value1: Math.round(a.deal.amount / 1000) }) : `${daysInStage(a)} d`}${quiet(a) ? t(" · last touch {value1} d ago", { value1: lastTouch(a) }) : ""}`} href={`/abm/accounts/${a.id}?tab=activity`}
            right={<><span className="small">{tx(a.next.text)}</span>{quiet(a) ? <Status tone="warn">{t("Going quiet")}</Status> : <Status tone="good">{t("On track")}</Status>}</>} />)}</List>
        </Ag>
        <Ag n={5} title={t("Research worth sharing")} meta={t("{value1} of {length}", { value1: Math.min(3, research.length), length: research.length })} mins={3}>
          {!research.length ? <div className="small dim">{t("Nothing new to share.")}</div> : <List>{research.slice(0, 3).map(({ a, f }) => <Row key={f.id} icon={<Src k={f.source} sm />} title={`${a.name}: ${f.title}`} meta={f.why ?? f.detail}
            right={<button className="btn ghost small" onClick={() => flow.shareFinding(a.id, f.id, a.stage === "sales" || a.stage === "opportunity" ? t("Sent to {owner} in Slack", { owner: a.owner }) : t("Added to {name}’s play", { name: a.name }))}>{a.stage === "sales" || a.stage === "opportunity" ? t("Send to {value1}", { value1: a.owner.split(" ")[0] }) : t("Add to the play")}</button>} />)}</List>}
        </Ag>
        <Ag n={6} title={t("New tasks")} meta={t("owner and date each")} mins={2}>
          <div className="col" style={{ gap: 12 }}>
            {now.length > 0 && <List>{now.map((itemText) => <Row key={itemText.id} icon={<input type="checkbox" checked={!!itemText.done} onChange={(e) => flow.setTask(itemText.id, { done: e.target.checked })} aria-label={t("Done: {text}", { text: itemText.text })} />} title={itemText.text}
              right={<><Sel value={itemText.owner} opts={who} on={(v) => flow.setTask(itemText.id, { owner: v })} label={t("Owner")} /><Sel value={itemText.due} opts={DUES.map((x) => [x, x])} on={(v) => flow.setTask(itemText.id, { due: v })} label={t("Due")} w={110} /><button className="btn ghost small" onClick={() => flow.removeTask(itemText.id)}>{t("Remove")}</button></>} />)}</List>}
            <form className="card row" style={{ padding: 12, gap: 8, flexWrap: "wrap" }} onSubmit={(e) => { e.preventDefault(); flow.addTask(text, owner, due); setText(""); }}>
              <input className="input grow" style={{ minWidth: 220 }} placeholder={t("Who does what")} value={text} onChange={(e) => setText(e.target.value)} aria-label={t("New task")} />
              <Sel value={owner} opts={who} on={setOwner} label={t("Owner")} /><Sel value={due} opts={DUES.map((x) => [x, x])} on={setDue} label={t("Due")} w={110} />
              <button className="btn small" disabled={!text.trim()}>{t("Add task")}</button></form>
          </div>
        </Ag>
      </div>
    </Frame>
  );
}

// ---- Settings › Hand-off to sales ------------------------------------------------------------------------------------
const THENS = [msg("Marketing keeps warming"), msg("Back in 30 days"), msg("To the weekly review")];
export function HandoffSettings() {
  const s = useAbmFlow(); const h = s.handoffSet!; const [ex, setEx] = useState(false);
  const signed = s.plan.signed.sales;
  return (
    <Frame title={t("Hand-off to sales")} sub={<>{t("Part of the plan{value}", { value: signed ? t(" · {who} signed", { who: signed.who }) : "" })}</>}>
      <div className="card col" style={{ gap: 20, maxWidth: 880 }}>
        <Field group label={t("Before it goes to sales")}><div className="col" style={{ gap: 8 }}>
          <div className="chips"><button className={!h.check ? "on" : ""} onClick={() => flow.setHandoffSet({ check: false })}>{t("Straight to the rep")}</button><button className={h.check ? "on" : ""} onClick={() => flow.setHandoffSet({ check: true })}>{t("Marketing checks the brief first")}</button></div>
          {h.check && <span className="small">{t("You get")}<Sel value={h.holdHours} opts={[1, 2, 4, 8].map((x) => [x, t("{x} working {value2}", { x, value2: x === 1 ? "hour" : "hours" })])} on={(v) => flow.setHandoffSet({ holdHours: +v })} label={t("Hours to check")} w={150} />{t("to edit or hold the brief; then it goes on its own. Demo requests always go straight away.")}</span>}</div></Field>
        <Field group label={t("If the rep doesn’t accept")}><div className="col small" style={{ gap: 8 }}>
          <span>{t("After")}<Sel value={h.remindDays} opts={[1, 2].map((x) => [x, tn(x, "{count} working day", "{count} working days")])} on={(v) => flow.setHandoffSet({ remindDays: +v })} label={t("Remind after")} w={140} />{t("remind the rep in Slack")}</span>
          <span>{t("After")}<Sel value={h.escalateDays} opts={[2, 3, 5].map((x) => [x, t("{x} working days", { x: x })])} on={(v) => flow.setHandoffSet({ escalateDays: +v })} label={t("Escalate after")} w={140} />{t("tell {salesLead} (sales manager) and show it on Home", { salesLead: s.plan.salesLead })}</span>
          <span>{t("No owner: goes to {salesLead} to assign", { salesLead: s.plan.salesLead })}</span>
          <span>{t("A rep holds at most")}<Sel value={h.repCap} opts={[5, 8, 10, 15].map((x) => [x, tn(x, "{count} account", "{count} accounts")])} on={(v) => flow.setHandoffSet({ repCap: +v })} label={t("Accounts per rep")} />{t("; more wait in a queue on Hand-offs while marketing keeps warming them")}</span></div></Field>
        <Field group label={t("“Not now” reasons · the rep picks one; it goes back to Interested")}>
          <div className="tcard"><table className="dt"><tbody>{h.reasons.map((r, i) => <tr key={r.text}><td>{tx(r.text)}</td><td className="num"><Sel value={r.then} opts={THENS.map((itemText) => [itemText, itemText])} on={(v) => flow.setReason(i, v)} label={t("Then, for {text}", { text: tx(r.text) })} w={220} /></td></tr>)}</tbody></table></div></Field>
        <Field group label={t("What the rep gets")}><div><KV rows={[[msg("Right away"), msg("A Slack message: why now, who, what marketing did, how we can help · Accept / Not now")], [msg("Monday 8:00"), msg("Their accounts this week")], [msg("In HubSpot"), msg("The ABM card on the company record")]]} />
          <button className="btn small" style={{ marginTop: 10 }} onClick={() => setEx(!ex)}>{ex ? t("Hide examples") : t("See examples")}</button></div></Field>
      </div>
      {ex && <div className="col" style={{ gap: 16 }}><HandoffExamples /></div>}
      <div className="row" style={{ gap: 8, marginTop: 8 }}><button className="btn small" onClick={() => { flow.zero(); location.assign("/abm"); }}>{t("Start the demo from zero")}</button><button className="btn ghost small" onClick={() => flow.reset()}>{t("Reset the ABM demo")}</button></div>
    </Frame>
  );
}

// ---- Settings › Contact limits ---------------------------------------------------------------------------------------
export function ContactLimits() {
  const s = useAbmFlow(); const l = s.limits!;
  return (
    <Frame title={t("Contact limits")} sub={t("So no one hears from you too often")}>
      <div className="card col" style={{ gap: 20, maxWidth: 880 }}>
        <Field group label={t("Per person, per week")}><div className="col small" style={{ gap: 8 }}>
          <span>{t("Ads: seen at most")}<Sel value={l.adsPerWeek} opts={[2, 3, 5, 7].map((x) => [x, t("{x} times", { x })])} on={(v) => flow.setLimits({ adsPerWeek: +v })} label={t("Ads per week")} w={110} />{t("· a creative seen more is paused")}</span>
          <span>{t("Rep posts: at most")}<Sel value={l.postsPerWeek} opts={[1, 2].map((x) => [x, String(x)])} on={(v) => flow.setLimits({ postsPerWeek: +v })} label={t("Rep posts per week")} w={70} />{t("tagged or sent")}</span>
          <span>{t("Mail: at most")}<Sel value={l.mailPerMonth} opts={[1, 2].map((x) => [x, `${x} ${x === 1 ? "piece" : "pieces"}`])} on={(v) => flow.setLimits({ mailPerMonth: +v })} label={t("Mail per month")} w={110} />{t("a month")}</span>
          <span className="dim">{t("Sales emails: sales’ own sequences, in HubSpot; ABM adds none")}</span></div></Field>
        <Field group label={t("With Outbound")}><div className="col small" style={{ gap: 8 }}>
          <label className="row" style={{ gap: 8 }}><input type="checkbox" checked={l.outboundOwner} onChange={(e) => flow.setLimits({ outboundOwner: e.target.checked })} />{t("An account on the ABM list leaves Outbound’s plays; its people aren’t emailed by Outbound")}</label>
          <span>{t("If Outbound emailed someone in the last")}<Sel value={l.outboundWaitDays} opts={[14, 30, 60].map((x) => [x, tn(x, "{count} day", "{count} days")])} on={(v) => flow.setLimits({ outboundWaitDays: +v })} label={t("Days")} w={100} />{t("ABM waits for that to finish")}</span></div></Field>
        <Field group label={t("Never contact")}><div className="col small" style={{ gap: 8 }}>
          <span>{t("From the plan: {value} · competitors · Do not contact in HubSpot · people who left ·", { value: s.plan.no[0] })} <Link href="/abm/settings?tab=plan">{t("Plan")}</Link></span>
          <span className="row" style={{ gap: 6 }}>{t("No new touches from")}<input className="input acctsel" style={{ width: 90 }} value={l.quietFrom} onChange={(e) => flow.setLimits({ quietFrom: e.target.value })} aria-label={t("Quiet from")} />{t("to")}<input className="input acctsel" style={{ width: 90 }} value={l.quietTo} onChange={(e) => flow.setLimits({ quietTo: e.target.value })} aria-label={t("Quiet to")} /></span></div></Field>
      </div>
    </Frame>
  );
}

// ---- Settings › Team and notifications -------------------------------------------------------------------------------
const GETS: Record<TeamRole, [string, string]> = {
  Admin: [msg("Approves pages, ads, plans"), msg("Slack: approvals, stuck, late hand-offs · Email: Monday summary")],
  Marketing: [msg("Edits plays, can’t approve"), msg("Slack: drafts ready")],
  "Sales manager": [msg("Signs the plan and the list"), msg("Slack: late hand-offs, accounts with no owner")],
  Rep: [msg("Accepts hand-offs"), msg("Slack: hand-offs · Email: hot accounts each weekday, Monday copy")],
  Viewer: [msg("Sees everything, changes nothing"), msg("Email: Monday summary")],
};
export function TeamSettings() {
  const s = useAbmFlow(); const [inv, setInv] = useState(false); const [n, setN] = useState(""); const [e, setE] = useState(""); const [r, setR] = useState<TeamRole>(msg("Rep"));
  return (
    <Frame title={t("Team and notifications")} sub={t("Reps don’t need to log in; they get a Slack message")} actions={<button className="btn primary" onClick={() => setInv(!inv)}>{t("Invite")}</button>}>
      {inv && <form className="card row" style={{ padding: 12, gap: 8, flexWrap: "wrap" }} onSubmit={(ev) => { ev.preventDefault(); flow.invite(n, e, r); setN(""); setE(""); setInv(false); }}>
        <input className="input" style={{ width: 160 }} placeholder={t("Name")} value={n} onChange={(x) => setN(x.target.value)} aria-label={t("Name")} autoFocus /><input className="input grow" placeholder={t("Work email")} value={e} onChange={(x) => setE(x.target.value)} aria-label={t("Email")} />
        <select className="input acctsel" value={r} onChange={(x) => setR(x.target.value as TeamRole)} aria-label={t("Role")}>{TEAM_ROLES.map(([k]) => <option key={k} value={k}>{tx(k)}</option>)}</select>
        <button className="btn small primary" disabled={!n.trim()}>{t("Send invite")}</button><button type="button" className="btn ghost small" onClick={() => setInv(false)}>{t("Cancel")}</button></form>}
      <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Person")}</th><th>{t("Role")}</th><th>{t("Can")}</th><th>{t("Gets")}</th></tr></thead>
        <tbody>{s.team!.map((m) => <tr key={m.id}><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Av name={m.name} /><span className="col" style={{ gap: 0 }}><b>{m.name}</b><span className="sub">{m.title || m.email}{m.invited ? t(" · invited") : ""}</span></span></span></td>
          <td><select className="input acctsel" style={{ width: 150 }} value={m.role} onChange={(x) => flow.setMember(m.id, { role: x.target.value as TeamRole })} aria-label={t("Role for {name}", { name: m.name })}>{TEAM_ROLES.map(([k]) => <option key={k} value={k}>{tx(k)}</option>)}</select></td>
          <td>{tx(GETS[m.role][0])}</td><td className="sub wrap">{tx(GETS[m.role][1])}</td></tr>)}</tbody></table></div>
      <div className="small dim">{"Roles:"} {TEAM_ROLES.map(([k, d]) => `${k} (${d.toLowerCase()})`).join(" · ")}.</div>
      <RepDigest />
    </Frame>
  );
}

// ---- A person's page: the account page's shape -------------------------------------------------------------------------
export function AbmPerson({ id }: { id: string }) {
  const s = useAbmFlow();
  const a = s.accounts.find((x) => x.people.some((p) => p.id === id)); const p = a?.people.find((x) => x.id === id);
  if (!a || !p) return <Empty icon="users" title={t("Person not found")} action={<Link className="btn" href="/abm/people">{t("Buying groups")}</Link>} />;
  const ln = lines(s.rules!, a).filter((l) => l.s.personId === p.id && Date.now() - new Date(l.s.at).getTime() < 30 * 864e5).sort((x, y) => (x.s.at < y.s.at ? 1 : -1));
  const touches = a.sales.filter((itemText) => itemText.text.includes(p.name.split(" ")[0]!) && new Date(itemText.at).getTime() <= Date.now());
  const booked = a.sales.filter((itemText) => itemText.text.includes(p.name.split(" ")[0]!) && new Date(itemText.at).getTime() > Date.now());
  const r = a.research.people.find((x) => x.name === p.name); const help = a.research.help.find((x) => x.who.startsWith(p.name));
  const jc = p.joined ? [p] : [];   // this person's own alert only
  const first = a.owner.split(" ")[0]!;
  return (
    <div className="acct">
      <PageHeader back={["/abm/people", t("Buying groups")]} icon={<span className="ob-av" style={{ width: 40, height: 40, fontSize: 15 }}>{p.name.replace(/\./g, "").split(" ").map((x) => x[0]).join("").slice(0, 2)}</span>} title={p.name}
        sub={<span className="acctsub">{p.title} · <Link href={`/abm/accounts/${a.id}?tab=buying`}>{a.name}</Link> · {a.place}{p.email && <> · {p.email}{p.emailOk ? t(" (verified)") : ""}</>}</span>}
        actions={<button className="btn small" onClick={() => flow.tellRep(a.id, p.joined ? t("{name} joined from {from}{value3}", { name: p.name, from: p.joined.from, value3: p.joined.usedUs ? " and used you there" : "" }) : `${p.name} (${p.title}): ${ln[0]?.s.what ?? p.latest ?? msg("worth a look")}`)}>{t("Tell {first}", { first })}</button>} />
      <div className="acctchips">
        <Status tone={p.engagement === "engaged" ? "good" : p.engagement === "reached" ? "acc" : "mute"}>{p.engagement === "engaged" ? t("Engaged") : p.engagement === "reached" ? t("Reached") : t("Not reached")}</Status>
        <span className="acctowner"><span className="dim small">{t("Role")}</span><select className="input acctsel" value={p.role ?? ""} onChange={(e) => flow.setRole(a.id, p.id, (e.target.value || undefined) as Role | undefined)} aria-label={t("Role")}><option value="">{t("No role")}</option>{ROLES.map((x) => <option key={x} value={x}>{tx(x)}</option>)}</select></span>
        <span className="row small" style={{ gap: 6 }}><Favicon domain={a.domain} name={a.name} size={14} /><StagePill s={a.stage} /></span>
      </div>
      <div className="acctgrid">
        <div className="col" style={{ gap: 20, minWidth: 0 }}>
          {jc.map((x) => <div key={x.id} className="flag amber"><span className="small"><b>{x.name}</b> {t("joined {name} {value} weeks ago from {from}{value2}", { name: a.name, value: Math.round(daysSince(x.joined!.at) / 7), from: x.joined!.from, value2: x.joined!.usedUs ? t(", where they used you. People who used you before often become champions.") : "." })}</span>
            <span className="row" style={{ gap: 6 }}>
              <button className="btn ghost small" disabled={x.role === "Champion"} onClick={() => flow.setRole(a.id, x.id, msg("Champion"))}>{x.role === "Champion" ? t("Champion") : t("Make them Champion")}</button></span></div>)}
          <Section title={<>{t("What {value} did", { value: p.name.split(" ")[0] })} <span className="dim" style={{ fontWeight: 400 }}>{t("last 30 days · website, LinkedIn and HubSpot")}</span></>}>
            {booked.map((itemText) => <div key={itemText.at} className="flag done small" style={{ marginBottom: 8 }}><span>{t("Coming up: {text} · {value}", { text: itemText.text, value: fmtDay(itemText.at) })}</span></div>)}
            {!ln.length && !touches.length ? <Empty icon="history" title={t("Nothing in the last 30 days")} /> : <List>
              {ln.map((l) => <Row key={l.s.id} icon={<Src k={l.s.source} sm />} title={l.s.what} meta={`${fmtDay(l.s.at)}${l.note ? ` · ${l.note}` : ""}`} right={l.adds ? <b className="small" title={t("{base} points × {mult} × {value3} still counts", { base: l.base, mult: l.mult, value3: l.still.toFixed(2) })}>+{Math.round(l.adds)}</b> : null} />)}
              {touches.map((itemText) => <Row key={itemText.at + itemText.text} icon={<Src k="web" sm />} title={itemText.text} meta={t("{value1} · HubSpot · sales", { value1: fmtDay(itemText.at) })} />)}</List>}
          </Section>
        </div>
        <aside className="acctside">
          {help && <div className="card" style={{ padding: 16 }}><b className="small">{t("For {first}", { first })}</b><div className="small" style={{ marginTop: 8 }}>{t("Lead with {value}. {fit}.", { value: help.goal.toLowerCase(), fit: help.fit })} <span className="dim">{help.proof}</span></div></div>}
          <div className="card" style={{ padding: 16 }}><b className="small">{t("Details")}</b><KV rows={[...(r ? [[msg("Posts about"), r.about] as [string, string]] : []), [msg("Found"), p.source], [msg("Research"), msg("Checked with the account")], [msg("Latest"), p.latest ?? "—"], ...(p.linkedin ? [["LinkedIn", <a key="l" href={`https://${p.linkedin}`} target="_blank" rel="noreferrer">{t("Profile")}</a>] as [string, ReactNode]] : [])]} /></div>
        </aside>
      </div>
    </div>
  );
}

// ---- Campaign results --------------------------------------------------------------------------------------------------
const FUNCS: [string, number, number, RegExp][] = [[msg("Head of Operations"), 0.36, 0.43, /oper/i], [msg("Finance (CFO, finance team)"), 0.31, 0.36, /cfo|financ/i], ["IT", 0.2, 0.14, /\bit\b|tech/i], [msg("Other titles"), 0.13, 0.07, /^$/]];
export function CampaignResults({ id }: { id: string }) {
  const s = useAbmFlow(); const c = s.campaigns.find((x) => x.id === id);
  if (!c) return <Empty icon="megaphone" title={t("Campaign not found")} action={<Link className="btn" href="/abm/ads">{t("Campaigns")}</Link>} />;
  const a = c.accountId ? s.accounts.find((x) => x.id === c.accountId) : undefined;
  // A live campaign whose creative waits for approval keeps running the approved one (the stage's proof) until then.
  const cur = s.creatives.find((x) => x.id === c.creativeId);
  const runId = cur?.status === "approved" ? cur.id : s.creatives.find((x) => x.status === "approved" && !x.accountId && /proof/i.test(x.name))?.id;
  const crs = s.creatives.filter((x) => x.id === runId || x.id === c.creativeId || (c.accountId ? x.accountId === c.accountId : !x.accountId && x.stage === c.stage));
  const planned = c.daily * 30;
  const movesWhile = a ? a.history.filter((m) => daysSince(m.at) <= 30).length : s.accounts.filter((x) => x.stage !== c.stage && x.history.some((m) => m.to === c.stage) && x.history.at(-1)!.to !== c.stage).length;
  const lim = s.limits!.adsPerWeek;
  return (
    <div className="col" style={{ gap: 28 }}>
      <PageHeader back={["/abm/ads", t("Campaigns")]} title={c.name} sub={c.status === "live" ? t("Live{value1} · ${daily} a day", { value1: c.since ? t(" since {value1}", { value1: fmtDay(c.since) }) : "", daily: c.daily }) : t("Draft · LinkedIn Ads")}
        actions={c.status !== "live" ? undefined : <><select className="input acctsel" style={{ width: 130 }} value={c.daily} onChange={(e) => flow.setDaily(c.id, +e.target.value)} aria-label={t("Daily budget")}>{[...new Set([15, 20, 25, 30, 40, 50, c.daily])].sort((x, y) => x - y).map((d) => <option key={d} value={d}>{t("${d} a day", { d: d })}</option>)}</select>
          {c.status === "live" ? <button className="btn" onClick={() => flow.setCampaign(c.id, "ready")}>{t("Pause")}</button> : null}</>} />
      {c.status !== "live" && <CampaignDraft s={s} c={c} />}
      {c.status === "live" && (<>
      <MetricStrip items={[
        { label: t("Spend"), value: `$${c.spend}`, sub: t("of ${value1} planned", { value1: planned.toLocaleString("en-US") }) },
        { label: t("Views"), value: c.impressions.toLocaleString("en-US"), sub: t("about {value1} people", { value1: Math.round(c.impressions / 2.5).toLocaleString("en-US") }) },
        { label: t("Clicks"), value: c.clicks, sub: c.impressions ? `${((c.clicks / c.impressions) * 100).toFixed(2)}%` : "—" },
        { label: a ? t("Stage after") : t("Moved on"), value: a ? STAGE_LABEL[a.stage] : movesWhile, sub: a ? t("moved {value1} while it ran", { value1: movesWhile > 1 ? t("{value1} times", { value1: movesWhile - 1 }) : "—" }) : t("accounts while it ran") },
      ]} />
      <Section title={<>{t("Creatives")} <span className="dim" style={{ fontWeight: 400 }}>{t("the better one gets the budget")}</span></>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Creative")}</th><th className="num">{t("Views")}</th><th className="num">{t("Clicks")}</th><th className="num">{t("Click rate")}</th><th>{t("Status")}</th></tr></thead>
          <tbody>{crs.map((x) => { const on = x.id === runId && c.status === "live" && c.impressions > 0; return <tr key={x.id}><td><b>{x.headline.replace(/[“”]/g, "")}</b> <span className="sub">· {x.sub}</span></td>
            <td className="num">{on ? c.impressions.toLocaleString("en-US") : <span className="sub">—</span>}</td><td className="num">{on ? c.clicks : <span className="sub">—</span>}</td><td className="num">{on && c.impressions ? `${((c.clicks / c.impressions) * 100).toFixed(2)}%` : <span className="sub">—</span>}</td>
            <td>{x.status === "waiting" ? <button className="btn primary small" onClick={() => flow.approveCreative(x.id)}>{t("Approve")}</button> : on ? <Status tone="good">{t("Live")}</Status> : <Status tone="mute">{t("Approved")}</Status>}</td></tr>; })}</tbody></table></div>
        {c.status === "live" && c.impressions > 1000 && crs.some((x) => x.status === "waiting") && <div className="small dim" style={{ marginTop: 8 }}>{t("People see the current creative about {lim} times a week, the limit. Approve the new version to give them something fresh; the better one then gets the budget.", { lim })}</div>}
      </Section>
      <Section title={<>{t("Who saw it")} <span className="dim" style={{ fontWeight: 400 }}>{t("LinkedIn reports by job function")}</span></>}>
        {!c.impressions ? <Empty icon="bars" title={t("Nothing yet")} text={t("Numbers arrive a day after it goes live.")} /> : (
          <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Function")}</th><th className="num">{t("Views")}</th><th className="num">{t("Clicks")}</th><th>{t("What happened after")}</th></tr></thead>
            <tbody>{FUNCS.map(([f, v, k, re]) => { const who = a?.people.filter((p) => re.test(p.title) && p.engagement !== "none") ?? [];
              return <tr key={f}><td>{tx(f)}</td><td className="num">{Math.round(c.impressions * v).toLocaleString("en-US")}</td><td className="num">{Math.round(c.clicks * k)}</td><td>{who.length ? who.map((p) => <Link key={p.id} className="lnk" href={`/abm/people/${p.id}`}>{p.name} · {p.latest}</Link>) : <span className="sub">—</span>}</td></tr>; })}</tbody></table></div>)}
      </Section>
      </>)}
    </div>
  );
}

// ---- Settings › Team › the daily email to reps ------------------------------------------------------------------------
// Each rep gets their hot accounts every weekday morning (engagement at least
// twice a usual week), what to do about each, and what's booked. No email on a day with nothing hot unless asked.
function RepDigest() {
  const s = useAbmFlow(); const d = { ...DIGEST, ...s.digest }; const r = s.rules!;
  const [rep, setRep] = useState(s.plan.reps[0] ?? "");
  const mine = s.accounts.filter((a) => a.owner === rep);
  const hot = mine.filter((a) => heat(r, a).hot);
  const booked = mine.flatMap((a) => a.sales.filter((x) => new Date(x.at).getTime() > Date.now()).map((x) => ({ a, x })));
  const first = rep.split(" ")[0];
  return (
    <div className="col" style={{ gap: 12, marginTop: 24 }}>
      <div className="row" style={{ gap: 12 }}><b>{t("Daily email to reps")}</b><span className="small dim">{t("Weekdays · their hot accounts · from HubSpot owners")}</span><span className="grow" />
        <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={d.on} onChange={(e) => flow.setDigest({ on: e.target.checked })} />{t("Send it")}</label></div>
      {d.on && <div className="card col" style={{ gap: 14, padding: 16 }}>
        <div className="row" style={{ gap: 16, flexWrap: "wrap" }}>
          <label className="row small" style={{ gap: 6 }}>{t("At")}<input className="input" type="time" style={{ width: 110, height: 30 }} value={d.time} onChange={(e) => flow.setDigest({ time: e.target.value })} aria-label={t("Send time")} />{t("their time")}</label>
          <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={d.zero} onChange={(e) => flow.setDigest({ zero: e.target.checked })} />{t("Also on days with nothing hot")}</label>
          <span className="grow" />
          <div className="chips">{s.plan.reps.map((x) => <button key={x} className={rep === x ? "on" : ""} onClick={() => setRep(x)}>{x.split(" ")[0]}</button>)}</div>
        </div>
        <div className="card col" style={{ gap: 10, padding: 16, background: "var(--n25)" }}>
          <span className="small dim">{t("Preview · to {rep} · {value}", { rep, value: fmtClock(d.time) })}</span>
          {!hot.length && !d.zero ? <span className="small">{t("No email today: none of {first}’s accounts are hot.", { first })}</span> : <>
            <b>{t("Good morning, {first}. {value}", { first, value: hot.length ? t("{length} of your accounts {value2} hot this week.", { length: hot.length, value2: hot.length === 1 ? "is" : "are" }) : t("Nothing is hot today.") })}</b>
            {hot.length > 0 && <List>{hot.map((a) => <Row key={a.id} icon={<Logo a={a} size={20} />} title={<>{a.name} <span className="dim" style={{ fontWeight: 400 }}>· {tx(STAGE_LABEL[a.stage])}</span></>} meta={`${heatWord(heat(r, a))} · ${a.latest}`} right={<span className="small dim">{a.next.who === "sales" ? tx(a.next.text) : t("Marketing: {value1}", { value1: a.next.text.toLowerCase() })}</span>} />)}</List>}
            {booked.length > 0 && <span className="small">{"Booked:"} {booked.map(({ a, x }) => `${a.name}: ${x.text}, ${fmtDay(x.at)}`).join(" · ")}</span>}
            <span className="tiny dim">{t("Each account opens its HubSpot record with the ABM card.")}</span></>}
        </div>
      </div>}
    </div>
  );
}
