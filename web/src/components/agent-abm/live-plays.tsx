"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// Two ABM panels in the new look,
// in LinkedIn's set-up pattern (live-setup.tsx): plain labelled groups and rows, ONE primary button in the title.
//  · Play steps (play-edit:<id>): the play's steps in order, what starts it (the Start block, the part a customer
//    changes), Test, Publish / Turn on, versions. Same store actions as the old /abm/plays/<id>/edit
//    (components/abm-flow/play.tsx, canvas.tsx). The block canvas is our team's builder (plays are built by us, note
//    "Plays built by us"): an operator opens it on its own page, never inside this panel.
//  · Plan your accounts (candidates, repick, run:abm.accounts once ABM runs): the ICPs in place, what waits for sales
//    (Agree / Drop, owner, Add to the list), finding more to propose, and who's on the list. Same store as the old
//    /abm/list (components/abm-flow/pages.tsx AbmAccounts, find-step.tsx, who-fits.tsx).
import { useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { ConfirmButton, EmptyState, Logo, Status, useFrame, useView } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { Group, LoadFailed, Primary, Row, Warn } from "@/components/agent-frame/ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { abmLiveFailed, abmLiveReady, flow, retryAbm, useLiveAbmFlow } from "@/lib/abm-flow-store";
import { STAGE_LABEL, type AbmFlow, type Play, type Stage } from "@/lib/abm-flow";
import { SCHEDULES_G, TRIGGERS, SIGNALS, inPlay, nextStageLabel, problems, type GNode, type Graph } from "@/lib/abm-graph";
import { entering, type RunState, type TestPath } from "@/lib/abm-run";
import { playOrder, stepSub, stepTitle } from "@/components/abm-flow/canvas";
import { usePlaysWho } from "@/components/plays-team";
import { usePlanIcps } from "@/components/abm-flow/who-fits";
import { cents } from "@/lib/money";
import { AccountsStep, Field, Hint, IcpStep, Pills, box, sel, useFind, type Ctx } from "./live-setup";
import { Loading, nf, plural } from "@/components/agent-outbound/live-bits";
import { RiSlideshowLine } from "@remixicon/react";

const grey = (textValue: ReactNode) => <span className="text-body-2-regular text-text-tertiary">{textValue}</span>;
const stageTone = (s: Stage) => (s === "sales" || s === "opportunity" || s === "won" ? "good" : s === "interested" ? "amber" : "neutral") as "good" | "amber" | "neutral";
const StageTag = ({ s }: { s: Stage }) => <Status size="sm" tone={stageTone(s)}>{tx(STAGE_LABEL[s])}</Status>;

/** The company's ABM once it's read; a retry when it couldn't be. */
function useAbm(): AbmFlow | null {
  const s = useLiveAbmFlow((textValue) => toast(tx(textValue)));
  return abmLiveReady() ? s : null;
}
const Failed = () => <LoadFailed what="ABM" onRetry={retryAbm} />;
const waiting = () => (abmLiveFailed() ? <Failed /> : <Loading />);

/* ================================================================ Play steps */

const ONLY: [NonNullable<GNode["start"]>["only"], string][] = [["all", msg("All")], [msg("1:1 and 1:few"), msg("1:1 and 1:few")], ["1:1", "1:1"]];

/** A play's steps for a signed-in company: the order, what starts it, test, publish or turn on, versions. */
export function LivePlaySteps({ id }: { id: string }) {
  const s = useAbm(); const { openArtifact } = useFrame();
  const builder = !!usePlaysWho()?.builder;
  const [startOpen, setStartOpen] = useState(false);
  const [ask, setAsk] = useState<null | "publish" | "on">(null);
  const [tests, setTests] = useState<TestPath[] | null>(null);
  const [pick, setPick] = useState("");
  if (!s) return waiting();
  const p = s.plays.find((x) => x.id === id);
  if (!p) return <EmptyState icon={RiSlideshowLine} title={t("That play isn't here")} action={<Primary label={t("See all plays")} variant="secondary" onClick={() => openArtifact("plays")} />} />;
  const g: Graph = p.gdraft ?? p.graph ?? { nodes: [], edges: [] };
  const pr = p as Play & RunState;
  const accs = inPlay(s, p, g);
  const bad = p.gdraft ? problems(p.gdraft) : [];
  const v = (p.version ?? 1) + (p.gdraft ? 1 : 0);
  const already = entering(s, { ...pr, graph: g, skip: [] }, Date.now()).length;
  const order = playOrder(g);
  const start = g.nodes.find((x) => x.kind === "start"); const st = start?.start;
  const patch = (o: Partial<NonNullable<GNode["start"]>>) => { if (start && st) flow.editGraph(p.id, { ...g, nodes: g.nodes.map((x) => (x.id === start.id ? { ...x, start: { ...st, ...o } } : x)) }); };
  const confirm = (runExisting: boolean) => { if (ask === "publish") flow.publishGraph(p.id, runExisting); else flow.togglePlay(p.id, runExisting); setAsk(null); };
  const turn = () => (p.on || pr.liveAt || !already ? flow.togglePlay(p.id) : setAsk("on"));
  const publish = () => (already ? setAsk("publish") : flow.publishGraph(p.id, true));

  const action = p.gdraft ? <Primary label={p.version ? t("Publish v{v}", { v: v }) : t("Publish play")} disabled={bad.length > 0} title={tx(bad[0])} onClick={publish} />
    : p.steps.length ? <Primary label={p.on ? t("Pause play") : t("Turn on play")} variant={p.on ? "secondary" : "primary"} onClick={turn} /> : undefined;
  const status = p.version ? `${p.on ? msg("Live") : msg("Paused")} · v${p.version}` : msg("Draft");
  const signalOn = (k: string) => (st?.signals ?? []).includes(k) || (k === "pricing" && st?.signal === SIGNALS[0]) || (k === "champion" && st?.signal === SIGNALS[1]);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={p.name} sub={t("{status}{value} · starts when an account enters {value2} · {value3} in it", { status: status, value: p.gdraft && p.version ? t(" · draft of v{v}", { v: v }) : "", value2: STAGE_LABEL[p.stage], value3: tn(accs.length, "{count} account", "{count} accounts") })} right={action} />
      {ask && <Group title={t("{value} and run on the {value2} already in {value3}?", { value: ask === "publish" ? t("Publish v{v}", { v: v }) : msg("Turn on"), value2: tn(already, "{count} account", "{count} accounts"), value3: STAGE_LABEL[p.stage] })}>
        <Row label={t("Otherwise only accounts that come in from now on start it")}>
          <span className="flex gap-1"><Primary label={t("Cancel")} variant="ghost" onClick={() => setAsk(null)} /><Primary label={t("Only new ones")} variant="ghost" onClick={() => confirm(false)} /><Primary label={t("Run on {value}", { value: nf(already) })} variant="secondary" onClick={() => confirm(true)} /></span>
        </Row>
      </Group>}
      {bad.length > 0 && <Warn>{bad.join(" · ")}</Warn>}

      <Group title={t("Steps · {value}", { value: nf(order.length) })} action={<span className="flex gap-1">
        {p.gdraft && p.version ? <ConfirmButton label={t("Discard changes")} question={t("Discard your changes?")} yes={t("Discard")} onConfirm={() => flow.discardGraph(p.id)} /> : null}
        {accs.length > 0 && <Primary label={t("Test on {value}", { value: Math.min(3, accs.length) })} variant="ghost" title={t("Walks the play for up to 3 accounts: waits skipped, nothing sent or saved")} onClick={() => setTests(flow.testPlay(p.id))} />}
      </span>}>
        {!order.length ? <Row label={grey(t("No steps yet · our team builds them"))} /> : order.map(({ n, branch }, i) => (
          <Row key={n.id} label={t("{value}. {value2}{value3}", { value: i + 1, value2: branch ? `${branch} · ` : "", value3: stepTitle(n) })} sub={stepSub(n, p.stage)}
            value={n.kind === "start" ? <Primary label={startOpen ? t("Close") : t("Change what starts it")} variant="ghost" onClick={() => setStartOpen(!startOpen)} /> : undefined} />
        ))}
      </Group>
      {!builder && <Hint>{t("Our team builds the steps · ask for a change from Plays")}</Hint>}
      {builder && <div className="px-1"><Primary label={t("Open the builder")} variant="ghost" href={`/abm/plays/${p.id}/edit`} /></div>}

      {tests && <Group title={t("Test · nothing sent or saved")} action={<span className="flex items-center gap-1">{grey(t("{value} for these when it runs", { value: cents(tests.reduce((textValue, x) => textValue + x.credits, 0)) }))}<Primary label={t("Close")} variant="ghost" onClick={() => setTests(null)} /></span>}>
        {tests.length ? tests.map((textValue) => <Row key={textValue.accountId} label={textValue.account} sub={textValue.path.join(" → ") || t("Nothing to do")} value={textValue.credits ? grey(cents(textValue.credits)) : undefined} />) : <Row label={grey(t("No accounts in this play to test on"))} />}
      </Group>}

      {startOpen && st && <Group title={t("What starts it")} action={grey(t("{value} would start", { value: tn(accs.length, "{count} account", "{count} accounts") }))}>
        <div className="flex flex-col gap-4 py-3 pe-3">
          <Field label={t("Start when, any of")}>
            <div className="flex flex-col gap-2">
              <Checkbox isSelected={st.stage} onChange={(on) => patch({ stage: on })}>{t("An account enters {value}", { value: tx(STAGE_LABEL[p.stage]) })}</Checkbox>
              {TRIGGERS.map((textValue) => <Checkbox key={textValue.key} isSelected={signalOn(textValue.key)} onChange={(on) => patch({ signal: undefined, signals: on ? [...new Set([...(st.signals ?? []), textValue.key])] : (st.signals ?? []).filter((k) => k !== textValue.key) })}>{textValue.label}</Checkbox>)}
              <span className="flex flex-wrap items-center gap-2">
                <Checkbox isSelected={!!st.schedule} onChange={(on) => patch({ schedule: on ? SCHEDULES_G[0] : undefined })}>{t("On a schedule")}</Checkbox>
                {st.schedule && <select className={sel} value={st.schedule} onChange={(e) => patch({ schedule: e.target.value })} aria-label={t("Schedule")}>{SCHEDULES_G.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select>}
              </span>
            </div>
          </Field>
          <Field label={t("Accounts I pick")}>
            <div className="flex flex-wrap items-center gap-1.5">
              {st.picked.map((aid) => { const a = s.accounts.find((y) => y.id === aid); return a ? <button key={aid} type="button" title={t("Remove")} onClick={() => patch({ picked: st.picked.filter((y) => y !== aid) })} className="flex min-h-9 cursor-pointer items-center gap-1 rounded-full bg-background-secondary-default px-3 text-body-2-regular text-text-primary hover:bg-background-secondary-hover">{a.name}<span className="text-text-tertiary">✕</span></button> : null; })}
              <select className={sel} value={pick} onChange={(e) => { if (e.target.value) patch({ picked: [...st.picked, e.target.value] }); setPick(""); }} aria-label={t("Add an account")}>
                <option value="">{t("Add an account")}</option>{s.accounts.filter((a) => !st.picked.includes(a.id)).map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select>
            </div>
          </Field>
          <Field label={t("Only for")}><Pills label={t("Only for")} options={ONLY.map((x) => x[1])} value={[ONLY.find((x) => x[0] === st.only)?.[1] ?? msg("All")]} onChange={(x) => { const l = x.find((y) => y !== (ONLY.find((z) => z[0] === st.only)?.[1] ?? msg("All"))); const k = ONLY.find((z) => z[1] === l)?.[0]; if (k) patch({ only: k }); }} /></Field>
          <Field label={t("Leaves the play when it moves to {value}, or after", { value: nextStageLabel(p.stage) })}>
            <select className={`${sel} w-40`} value={st.leaveDays ?? 45} onChange={(e) => patch({ leaveDays: +e.target.value })} aria-label={t("Days")}>{[30, 45, 60, 90].map((d) => <option key={d} value={d}>{t("{d} days", { d: d })}</option>)}</select>
          </Field>
          <Hint>{p.version ? t("v{version} keeps running · your change is a draft until you publish", { version: p.version }) : t("Saved as you go · publish to run it")}</Hint>
        </div>
      </Group>}

      <Group title={t("Versions")}>
        {p.gdraft && <Row label={t("Draft of v{v}", { v: v })} sub={bad.length ? bad.join(" · ") : t("Saved as you go · publish to run it")} />}
        {Array.from({ length: p.version ?? 0 }, (_, i) => (p.version ?? 0) - i).map((n) => <Row key={n} label={t("Version {n}", { n: n })} value={n === p.version ? <Status size="sm" tone={p.on ? "good" : "neutral"}>{p.on ? t("Live") : t("Paused")}</Status> : grey(t("Earlier"))} />)}
        {!p.gdraft && !p.version && <Row label={grey(t("Not published yet"))} />}
      </Group>
      <div className="px-1"><Primary label={t("See the accounts in it")} variant="ghost" onClick={() => openArtifact(`play:${p.id}`)} /></div>
    </div>
  );
}

/* ================================================================ Plan your accounts */

/** The plan's ICPs in one line; open them to change the ICPs or the buying signals right here (who-fits.tsx). */
function WhoFits({ s }: { s: AbmFlow }) {
  const [open, setOpen] = useState(false); const { plan } = usePlanIcps();
  const ctx = useView("search.workspace").data?.summary.context as Ctx;
  const line = !plan ? "" : plan.length ? plan.map((r) => r.name).join(" · ") : t("Not set");
  return (
    <Group title={plan && plan.length > 1 ? t("{length} ICPs", { length: plan.length }) : "ICP"} action={<Primary label={open ? t("Done") : t("Change ICPs")} variant="ghost" onClick={() => setOpen(!open)} />}>
      {!open ? <Row label={tx(line)} sub={s.setup.signs.length ? tn(s.setup.signs.length, "{count} buying signal", "{count} buying signals") : t("No buying signals picked")} />
        : <div className="py-3 pe-3"><IcpStep s={s} ctx={ctx} first={null} setFirst={() => {}} /></div>}
    </Group>
  );
}

/** Plan your accounts for a signed-in company: what waits for sales first, then finding more, then who's on the list. */
export function LivePlanAccounts() {
  const s = useAbm(); const { openArtifact } = useFrame();
  const [site, setSite] = useState("");
  const [finding, setFinding] = useState<boolean | null>(null);
  const [listOpen, setListOpen] = useState(false);
  const findOn = !!s && (finding ?? (!s.candidates.length && !(s.plan.goal.accounts && s.accounts.length >= s.plan.goal.accounts)));
  const f = useFind(s ?? (EMPTY as AbmFlow), findOn, true);
  if (!s) return waiting();
  const open = s.candidates.filter((c) => !c.decision).length;
  const agreed = s.candidates.filter((c) => c.decision === "agreed").length;
  const goal = s.plan.goal.accounts; const full = !!goal && s.accounts.length >= goal;
  const showFind = finding ?? (!s.candidates.length && !full);
  const add = () => { if (flow.proposeAccounts([{ name: "", domain: site }])) setSite(""); };
  const action = agreed > 0 ? <Primary label={t("Add {value} to the list", { value: nf(agreed) })} onClick={() => flow.addAgreed()} />
    : showFind && f.picked.length ? <Primary label={t("Propose {value} to sales", { value: nf(f.picked.length) })} onClick={f.use} />
    : !showFind ? <Primary label={t("Find more companies")} variant="secondary" onClick={() => setFinding(true)} /> : undefined;
  const website = (
    <div className="flex flex-wrap items-center gap-2 px-1">
      <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" className={`${box} w-64`} placeholder={t("Company website")} aria-label={t("Company website")} value={site} onChange={(e) => setSite(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && site.trim()) add(); }} />
      <Primary label={t("Propose to sales")} variant="ghost" disabled={!site.trim()} onClick={add} />
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plan your accounts")} sub={t("{value} on the list{value2}{value3}", { value: tn(s.accounts.length, "{count} account", "{count} accounts"), value2: goal ? t(" · goal {value}", { value: nf(goal) }) : "", value3: s.plan.salesLead ? t(" · with {salesLead}", { salesLead: s.plan.salesLead }) : "" })} right={action} />
      <WhoFits s={s} />

      {s.candidates.length > 0 && <Group title={t("Waiting for sales · {value}{value2}", { value: open ? t("{value} to answer", { value: nf(open) }) : msg("all answered"), value2: agreed ? t(" · {value} agreed", { value: nf(agreed) }) : "" })}
        action={open > 1 ? <Primary label={t("Agree all")} variant="ghost" onClick={() => flow.agreeAll()} /> : undefined}>
        <div className="max-h-[26rem] overflow-y-auto">{s.candidates.map((c) => (
          <Row key={c.id} className={c.decision === "dropped" ? "opacity-50" : undefined}
            label={<span className="flex min-w-0 items-center gap-2"><Logo name={c.name} domain={c.domain} size="xs" /><span className="truncate">{c.name}</span></span>} sub={c.why || c.domain}>
            <span className="flex items-center gap-1">
              {s.plan.reps.length > 0 && <select className={sel} value={c.owner} onChange={(e) => flow.setOwner(c.id, e.target.value)} aria-label={t("Owner of {name}", { name: c.name })}>{["–", ...s.plan.reps].map((r) => <option key={r}>{r}</option>)}</select>}
              {c.decision ? <><Status size="sm" tone={c.decision === "agreed" ? "good" : "neutral"}>{c.decision === "agreed" ? t("Agreed") : t("Dropped")}</Status><Primary label={t("Undo")} variant="ghost" onClick={() => flow.decide(c.id, c.decision === "agreed" ? "dropped" : "agreed")} /></>
                : <><Primary label={t("Agree")} variant="secondary" compact onClick={() => flow.decide(c.id, "agreed")} /><Primary label={t("Drop")} variant="ghost" onClick={() => flow.decide(c.id, "dropped")} /></>}
            </span>
          </Row>))}</div>
      </Group>}

      {showFind ? <section aria-label={t("Find companies")} className="flex flex-col gap-3">
        <div className="flex min-h-7 items-center gap-2 px-1"><h3 className="text-body-medium text-text-primary">{t("Find companies")}</h3>{full && grey(t("The list is at its goal"))}<span className="flex-1" />{finding && <Primary label={t("Close")} variant="ghost" onClick={() => setFinding(false)} />}</div>
        <AccountsStep s={s} f={f} extra={website} />
      </section> : null}

      <Group title={t("On the list · {value}", { value: nf(s.accounts.length) })} action={<Primary label={listOpen ? t("Hide") : t("Show")} variant="ghost" onClick={() => setListOpen(!listOpen)} />}>
        {!listOpen ? <Row label={grey(s.accounts.length ? s.accounts.slice(0, 4).map((a) => a.name).join(", ") + (s.accounts.length > 4 ? ` +${nf(s.accounts.length - 4)}` : "") : t("No accounts yet"))} />
          : <div className="max-h-[26rem] overflow-y-auto">{s.accounts.map((a) => (
            <Row key={a.id} onClick={() => openArtifact(`account:${a.id}`)} label={<span className="flex min-w-0 items-center gap-2"><Logo name={a.name} domain={a.domain} size="xs" /><span className="truncate">{a.name}</span></span>}
              sub={[a.picked?.why || a.history[0]?.why || msg("On the list"), a.picked?.by ? t("picked by {by}", { by: a.picked.by }) : a.history[0]?.by ?? "", a.owner && a.owner !== "–" ? a.owner : ""].filter(Boolean).join(" · ")}
              value={<StageTag s={a.stage} />} />))}</div>}
      </Group>
    </div>
  );
}
// useFind's hooks run before the store has loaded: a blank ABM keeps their order steady.
const EMPTY = { accounts: [], candidates: [], finds: [], plan: { goal: { accounts: 0 }, icps: [] }, sync: undefined, setup: { signs: [] } } as unknown;
