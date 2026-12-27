"use client";
import { t, tn, msg, tx } from "@/lib/i18n";

// ABM in the new look for a signed-in company: the company's own ABM, the same store and actions
// as the old screens (lib/abm-flow-store.tsx: the server copy at /api/abm/flow, saved with its version; the worker's
// abm_flow_sync carries hand-offs to Slack, HubSpot both ways, research, people searches, plays, approved mail and
// gifts). Landing pages read /api/abm/lp/pages; mail tools connect with POST /api/abm/mail (the key is checked by the
// tool, never shown again). Set-up, plan, settings, connections, play steps and ads are their own native panels
// (live-setup.tsx, live-plays.tsx, live-settings.tsx, live-ads.tsx). Only for a signed-in company (live-resolve.tsx).
import { their } from "@/lib/possessive";
import { RiAdvertisementLine, RiBuilding2Line, RiCalendarCheckLine, RiGiftLine, RiGroupLine, RiLayoutLine, RiMailLine, RiPulseLine, RiSlideshowLine } from "@remixicon/react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { DataTable, EmptyState, NeedsList, Status, useFrame, useUndo, type Column } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { Card, Group, Line, LoadFailed, Primary, Row, Tabs, Toggle } from "@/components/agent-frame/ui";
import { absorbAbmAccounts, abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { abmNeeds, abmRunning } from "@/lib/abm-needs";
import {
  MAIL_KIND, MAIL_NAME, ROLES, STAGES, STAGE_LABEL, daysInStage, deliveryWords, handoffBrief, handoffLine, isStuck, missingRoles, movedFrom, movedThisWeek, newFindings, signOffWord,
  type AbmFlow, type Account, type Addr, type MailItem, type MailVia, type Role, type Stage,
} from "@/lib/abm-flow";
import { PanelTitle } from "./ui";
import { LiveAbmSetup } from "./live-setup";
import { LivePlanAccounts } from "./live-plays";
import { area, day, input, Loading, Note, nf, plural, Problem, send, useGet, when } from "@/components/agent-outbound/live-bits";
import { tidyPrice } from "@/lib/job-price";
import { money as usdText } from "@/lib/money";

/* ================================================================ shared */

const FIND_USD = 0.01;      // one role search (lib/server/credits.ts abm.find_people)
const CHECK_USD = 0.01;     // one full research check (pipeline/engine/research-report.ts REPORT_USD.full)
const usd = (n: number) => usdText(n);
const say = (textValue: string) => { toast(tx(textValue)); };
const pill = (on: boolean) => `min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium tabular-nums ${on ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`;
const sel = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-2 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
const btnLink = "cursor-pointer text-start hover:underline";
const stageTone = (s: Stage) => (s === "sales" || s === "opportunity" || s === "won" ? "good" : s === "interested" ? "amber" : "neutral") as "good" | "amber" | "neutral";
const StageTag = ({ s }: { s: Stage }) => <Status size="sm" tone={stageTone(s)}>{tx(STAGE_LABEL[s])}</Status>;
const grey = (textValue: ReactNode) => <span className="text-body-2-regular text-text-tertiary">{textValue}</span>;

/** The company's ABM, loaded; until it's set up, the step that sets it up. */
function useAbm(): AbmFlow | null {
  // The store re-renders its readers when the first server read lands (abmLiveReady flips then).
  const s = useLiveAbmFlow(say);
  return abmLiveReady() ? s : null;
}
const Failed = () => <LoadFailed what="ABM" onRetry={retryAbm} />;
function Wait({ s, children }: { s: AbmFlow | null; children: (s: AbmFlow) => ReactNode }) {
  const { openArtifact } = useFrame();
  const ready = !!s;
  useEffect(() => { if (ready) void absorbAbmAccounts(); }, [ready]);
  if (!s) return abmLiveFailed() ? <Failed /> : <Loading />;
  // Set-up hides nothing that exists: with accounts on the list (from a chat or the older table) the
  // panels show them; only an empty ABM is the set-up page.
  if (!s.setup.done && !s.accounts.length) return <EmptyState icon={RiBuilding2Line} title={t("ABM isn't set up yet")} hint={t("Pick your accounts, connect HubSpot and Slack, then plays run.")} action={<Primary label={t("Set up ABM")} variant="secondary" onClick={() => openArtifact("setup")} />} />;
  return <>{children(s)}</>;
}
/** By its id here, or by its website (how a search result names it). */
const acc = (s: AbmFlow, id?: string) => s.accounts.find((a) => a.id === id) ?? (id?.includes(".") ? s.accounts.find((a) => a.domain.toLowerCase() === id.toLowerCase()) : undefined);

/* ================================================================ The chat's opening and Work: what needs you, what's running */

const n = (k: number, one: string, many = `${one}s`) => `${nf(k)} ${k === 1 ? one : many}`;
/** What waits for a person and what's running: one definition with ABM's header count and sidebar row (lib/abm-needs.ts). */
const needsOf = abmNeeds, runningOf = abmRunning;

/** The ABM chat's opening for a signed-in company: set up ABM, or what needs you now (the store the panels read). */
export function LiveOpening() {
  const s = useAbm(); const { openArtifact } = useFrame();
  if (!s) return abmLiveFailed() ? <Failed /> : <Loading />;
  if (!s.setup.done) return (
    <Card title={1 < s.setup.step ? t("Finish setting up ABM") : t("Set up ABM")}>
      <div className="flex flex-col gap-2">
        <Line>{t("{value}ICPs, target accounts and HubSpot, then the plan. Nothing costs money until you approve it.", { value: s.setup.step > 1 ? t("Step {step} of 5. ", { step: s.setup.step }) : "" })}</Line>
        {/* Step 1 starts in the chat (the ICP, one question at a time); later steps open the panel. */}
        <div className="pt-1"><Primary label={1 < s.setup.step ? t("Finish setting up ABM") : t("Set up ABM")} onClick={() => (1 < s.setup.step ? openArtifact("setup") : window.dispatchEvent(new CustomEvent("abm:flow", { detail: "setup" })))} /></div>
      </div>
    </Card>
  );
  const needs = needsOf(s), running = runningOf(s);
  const plays = s.plays.filter((p) => p.on).length;
  return (
    <div className="flex w-full flex-col gap-2">
      {needs.length ? <NeedsList more={0} onMore={() => openArtifact("work")} rows={needs.map((x) => ({ id: x.id, title: x.title, button: { label: x.button, onClick: () => openArtifact(x.open) } }))} />
        : <Line>{t("Nothing needs you. {value} · {value2} on.", { value: tn(s.accounts.length, "{count} account", "{count} accounts"), value2: tn(plays, "{count} play", "{count} plays") })}</Line>}
      {running.length > 0 && <Line className="text-text-tertiary">{running.join(" · ")}</Line>}
    </div>
  );
}

/** Work (and notifications) for a signed-in company: what needs you, what's running, from the same store. */
export function LiveWork() {
  const s = useAbm(); const { openArtifact } = useFrame();
  if (!s) return abmLiveFailed() ? <Failed /> : <Loading />;
  if (!s.setup.done) return <Wait s={s}>{() => null}</Wait>;
  const needs = needsOf(s), running = runningOf(s);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Work")} sub={t("{value} need you · {value2} running", { value: nf(needs.length), value2: nf(running.length) })} />
      <Group title={t("Needs you")}>{needs.length ? needs.map((x) => <Row key={x.id} label={x.title} value={<Primary label={x.button} variant="secondary" compact onClick={() => openArtifact(x.open)} />} />) : <Row label={grey(t("Nothing needs you"))} />}</Group>
      <Group title={t("Running")}>{running.length ? running.map((textValue) => <Row key={textValue} label={tx(textValue)} />) : <Row label={grey(t("Nothing running"))} />}</Group>
    </div>
  );
}

/** Target accounts asked for from anywhere (run:abm.accounts): ABM's own set-up or account planning, never a second list. */
export function LiveTargetAccounts() {
  const s = useAbm();
  if (!s) return abmLiveFailed() ? <Failed /> : <Loading />;
  return s.setup.done ? <LivePlanAccounts /> : <LiveAbmSetup />;
}

/* ================================================================ Accounts */

type AccRow = { id: string; a: Account };
export function LiveAccounts() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [stage, setStage] = useState<Stage | "">("");
  return <Wait s={s}>{(s) => {
    const rows: AccRow[] = s.accounts.filter((a) => !stage || a.stage === stage).map((a) => ({ id: a.id, a }));
    const cols: Column<AccRow>[] = [
      { id: "name", label: t("Account"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`account:${r.id}`)}>{r.a.name}</button>, sort: (r) => r.a.name },
      { id: "stage", label: t("Stage"), cell: (r) => <StageTag s={r.a.stage} />, sort: (r) => STAGES.indexOf(r.a.stage) },
      { id: "days", label: t("Days in stage"), cell: (r) => nf(daysInStage(r.a)), sort: (r) => daysInStage(r.a), num: true },
      { id: "prio", label: t("Priority"), cell: (r) => r.a.priority ?? "1:many" },
      { id: "group", label: t("Buying group"), cell: (r) => t("{value} of {length}", { value: ROLES.length - missingRoles(r.a).length, length: ROLES.length }), sort: (r) => missingRoles(r.a).length, num: true },
      { id: "signals", label: t("Signals"), cell: (r) => nf((r.a.signals ?? []).filter((x) => !x.ignored).length), sort: (r) => (r.a.signals ?? []).length, num: true },
      { id: "owner", label: t("Owner"), cell: (r) => r.a.owner || "–" },
      { id: "latest", label: t("Latest"), cell: (r) => grey(r.a.latest || "–") },
    ];
    const counts = Object.fromEntries(STAGES.map((x) => [x, s.accounts.filter((a) => a.stage === x).length])) as Record<Stage, number>;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Accounts")} sub={tn(s.accounts.length, "{count} account", "{count} accounts")} right={<span className="flex gap-1"><Primary label={t("Add accounts")} variant="secondary" onClick={() => openArtifact("candidates")} /><Primary label={t("Hand-offs")} variant="ghost" onClick={() => openArtifact("handoff")} /></span>} />
        {!s.setup.done && <Group><Row label={t("Finish setting up ABM")} sub={t("Agree the list with sales, connect your CRM and Slack, then plays run on these accounts.")}><Primary label={t("Finish set-up")} variant="secondary" onClick={() => openArtifact("setup")} /></Row></Group>}
        <div className="flex flex-wrap gap-1.5">
          <button type="button" aria-pressed={!stage} className={pill(!stage)} onClick={() => setStage("")}>{t("All")}</button>
          {STAGES.filter((x) => counts[x]).map((x) => <button key={x} type="button" aria-pressed={stage === x} className={pill(stage === x)} onClick={() => setStage(x)}>{tx(STAGE_LABEL[x])} · {nf(counts[x])}</button>)}
        </div>
        {!s.accounts.length ? <EmptyState icon={RiBuilding2Line} title={t("No target accounts yet")} hint={t("Accounts you pick, from your ICPs or HubSpot.")} />
          : <DataTable label={t("Accounts")} rows={rows} columns={cols} minWidth="min-w-[860px]" selectable bulk={[{ label: t("Pause plays"), onSelected: (ids) => ids.forEach((id) => flow.pauseAccount(id, true)) }, { label: t("Remove from ABM"), onSelected: (ids) => flow.removeAccounts(ids) }]} />}
        {!!s.removedAccounts?.length && <Group title={t("Removed · {value}", { value: nf(s.removedAccounts.length) })}>
          {s.removedAccounts.slice(0, 20).map((x) => <Row key={x.id} label={x.name} sub={x.latest}><Primary label={t("Put back")} variant="ghost" onClick={() => flow.restoreAccounts([x.id])} /></Row>)}
        </Group>}
      </div>
    );
  }}</Wait>;
}

/** One account: stage and why, buying group, signals, research, notes, hand-off, ads. */
export function LiveAccount({ id }: { id: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [to, setTo] = useState<Stage | "">(""); const [why, setWhy] = useState(""); const [note, setNote] = useState("");
  const [brief, setBrief] = useState<string | null>(null);
  return <Wait s={s}>{(s) => {
    const a = acc(s, id);
    if (!a) { const gone = (s.removedAccounts ?? []).find((x) => x.id === id);
      return <><Note>{gone ? <>{gone.name} {t("was removed from ABM.")} <Primary label={t("Put it back")} variant="ghost" onClick={() => flow.restoreAccounts([id])} /></> : <>{t("That account isn't on your list.")}</>}</Note><LiveAccounts /></>; }
    const miss = missingRoles(a); const last = a.history.at(-1); const sigs = (a.signals ?? []).slice().sort((x, y) => y.at.localeCompare(x.at));
    const fresh = newFindings(a); const h = a.handoff;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={a.name} sub={[a.domain, a.industry, a.employees ? t("{value} people", { value: nf(a.employees) }) : "", a.place].filter(Boolean).join(" · ")} right={<StageTag s={a.stage} />} />
        <Group>
          <Row label={t("Stage")} sub={last ? t("{why} · {by}, {value}", { why: last.why, by: last.by, value: day(last.at) }) : undefined} value={`${tx(STAGE_LABEL[a.stage])} · ${tn(daysInStage(a), "{count} day", "{count} days")}`} />
          <Row label={t("Next")} sub={a.next.who === "sales" ? t("Sales") : t("Marketing")} value={a.next.text} />
          <Row label={t("Owner")} value={a.owner || "–"} />
          <Row label={t("Priority")} value={<select className={sel} aria-label={t("Priority")} value={a.priority ?? "1:many"} onChange={(e) => flow.setPriority([a.id], e.target.value as "1:1")}>{["1:1", "1:few", "1:many"].map((p) => <option key={p}>{p}</option>)}</select>} />
          {a.picked?.why && <Row label={t("Why it's on the list")} sub={a.picked.by} value={grey(a.picked.why)} />}
          {a.paused && <Row label={t("Paused")} sub={a.paused.why} value={`${a.paused.by}, ${day(a.paused.at)}`} />}
        </Group>
        <div className="flex flex-wrap gap-2">
          <Primary label={a.paused ? t("Resume plays") : t("Pause plays")} variant="ghost" title={a.paused ? t("Plays pick it up on their next trigger") : t("Stays on the list; its plays stop until you resume")} onClick={() => flow.pauseAccount(a.id, !a.paused)} />
          <Primary label={t("Remove from ABM")} variant="ghost" title={t("Plays stop for it and waiting gifts or mail are skipped · you can put it back")} onClick={() => flow.removeAccounts([a.id])} />
        </div>
        <Group title={t("Move it")}>
          <div className="flex flex-wrap items-center gap-2 py-2.5 pe-3">
            <select className={sel} aria-label={t("New stage")} value={to} onChange={(e) => setTo(e.target.value as Stage)}><option value="">{t("Stage…")}</option>{STAGES.filter((x) => x !== a.stage).map((x) => <option key={x} value={x}>{tx(STAGE_LABEL[x])}</option>)}</select>
            <input className={`${input} flex-1`} placeholder={t("Why")} aria-label={t("Why")} value={why} onChange={(e) => setWhy(e.target.value)} />
            <Primary label={t("Move stage")} variant="secondary" disabled={!to || !why.trim()} title={t("Locks it there for 14 days; Sales working hands it off")} onClick={() => { if (to) flow.moveStage(a.id, to, why.trim()); setTo(""); setWhy(""); }} />
            {a.history.length > 1 && last?.by !== "HubSpot" && <Primary label={t("Undo last move")} variant="ghost" onClick={() => flow.undoMove(a.id, msg("Undone by hand"))} />}
          </div>
        </Group>
        {h && (
          <Group title={t("Hand-off")} action={<Primary label={t("All hand-offs")} variant="ghost" onClick={() => openArtifact("handoff")} />}>
            <Row label={t("To {to}", { to: h.to })} sub={handoffLine(h, s.setup.connected.slack).text} value={h.accepted ? msg("Accepted") : h.notNow ? t("Not now: {notNow}", { notNow: h.notNow }) : t("Since {value}", { value: day(h.at) })} />
            {!h.accepted && !h.notNow && (
              <div className="flex flex-col gap-2 py-2.5 pe-3">
                <textarea className={area} aria-label={t("Brief for the rep")} value={brief ?? handoffBrief(a, true)} onChange={(e) => setBrief(e.target.value)} />
                <div className="flex flex-wrap gap-2">
                  <Primary label={t("Save brief")} variant="secondary" disabled={brief === null} onClick={() => { flow.saveBrief(a.id, brief ?? ""); setBrief(null); }} />
                  {h.holdUntil && <Primary label={t("Send to the rep now")} variant="ghost" onClick={() => flow.sendHandoffNow(a.id)} />}
                </div>
              </div>
            )}
          </Group>
        )}
        <Group title={t("Buying group · {value} of {length}", { value: ROLES.length - miss.length, length: ROLES.length })} action={<Primary label={t("Edit buying group")} variant="ghost" onClick={() => openArtifact(`group:${a.id}`)} />}>
          {a.people.length ? a.people.map((p) => <Row key={p.id} label={p.name} sub={[p.title, p.role].filter(Boolean).join(" · ")} value={grey(p.engagement === "engaged" ? t("Engaged") : p.engagement === "reached" ? t("Reached") : p.email ? (p.emailOk ? t("Email checked") : t("Email")) : "")} onClick={() => openArtifact(`person:${a.id}.${p.id}`)} />)
            : <Row label={grey(t("Nobody yet"))} />}
          {miss.length > 0 && <div className="flex flex-wrap items-center gap-2 py-2.5 pe-3">{grey(t("Missing {value}", { value: miss.join(", ").toLowerCase() }))}<span className="flex-1" />
            {a.peopleAsked ? grey(t("Looking since {value}", { value: day(a.peopleAsked.at) })) : <Primary label={t("Find the missing roles")} variant="secondary" price={tidyPrice(`${usd(miss.length * FIND_USD)}`)} title={t("{value} a role search", { value: usd(FIND_USD) })} onClick={() => flow.askPeople([a.id])} />}</div>}
        </Group>
        <Group title={t("Signals · {value}", { value: nf(sigs.filter((x) => !x.ignored).length) })} action={<Primary label={t("All signals")} variant="ghost" onClick={() => openArtifact("signals")} />}>
          {sigs.length ? sigs.slice(0, 8).map((x) => <Row key={x.id} label={x.what} sub={t("{who} · {source} · {value}{value2}", { who: x.who, source: x.source, value: day(x.at), value2: x.ignored ? t(" · ignored: {why}", { why: x.ignored.why }) : "" })}
            value={x.ignored ? <Primary label={t("Count it")} variant="ghost" onClick={() => flow.countSignal(a.id, x.id)} /> : <Primary label={t("Ignore")} variant="ghost" title={t("Wrong company, a partner, staff: the score updates")} onClick={() => flow.ignoreSignal(a.id, x.id, msg("Not a buying signal"))} />} />)
            : <Row label={grey(t("No signals yet"))} />}
        </Group>
        <Group title={t("Research")} action={<span className="flex gap-1">{a.report && <Primary label={t("Open the brief")} variant="ghost" onClick={() => openArtifact(`brief:${a.id}`)} />}
          {a.checkAsked ? grey(t("Checking…")) : <Primary label={t("Run a check now")} variant="secondary" price={tidyPrice(usd(CHECK_USD))} onClick={() => flow.runCheck(a.id)} />}</span>}>
          {a.report ? <>
            <Row label={a.report.summary} sub={t("Checked {value}", { value: day(a.report.at) })} />
            {a.report.angle?.text && <Row label={t("Angle")} sub={a.report.angle.text} />}
            {(a.report.changes ?? []).slice(0, 3).map((c, i) => <Row key={i} label={grey(t("Changed"))} sub={c} />)}
          </> : <Row label={grey(t("No report yet"))} />}
          {fresh.length > 0 && <div className="flex items-center gap-2 py-2.5 pe-3">{grey(t("{value}", { value: tn(fresh.length, "{count} new finding", "{count} new findings") }))}<span className="flex-1" /><Primary label={t("Mark seen")} variant="ghost" onClick={() => flow.markSeen(a.id)} /></div>}
          {a.findings.slice(0, 5).map((f) => <Row key={f.id} label={f.title} sub={[f.why ?? f.detail, day(f.at)].filter(Boolean).join(" · ")} value={f.used ? grey(t("Used")) : <Primary label={t("Use in the play")} variant="ghost" onClick={() => flow.useFinding(a.id, f.id)} />} />)}
        </Group>
        {a.ads && <Group title={t("LinkedIn ads · 30 days")}><Row label={t("Impressions")} value={nf(a.ads.impressions)} /><Row label={t("Clicks")} value={nf(a.ads.clicks)} /><Row label={t("Spend")} value={usd(a.ads.spend)} /></Group>}
        <Group title={t("Notes")}>
          <form className="flex gap-2 py-2.5 pe-3" onSubmit={(e) => { e.preventDefault(); flow.addNote(a.id, note); setNote(""); }}>
            <input className={`${input} flex-1`} placeholder={t("Add a note")} aria-label={t("Note")} value={note} onChange={(e) => setNote(e.target.value)} />
            <Primary label={t("Add note")} variant="secondary" disabled={!note.trim()} onClick={() => { flow.addNote(a.id, note); setNote(""); }} />
          </form>
          {a.notes.slice(0, 10).map((n) => <Row key={n.id} label={n.text} sub={t("{by} · {value}", { by: n.by, value: when(n.at) })} />)}
        </Group>
      </div>
    );
  }}</Wait>;
}

/** The latest research report for an account, with the angle and what changed. */
export function LiveBrief({ id }: { id?: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const a = acc(s, id); const r = a?.report;
    if (!a) return <LiveAccounts />;
    if (!r) return <EmptyState icon={RiBuilding2Line} title={t("No brief for {name} yet", { name: a.name })} hint={t("A research check writes it.")} action={<Primary label={t("Run a check now")} variant="secondary" price={tidyPrice(usd(CHECK_USD))} onClick={() => flow.runCheck(a.id)} />} />;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("{name} brief", { name: a.name })} sub={t("Checked {value}", { value: day(r.at) })} right={<Primary label={t("Open the account")} variant="ghost" onClick={() => openArtifact(`account:${a.id}`)} />} />
        <Group><Row label={r.summary} /></Group>
        {r.angle?.text && <Group title={t("Angle")}><Row label={r.angle.text} /></Group>}
        <Group title={t("What they do")}><Row label={r.business.text} /><Row label={r.motion.text} sub={t("How they sell")} /></Group>
        {r.signals.length > 0 && <Group title={t("Signals")}>{r.signals.map((x, i) => <Row key={i} label={tx(x.text)} sub={x.date} />)}</Group>}
        {r.gaps.text && <Group title={t("Gaps")}><Row label={r.gaps.text} /></Group>}
        {(r.changes ?? []).length > 0 && <Group title={t("What changed")}>{r.changes!.map((c, i) => <Row key={i} label={c} />)}</Group>}
        {r.citations.length > 0 && <Group title={t("Sources")}>{r.citations.slice(0, 12).map((c, i) => <Row key={i} label={<a className="hover:underline" href={c.url} target="_blank" rel="noreferrer">{c.title || c.url}</a>} />)}</Group>}
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Buying groups and people */

type PRow = { id: string; a: Account; p: Account["people"][number] };
export function LivePeople() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const rows: PRow[] = s.accounts.flatMap((a) => a.people.map((p) => ({ id: `${a.id}.${p.id}`, a, p })));
    const gaps = s.accounts.filter((a) => missingRoles(a).length && !a.peopleAsked);
    const searches = gaps.reduce((n, a) => n + missingRoles(a).length, 0);
    const cols: Column<PRow>[] = [
      { id: "name", label: t("Person"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`person:${r.id}`)}>{r.p.name}</button>, sort: (r) => r.p.name },
      { id: "title", label: t("Title"), cell: (r) => r.p.title || "–" },
      { id: "role", label: t("Role"), cell: (r) => r.p.role ?? "–", sort: (r) => r.p.role ?? "" },
      { id: "acct", label: t("Account"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`group:${r.a.id}`)}>{r.a.name}</button>, sort: (r) => r.a.name },
      { id: "eng", label: t("Engaged"), cell: (r) => (r.p.engagement === "engaged" ? msg("Engaged") : r.p.engagement === "reached" ? msg("Reached") : "–") },
      { id: "email", label: t("Email"), cell: (r) => grey(r.p.email ? t("{email}{value}", { email: r.p.email, value: r.p.emailOk ? t(" · checked") : "" }) : "–") },
    ];
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Buying groups")} sub={t("{value} · {value2} missing roles", { value: tn(rows.length, "{count} person", "{count} people"), value2: tn(gaps.length, "{count} account", "{count} accounts") })} /* not-a-count: counts the rows this panel shows */
          right={gaps.length ? <Primary label={t("Find the missing roles")} variant="secondary" price={tidyPrice(usd(searches * FIND_USD))} title={t("{value} · {value2} each", { value: tn(searches, "{count} role search", "{count} role searches"), value2: usd(FIND_USD) })} onClick={() => flow.findMissing()} /> : undefined} />
        {!rows.length ? <EmptyState icon={RiGroupLine} title={t("Nobody in a buying group yet")} hint={t("People come from HubSpot, role searches and what you add.")} />
          : <DataTable label={t("People")} rows={rows} columns={cols} minWidth="min-w-[820px]" />}
      </div>
    );
  }}</Wait>;
}

/** One account's buying group: roles, add someone, find a role. */
export function LiveGroup({ id }: { id?: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [f, setF] = useState({ name: "", title: "", role: "" as Role | "", email: "" });
  const undoable = useUndo(); const [gone, setGone] = useState<string[]>([]);
  return <Wait s={s}>{(s) => {
    const a = acc(s, id); if (!a) return <LivePeople />;
    const miss = missingRoles(a);
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("{name} buying group", { name: a.name })} sub={t("{value} of {length} roles", { value: ROLES.length - miss.length, length: ROLES.length })} right={<Primary label={t("Open the account")} variant="ghost" onClick={() => openArtifact(`account:${a.id}`)} />} />
        <Group>
          {a.people.some((p) => !gone.includes(p.id)) ? a.people.filter((p) => !gone.includes(p.id)).map((p) => <Row key={p.id} label={p.name} sub={[p.title, p.source].filter(Boolean).join(" · ")}>
            <select className={sel} aria-label={t("Role for {name}", { name: p.name })} value={p.role ?? ""} onChange={(e) => flow.setRole(a.id, p.id, (e.target.value || undefined) as Role | undefined)}><option value="">{t("No role")}</option>{ROLES.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select>
            <Primary label={t("Remove")} variant="ghost" onClick={() => { setGone((g) => [...g, p.id]); undoable({ message: t("{name} removed from the buying group", { name: p.name }), run: () => flow.removePerson(a.id, p.id), onUndo: () => setGone((g) => g.filter((x) => x !== p.id)) }); }} />
          </Row>) : <Row label={grey(t("Nobody yet"))} />}
        </Group>
        {miss.length > 0 && <Group title={t("Missing roles")}>{miss.map((r) => <Row key={r} label={tx(r)} value={a.peopleAsked?.roles.includes(r) ? grey(t("Looking")) : <Primary label={t("Find someone")} variant="ghost" price={tidyPrice(usd(FIND_USD))} onClick={() => flow.findPerson(a.id, r)} />} />)}</Group>}
        {a.others.length > 0 && <Group title={t("Others at the company")}>{a.others.slice(0, 20).map((p) => <Row key={p.id} label={p.name} sub={p.title} value={<Primary label={t("Add to the group")} variant="ghost" onClick={() => flow.promote(a.id, p.id)} />} />)}</Group>}
        <Group title={t("Add someone")}>
          <form className="flex flex-wrap gap-2 py-2.5 pe-3" onSubmit={(e) => e.preventDefault()}>
            <input className={`${input} flex-1`} placeholder={t("Name")} aria-label={t("Name")} value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} />
            <input className={`${input} flex-1`} placeholder={t("Title")} aria-label={t("Title")} value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} />
            <input className={`${input} flex-1`} placeholder={t("Email (optional)")} aria-label={t("Email")} value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} />
            <select className={sel} aria-label={t("Role")} value={f.role} onChange={(e) => setF({ ...f, role: e.target.value as Role })}><option value="">{t("Role…")}</option>{ROLES.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select>
            <Primary label={t("Add person")} variant="secondary" disabled={!f.name.trim()} onClick={() => { flow.addPerson(a.id, { name: f.name.trim(), title: f.title.trim(), role: f.role || undefined, email: f.email.trim() || undefined, by: s.plan.lead || msg("You") }); setF({ name: "", title: "", role: "", email: "" }); }} />
          </form>
        </Group>
      </div>
    );
  }}</Wait>;
}

/** person:<account id>.<person id> */
export function LivePerson({ id }: { id?: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const [aid, pid] = String(id ?? "").split(".");
    const a = acc(s, aid); const p = a?.people.find((x) => x.id === pid) ?? a?.others.find((x) => x.id === pid);
    if (!a || !p) return <LivePeople />;
    const sigs = (a.signals ?? []).filter((x) => x.personId === p.id);
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={p.name} sub={[p.title, a.name].filter(Boolean).join(" · ")} right={<Primary label={t("Open the account")} variant="ghost" onClick={() => openArtifact(`account:${a.id}`)} />} />
        <Group>
          <Row label={t("Role")} value={p.role ?? "–"} />
          <Row label={t("Email")} value={p.email ? `${p.email}${p.emailOk ? msg(" · checked") : ""}` : "–"} />
          {p.linkedin && <Row label="LinkedIn" value={<a className="hover:underline" href={p.linkedin} target="_blank" rel="noreferrer">{t("Open")}</a>} />}
          <Row label={t("Engaged")} value={p.engagement === "engaged" ? msg("Engaged") : p.engagement === "reached" ? msg("Reached") : t("Not yet")} />
          <Row label={t("Found by")} value={grey(p.source)} />
          {p.left && <Row label={t("Left")} value={p.left} />}
        </Group>
        <Group title={t("Signals")}>{sigs.length ? sigs.map((x) => <Row key={x.id} label={x.what} sub={t("{source} · {value}", { source: x.source, value: day(x.at) })} />) : <Row label={grey(t("None yet"))} />}</Group>
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Signals, website visits, stage changes */

type SRow = { id: string; a: Account; x: NonNullable<Account["signals"]>[number] };
export function LiveSignals({ web = false }: { web?: boolean }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [shown, setShown] = useState<"counted" | "ignored">("counted");
  return <Wait s={s}>{(s) => {
    const all: SRow[] = s.accounts.flatMap((a) => (a.signals ?? []).map((x) => ({ id: `${a.id}.${x.id}`, a, x }))).filter((r) => !web || r.x.source === "web").sort((p, q) => q.x.at.localeCompare(p.x.at));
    const rows = all.filter((r) => (shown === "ignored" ? !!r.x.ignored : !r.x.ignored));
    const cols: Column<SRow>[] = [
      { id: "what", label: web ? t("Visit") : t("Signal"), cell: (r) => r.x.what, sort: (r) => r.x.what },
      { id: "acct", label: t("Account"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`account:${r.a.id}`)}>{r.a.name}</button>, sort: (r) => r.a.name },
      { id: "who", label: t("Who"), cell: (r) => grey(r.x.who) },
      { id: "src", label: t("From"), cell: (r) => r.x.source },
      { id: "at", label: t("When"), cell: (r) => day(r.x.at), sort: (r) => r.x.at },
      { id: "do", label: "", cell: (r) => (r.x.ignored ? <Primary label={t("Count it")} variant="ghost" onClick={() => flow.countSignal(r.a.id, r.x.id)} /> : <Primary label={t("Ignore")} variant="ghost" onClick={() => flow.ignoreSignal(r.a.id, r.x.id, msg("Not a buying signal"))} />) },
    ];
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={web ? t("Website visits") : t("Signals")} sub={plural(all.filter((r) => !r.x.ignored).length, web ? "visit" : "signal")} right={web ? <Primary label={t("Website tag")} variant="ghost" onClick={() => openArtifact("abm-connections")} /> : undefined} />
        <Tabs items={[["counted", msg("Counted")], ["ignored", msg("Ignored")]]} value={shown} onChange={(v) => setShown(v as "counted" | "ignored")} />
        {!rows.length ? <EmptyState icon={RiPulseLine} title={web ? t("No visits matched yet") : t("No signals yet")} hint={web ? t("Visits come from your website tag or visitor tool.") : t("Visits, ad clicks, hires, news and replies, matched to your accounts.")} />
          : <DataTable label={web ? t("Visits") : t("Signals")} rows={rows} columns={cols} minWidth="min-w-[820px]" />}
        <Note>{t("Member data never counts toward the score: LinkedIn ad results are by company only.")}</Note>
      </div>
    );
  }}</Wait>;
}

type MRow = { id: string; a: Account; m: Account["history"][number]; from?: Stage; latest: boolean };
export function LiveChanges() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const since = Date.now() - 30 * 864e5;
    const rows: MRow[] = s.accounts.flatMap((a) => a.history.map((m, i) => ({ id: `${a.id}.${i}`, a, m, from: i > 0 ? a.history[i - 1]!.to : undefined, latest: i === a.history.length - 1 && i > 0 }))).filter((r) => r.from && new Date(r.m.at).getTime() >= since).sort((p, q) => q.m.at.localeCompare(p.m.at));
    const cols: Column<MRow>[] = [
      { id: "acct", label: t("Account"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`account:${r.a.id}`)}>{r.a.name}</button>, sort: (r) => r.a.name },
      { id: "move", label: t("Move"), cell: (r) => <span className="flex items-center gap-1.5">{r.from && <StageTag s={r.from} />}→<StageTag s={r.m.to} /></span> },
      { id: "why", label: t("Why"), cell: (r) => grey(r.m.why) },
      { id: "by", label: t("By"), cell: (r) => r.m.by },
      { id: "at", label: t("When"), cell: (r) => day(r.m.at), sort: (r) => r.m.at },
      { id: "do", label: "", cell: (r) => (r.latest && r.m.by !== "HubSpot" ? <Primary label={t("Undo")} variant="ghost" onClick={() => flow.undoMove(r.a.id, msg("Undone by hand"))} /> : null) },
    ];
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Stage changes")} sub={t("{value} in 30 days", { value: tn(rows.length, "{count} move", "{count} moves") })} right={<Primary label={t("Scoring & stages")} variant="ghost" onClick={() => openArtifact("scoring")} />} /> {/* not-a-count: counts the rows this panel shows */}
        {!rows.length ? <EmptyState icon={RiPulseLine} title={t("No stage changes yet")} hint={t("Accounts move as signals add up, or when you move them.")} /> : <DataTable label={t("Stage changes")} rows={rows} columns={cols} minWidth="min-w-[820px]" />}
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Plays */

export function LivePlays() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [asking, setAsking] = useState(false); const [text, setText] = useState(""); const [sent, setSent] = useState(false); const [err, setErr] = useState("");
  const ask = async () => { setErr(""); const r = await send("/api/plays/requests", { agent: "abm", text: text.trim() }); if (!r.ok) return setErr(r.error); setSent(true); setAsking(false); setText(""); };
  return <Wait s={s}>{(s) => (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays")} sub={t("{value} · {value2} on", { value: tn(s.plays.length, "{count} play", "{count} plays"), value2: nf(s.plays.filter((p) => p.on).length) })} right={<Primary label={t("Ask for a play")} variant="secondary" onClick={() => { setAsking(!asking); setSent(false); }} />} />
      {asking && <Group title={t("What should it do?")}><div className="flex flex-col gap-2 py-2.5 pe-3"><textarea className={area} aria-label={t("The play you want")} placeholder={t("When an account visits pricing twice, send the rep a brief")} value={text} onChange={(e) => setText(e.target.value)} /><Primary label={t("Send the ask")} variant="secondary" disabled={text.trim().length < 8} onClick={() => void ask()} /></div></Group>}
      {sent && <Note>{t("Sent. Our team builds it and it shows here.")}</Note>}
      <Problem text={tx(err)} />
      {!s.plays.length ? <EmptyState icon={RiSlideshowLine} title={t("No plays yet")} hint={t("Plays run on your accounts at each stage. Nothing reaches a buyer without your approval.")} />
        : <Group>{s.plays.map((p) => {
          const accts = Object.keys(p.cells).length; const waiting = Object.values(p.cells).flatMap((r) => Object.values(r)).filter((c) => c.state === "wait").length;
          return <Row key={p.id} label={<button type="button" className={btnLink} onClick={() => openArtifact(`play:${p.id}`)}>{p.name}</button>} sub={t("{value} · {value2}{value3}", { value: STAGE_LABEL[p.stage], value2: tn(accts, "{count} account", "{count} accounts"), value3: waiting ? t(" · {value} waiting for you", { value: nf(waiting) }) : "" })}>
            <Toggle label={p.on ? t("On") : t("Off")} on={p.on} onChange={() => flow.togglePlay(p.id)} />
          </Row>;
        })}</Group>}
    </div>
  )}</Wait>;
}

type CRow = { id: string; a?: Account; cells: Record<string, { state: string; v: string; s?: string }> };
export function LivePlay({ id }: { id: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const p = s.plays.find((x) => x.id === id); if (!p) return <LivePlays />;
    const rows: CRow[] = Object.entries(p.cells).map(([aid, cells]) => ({ id: aid, a: acc(s, aid), cells }));
    const cols: Column<CRow>[] = [
      { id: "acct", label: t("Account"), cell: (r) => (r.a ? <button type="button" className={btnLink} onClick={() => openArtifact(`account:${r.id}`)}>{r.a.name}</button> : grey(t("Removed"))), sort: (r) => r.a?.name ?? "" },
      ...p.steps.map((st): Column<CRow> => ({ id: st.key, label: st.name, cell: (r) => { const c = r.cells[st.key]; if (!c) return grey("–");
        return c.state === "wait" ? <Primary label={t("Approve")} variant="ghost" title={c.v} onClick={() => flow.approveCell(p.id, r.id, st.key)} /> : <span title={c.s}>{c.state === "off" ? grey(c.v) : c.v}</span>; } })),
    ];
    const asks = (s.asks ?? []).filter((k) => k.playId === p.id && k.status === "waiting").length;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={p.name} sub={t("{value} · stops when {stops} · v{value2}", { value: STAGE_LABEL[p.stage], stops: p.stops, value2: p.version ?? 1 })} right={<span className="flex items-center gap-2"><Toggle label={p.on ? t("On") : t("Off")} on={p.on} onChange={() => flow.togglePlay(p.id)} /><Primary label={t("Edit steps")} variant="ghost" onClick={() => openArtifact(`play-edit:${p.id}`)} /></span>} />
        {asks > 0 && <Group>
          {asks > 0 && <Row label={t("{value} to review", { value: tn(asks, "{count} draft", "{count} drafts") })} onClick={() => openArtifact("emails")} />}
        </Group>}
        <Group title={t("Steps")}>{p.steps.length ? p.steps.map((st, i) => <Row key={st.key} label={t("{value}. {name}", { value: i + 1, name: st.name })} sub={st.sub} />) : <Row label={grey(t("No steps published yet"))} />}</Group>
        {!rows.length ? <Note>{t("No accounts in this play yet.")}</Note> : <DataTable label={t("Accounts in the play")} rows={rows} columns={cols} minWidth="min-w-[760px]" />}
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Hand-offs and drafts for review */

export function LiveHandoffs() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const L = s.accounts.filter((a) => a.handoff).sort((p, q) => q.handoff!.at.localeCompare(p.handoff!.at));
    const reasons = s.handoffSet?.reasons ?? [];
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Hand-offs")} sub={t("{value} waiting · {value2}", { value: nf(L.filter((a) => !a.handoff!.accepted && !a.handoff!.notNow).length), value2: s.setup.connected.slack ? t("Slack connected") : t("Slack not connected") })} right={<Primary label={t("Hand-off rules")} variant="ghost" onClick={() => openArtifact("abm-settings:handoff")} />} />
        {!L.length ? <EmptyState icon={RiMailLine} title={t("No hand-offs yet")} hint={t("An account goes to its owner when it reaches Sales working.")} />
          : <Group>{L.map((a) => { const h = a.handoff!; const line = handoffLine(h, s.setup.connected.slack);
            return <Row key={a.id} label={<button type="button" className={btnLink} onClick={() => openArtifact(`account:${a.id}`)}>{a.name}</button>} sub={t("To {to} · {text}", { to: h.to, text: line.text })}>
              <span className="flex flex-wrap items-center gap-1.5">
                {h.accepted ? <Status size="sm" tone="good">{t("Accepted {value}", { value: day(h.accepted) })}</Status> : h.notNow ? <Status size="sm">{t("Not now · {notNow}", { notNow: h.notNow })}</Status> : <>
                  {h.holdUntil && <Primary label={t("Send now")} variant="ghost" onClick={() => flow.sendHandoffNow(a.id)} />}
                  <Primary label={t("Mark accepted")} variant="ghost" title={t("For {to}, if they took it outside Slack", { to: h.to })} onClick={() => flow.acceptHandoff(a.id)} />
                  <select className={sel} aria-label={t("Not now reason")} value="" onChange={(e) => e.target.value && flow.notNow(a.id, e.target.value)}><option value="">{t("Not now…")}</option>{reasons.map((r) => <option key={r.text} value={r.text}>{tx(r.text)}</option>)}</select>
                </>}
              </span>
            </Row>; })}</Group>}
      </div>
    );
  }}</Wait>;
}

/** Rep emails, rep posts, briefs and page versions written by the company's own AI: read, change, approve or skip. */
export function LiveEmails() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [edit, setEdit] = useState<Record<string, { text?: string; subject?: string }>>({});
  return <Wait s={s}>{(s) => {
    const all = (s.asks ?? []).slice().sort((p, q) => q.at.localeCompare(p.at));
    const waiting = all.filter((k) => k.status === "waiting"); const writing = all.filter((k) => k.status === "writing").length;
    const done = all.filter((k) => k.status === "approved" || k.status === "skipped").slice(0, 15);
    const kindWord = { email: msg("Email"), post: msg("Rep post"), brief: msg("Brief"), page: msg("Page version") } as const;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Drafts for review")} sub={t("{value} waiting{value2}", { value: nf(waiting.length), value2: writing ? t(" · {value} being written", { value: nf(writing) }) : "" })} />
        {!waiting.length ? <EmptyState icon={RiMailLine} title={t("Nothing to review")} hint={t("Plays write rep emails, posts and briefs on your own AI; each waits here for your yes.")} />
          : waiting.map((k) => { const a = acc(s, k.accountId); const e = edit[k.id] ?? {};
            return (
              <Group key={k.id} title={t("{value} · {value2}{value3}", { value: kindWord[k.kind], value2: a?.name ?? "", value3: k.to ? t(" · to {name}{value}", { name: k.to.name, value: k.to.title ? `, ${k.to.title}` : "" }) : "" })}>
                <div className="flex flex-col gap-2 py-2.5 pe-3">
                  {k.kind === "email" && <input className={input} aria-label={t("Subject")} value={e.subject ?? k.subject ?? ""} onChange={(x) => setEdit({ ...edit, [k.id]: { ...e, subject: x.target.value } })} />}
                  {k.kind === "page" ? <Primary label={t("Open the page")} variant="ghost" onClick={() => openArtifact("lp-list")} />
                    : <textarea className={`${area} min-h-40`} aria-label={t("Text")} value={e.text ?? k.text ?? ""} onChange={(x) => setEdit({ ...edit, [k.id]: { ...e, text: x.target.value } })} />}
                  <div className="flex flex-wrap gap-2">
                    <Primary label={k.kind === "email" ? t("Approve and send") : k.kind === "brief" ? t("Approve and send to the rep") : k.kind === "post" ? t("Approve for the rep") : t("Approve page version")} variant="secondary"
                      title={k.kind === "email" ? (s.setup.emailCampaign ? t("Through your {value} campaign", { value: s.setup.emailCampaign.app === "smartlead" ? msg("Smartlead") : msg("Instantly") }) : msg("Pick a sending campaign in ABM settings first")) : undefined}
                      onClick={() => flow.approveAsk(k.id, e.text, e.subject)} />
                    <Primary label={t("Skip")} variant="ghost" onClick={() => flow.skipAsk(k.id)} />
                  </div>
                </div>
              </Group>
            ); })}
        {done.length > 0 && <Group title={t("Done")}>{done.map((k) => <Row key={k.id} label={t("{value} · {value2}", { value: kindWord[k.kind], value2: acc(s, k.accountId)?.name ?? "" })} sub={k.status === "skipped" ? t("Skipped") : k.sendError ? t("Not sent: {sendError}", { sendError: k.sendError }) : k.sentAt ? t("Sent {value}", { value: day(k.sentAt) }) : t("Approved by {value}", { value: k.by ?? "you" })} />)}</Group>}
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Gifts and direct mail (own keys, approval) */

const MAIL_APPS: { k: MailVia; what: string }[] = [
  { k: "lob", what: msg("Printed postcards") }, { k: "postgrid", what: msg("Printed postcards") }, { k: "thanks", what: msg("Handwritten cards") }, { k: "goody", what: msg("Gifts by email") }, { k: "snappy", what: msg("Gifts by email") },
];
const BLANK: Addr = { line1: "", line2: "", city: "", state: "", zip: "" };
function MailApprove({ m }: { m: MailItem }) {
  const [msg, setMsg] = useState(m.message); const [a, setA] = useState<Addr>(m.address ?? BLANK);
  const needAddr = m.kind !== "gift";
  const bad = needAddr ? (!a.line1.trim() ? t("Add the street") : !a.city.trim() ? t("Add the city") : !/^[A-Za-z]{2}$/.test(a.state.trim()) ? t("State as two letters") : !/^\d{5}(-\d{4})?$/.test(a.zip.trim()) ? t("ZIP as 5 digits") : "") : "";
  return (
    <div className="flex flex-col gap-2 py-2.5 pe-3">
      <textarea className={area} aria-label={t("Message")} value={msg} onChange={(e) => setMsg(e.target.value)} />
      {needAddr && <div className="flex flex-wrap gap-2">
        <input className={`${input} flex-[2]`} placeholder={t("Street")} aria-label={t("Street")} value={a.line1} onChange={(e) => setA({ ...a, line1: e.target.value })} />
        <input className={`${input} flex-1`} placeholder={t("Suite (optional)")} aria-label={t("Suite")} value={a.line2 ?? ""} onChange={(e) => setA({ ...a, line2: e.target.value })} />
        <input className={`${input} flex-1`} placeholder={t("City")} aria-label={t("City")} value={a.city} onChange={(e) => setA({ ...a, city: e.target.value })} />
        <input className={`${input} w-16`} placeholder={t("State")} maxLength={2} aria-label={t("State")} value={a.state} onChange={(e) => setA({ ...a, state: e.target.value.toUpperCase() })} />
        <input className={`${input} w-24`} placeholder={t("ZIP")} aria-label={t("ZIP")} value={a.zip} onChange={(e) => setA({ ...a, zip: e.target.value })} />
      </div>}
      <div className="flex flex-wrap items-center gap-2">
        <Primary label={m.kind === "gift" ? t("Approve and send the gift") : m.kind === "card" ? t("Approve and mail the card") : t("Approve and mail it")} variant="secondary" disabled={!!bad || !msg.trim()}
          title={m.test ? t("Test key: nothing is mailed") : t("Billed to your own {value} account{value2}", { value: MAIL_NAME[m.via], value2: m.kind !== "gift" ? t(" · printed mail can't be recalled") : "" })}
          onClick={() => flow.approveMail(m.id, needAddr ? { ...a, state: a.state.trim().toUpperCase(), zip: a.zip.trim() } : undefined, msg)} />
        <Primary label={t("Don't send")} variant="ghost" onClick={() => flow.skipMail(m.id)} />
        {bad && grey(bad)}
      </div>
    </div>
  );
}
function MailTools({ s }: { s: AbmFlow }) {
  const textValue = s.setup.mailTools ?? {};
  const [open, setOpen] = useState<MailVia | null>(null); const [val, setVal] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const call = async (body: Record<string, unknown>) => { setBusy(true); setErr(""); const r = await send("/api/abm/mail", body); setBusy(false); if (!r.ok) { setErr(r.error); return null; } return r.j; };
  return (
    <Group title={t("Your mail and gift tools")} action={grey(t("Your own accounts · no markup"))}>
      {MAIL_APPS.map((x) => { const mode = textValue[x.k]; const name = MAIL_NAME[x.k];
        return <Row key={x.k} label={name} sub={open === x.k && err ? err : x.what}>
          {open === x.k ? <span className="flex flex-wrap items-center gap-2">
            <input className={`${input} w-56`} type="password" autoComplete="off" placeholder={t("Paste your {name} API key", { name: name })} aria-label={t("{name} API key", { name: name })} value={val} onChange={(e) => setVal(e.target.value)} />
            <Primary busy={!!busy} label={busy ? t("Checking…") : t("Connect {name}", { name: name })} variant="secondary" disabled={busy || !val.trim()} onClick={async () => { const j = await call({ app: x.k, api_key: val }); if (j?.mode) { flow.setMailTool(x.k, j.mode); setOpen(null); setVal(""); } }} />
            <Primary label={t("Cancel")} variant="ghost" onClick={() => { setOpen(null); setVal(""); setErr(""); }} />
          </span> : mode ? <span className="flex items-center gap-1.5"><Status size="sm" tone={mode === "live" ? "good" : "amber"}>{mode === "live" ? t("Connected") : t("Test key")}</Status>
            <Primary label={t("Disconnect")} variant="ghost" disabled={busy} onClick={async () => { if (await call({ app: x.k, disconnect: true })) flow.setMailTool(x.k, undefined); }} /></span>
            : <Primary label={t("Connect {name}", { name: name })} variant="ghost" onClick={() => { setOpen(x.k); setVal(""); setErr(""); }} />}
        </Row>; })}
    </Group>
  );
}
export function LiveGifts() {
  const s = useAbm();
  return <Wait s={s}>{(s) => {
    const all = (s.mail ?? []).slice().sort((p, q) => String(q.sentAt ?? "").localeCompare(String(p.sentAt ?? "")));
    const waiting = all.filter((m) => m.status === "waiting"); const rest = all.filter((m) => m.status !== "waiting").slice(0, 20);
    const what = (m: MailItem) => `${m.kind === "gift" ? m.gift?.name ?? msg("Gift") : MAIL_KIND[m.kind]} · ${MAIL_NAME[m.via]}`;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Gifts & mail")} sub={t("{value} waiting for your yes", { value: nf(waiting.length) })} />
        {!waiting.length ? <EmptyState icon={RiGiftLine} title={t("Nothing to approve")} hint={t("A play's Mail step waits here for your yes; nothing is sent before.")} />
          : waiting.map((m) => <Group key={m.id} title={t("{value} · {name}{value2} · {company}", { value: what(m), name: m.to.name, value2: m.to.title ? `, ${m.to.title}` : "", company: m.to.company })}><MailApprove m={m} /></Group>)}
        {rest.length > 0 && <Group title={t("Sent and skipped")}>{rest.map((m) => <Row key={m.id} label={t("{value} · {name}", { value: what(m), name: m.to.name })} sub={m.status === "sent" ? (m.delivery ? deliveryWords(m) : t("Sent {value}{value2}", { value: day(m.sentAt), value2: m.test ? msg(" · test") : "" })) : m.status === "approved" ? t("Approved · sending") : m.note ?? m.status} />)}</Group>}
        <MailTools s={s} />
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Monday review */

const DUES = [msg("Mon"), msg("Tue"), msg("Wed"), msg("Thu"), msg("Fri"), msg("Next week")];
export function LiveMonday() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [text, setText] = useState(""); const [owner, setOwner] = useState(""); const [due, setDue] = useState("Fri"); const [dec, setDec] = useState<string | null>(null);
  return <Wait s={s}>{(s) => {
    const people = [s.plan.lead, s.plan.salesLead, ...s.plan.reps].filter(Boolean);
    const last = (s.tasks ?? []).filter((textValue) => textValue.week === "last"), now = (s.tasks ?? []).filter((textValue) => textValue.week === "this");
    const moved = s.accounts.filter(movedThisWeek); const stuck = s.accounts.filter(isStuck);
    const sendBack = s.accounts.filter((a) => a.handoff?.notNow && a.next.text === "Decide at the weekly review");
    const withSales = s.accounts.filter((a) => a.stage === "sales" || a.stage === "opportunity");
    const research = s.accounts.flatMap((a) => a.findings.filter((f) => f.at > a.seenAt && !f.used).map((f) => ({ a, f })));
    const who = owner || s.plan.lead || people[0] || "";
    if (!s.accounts.length) return <EmptyState icon={RiCalendarCheckLine} title={t("The first review is after week 1")} hint={t("It fills itself from what moved, what's stuck and what sales did.")} />;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Monday review")} sub={t("30 min{value}", { value: people.length ? ` · ${people.join(", ")}` : "" })}
          right={<Primary label={s.weekly.sent ? t("Notes and tasks sent") : t("Send notes and tasks")} variant="secondary" disabled={!!s.weekly.sent} title={t("To everyone and onto each HubSpot record; owners get their tasks in Slack")} onClick={() => flow.sendNotes()} />} />
        <Group title={t("1 · Last week's tasks · {length} of {length2} done", { length: last.filter((textValue) => textValue.done).length, length2: last.length })}>
          {last.length ? last.map((textValue) => { const carried = now.some((x) => x.text === textValue.text);
            return <Row key={textValue.id} label={<label className="flex items-center gap-2"><input type="checkbox" checked={!!textValue.done} onChange={(e) => flow.setTask(textValue.id, { done: e.target.checked })} />{textValue.text}</label>} sub={t("{owner} · due {due}{value}", { owner: textValue.owner, due: textValue.due, value: textValue.note ? ` · ${textValue.note}` : "" })}
              value={!textValue.done ? <Primary label={carried ? t("Carried over") : t("Carry over")} variant="ghost" disabled={carried} onClick={() => flow.carryOver(textValue.id)} /> : grey(t("Done"))} />; }) : <Row label={grey(t("No tasks from last week"))} />}
        </Group>
        <Group title={t("2 · What moved · {length}", { length: moved.length })}>
          {moved.length ? moved.map((a) => <Row key={a.id} label={a.name} sub={a.history.at(-1)!.why} value={<span className="flex items-center gap-1.5">{movedFrom(a) && <StageTag s={movedFrom(a)!} />}→<StageTag s={a.stage} /></span>} onClick={() => openArtifact(`account:${a.id}`)} />) : <Row label={grey(t("Nothing moved this week"))} />}
        </Group>
        <Group title={t("3 · Decide: stuck accounts · {value}", { value: stuck.length + sendBack.length })}>
          {!stuck.length && !sendBack.length ? <Row label={grey(t("Nothing stuck"))} /> : <>
            {stuck.map((a) => { const drop = a.next.text === "Drop at the next re-pick";
              return <Row key={a.id} label={a.name} sub={t("{value} {value2} days · {latest}", { value: STAGE_LABEL[a.stage], value2: daysInStage(a), latest: a.latest })}>
                <Primary label={t("New angle")} variant="ghost" disabled={now.some((x) => x.accountId === a.id)} onClick={() => flow.newAngle(a.id)} />
                <Primary label={drop ? t("Drops next quarter") : t("Drop next quarter")} variant="ghost" disabled={drop} onClick={() => flow.dropAtRepick(a.id)} />
              </Row>; })}
            {sendBack.map((a) => <Row key={a.id} label={a.name} sub={t("{owner} said not now: {notNow}", { owner: a.owner, notNow: a.handoff!.notNow })}>
              <Primary label={t("Keep, new angle")} variant="ghost" onClick={() => flow.newAngle(a.id)} /><Primary label={t("Drop next quarter")} variant="ghost" onClick={() => flow.dropAtRepick(a.id)} />
            </Row>)}
          </>}
        </Group>
        <Group title={t("4 · With sales · {length}", { length: withSales.length })}>
          {withSales.length ? withSales.map((a) => <Row key={a.id} label={a.name} sub={t("{owner} · {value}", { owner: a.owner, value: a.deal ? t("deal ${value}", { value: nf(a.deal.amount) }) : t("{value} days", { value: daysInStage(a) }) })} value={grey(a.next.text)} onClick={() => openArtifact(`account:${a.id}`)} />) : <Row label={grey(t("None with sales yet"))} />}
        </Group>
        <Group title={t("5 · Research worth sharing · {length}", { length: research.length })}>
          {research.length ? research.slice(0, 5).map(({ a, f }) => { const toRep = a.stage === "sales" || a.stage === "opportunity";
            return <Row key={f.id} label={t("{name}: {title}", { name: a.name, title: f.title })} sub={f.why ?? f.detail} value={<Primary label={toRep ? t("Send to {value}", { value: a.owner.split(" ")[0] || msg("the rep") }) : t("Add to the play")} variant="ghost" onClick={() => flow.shareFinding(a.id, f.id, toRep ? t("Sent to {owner} in Slack", { owner: a.owner }) : t("Added to {value} play", { value: their(a.name) }))} />} />; }) : <Row label={grey(t("Nothing new to share"))} />}
        </Group>
        <Group title={t("6 · New tasks")}>
          {now.map((textValue) => <Row key={textValue.id} label={<label className="flex items-center gap-2"><input type="checkbox" checked={!!textValue.done} onChange={(e) => flow.setTask(textValue.id, { done: e.target.checked })} />{textValue.text}</label>} sub={t("{owner} · due {due}", { owner: textValue.owner, due: textValue.due })} value={<Primary label={t("Remove")} variant="ghost" onClick={() => flow.removeTask(textValue.id)} />} />)}
          <form className="flex flex-wrap gap-2 py-2.5 pe-3" onSubmit={(e) => { e.preventDefault(); flow.addTask(text, who, due); setText(""); }}>
            <input className={`${input} flex-[2]`} placeholder={t("Who does what")} aria-label={t("New task")} value={text} onChange={(e) => setText(e.target.value)} />
            <select className={sel} aria-label={t("Owner")} value={who} onChange={(e) => setOwner(e.target.value)}>{[...people, t("Agent")].map((p) => <option key={p}>{p}</option>)}</select>
            <select className={sel} aria-label={t("Due")} value={due} onChange={(e) => setDue(e.target.value)}>{DUES.map((d) => <option key={d} value={d}>{tx(d)}</option>)}</select>
            <Primary label={t("Add task")} variant="secondary" disabled={!text.trim()} onClick={() => { flow.addTask(text, who, due); setText(""); }} />
          </form>
        </Group>
        <Group title={t("Decisions")}>
          <div className="flex flex-col gap-2 py-2.5 pe-3">
            <textarea className={area} aria-label={t("Decisions")} placeholder={t("What you agreed")} value={dec ?? s.weekly.decisions ?? ""} onChange={(e) => setDec(e.target.value)} />
            <Primary label={t("Save decisions")} variant="ghost" disabled={dec === null} onClick={() => { flow.setDecisions(dec ?? ""); setDec(null); say(t("Decisions saved")); }} />
          </div>
        </Group>
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Results */

export function LiveResults() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const counts = Object.fromEntries(STAGES.map((x) => [x, s.accounts.filter((a) => a.stage === x).length])) as Record<Stage, number>;
    const moved = s.accounts.filter(movedThisWeek).length;
    const pipe = s.accounts.reduce((n, a) => n + (a.deal?.amount ?? 0), 0);
    const spend = s.campaigns.reduce((n, c) => n + (c.spend || 0), 0);
    const opps = counts.opportunity + counts.won; const goal = s.plan.goal;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Results")} sub={t("{value}", { value: s.plan.quarter || msg("This quarter") })} right={<Primary label={t("Monday review")} variant="ghost" onClick={() => openArtifact("monday")} />} />
        <Group>
          <Row label={t("Opportunities")} value={goal.opps ? t("{value} of {value2}", { value: nf(opps), value2: nf(goal.opps) }) : nf(opps)} />
          <Row label={t("Moved a stage this week")} value={nf(moved)} />
          <Row label={t("Pipeline")} value={`$${nf(pipe)}`} />
          <Row label={t("LinkedIn ad spend")} value={goal.budget ? t("{value} of ${value2}", { value: usd(spend), value2: nf(goal.budget) }) : usd(spend)} />
        </Group>
        <Group title={t("Accounts by stage")}>{STAGES.map((x) => <Row key={x} label={STAGE_LABEL[x]} value={nf(counts[x])} />)}</Group>
        <Group title={t("Plays")}>{s.plays.length ? s.plays.map((p) => <Row key={p.id} label={p.name} sub={t("{value} reached", { value: tn(Object.keys(p.cells).length, "{count} account", "{count} accounts") })} value={p.on ? msg("On") : grey(t("Off"))} onClick={() => openArtifact(`play:${p.id}`)} />) : <Row label={grey(t("No plays yet"))} />}</Group>
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Plan (goals start blank) */

export function LivePlan() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [g, setG] = useState<Record<string, string>>({});
  return <Wait s={s}>{(s) => {
    const p = s.plan; const val = (k: keyof typeof p.goal) => g[k] ?? (p.goal[k] ? String(p.goal[k]) : "");
    const F: [keyof typeof p.goal, string, string][] = [["opps", msg("Opportunities"), msg("e.g. 10")], ["accounts", msg("Target accounts"), msg("e.g. 50")], ["budget", msg("Budget ($)"), msg("e.g. 5000")], ["perRep", msg("Accounts per rep"), msg("e.g. 10")]];
    const dirty = Object.keys(g).length > 0;
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("{value} plan", { value: p.quarter || msg("Quarter") })} sub={t("{value}{value2}", { value: p.from && p.to ? `${p.from} – ${p.to} · ` : "", value2: signOffWord(p) })} right={<Primary label={t("Edit the plan")} variant="ghost" onClick={() => openArtifact("icp")} />} />
        <Group title={t("Goals")}>
          {F.map(([k, label, ph]) => <Row key={k} label={tx(label)}><input className={`${input} w-32 text-end`} inputMode="numeric" placeholder={tx(ph)} aria-label={tx(label)} value={val(k)} onChange={(e) => setG({ ...g, [k]: e.target.value.replace(/[^\d]/g, "") })} /></Row>)}
          <div className="py-2.5 pe-3"><Primary label={t("Save goals")} variant="secondary" disabled={!dirty} onClick={() => { flow.setGoal(Object.fromEntries(Object.entries(g).map(([k, v]) => [k, Number(v) || 0]))); setG({}); say(t("Goals saved")); }} /></div>
        </Group>
        <Group title={t("Fits")}>{p.yes.length ? p.yes.map((x, i) => <Row key={i} label={x} />) : <Row label={grey(t("None written yet"))} />}</Group>
        {p.no.length > 0 && <Group title={t("Doesn't fit")}>{p.no.map((x, i) => <Row key={i} label={x} />)}</Group>}
        <Group title={t("Sign-off")}>
          <Row label={t("Marketing")} value={p.signed.marketing ? `${p.signed.marketing.who}, ${day(p.signed.marketing.at)}` : <Primary label={t("Sign the plan")} variant="ghost" onClick={() => flow.signPlan("marketing", p.lead || msg("You"))} />} />
          <Row label={t("Sales")} value={p.signed.sales ? `${p.signed.sales.who}${p.signed.sales.markedBy ? t(" (marked by {markedBy})", { markedBy: p.signed.sales.markedBy }) : ""}, ${day(p.signed.sales.at)}` : <Primary label={t("Mark sales agreed")} variant="ghost" disabled={!p.salesLead} title={p.salesLead ? t("For {salesLead}", { salesLead: p.salesLead }) : t("Add your sales lead in the plan first")} onClick={() => flow.signPlan("sales", p.salesLead)} />} />
        </Group>
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Ads (LinkedIn drafts; never started here) */

export function LiveAds() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const waiting = s.creatives.filter((c) => c.status === "waiting");
    const state = (c: AbmFlow["campaigns"][number]) => { const li = (c as { linkedin?: { state: string } }).linkedin; return li ? ({ draft: msg("Draft on LinkedIn"), on_hold: msg("On hold"), active: msg("Running"), paused: msg("Paused"), error: msg("LinkedIn refused it") } as Record<string, string>)[li.state] ?? li.state : c.status === "live" ? msg("Running") : msg("Not on LinkedIn yet"); };
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Ads")} sub={t("{value} · LinkedIn {value2}", { value: tn(s.campaigns.length, "{count} campaign", "{count} campaigns"), value2: s.setup.connected.linkedin ? "connected" : msg("not connected") })} right={<span className="flex gap-1"><Primary label={t("Make an ad")} variant="secondary" onClick={() => openArtifact("admaker")} /><Primary label={t("By account")} variant="ghost" onClick={() => openArtifact("ads-by-account")} /></span>} />
        {waiting.length > 0 && <Group title={t("Ads to approve")}>{waiting.map((c) => <Row key={c.id} label={c.headline || c.name} sub={t("{name} · {value}", { name: c.name, value: STAGE_LABEL[c.stage] })} value={<Primary label={t("Approve ad")} variant="ghost" onClick={() => flow.approveCreative(c.id)} />} />)}</Group>}
        {!s.campaigns.length ? <EmptyState icon={RiAdvertisementLine} title={t("No campaigns yet")} hint={t("Campaigns go to your LinkedIn ad account as drafts. You start them there, or here when you're ready.")} />
          : <Group>{s.campaigns.map((c) => <Row key={c.id} label={c.name} sub={t("{value} · {value2}{value3}", { value: STAGE_LABEL[c.stage], value2: state(c), value3: c.daily ? t(" · ${value} a day", { value: nf(c.daily) }) : "" })} value={grey(t("{value} seen · {value2} clicks · {value3}", { value: nf(c.impressions), value2: nf(c.clicks), value3: usd(c.spend || 0) }))} onClick={() => openArtifact(`ad:${c.id}`)} />)}</Group>}
        <Note>{t("Drafts only from here: nothing starts or spends until someone who can approve starts it.")}</Note>
      </div>
    );
  }}</Wait>;
}
type ARow = { id: string; a: Account };
export function LiveAdsByAccount() {
  const s = useAbm(); const { openArtifact } = useFrame();
  return <Wait s={s}>{(s) => {
    const rows: ARow[] = s.accounts.filter((a) => a.ads).map((a) => ({ id: a.id, a }));
    const cols: Column<ARow>[] = [
      { id: "acct", label: t("Account"), cell: (r) => <button type="button" className={btnLink} onClick={() => openArtifact(`account:${r.id}`)}>{r.a.name}</button>, sort: (r) => r.a.name },
      { id: "imp", label: t("Impressions"), cell: (r) => nf(r.a.ads!.impressions), sort: (r) => r.a.ads!.impressions, num: true },
      { id: "clk", label: t("Clicks"), cell: (r) => nf(r.a.ads!.clicks), sort: (r) => r.a.ads!.clicks, num: true },
      { id: "sp", label: t("Spend"), cell: (r) => usd(r.a.ads!.spend), sort: (r) => r.a.ads!.spend, num: true },
      { id: "at", label: t("As of"), cell: (r) => day(r.a.ads!.at) },
    ];
    return (
      <div className="flex flex-col gap-4">
        <PanelTitle title={t("Ads by account")} sub={t("LinkedIn's company results, 30 days, 12–24 h late")} />
        {!rows.length ? <EmptyState icon={RiAdvertisementLine} title={t("No ad results yet")} hint={t("They come in daily once a campaign runs on your LinkedIn ad account.")} /> : <DataTable label={t("Ads by account")} rows={rows} columns={cols} minWidth="min-w-[620px]" />}
      </div>
    );
  }}</Wait>;
}

/* ================================================================ Landing pages (list; the editor opens whole) */

type Lp = { id: string; name: string; slug: string; status: "draft" | "live"; updatedAt: string; publishedAt?: string; sample?: boolean; audiences?: { id: string; name: string }[]; site?: { url: string } };
export function LiveLandingPages() {
  const { openArtifact } = useFrame();
  const { d, err, load } = useGet<{ pages: Lp[]; views: Record<string, number> }>("/api/abm/lp/pages");
  const pages = useMemo(() => (d?.pages ?? []).filter((p) => !p.sample), [d]);
  if (!d) return err ? <LoadFailed what={t("your landing pages")} onRetry={() => void load()} /> : <Loading />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Landing pages")} sub={tn(pages.length, "{count} page", "{count} pages")} right={<Primary label={t("New page")} variant="secondary" onClick={() => openArtifact("lp-pick")} />} />
      {!pages.length ? <EmptyState icon={RiLayoutLine} title={t("No landing pages yet")} hint={t("A page with a version for each account or audience, on your own domain.")} />
        : <Group>{pages.map((p) => <Row key={p.id} label={p.name || p.slug} sub={t("{value}{value2}{value3}", { value: p.status === "live" ? t("Live{value}", { value: p.publishedAt ? t(" since {value}", { value: day(p.publishedAt) }) : "" }) : msg("Draft"), value2: p.audiences?.length ? ` · ${tn(p.audiences.length, "{count} version", "{count} versions")}` : "", value3: p.site ? msg(" · on your site") : "" })} value={grey(t("{value} views", { value: nf(d.views[p.id] ?? 0) }))} onClick={() => openArtifact(`lp-editor:${p.id}`)} />)}</Group>}
    </div>
  );
}
