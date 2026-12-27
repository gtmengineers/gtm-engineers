"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// ABM's settings and connections in the new look. One panel per settings tab, each the tab's rows in
// plain labelled groups, ONE primary button in the title (LinkedIn's set-up pattern, live-setup.tsx). Same store and
// actions as the old /abm/settings tabs (components/abm-flow/more.tsx, pages.tsx AbmPlan, engine-ui.tsx RulesEditor,
// phase2.tsx HandoffSettings / ContactLimits / TeamSettings) and /abm/connections (setup.tsx LinkedInLive + SyncLog,
// abm-signals.tsx, outbound-waterfall.tsx). Mail and gifts stay out of the new version. The rules'
// "tested on last quarter" line is left out: it was the demo's fixed sample, not the company's deals.
import { useEffect, useState, type ReactNode } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { Done, Group, LoadFailed, Primary, Row, Skeleton, Tabs, Toggle, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { VisitorTools } from "@/components/agent-frame/visitor-tools";
import { abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { DIGEST, SCHEDULES, STAGES, STAGE_LABEL, STAGE_OWNER, STAGE_RULE, TEAM_ROLES, scheduleKey, scheduleLabel, signOffWord, type AbmFlow, type TeamRole } from "@/lib/abm-flow";
import { KIND_LABEL, heat, preview, type Rules } from "@/lib/abm-engine";
import { usePlanIcps } from "@/components/abm-flow/who-fits";
import { post } from "@/components/outbound-agent";
import { cents } from "@/lib/money";
import { Field, Hint, Pills, box, sel, useLinkedInAds, useTag } from "./live-setup";
import { Loading, day, nf, plural } from "@/components/agent-outbound/live-bits";

const grey = (textValue: ReactNode) => <span className="text-body-2-regular text-text-tertiary">{textValue}</span>;
const num = `${box} w-20 text-end`;
function useAbm(): AbmFlow | null { const s = useLiveAbmFlow((textValue) => toast(tx(textValue))); return abmLiveReady() ? s : null; }
const Failed = () => <LoadFailed what="ABM" onRetry={retryAbm} />;
const waiting = () => (abmLiveFailed() ? <Failed /> : <Loading />);
/** A small select of numbers or words. */
function Pick<T extends string | number>({ value, opts, on, label, w = "w-40" }: { value: T; opts: [T, string][]; on: (v: T) => void; label: string; w?: string }) {
  return <select className={`${sel} ${w}`} value={String(value)} aria-label={tx(label)} onChange={(e) => { const o = opts.find((x) => String(x[0]) === e.target.value); if (o) on(o[0]); }}>{opts.map(([v, l]) => <option key={String(v)} value={String(v)}>{tx(l)}</option>)}</select>;
}
/** A whole number, saved when you leave the box. */
function NumBox({ value, max, unit, label, on }: { value: number; max: number; unit: string; label: string; on: (v: number) => void }) {
  return <span className="flex items-center gap-2"><input key={value} type="number" min={1} max={max} step={1} className={num} defaultValue={value} aria-label={tx(label)} title={t("1 to {max}", { max })}
    onBlur={(e) => { const v = Math.min(max, Math.max(1, Math.round(Number(e.target.value) || value))); e.target.value = String(v); if (v !== value) on(v); }} onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }} />{grey(unit)}</span>;
}
/** One of two choices as pills. */
function Two({ label, a, b, isB, on }: { label: string; a: string; b: string; isB: boolean; on: (b: boolean) => void }) {
  return <Pills label={tx(label)} options={[a, b]} value={[isB ? b : a]} onChange={(v) => { if (v.includes(b) && !isB) on(true); else if (v.includes(a) && isB) on(false); }} />;
}

/* ================================================================ the settings panel */

export type SettingsTab = "plan" | "stages" | "handoff" | "limits" | "team";
const TABS: [SettingsTab, string][] = [["plan", msg("Plan")], ["stages", msg("Stages")], ["handoff", msg("Hand-off")], ["limits", msg("Limits")], ["team", msg("Team")]];

/** ABM settings for a signed-in company: one tab's rows at a time; the tabs switch in place. */
export function LiveAbmSettings({ tab: first = "plan", tabs = true }: { tab?: SettingsTab; tabs?: boolean }) {
  const s = useAbm(); const [tab, setTab] = useState<SettingsTab>(first);
  useEffect(() => setTab(first), [first]);
  if (!s) return waiting();
  return (
    <div className="flex flex-col gap-4">
      {tabs && <Tabs items={TABS.map(([id, label]) => [id, tx(label)])} value={tab} onChange={(v) => setTab(v as SettingsTab)} />}
      {tab === "plan" ? <PlanTab s={s} /> : tab === "stages" ? <StagesTab s={s} /> : tab === "handoff" ? <HandoffTab s={s} /> : tab === "limits" ? <LimitsTab s={s} /> : <TeamTab s={s} />}
    </div>
  );
}

/* ---------------------------------------------------------------- Plan and sign-off */

function PlanTab({ s }: { s: AbmFlow }) {
  const { openArtifact } = useFrame(); const p = s.plan; const { plan: icps } = usePlanIcps();
  const both = !!(p.signed.marketing && p.signed.sales);
  const [g, setG] = useState<Record<string, string>>({});
  const val = (k: keyof typeof p.goal) => g[k] ?? (p.goal[k] ? String(p.goal[k]) : "");
  const commit = (k: keyof typeof p.goal) => { if (g[k] === undefined) return; flow.setGoal({ [k]: Math.max(0, Math.round(+g[k]! || 0)) }); setG(({ [k]: _drop, ...rest }) => rest); };
  const goalRow = (k: keyof typeof p.goal, label: string, sub: string, dollar = false) => (
    <Row key={k} label={tx(label)} sub={tx(sub)}><span className="flex items-center gap-1">{dollar && grey("$")}<input className={`${box} w-28 text-end`} inputMode="numeric" placeholder={t("Number")} aria-label={tx(label)} disabled={both} value={val(k)} onChange={(e) => setG({ ...g, [k]: e.target.value.replace(/[^\d]/g, "") })} onBlur={() => commit(k)} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} /></span></Row>
  );
  const firstName = (n: string) => n.split(" ")[0] || n;
  const [naming, setNaming] = useState<string | null>(null);
  const action = both ? <Primary label={t("Change plan")} variant="secondary" onClick={() => flow.changePlan()} />
    : !p.signed.marketing ? (p.lead ? <Primary label={t("Sign as {value}", { value: firstName(p.lead) })} onClick={() => flow.signPlan("marketing", p.lead)} />
      : naming === null ? <Primary label={t("Sign with your name")} onClick={() => setNaming("")} />
      : <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); if (naming.trim()) flow.signPlan("marketing", naming.trim()); }}>
          <input className={`${box} w-40`} autoFocus autoComplete="name" aria-label={t("Your name")} placeholder={t("Your name")} value={naming} onChange={(e) => setNaming(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setNaming(null); }} />
          <Primary label={t("Sign the plan")} disabled={!naming.trim()} title={naming.trim() ? undefined : t("Type your name first")} onClick={() => { if (naming.trim()) flow.signPlan("marketing", naming.trim()); }} />
        </form>)
    : <Primary label={t("Mark agreed by {value}", { value: firstName(p.salesLead || "sales") })} disabled={!p.salesLead} title={p.salesLead ? t("You confirm sales agreed") : t("Add the sales lead first")} onClick={() => flow.signPlan("sales", p.salesLead)} />;
  const sched = (k: "hot" | "interested" | "cold", label: string) => (
    <Row key={k} label={tx(label)}><select className={`${sel} w-52`} disabled={both} value={scheduleKey(p.checks[k])} aria-label={tx(label)} onChange={(e) => { const x = SCHEDULES.find((y) => y.key === e.target.value); if (x) flow.setPlanCheck(k, x.s); }}>
      {SCHEDULES.map((x) => <option key={x.key} value={x.key}>{tx(scheduleLabel(x.s))}</option>)}</select></Row>
  );
  return (
    <>
      <PanelTitle title={t("Plan and sign-off")} sub={t("{quarter} · {from} to {to} · {value}", { quarter: p.quarter, from: p.from, to: p.to, value: both ? signOffWord(p) : t("needs both sign-offs") })} right={action} />
      {both && <Hint>{t("Signed: change the plan to edit it · any change needs both again")}</Hint>}
      <Group title={t("Goal")}>
        {goalRow("opps", t("Opportunities"), t("by {to}", { to: p.to }))}
        {goalRow("accounts", t("Target accounts"), t("on the list"))}
        {goalRow("budget", t("Budget"), t("LinkedIn ads and events"), true)}
        {goalRow("perRep", t("Accounts per rep"), t("with sales, at most"))}
      </Group>
      <Group title={t("ICPs")} action={<Primary label={t("Change ICPs")} variant="ghost" onClick={() => openArtifact("candidates")} />}>
        {!icps ? <Skeleton rows={2} /> : icps.length ? icps.map((r) => <Row key={r.id} label={r.name} sub={[(r.fields.titles ?? []).slice(0, 3).join(", "), (r.fields.countries ?? []).slice(0, 2).join(", ")].filter(Boolean).join(" · ")} />) : <Row label={grey(t("No ICP yet"))} />}
        {p.no.length > 0 && <Row label={t("Never")} sub={p.no.join(" · ")} />}
      </Group>
      <Group title={t("Stages")} action={<Primary label={t("Change the rules")} variant="ghost" onClick={() => openArtifact("abm-settings:stages")} />}>
        {STAGES.map((st) => <Row key={st} label={STAGE_LABEL[st]} sub={STAGE_RULE[st]} value={grey(tx(STAGE_OWNER[st]))} />)}
      </Group>
      <Group title={t("Hand-off to sales")} action={<Primary label={t("Hand-off settings")} variant="ghost" onClick={() => openArtifact("abm-settings:handoff")} />}>
        <Row label={t("Right away")} sub={t("An account reaches Sales working: a Slack message to its owner")} />
        <Row label={t("Monday 8:00")} sub={t("Each rep gets a copy of their accounts")} />
        <Row label={t("1 working day")} sub={t("For the owner to accept; otherwise the weekly review picks it up")} />
        <Row label="HubSpot" sub={t("Stage, buying group and research on the company record")} />
      </Group>
      <Group title={t("Research checks")}>
        {sched("hot", t("Sales working and Opportunity"))}
        {sched("interested", t("Interested"))}
        {sched("cold", t("Target and Aware"))}
      </Group>
      <Group title={t("Sign-off")}>
        {([["marketing", p.lead, t("Marketing")], ["sales", p.salesLead, t("Sales")]] as const).map(([side, who, word]) => { const sg = p.signed[side]; const marked = !!(sg && "markedBy" in sg && sg.markedBy);
          return <Row key={side} label={who || word} sub={t("{word} · {value}", { word: word, value: sg ? day(sg.at) : t("not yet") })}
            value={sg ? <Status size="sm" tone={marked ? "amber" : "good"}>{marked ? t("Marked by you") : t("Signed")}</Status> : grey(t("Not yet"))} />; })}
      </Group>
      <Group title={t("People")}>
        <Row label={t("Runs it")} value={p.lead || grey(t("Not set"))} />
        <Row label={t("Signs off for sales")} value={p.salesLead || grey(t("Not set"))} />
        <Row label={t("Reps")} sub={p.reps.join(", ") || t("None yet")} />
      </Group>
    </>
  );
}

/* ---------------------------------------------------------------- Journey stages (the rules) */

function StagesTab({ s }: { s: AbmFlow }) {
  const { openArtifact } = useFrame();
  const cur = s.rules!; const d = s.ruleDraft ?? cur; const editing = !!s.ruleDraft;
  const n = (k: keyof Rules, label: string) => (
    <input className={`${num} ${d[k] !== cur[k] ? "ring-2 ring-amber-400" : ""}`} type="number" aria-label={tx(label)} value={d[k] as number} onChange={(e) => flow.draftRules({ [k]: +e.target.value } as Partial<Rules>)} />
  );
  const pv = editing ? preview(cur, d, s) : [];
  const handoffChanged = editing && (d.salesScore !== cur.salesScore || d.salesPricing !== cur.salesPricing || d.salesRoles !== cur.salesRoles);
  const salesSigned = !!d.signed?.some((x) => x.by === s.plan.salesLead);
  const action = editing ? <Primary label={t("Apply the rules")} disabled={handoffChanged && !salesSigned} title={handoffChanged && !salesSigned ? t("{value} signs first: it changes the hand-off", { value: s.plan.salesLead || msg("Sales") }) : undefined} onClick={() => flow.applyRules()} /> : undefined;
  return (
    <>
      <PanelTitle title={t("Journey stages")} sub={<span title={t("Rules v{version} · {value}", { version: cur.version, value: editing ? msg("Nothing moves until it's applied") : msg("Change a number to start a draft") })}>{editing ? t("Draft · not applied yet") : t("In use")}</span>} right={action} />
      {editing && <Group title={t("Preview · {value} would move", { value: tn(pv.length, "{count} account", "{count} accounts") })} action={<Primary label={t("Discard draft")} variant="ghost" onClick={() => flow.discardDraft()} />}>
        {pv.length ? pv.map(({ a, from, to }) => <Row key={a.id} label={a.name} sub={t("{value} → {value2}{value3}", { value: STAGE_LABEL[from], value2: STAGE_LABEL[to], value3: to === "sales" ? t(" · handed to {owner}", { owner: a.owner }) : "" })} onClick={() => openArtifact(`account:${a.id}`)} />) : <Row label={grey(t("No account moves with these rules"))} />}
        {handoffChanged && <Row label={t("Changes the hand-off, so {value} signs again", { value: s.plan.salesLead || "sales" })} value={salesSigned ? <Status size="sm" tone="good">{t("Signed")}</Status> : <Primary label={t("Sign as {value}", { value: (s.plan.salesLead || "sales").split(" ")[0] })} variant="secondary" disabled={!s.plan.salesLead} onClick={() => flow.signDraft(s.plan.salesLead)} />} />}
      </Group>}
      <Hint>{t("Everything on a line must be true, in the last 30 days")}</Hint>
      <Group title={t("Target → Aware")}><Row label={t("Any engagement")} sub={t("An ad click, a visit or content")} /></Group>
      <Group title={t("Aware → Interested")}>
        <Row label={t("Score at least")}>{n("interestedScore", t("Interested score"))}</Row>
        <Row label={t("People engaged")} sub={t("Or one strong action")}>{n("interestedPeople", t("People engaged"))}</Row>
      </Group>
      <Group title={t("Interested → Sales working")} action={<Status size="sm" tone="amber">{t("Hand-off")}</Status>}>
        <Row label={t("A buying signal, or score at least")}>{n("salesScore", t("Sales score"))}</Row>
        <Row label={t("Pricing visits by a known person")}>{n("salesPricing", t("Pricing visits"))}</Row>
        <Row label={t("Buying roles engaged")}>{n("salesRoles", t("Buying roles engaged"))}</Row>
      </Group>
      <Group title={t("Sales working → Opportunity")}><Row label={t("A deal opened in HubSpot")} /></Group>
      <Group title={t("Back a stage")}>
        <Row label={t("Score under")}>{n("backScore", t("Back score"))}</Row>
        <Row label={t("For days")}>{n("backDays", t("Back days"))}</Row>
      </Group>
      <Group title={t("Stuck")}><Row label={t("Days without moving")} sub={t("Goes to the weekly review")}>{n("stuckDays", t("Stuck days"))}</Row></Group>
      <Group title={t("Points")}>
        {(Object.keys(KIND_LABEL) as (keyof Rules["points"])[]).map((k) => <Row key={k} label={KIND_LABEL[k]}>
          <input className={`${num} ${d.points[k] !== cur.points[k] ? "ring-2 ring-amber-400" : ""}`} type="number" aria-label={KIND_LABEL[k]} value={d.points[k] ?? 0} onChange={(e) => flow.draftRules({ points: { ...d.points, [k]: +e.target.value } })} />
        </Row>)}
      </Group>
      <Group title={t("How much each signal counts")}>
        <Row label={t("Buying role")} value={`× ${d.role}`} />
        <Row label={t("No role")} value={`× ${d.noRole}`} />
        <Row label={t("Anonymous")} value={`× ${d.anonymous}`} />
        <Row label={t("Older signals")} sub={t("Count fully for {fullDays} days, half at {halfDays}, not at all after {goneDays}", { fullDays: d.fullDays, halfDays: d.halfDays, goneDays: d.goneDays })} />
        <Row label={t("Limit")} sub={t("One kind adds at most {weeklyCap} a week", { weeklyCap: d.weeklyCap })} />
        <Row label={t("Unsure visitors")} sub={t("Under {value}% sure it's the company: asks you first", { value: Math.round(d.matchMin * 100) })} />
      </Group>
      <Group title={t("Versions")}>
        <Row label={t("v{version}", { version: cur.version })} sub={cur.note ?? t("Current")} value={<Status size="sm" tone="good">{t("Live")}</Status>} />
        {(s.ruleVersions ?? []).map((v) => <Row key={v.version} label={t("v{version}", { version: v.version })} sub={v.note} value={<Primary label={t("Roll back")} variant="ghost" onClick={() => flow.rollback(v.version)} />} />)}
      </Group>
    </>
  );
}

/* ---------------------------------------------------------------- Hand-off to sales */

const THENS = [msg("Marketing keeps warming"), msg("Back in 30 days"), msg("To the weekly review")];
function HandoffTab({ s }: { s: AbmFlow }) {
  const h = s.handoffSet!; const signed = s.plan.signed.sales;
  const ex = s.accounts.find((x) => x.stage === "sales") ?? s.accounts[0];
  const help = ex ? ex.report?.angle?.text ?? ex.research?.help?.[0]?.fit : undefined;
  return (
    <>
      <PanelTitle title={t("Hand-off to sales")} sub={t("Part of the plan{value} · saved as you change it", { value: signed ? t(" · {who} signed", { who: signed.who }) : "" })} />
      <Group title={t("Before it goes to sales")}>
        <Row label={t("Who sees the brief first")}><Two label={t("Before it goes to sales")} a={t("Straight to the rep")} b={t("Marketing checks first")} isB={h.check} on={(v) => flow.setHandoffSet({ check: v })} /></Row>
        {h.check && <Row label={t("Time to edit or hold the brief")} sub={t("Then it goes on its own · demo requests always go straight away")}><NumBox label={t("Hours to check")} value={h.holdHours} max={24} unit={t("working hours")} on={(v) => flow.setHandoffSet({ holdHours: v })} /></Row>}
      </Group>
      <Group title={t("If the rep doesn't accept")}>
        <Row label={t("Remind the rep in Slack after")}><NumBox label={t("Remind after")} value={h.remindDays} max={30} unit={t("working days")} on={(v) => flow.setHandoffSet({ remindDays: v })} /></Row>
        <Row label={t("Tell {value} after", { value: s.plan.salesLead || msg("the sales manager") })} sub={t("And show it on Home")}><NumBox label={t("Escalate after")} value={h.escalateDays} max={30} unit={t("working days")} on={(v) => flow.setHandoffSet({ escalateDays: v })} /></Row>
        <Row label={t("A rep holds at most")} sub={t("More wait in a queue on Hand-offs while marketing keeps warming them")}><NumBox label={t("Accounts per rep")} value={h.repCap} max={500} unit={t("accounts")} on={(v) => flow.setHandoffSet({ repCap: v })} /></Row>
        <Row label={t("No owner")} sub={t("Goes to {value} to assign", { value: s.plan.salesLead || msg("the sales lead") })} />
      </Group>
      <Group title={t("“Not now” reasons")} action={grey(t("The rep picks one; it goes back to Interested"))}>
        {h.reasons.map((r, i) => <Row key={r.text} label={tx(r.text)}><Pick label={t("Then, for {text}", { text: r.text })} w="w-56" value={r.then} opts={THENS.map((textValue) => [textValue, textValue])} on={(v) => flow.setReason(i, v)} /></Row>)}
      </Group>
      <Group title={t("What the rep gets")}>
        <Row label={t("Right away")} sub={t("A Slack message: why now, who, what marketing did, how we can help · Accept / Not now")} />
        <Row label={t("Monday 8:00")} sub={t("Their accounts this week")} />
        <Row label={t("In HubSpot")} sub={t("The ABM card on the company record")} />
      </Group>
      {ex && <Group title={t("Example · {name}", { name: ex.name })}>
        <Row label={t("{name} is ready for you", { name: ex.name })} sub={ex.latest && ex.latest !== "–" ? ex.latest : t("Stage: {value}", { value: STAGE_LABEL[ex.stage] })} />
        <Row label={t("Buying group")} sub={t("{value} · {value2}", { value: tn(ex.people.length, "{count} person", "{count} people"), value2: ex.people.filter((p) => p.engagement === "engaged").map((p) => p.name).join(", ") || t("none engaged yet") })} />
        {help && <Row label={t("How we can help")} sub={help} />}
      </Group>}
    </>
  );
}

/* ---------------------------------------------------------------- Contact limits */

function LimitsTab({ s }: { s: AbmFlow }) {
  const l = s.limits!;
  return (
    <>
      <PanelTitle title={t("Contact limits")} sub={t("So no one hears from you too often · saved as you change it")} />
      <Group title={t("Per person, per week")}>
        <Row label={t("Ads seen at most")} sub={t("A creative seen more is paused")}><NumBox label={t("Ads per week")} value={l.adsPerWeek} max={50} unit={t("times")} on={(v) => flow.setLimits({ adsPerWeek: v })} /></Row>
        <Row label={t("Rep posts at most")} sub={t("Tagged or sent")}><NumBox label={t("Rep posts per week")} value={l.postsPerWeek} max={20} unit={t("times")} on={(v) => flow.setLimits({ postsPerWeek: v })} /></Row>
        <Row label={t("Sales emails")} sub={t("Sales' own sequences, in HubSpot; ABM adds none")} />
      </Group>
      <Group title={t("With Outbound")}>
        <Row label={t("An account on the ABM list leaves Outbound's plays")} sub={t("Its people aren't emailed by Outbound")}><Toggle label={t("Leaves Outbound's plays")} on={l.outboundOwner} onChange={(v) => flow.setLimits({ outboundOwner: v })} /></Row>
        <Row label={t("If Outbound emailed someone in the last")} sub={t("ABM waits for that to finish")}><NumBox label={t("Days")} value={l.outboundWaitDays} max={365} unit={t("days")} on={(v) => flow.setLimits({ outboundWaitDays: v })} /></Row>
      </Group>
      <Group title={t("Never contact")}>
        <Row label={t("From the plan")} sub={[s.plan.no[0], msg("Competitors"), msg("Do not contact in HubSpot"), msg("People who left")].filter(Boolean).join(" · ")} />
        <Row label={t("No new touches from")}>
          <span className="flex items-center gap-2"><input className={`${box} w-24`} value={l.quietFrom} placeholder={t("Time")} onChange={(e) => flow.setLimits({ quietFrom: e.target.value })} aria-label={t("Quiet from")} />{grey(t("to"))}<input className={`${box} w-24`} value={l.quietTo} placeholder={t("Time")} onChange={(e) => flow.setLimits({ quietTo: e.target.value })} aria-label={t("Quiet to")} /></span>
        </Row>
      </Group>
    </>
  );
}

/* ---------------------------------------------------------------- Team and notifications */

const GETS: Record<TeamRole, string> = {
  Admin: msg("Slack: approvals, stuck, late hand-offs · Email: Monday summary"),
  Marketing: msg("Slack: drafts ready"),
  "Sales manager": msg("Slack: late hand-offs, accounts with no owner"),
  Rep: msg("Slack: hand-offs · Email: hot accounts each weekday, Monday copy"),
  Viewer: msg("Email: Monday summary"),
};
function TeamTab({ s }: { s: AbmFlow }) {
  const [inv, setInv] = useState(false); const [n, setN] = useState(""); const [e, setE] = useState(""); const [r, setR] = useState<TeamRole>(msg("Rep"));
  const d = { ...DIGEST, ...s.digest }; const rules = s.rules!;
  const [rep, setRep] = useState(s.plan.reps[0] ?? "");
  const hot = s.accounts.filter((a) => a.owner === rep && heat(rules, a).hot);
  const send = () => { flow.invite(n, e, r); setN(""); setE(""); setInv(false); };
  return (
    <>
      <PanelTitle title={t("Team and notifications")} sub={t("Reps don't need to sign in; they get a Slack message")} right={inv ? <Primary label={t("Send invite")} disabled={!n.trim()} onClick={send} /> : <Primary label={t("Invite a person")} variant="secondary" onClick={() => setInv(true)} />} />
      {inv && <Group title={t("Invite")} action={<Primary label={t("Cancel")} variant="ghost" onClick={() => setInv(false)} />}>
        <div className="flex flex-col gap-3 py-3 pe-3">
          <Field label={t("Name")}><input className={box} placeholder={t("Name")} value={n} onChange={(x) => setN(x.target.value)} aria-label={t("Name")} autoFocus /></Field>
          <Field label={t("Work email")}><input spellCheck={false} autoCapitalize="none" autoCorrect="off" className={box} type="email" placeholder={t("name@company.com")} value={e} onChange={(x) => setE(x.target.value)} aria-label={t("Work email")} /></Field>
          <Field label={t("Role")}><Pick label={t("Role")} w="w-60" value={r} opts={TEAM_ROLES.map(([k, l]) => [k, `${tx(k)} · ${tx(l).toLowerCase()}`])} on={setR} /></Field>
        </div>
      </Group>}
      <Group title={t("People · {value}", { value: nf(s.team?.length ?? 0) })}>
        {(s.team ?? []).map((m) => <Row key={m.id} label={m.name} sub={[m.title || m.email, m.invited ? t("invited") : "", tx(GETS[m.role])].filter(Boolean).join(" · ")}>
          <Pick label={t("Role for {name}", { name: m.name })} w="w-44" value={m.role} opts={TEAM_ROLES.map(([k]) => [k, k])} on={(v) => flow.setMember(m.id, { role: v })} />
        </Row>)}
        {!s.team?.length && <Row label={grey(t("No one yet"))} />}
      </Group>
      <Group title={t("Daily email to reps")} action={<Toggle label={t("Send the daily email")} on={d.on} onChange={(v) => flow.setDigest({ on: v })} />}>
        <Row label={t("Weekdays · their hot accounts")} sub={t("From HubSpot's owners")} />
        {d.on && <>
          <Row label={t("At, their time")}><input className={`${box} w-32`} type="time" value={d.time} onChange={(x) => flow.setDigest({ time: x.target.value })} aria-label={t("Send time")} /></Row>
          <Row label={t("Also on days with nothing hot")}><Toggle label={t("Also on quiet days")} on={d.zero} onChange={(v) => flow.setDigest({ zero: v })} /></Row>
          {s.plan.reps.length > 0 && <Row label={t("Preview for")}><Pick label={t("Rep")} w="w-44" value={rep} opts={s.plan.reps.map((x) => [x, x])} on={setRep} /></Row>}
          {rep && <Row label={!hot.length && !d.zero ? t("No email today: none of {value}'s accounts are hot", { value: rep.split(" ")[0] }) : t("Good morning, {value}. {value2}", { value: rep.split(" ")[0], value2: hot.length ? t("{value} hot this week.", { value: tn(hot.length, "{count} account", "{count} accounts") }) : msg("Nothing is hot today.") })}
            sub={hot.slice(0, 5).map((a) => `${a.name} · ${STAGE_LABEL[a.stage]}`).join(" · ") || undefined} />}
        </>}
      </Group>
    </>
  );
}

/* ================================================================ ABM connections */

/** The tools ABM uses, the signals its plays read and who its data columns ask first, for a signed-in company. */
export function LiveAbmConnections() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const li = useLinkedInAds(); const tag = useTag(); const [visits, setVisits] = useState(false);
  if (!s) return waiting();
  const c = s.setup.connected;
  const connect = (name: string, on: boolean) => on ? <Status size="sm" tone="good">{t("Connected")}</Status> : <Primary label={t("Connect {name}", { name: name })} variant="ghost" onClick={() => openArtifact("connections")} />;
  const liOn = li.st?.state === "ready" || (!li.st && c.linkedin);
  const seen = tag?.lastSeenAt;
  const log = s.sync?.log ?? [];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("ABM connections")} sub={[c.hubspot && "HubSpot", c.slack && "Slack", liOn && "LinkedIn Ads"].filter(Boolean).join(" · ") || t("Nothing connected yet")} right={<Primary label={t("See all connections")} variant="secondary" onClick={() => openArtifact("connections")} />} />
      <Group title={t("Tools")}>
        <Row label="HubSpot" sub={t("Owners, deals and the ABM card on each company")} value={connect("HubSpot", c.hubspot)} />
        <Row label="LinkedIn Ads" sub={li.st?.state === "reconnect" ? (li.st.error ?? msg("LinkedIn signed us out")) : li.st?.state === "ready" ? [li.st.adAccount?.name, li.st.adAccount?.currency].filter(Boolean).join(" · ") : li.st && !li.st.configured ? t("Not ready to connect yet") : t("Ads to each stage and per-company results")}
          value={liOn ? <span className="flex items-center gap-1"><Status size="sm" tone="good">{t("Connected")}</Status>{li.st?.state === "ready" && <Primary label={t("Disconnect")} variant="ghost" disabled={li.busy} onClick={() => void li.post({ disconnect: true })} />}</span>
            : li.st && !li.st.configured ? undefined : li.st?.state === "pick_account" ? grey(t("Pick an ad account below"))
            : <Primary label={li.st?.state === "reconnect" ? t("Reconnect LinkedIn") : t("Connect LinkedIn Ads")} variant="ghost" href="/api/abm/linkedin/start" />} />
        {li.st?.state === "pick_account" && (li.st.accounts ?? []).map((x) => <Row key={x.id} label={t("{name}{value}", { name: x.name, value: x.test ? msg(" · test account") : "" })} sub={t("{currency} · {value}", { currency: x.currency, value: x.role.toLowerCase().replace(/_/g, " ") })}
          value={<Primary label={t("Use this account")} variant="secondary" disabled={li.busy || !x.canWrite} title={x.canWrite ? undefined : t("Your role on this account can't create campaigns")} onClick={() => void li.post({ adAccount: x.id })} />} />)}
        <Row label="Slack" sub={t("Hand-offs and the Monday summary")} value={connect("Slack", c.slack)} />
        <Row label={t("Website visits")} sub={seen ? t("Tag seen {value}{value2}", { value: day(seen), value2: tag?.lastSeenUrl ? t(" on {value}", { value: tag.lastSeenUrl.replace(/^https?:\/\//, "").slice(0, 40) }) : "" }) : t("Leadfeeder, Snitcher, RB2B or Warmly")}
          value={<Primary label={visits ? t("Done") : t("Connect your visitor tool")} variant="ghost" onClick={() => setVisits(!visits)} />} />
      </Group>
      {visits && <VisitorTools />}
      <PlaySignals />
      <DataProviders />
      <Group title={t("What ABM did with your tools")}>
        {!log.length ? <Row label={grey(t("Nothing yet · HubSpot is read every 15 minutes once it's connected"))} />
          : log.slice(0, 12).map((x, i) => <Row key={i} label={tx(x.text)} sub={new Date(x.at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })} value={x.ok ? undefined : <Status size="sm" tone="amber">{t("Didn't work")}</Status>} />)}
      </Group>
    </div>
  );
}

/* ---------------------------------------------------------------- Signals for plays (abm-signals.tsx) */

type Ev = { id: string; name: string; date: string; url?: string; matched: string[]; note?: string; loadAsked?: string };
type Run = { at: string; note: string };
type SigView = { pages: { url: string; whose: string }[]; g2: boolean; events: Ev[]; runs: Partial<Record<"engaged" | "jobs" | "g2" | "events", Run>>; on: Record<"engaged_post" | "new_team" | "g2" | "event", boolean> };
const host = (u: string) => u.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");
const area = "min-h-24 w-full rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring";

function PlaySignals() {
  const [v, setV] = useState<SigView | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const [key, setKey] = useState(""); const [ev, setEv] = useState({ name: "", date: "", url: "", pasted: "" }); const [adding, setAdding] = useState(false);
  const [tries, setTries] = useState(0);
  useEffect(() => { setErr(""); void fetch("/api/abm/signals", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then(setV).catch(() => setErr(t("load"))); }, [tries]);
  const send = async (body: object, what: string) => {
    setBusy(what); setErr("");
    const r = await fetch("/api/abm/signals", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) { setErr(j.error ?? t("Couldn't save")); return false; } setV(j); return true;
  };
  if (!v) return <Group title={t("Signals for plays")}>{err ? <LoadFailed what={t("the signals")} onRetry={() => setTries((x) => x + 1)} /> : <Skeleton rows={2} />}</Group>;
  const state = (on: boolean, run?: Run) => `${on ? t("Play on") : t("Play off")}${run ? ` · ${day(run.at)}: ${run.note}` : on ? t(" · first read on the next run") : ""}`;
  return (
    <Group title={t("Signals for plays")}>
      {err && <div className="py-2 pe-3"><Warn>{tx(err)}</Warn></div>}
      <Row label={t("Engaged with us or a competitor")} sub={t("{value} · {value2}", { value: v.pages.length ? v.pages.map((p) => (p.whose === "you" ? t("Your page") : p.whose)).join(" · ") : t("Add your page in Company and competitors in Competitors"), value2: state(v.on.engaged_post, v.runs.engaged) })} />
      <Row label={t("Building a new team")} sub={t("Your accounts' job posts, read weekly · {value}", { value: state(v.on.new_team, v.runs.jobs) })} />
      <Row label={t("G2 buyer intent")} sub={t("From your own G2 account · {value}", { value: state(v.on.g2, v.runs.g2) })}
        value={v.g2 ? <span className="flex items-center gap-1"><Status size="sm" tone="good">{t("Key in")}</Status><Primary label={t("Remove")} variant="ghost" disabled={!!busy} onClick={() => void send({ g2_disconnect: true }, "g2")} /></span> : undefined} />
      {!v.g2 && <div className="flex flex-wrap items-center gap-2 py-2.5 pe-3">
        <input className={`${box} w-72`} type="password" autoComplete="off" placeholder={t("Paste your G2 API key")} aria-label={t("G2 API key")} value={key} onChange={(e) => setKey(e.target.value)} />
        <Primary busy={busy === "g2"} label={busy === "g2" ? t("Checking with G2…") : t("Connect G2")} variant="ghost" disabled={!!busy || !key.trim()} onClick={async () => { if (await send({ g2_key: key }, "g2")) setKey(""); }} />
      </div>}
      <Row label={t("Before the event")} sub={t("Accounts on an exhibitor or speaker list · {value}", { value: state(v.on.event, v.runs.events) })} value={!adding ? <Primary label={t("Add an event")} variant="ghost" onClick={() => setAdding(true)} /> : undefined} />
      {v.events.map((e) => <Row key={e.id} label={e.name} sub={[day(e.date), e.loadAsked ? msg("reading the list…") : e.note ?? t("{value} of your accounts", { value: nf(e.matched.length) }), e.url ? host(e.url) : ""].filter(Boolean).join(" · ")}
        value={<Primary label={t("Remove")} variant="ghost" disabled={!!busy} onClick={() => void send({ remove_event: e.id }, `rm:${e.id}`)} />} />)}
      {adding && <div className="flex flex-col gap-3 py-3 pe-3">
        <Field label={t("Event name")}><input className={box} placeholder={t("Event name")} value={ev.name} onChange={(e) => setEv({ ...ev, name: e.target.value })} aria-label={t("Event name")} /></Field>
        <Field label={t("Date")}><input className={`${box} w-44`} type="date" value={ev.date} onChange={(e) => setEv({ ...ev, date: e.target.value })} aria-label={t("Event date")} /></Field>
        <Field label={t("Exhibitor or speaker page")} hint={t("Reading a link costs about $0.02")}><input className={box} placeholder={t("Link")} value={ev.url} onChange={(e) => setEv({ ...ev, url: e.target.value })} aria-label={t("Exhibitor or speaker page")} /></Field>
        <Field label={t("Or company names or websites, one per line")}><textarea className={area} value={ev.pasted} onChange={(e) => setEv({ ...ev, pasted: e.target.value })} aria-label={t("Company names or websites")} /></Field>
        <span className="flex gap-1 px-1"><Primary busy={busy === "event"} label={busy === "event" ? t("Adding…") : t("Add event")} variant="secondary" disabled={!!busy || !ev.name.trim()} onClick={async () => { if (await send({ event: ev }, "event")) { setAdding(false); setEv({ name: "", date: "", url: "", pasted: "" }); } }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setAdding(false)} /></span>
      </div>}
    </Group>
  );
}

/* ---------------------------------------------------------------- Data providers (outbound-waterfall.tsx, ABM's own order) */

const TYPES: [string, string][] = [["email", msg("Work email")], ["phone", msg("Mobile phone")], ["personal_email", msg("Personal email")], ["linkedin", msg("LinkedIn URL")], ["domain", msg("Domain")], ["company", msg("Company details")]];
type Finder = { key: string; name: string; credits_per_100: number; found_rate: number; needs: string };
type WPrefs = { mode: "automatic" | "custom"; finders?: { key: string; on: boolean }[]; providers?: { key: string; on: boolean }[]; verifier?: string; catch_all?: boolean; drop_role?: boolean; drop_free?: boolean; recheck_days?: number; check?: string | null; mobile_only?: boolean; cap_usd: number };
type WData = { prefs?: WPrefs; workspace?: WPrefs; finders: Finder[]; verifiers?: { key: string; name: string; credits_per_100: number }[]; checks?: { key: string; name: string; credits_per_100: number }[]; catch_all?: { name: string; credits_per_100: number }; cap_credits: number };
const NEEDS: Record<string, string> = { linkedin: msg("LinkedIn link"), name: msg("Name + domain"), either: msg("LinkedIn or name + domain") };

function DataProviders() {
  const [textValue, setT] = useState("email");
  const [d, setD] = useState<WData | null>(null); const [p, setP] = useState<WPrefs | null>(null); const [cap, setCap] = useState("");
  const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null); const [n, setN] = useState(0);
  useEffect(() => { setD(null); setP(null); setMsg(null);
    fetch(`/api/outbound/waterfall?agent=abm${textValue === "email" ? "" : `&type=${textValue}`}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j: WData) => { setD(j); setP(j.prefs ?? j.workspace ?? null); setCap(String((j.cap_credits ?? 0) / 100)); }).catch(() => setMsg({ text: t("Couldn't load · try again"), bad: true }));
  }, [textValue, n]);
  const list = p ? p.finders ?? p.providers ?? [] : [];
  const set = (x: Partial<WPrefs>) => { if (p) setP({ ...p, ...x }); setMsg(null); };
  const setList = (l: { key: string; on: boolean }[]) => set(p?.finders ? { finders: l } : { providers: l });
  const move = (i: number, dir: -1 | 1) => { const j = i + dir; if (j < 0 || j >= list.length) return; const l = [...list]; [l[i], l[j]] = [l[j]!, l[i]!]; setList(l); };
  const by = new Map((d?.finders ?? []).map((f) => [f.key, f]));
  const save = async () => {
    if (!p) return; setBusy(true);
    const { ok, j } = await post("/api/outbound/waterfall", { ...(textValue === "email" ? {} : { type: textValue }), agent: "abm", prefs: p, cap_credits: Math.round((Number(cap) || 0) * 100) }).catch(() => ({ ok: false, j: {} as any }));
    setBusy(false);
    if (!ok) { setMsg({ text: j?.error ?? t("Didn't save"), bad: true }); return; }
    setP(j.prefs ?? p); if (j.cap_credits) setCap(String(j.cap_credits / 100)); setMsg({ text: t("Saved · new searches use it") });
  };
  const copy = async () => { const { ok, j } = await post("/api/outbound/waterfall", { agent: "abm", copy: "outbound" }).catch(() => ({ ok: false, j: {} as any })); setN(n + 1); setTimeout(() => setMsg(ok ? { text: t("Copied Outbound's order for every type") } : { text: j?.error ?? t("Didn't copy"), bad: true }), 0); };
  let k = 0;
  return (
    <section aria-label={t("Data providers")} className="flex flex-col gap-3">
      <div className="flex min-h-7 items-center gap-2 px-1"><h3 className="text-body-medium text-text-secondary">{t("Data providers")}</h3><span className="flex-1" /><Primary label={t("Copy from Outbound")} variant="ghost" onClick={() => void copy()} /></div>
      <Hint>{t("Who ABM's table columns ask first, second and next · separate from Outbound's")}</Hint>
      <Tabs items={TYPES.map(([id, label]) => [id, tx(label)])} value={textValue} onChange={setT} />
      {!d || !p ? (msg?.bad ? <LoadFailed what={t("the data providers")} onRetry={() => setN(n + 1)} /> : <Loading />) : <>
        <Group title={t("Order")} action={<Two label={t("Order")} a={t("Automatic")} b={t("My order")} isB={p.mode === "custom"} on={(v) => set({ mode: v ? "custom" : "automatic" })} />}>
          {p.mode === "automatic" ? <Row label={t("Cheapest first, across {value} providers", { value: nf(d.finders.length) })} sub={t("Each value shows who found it")} />
            : list.map((f, i) => { const x = by.get(f.key); if (!x) return null; return (
              <Row key={f.key} className={f.on ? undefined : "opacity-60"} label={t("{value}{name}", { value: f.on ? `${++k}. ` : "", name: x.name })} sub={t("{value} · {value2} per 100 found · finds {value3}%", { value: tx(NEEDS[x.needs] ?? x.needs), value2: cents(x.credits_per_100), value3: Math.round(x.found_rate * 100) })}>
                <span className="flex items-center gap-1">
                  <Primary label={t("Move up")} variant="ghost" disabled={i === 0} title={t("Move {name} up", { name: x.name })} onClick={() => move(i, -1)} />
                  <Primary label={t("Move down")} variant="ghost" disabled={i === list.length - 1} title={t("Move {name} down", { name: x.name })} onClick={() => move(i, 1)} />
                  <Toggle label={t("{name} on", { name: x.name })} on={f.on} onChange={() => setList(list.map((y, j) => (j === i ? { ...y, on: !y.on } : y)))} />
                </span>
              </Row>); })}
        </Group>
        <Group title={t("Checks")}>
          {d.verifiers?.length ? <Row label={t("Check with")}><select className={`${sel} w-64`} value={p.verifier} aria-label={t("Verifier")} onChange={(e) => set({ verifier: e.target.value })}>{d.verifiers.map((x) => <option key={x.key} value={x.key}>{x.name} · {cents(x.credits_per_100)}/100</option>)}</select></Row> : null}
          {p.finders && <Row label={t("Double-check unsure emails")} sub={d.catch_all ? t("{name} · {value}/100", { name: d.catch_all.name, value: cents(d.catch_all.credits_per_100) }) : undefined}><Toggle label={t("Double-check unsure emails")} on={!!p.catch_all} onChange={(v) => set({ catch_all: v })} /></Row>}
          {p.finders && <Row label={t("Skip info@ and sales@")}><Toggle label={t("Skip info@ and sales@")} on={!!p.drop_role} onChange={(v) => set({ drop_role: v })} /></Row>}
          {textValue === "email" && <Row label={t("Skip Gmail and Yahoo")}><Toggle label={t("Skip Gmail and Yahoo")} on={!!p.drop_free} onChange={(v) => set({ drop_free: v })} /></Row>}
          {textValue === "email" && <Row label={t("Check again before sending if older than")}><span className="flex items-center gap-1"><input className={num} type="number" min={1} max={365} aria-label={t("Days")} value={p.recheck_days ?? 90} onChange={(e) => set({ recheck_days: Number(e.target.value) })} />{grey("days")}</span></Row>}
          {d.checks?.length ? <Row label={t("Check each number")}><select className={`${sel} w-64`} value={p.check ?? ""} aria-label={t("Number check")} onChange={(e) => set({ check: e.target.value || null })}><option value="">{t("No check")}</option>{d.checks.map((x) => <option key={x.key} value={x.key}>{x.name} · {cents(x.credits_per_100)}/100</option>)}</select></Row> : null}
          {d.checks?.length ? <Row label={t("Mobile numbers only")}><Toggle label={t("Mobile numbers only")} on={!!p.mobile_only} onChange={(v) => set({ mobile_only: v })} /></Row> : null}
          <Row label={t("Most per row")}><span className="flex items-center gap-1">{grey("$")}<input className={num} inputMode="decimal" aria-label={t("Most per row")} value={cap} onChange={(e) => { setCap(e.target.value.replace(/[^0-9.]/g, "")); setMsg(null); }} /></span></Row>
        </Group>
        <div className="flex items-center gap-2 px-1"><Primary busy={!!busy} label={busy ? t("Saving…") : t("Save the order")} variant="secondary" disabled={busy} onClick={() => void save()} />{msg && (msg.bad ? <Warn>{tx(msg.text)}</Warn> : <Done>{tx(msg.text)}</Done>)}</div>
      </>}
    </section>
  );
}
