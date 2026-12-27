"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM › Plays: the plays table (Play · Starts when · Accounts · To review · Status), and
// one play page in the account-play shape (play-builder.tsx): the top bar (Plays / name, Account play, status,
// version, Test, Publish), the tab bar (Records · Steps · Versions, then what starts it), the work area, and the side
// panel. Records is the grid (accounts × steps, click a cell); Steps is the canvas; Versions lists them.
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { useRouter, useSearchParams } from "next/navigation";
import { Glyph, Empty, List, Row, Status } from "@/components/ui";
import { STAGE_LABEL, daysInStage, fmtDay, isStuck, movedFrom, movedThisWeek, type Play } from "@/lib/abm-flow";
import { inPlay, problems } from "@/lib/abm-graph";
import { TPL, accById, flow, unseen, useAbmFlow } from "@/lib/abm-flow-store";
import { Frame, Logo, StagePill } from "./ui";
import { NewPlayButton, PlayCanvas, PlaySteps } from "./canvas";
import { useState } from "react";
import { entering, nodeLabel, type PlayRun, type RunState, type TestPath } from "@/lib/abm-run";
import type { Graph } from "@/lib/abm-graph";
import { AskApproval, MailApproval, asksFor, mailFor } from "./mail";
import { AskForPlay, PlayRequests, ViewSwitch, usePlayRequests, usePlaysWho } from "@/components/plays-team";
import { cents } from "@/lib/money";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Status as Say } from "@/components/agent-frame/ui";
const graphOf = (p: Play & RunState, r: PlayRun): Graph | undefined => ((p as any).graphs?.[r.version] as Graph | undefined) ?? p.graph;

const PLAY_ICON: Record<string, string> = { target: "radar", aware: "eye", interested: "users", sales: "send", opportunity: "target", won: "check2" };
const needs = (p: Play) => Object.values(p.cells).flatMap((r) => Object.values(r)).filter((c) => c.state === "wait").length;

export function AbmPlays() {
  const s = useAbmFlow(); const router = useRouter();
  const live = s.plays.filter((p) => p.on).length;
  // Plays are built by our team: customers turn on what's ready, add ready-made plays and ask for new ones.
  const builder = !!usePlaysWho()?.builder;
  const [asking, setAsking] = useState(false);
  const reqs = usePlayRequests("abm");
  return (
    <Frame title={t("Plays")} sub={t("{live} live · {length} plays · marketing runs them; sales does email, calls and LinkedIn messages", { live, length: s.plays.length })}
      actions={<span className="row" style={{ gap: 8 }}><ViewSwitch />{!builder && <button className="btn small" title={t("Our team builds it and adds it here")} onClick={() => setAsking(true)}>{t("Ask for a play")}</button>}<NewPlayButton builder={builder} onAsk={() => setAsking(true)} /></span>}>
      <PlayRequests rows={reqs.rows} />
      {asking && <AskForPlay agent="abm" onClose={() => setAsking(false)} onSent={reqs.load} />}
      {!live && <div style={{ marginBottom: 16 }}><Empty icon="zap" title={t("No play is running")} text={t("Each stage has a play ready. Turn one on to start; nothing reaches a buyer without your approval.")} action={<button className="btn primary" onClick={() => flow.turnOnAll()}>{t("Turn on the {length} plays", { length: s.plays.length })}</button>} /></div>}
      <div className="tcard"><table className="dt ah">
        <thead><tr><th>{t("Play")}</th><th>{t("Starts when")}</th><th className="num" title={t("In the play now")}>{t("Accounts now")}</th><th className="num">{t("To review")}</th><th>{t("Status")}</th></tr></thead>
        <tbody>{s.plays.map((p) => { const n = needs(p); const accs = p.graph ? inPlay(s, p, p.graph) : s.accounts.filter((a) => a.stage === p.stage);
          const adWait = !!adsWaiting(s, p);
          return (
            <tr key={p.id} className="click" onClick={() => router.push(`/abm/plays/${p.id}`)}>
              <td><span className="row" style={{ gap: 12, flexWrap: "nowrap" }}><Glyph icon={PLAY_ICON[p.stage] ?? "zap"} tint="var(--ag-abm, var(--acc))" size={26} /><span className="col" style={{ gap: 0, minWidth: 0 }}><Link className="lnk" href={`/abm/plays/${p.id}`} onClick={(e) => e.stopPropagation()}>{p.name}</Link><span className="sub">{p.steps.map((x) => x.name).join(" → ") || t("No steps yet")}</span></span></span></td>
              <td>{t("Enters")} <StagePill s={p.stage} /></td>
              <td className="num">{accs.length || <span className="sub">—</span>}</td>
              <td className="num">{n ? <Link className="lnk" href={`/abm/plays/${p.id}`} onClick={(e) => e.stopPropagation()}>{n}</Link> : <span className="sub">—</span>}</td>
              <td>{adWait ? <span title={t("Its {value1} campaign isn’t running: start it from the play", { value1: tx(STAGE_LABEL[p.stage]) })}><Status tone="warn">{t("Ads step waits")}</Status></span> : <Status tone={p.on ? "good" : "mute"}>{p.on ? t("Live") : p.version === 0 ? t("Draft") : t("Paused")}</Status>}{p.gdraft && p.version ? <span className="tiny dim"> {t("· edits")}</span> : null}</td>
            </tr>); })}</tbody>
      </table></div>
    </Frame>
  );
}

type Tab = "records" | "runs" | "steps" | "versions";
export function AbmPlay({ id, tab: forced }: { id: string; tab?: Tab }) {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter();
  const p = s.plays.find((x) => x.id === id);
  // Steps open as a list; Edit on a step (or "Open the builder") shows the canvas.
  const [canvas, setCanvas] = useState<{ sel?: string } | null>(null);
  const [ask, setAsk] = useState<null | "publish" | "on">(null);
  const [tests, setTests] = useState<TestPath[] | null>(null);
  const builder = !!usePlaysWho()?.builder;
  if (!p) return <Empty icon="zap" title={t("That play isn’t here")} action={<Link className="btn" href="/abm/plays">{t("All plays")}</Link>} />;
  const tab = forced ?? ((sp.get("tab") as Tab | null) ?? (p.version ? "records" : "steps"));
  const go = (itemText: string) => router.replace(`/abm/plays/${p.id}${itemText === "records" ? "" : `?tab=${itemText}`}`, { scroll: false });
  const g = p.gdraft ?? p.graph; const accs = g ? inPlay(s, p, g) : s.accounts.filter((a) => a.stage === p.stage);
  const bad = p.gdraft ? problems(p.gdraft) : []; const v = (p.version ?? 1) + (p.gdraft ? 1 : 0);
  const pr = p as Play & RunState; const runs = allRuns(pr);
  // Accounts already in that would start a run now (the publish / turn on question).
  const already = g ? entering(s, { ...pr, graph: g, skip: [] }, Date.now()).length : 0;
  const confirm = (runExisting: boolean) => { if (ask === "publish") { if (flow.publishGraph(p.id, runExisting)) go("runs"); } else { flow.togglePlay(p.id, runExisting); go("runs"); } setAsk(null); };
  return (
    <div className="pl-full">
      <section className="pl-main">
        <div className="pl-top" style={{ flexWrap: "wrap" }}>
          <Link className="pl-crumb" href="/abm/plays">{t("Plays")}</Link><span className="dim">/</span>
          {p.version === 0 && builder ? <input className="input" style={{ width: 260, fontWeight: 600 }} value={p.name} onChange={(e) => flow.renamePlay(p.id, e.target.value)} aria-label={t("Play name")} /> : <h1>{p.name}</h1>}
          <span className="tag mute" title={t("Runs on target accounts")}>{t("Account play")}</span>
          {/* One status: what runs now, and the draft if there is one. */}
          {p.version ? <Status tone={p.on ? "good" : "mute"}>{t("{value} · v{version}", { value: p.on ? t("Live") : t("Paused"), version: p.version })}</Status> : <Status tone="mute">{t("Draft")}</Status>}
          {p.gdraft && p.version ? <span className={`tag ${bad.length ? "bad" : "warn"}`} title={bad.join(" · ") || t("Your edits run once you publish")}>{bad.length ? t("Draft of v{v} · {length} to fix", { v, length: bad.length }) : t("Draft of v{v} · not published", { v })}</span> : null}
          <span className="grow" />
          {p.gdraft && tab === "steps" && <ConfirmButton label={t("Discard changes")} question={t("Discard your changes?")} yes={t("Discard")} onConfirm={() => flow.discardGraph(p.id)} />}
          {p.steps.length > 0 && <button className="btn small" onClick={() => (p.on || pr.liveAt || !already ? flow.togglePlay(p.id) : setAsk("on"))}>{p.on ? t("Pause play") : t("Turn on")}</button>}
          {accs.length > 0 && <button className="btn small" title={t("Walks the play for up to 3 accounts: waits skipped, nothing sent or saved")} onClick={() => setTests(flow.testPlay(p.id))}>{t("Test on {value}", { value: Math.min(3, accs.length) })}</button>}
          {p.gdraft && <button className="btn small primary" title={bad[0]} disabled={bad.length > 0} onClick={() => (already ? setAsk("publish") : flow.publishGraph(p.id, true) && go("runs"))}>{p.version ? t("Publish v{v}", { v }) : t("Publish")}</button>}
        </div>
        {ask && <div className="pl-ask" role="dialog" aria-label={t("Run on accounts already here")}>
          <span className="grow"><b>{tn(already, "{value} and run on the {count} account already in {value3}?", "{value} and run on the {count} accounts already in {value3}?", { value: ask === "publish" ? t("Publish v{v}", { v }) : t("Turn on"), value3: tx(STAGE_LABEL[p.stage]) })}</b> <span className="small dim">{t("Otherwise only accounts that come in from now on start it.")}</span></span>
          <button className="btn ghost small" onClick={() => setAsk(null)}>{t("Cancel")}</button>
          <button className="btn small" autoFocus onClick={() => confirm(false)}>{t("Only new ones")}</button>
          <button className="btn small primary" onClick={() => confirm(true)}>{t("Run on {already}", { already })}</button></div>}
        <Say className="block">{tests && <div className="pl-ask col" style={{ alignItems: "stretch", gap: 8 }}>
          <span className="row" style={{ gap: 8 }}><b className="grow">{t("Test · nothing sent or saved")}</b><span className="small dim">{cents(tests.reduce((itemText, x) => itemText + x.credits, 0))} {t("for these {length} when it runs", { length: tests.length })}</span><button className="btn ghost small" onClick={() => setTests(null)}>{t("Close")}</button></span>
          {tests.length ? tests.map((itemText) => <div key={itemText.accountId} className="small"><b>{itemText.account}</b> <span className="dim">· {itemText.path.join(" → ") || t("nothing to do")}</span>{itemText.credits ? <span className="dim"> · {cents(itemText.credits)}</span> : null}</div>) : <span className="small dim">{t("No accounts in this play to test on.")}</span>}
        </div>}</Say>
        {tab !== "steps" && <AdsWait p={p} />}
        <div className="pl-bar">
          <div className="tabs pl-tabs" role="tablist">
            {(["records", "runs", "steps", "versions"] as const).map((itemText) => <button key={itemText} role="tab" aria-selected={tab === itemText} className={tab === itemText ? "on" : ""} onClick={() => go(itemText)}>
              {itemText === "records" ? <>{t("Accounts")} <span className="dim">{accs.length || ""}</span></> : itemText === "runs" ? <>{t("Runs")} <span className="dim">{runs.length || ""}</span></> : itemText === "steps" ? <>{t("Steps")} <span className="dim">{(g?.nodes ?? []).filter((x) => x.kind === "do").length || ""}</span></> : t("Versions")}</button>)}
          </div>
          <span className="grow" />
          <span className="small dim">{t("Starts when an account enters {value} · stops when {stops}", { value: tx(STAGE_LABEL[p.stage]), stops: p.stops })}</span>
        </div>
        <div className="pl-gridwrap" style={tab === "steps" && canvas ? { overflow: "hidden", display: "flex" } : { padding: 24, background: "var(--n25)" }}>
          {tab === "steps" ? (canvas ? <PlayCanvas id={p.id} startSel={canvas.sel} onBack={() => setCanvas(null)} /> : <PlaySteps id={p.id} onEdit={(sel) => setCanvas({ sel })} />) : tab === "versions" ? (
            <List>{p.gdraft && <Row icon={<Glyph icon="pen" tint="var(--wn)" />} title={t("Draft of v{v}", { v })} meta={bad.length ? bad.join(" · ") : t("Saved as you go · publish to run it")} right={<button className="btn small" onClick={() => go("steps")}>{t("Open")}</button>} />}
              {Array.from({ length: p.version ?? 0 }, (_, i) => (p.version ?? 0) - i).map((n) => <Row key={n} icon={<Glyph icon="history" tint="var(--n500)" />} title={t("Version {n}", { n })} meta={n === p.version ? t("Running now") : t("Earlier")} right={n === p.version ? <Status tone="good">{t("Live")}</Status> : null} />)}</List>
          ) : tab === "runs" ? <Runs p={pr} /> : <Records p={p} />}
        </div>
      </section>
      {tab === "records" && <RecordSide p={p} />}
      {tab === "runs" && <RunSide p={pr} />}
    </div>
  );
}

const RUN_TONE: Record<PlayRun["status"], ["good" | "warn" | "acc" | "mute" | "bad", string]> = { running: ["acc", msg("Running")], yes: ["warn", msg("Waiting for a yes")], waiting: ["acc", msg("Waiting")], done: ["good", msg("Done")], stopped: ["mute", msg("Stopped")], failed: ["bad", msg("Failed")] };
const ago = (itemText: string) => { const m = (Date.now() - new Date(itemText).getTime()) / 6e4; return m < 1 ? t("Just now") : m < 60 ? t("{value1} min ago", { value1: Math.round(m) }) : m < 1440 ? t("{value1} h ago", { value1: Math.round(m / 60) }) : t("{value1} d ago", { value1: Math.round(m / 1440) }); };
/** Where a run is now, in words: what it waits for and how long is left. */
function runNow(r: PlayRun, g?: Graph) {
  if (r.status === "stopped") return t("Stopped · {value1}", { value1: r.note ?? "" });
  const x = g?.nodes.find((y) => y.id === r.queue[0]);
  if (r.status === "yes") return t("Waiting for a yes · {value1}", { value1: x ? nodeLabel(x) : "approval" });
  if (r.status === "waiting" && x?.kind === "wait") { const left = Math.max(0, Math.ceil(((x.days ?? (x.until === "days" ? 2 : 7)) * 864e5 - (Date.now() - new Date(r.waitFrom ?? r.updated).getTime())) / 864e5)); return tn(left, "{value1} · {count} day left", "{value1} · {count} days left", { value1: nodeLabel(x) }); }
  return RUN_TONE[r.status][1];
}
/** The play's runs, then the older account play's runs carried over when it moved ("Before the move"). */
const allRuns = (p: Play & RunState): PlayRun[] => [...(p.runs ?? []), ...(p.past ?? [])];
type RunFilter = "all" | "open" | "yes" | "ended" | "before";
const inFilter = (r: PlayRun, k: RunFilter) => k === "all" || (k === "before" ? !!r.before : k === "open" ? ["running", "waiting", "yes"].includes(r.status) : k === "yes" ? r.status === "yes" : ["done", "stopped", "failed"].includes(r.status));
/** Runs: one row per account run, the version it's on, the path, where it is now. */
function Runs({ p }: { p: Play & RunState }) {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter();
  const runs = allRuns(p); const [f, setF] = useState<RunFilter>("all");
  const shown = runs.filter((r) => inFilter(r, f));
  if (!runs.length) return <Empty icon="play" title={t("No runs yet")} text={p.on ? t("A run starts when an account enters {value1}.", { value1: tx(STAGE_LABEL[p.stage]) }) : t("Publish or turn the play on; each account it brings in gets its own run.")} />;
  const sel = sp.get("run") ?? shown[0]?.id;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="chips">{([["all", t("All")], ["open", t("Open")], ["yes", t("Waiting for a yes")], ["ended", t("Ended")], ...(p.past?.length ? [["before", t("Before the move")]] : [])] as [RunFilter, string][]).map(([k, l]) => <button key={k} className={f === k ? "on" : ""} onClick={() => setF(k)} title={k === "before" ? t("Runs of the older account play, copied over when it moved onto the canvas") : undefined}>{tx(l)} <span className="dim">{runs.filter((r) => inFilter(r, k)).length}</span></button>)}</div>
      <div className="tcard"><table className="dt ah">
        <thead><tr><th>{t("Account")}</th><th style={{ width: 60 }}>{t("Version")}</th><th>{t("Path")}</th><th>{t("Now")}</th><th style={{ width: 110 }}>{t("Started")}</th></tr></thead>
        <tbody>{shown.map((r) => { const a = accById(s, r.accountId); const [tone] = RUN_TONE[r.status]; return (
          <tr key={r.id} onClick={() => router.replace(`/abm/plays/${p.id}?tab=runs&run=${r.id}`, { scroll: false })} style={{ cursor: "pointer", ...(sel === r.id ? { background: "var(--acc-bg)" } : {}) }}>
            <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{a && <Logo a={a} />}<button type="button" className="cursor-pointer text-start" aria-current={sel === r.id || undefined} onClick={(e) => { e.stopPropagation(); router.replace(`/abm/plays/${p.id}?tab=runs&run=${r.id}`, { scroll: false }); }}><b>{a?.name ?? r.accountName ?? t("Removed")}</b></button></span></td>
            <td className="tiny dim">{t("v{version}", { version: r.version })}</td>
            <td className="wrap tiny dim">{r.path.join(" → ") || (r.before ? "—" : t("Starting"))}</td>
            <td title={r.before ? r.note : undefined}><Status tone={tone}>{r.before ? RUN_TONE[r.status][1] : runNow(r, graphOf(p, r))}</Status></td>
            <td className="tiny dim" title={fmtDay(r.started)}>{r.before ? <>{fmtDay(r.started)} <span className="tag mute">{t("Before the move")}</span></> : <>{ago(r.started)}{r.by === "publish" ? t(" · at publish") : r.by === "hand" ? t(" · by hand") : ""}</>}</td>
          </tr>); })}</tbody>
      </table></div>
    </div>
  );
}
/** One run, step by step: what each block did, credits and why a branch went its way. */
function RunSide({ p }: { p: Play & RunState }) {
  const s = useAbmFlow(); const sp = useSearchParams();
  const runs = allRuns(p); const r = runs.find((x) => x.id === sp.get("run")) ?? runs[0];
  const a = r ? accById(s, r.accountId) : undefined;
  const credits = r?.steps.reduce((itemText, x) => itemText + (x.credits ?? 0), 0) ?? 0;
  const key = r?.status === "yes" && !r.before ? p.steps.find((x) => p.cells[r.accountId]?.[x.key]?.state === "wait")?.key : undefined;
  const ml = r && key ? mailFor(s, p.id, r.accountId, key) : undefined;
  const aks = r && key ? asksFor(s, p.id, r.accountId, key) : []; const ak = aks[0];
  return (
    <aside className="pl-side">
      <header>{r ? t("{value1} · v{version}{value3}", { value1: a?.name ?? r.accountName ?? "A run", version: r.version, value3: r.before ? " · before the move" : "" }) : t("A run")}</header>
      <div className="col" style={{ padding: 16, gap: 10, overflow: "auto", flex: 1 }}>
        {!r ? <div className="small dim">{t("Runs show here once the play brings accounts in.")}</div> : <>
          <div className="row" style={{ gap: 8 }}><Status tone={RUN_TONE[r.status][0]}>{r.before ? (r.note ?? t("Before the move")) : runNow(r, graphOf(p, r))}</Status><span className="tiny dim">{credits ? t("{value1} so far", { value1: cents(credits) }) : t("$0 so far")}</span></div>
          {ml && <div className="card" style={{ padding: 14 }}><MailApproval key={ml.id} m={ml} /></div>}
          {aks.map((k) => <div key={k.id} className="card" style={{ padding: 14 }}><AskApproval k={k} /></div>)}
          <ol className="pl-steps">{r.steps.map((x, i) => <li key={i}><b className="small">{tx(x.label)}</b><span className="small">{tx(x.out)}</span>{x.why && <span className="tiny dim">{tx(x.why)}</span>}<span className="tiny dim">{fmtDay(x.at)}{x.credits ? ` · ${cents(x.credits)}` : ""}</span></li>)}</ol>
        </>}
      </div>
      {r && a && key && !ml && !ak && <div className="row" style={{ gap: 8, padding: "12px 16px", borderTop: "1px solid var(--n200)", justifyContent: "flex-end" }}><Link className="btn ghost small" href={`/abm/accounts/${a.id}?tab=research`}>{t("See research")}</Link><button className="btn primary small" onClick={() => flow.approveCell(p.id, a.id, key)}>{t("Approve")} {p.steps.find((x) => x.key === key)?.name.toLowerCase()}</button></div>}
    </aside>
  );
}

/** Records: the accounts in the play × its steps, as a table; click a cell to see what it did. */
function Records({ p }: { p: Play }) {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter();
  const accs = p.graph ? inPlay(s, p, p.graph) : s.accounts.filter((a) => a.stage === p.stage);
  const sel = cellOf(p, sp, accs);
  const moved = s.accounts.filter((x) => movedThisWeek(x) && movedFrom(x) === p.stage);
  if (!p.steps.length) return <Empty icon="zap" title={t("No steps yet")} text={t("Build it on the Steps tab, then publish.")} action={<button className="btn" onClick={() => router.replace(`/abm/plays/${p.id}?tab=steps`)}>{t("Open Steps")}</button>} />;
  if (!accs.length) return <Empty icon="play" title={t("No accounts in {value1} right now", { value1: tx(STAGE_LABEL[p.stage]) })} text={t("Accounts join this play when they enter the stage.")} />;
  const TONE = { ok: "good", wait: "warn", run: "acc", off: "mute" } as const;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="tcard"><table className="dt ah">
        <thead><tr><th>{t("Account")} <span className="sub">{t("· days in {value}", { value: tx(STAGE_LABEL[p.stage]) })}</span></th>{p.steps.map((x) => <th key={x.key} title={x.sub}>{x.name}</th>)}</tr></thead>
        <tbody>{accs.map((a) => (
          <tr key={a.id}>
            <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} /><Link className="lnk" href={`/abm/accounts/${a.id}`}>{a.name}</Link><span className={isStuck(a) ? "tiny warnt" : "tiny dim"}>{t("{value} d{value2}", { value: daysInStage(a), value2: isStuck(a) ? t(" · stuck") : "" })}</span></span></td>
            {p.steps.map((x) => { const c = p.cells[a.id]?.[x.key] ?? (x.key === "research" ? { state: "ok" as const, v: unseen(a) ? t("{value1} new", { value1: unseen(a) }) : t("Up to date") } : { state: "run" as const, v: t("Queued") }); const on = sel?.a === a.id && sel.k === x.key;
              return <td key={x.key} style={on ? { background: "var(--acc-bg)" } : undefined} title={tx(c.s ?? "")}><button type="button" className="block w-full cursor-pointer text-start" aria-pressed={on} aria-label={`${a.name} · ${x.name}: ${c.v}`} onClick={() => router.replace(`/abm/plays/${p.id}?account=${a.id}&step=${x.key}`, { scroll: false })}><Status tone={TONE[c.state]}>{tx(c.v)}</Status>{c.s && <div className="tiny dim">{tx(c.s)}</div>}</button></td>; })}
          </tr>))}</tbody>
      </table></div>
      {moved.length > 0 && <div className="small dim">{t("Moved on this week:")} {moved.map((x) => `${x.name} → ${STAGE_LABEL[x.stage]}`).join(" · ")}</div>}
    </div>
  );
}
function cellOf(p: Play, sp: URLSearchParams, accs: { id: string }[]) {
  const firstWait = Object.entries(p.cells).flatMap(([acc, r]) => Object.entries(r).filter(([, c]) => c.state === "wait").map(([k]) => [acc, k] as const))[0];
  const a = sp.get("account") ?? firstWait?.[0] ?? accs[0]?.id; const k = sp.get("step") ?? firstWait?.[1] ?? p.steps[0]?.key;
  return a && k ? { a, k } : undefined;
}
/** The side panel on Records: what the selected cell did, the draft to approve, and Approve. */
function RecordSide({ p }: { p: Play }) {
  const s = useAbmFlow(); const sp = useSearchParams();
  const accs = p.graph ? inPlay(s, p, p.graph) : s.accounts.filter((a) => a.stage === p.stage);
  const sel = cellOf(p, sp, accs); const a = sel ? accById(s, sel.a) : undefined; const st = p.steps.find((x) => x.key === sel?.k);
  const cell = a && st ? p.cells[a.id]?.[st.key] : undefined;
  const ml = a && st ? mailFor(s, p.id, a.id, st.key) : undefined;
  const aks = a && st ? asksFor(s, p.id, a.id, st.key) : []; const ak = aks[0];
  return (
    <aside className="pl-side">
      <header>{a && st ? `${st.name} · ${a.name}` : t("A cell")}</header>
      <div className="col" style={{ padding: 16, gap: 12, overflow: "auto", flex: 1 }}>
        {ml ? <MailApproval key={ml.id} m={ml} /> : ak ? <div className="col" style={{ gap: 12 }}>{aks.map((k) => <AskApproval key={k.id} k={k} />)}</div>
          : !a || !st ? <div className="small dim">{t("Pick an account’s step to see what it did.")}</div>
          : p.page && p.page.accountId === a.id && st.key === "page" ? (<>
            <div className="small dim">{t("Written by your Claude from the research · {url}", { url: p.page.url })}</div>
            <div className="card" style={{ padding: 16 }}><b>{p.page.title}</b><p className="small" style={{ margin: "8px 0" }}>{p.page.body}</p><span className="tiny dim">{t("Proof · Brightline case study · Book a 20-minute walk-through")}</span></div>
            <div className="small"><b>{t("Uses from research")}</b>{p.page.uses.map((u) => <div key={u} className="dim">· {u}</div>)}</div></>)
          : cell?.state === "wait" ? (<>
            <div className="small dim">{t("Written by your Claude from {name}’s research", { name: a.name })}</div>
            <div className="card" style={{ padding: 16 }}><b>{t("Business case for")} {a.people.find((x) => x.role === "Economic buyer")?.name ?? t("the buyer")}</b>{a.research.help.map((h) => <p key={h.who} className="small" style={{ margin: "8px 0 0" }}><b>{h.who}:</b> {h.goal}. {h.fit}. <span className="dim">{h.proof}</span></p>)}</div>
            <div className="small"><b>{t("Uses from research")}</b>{a.findings.slice(0, 3).map((f) => <div key={f.id} className="dim">· {f.title}</div>)}</div></>)
          : <div className="small">{cell ? <><Status tone={cell.state === "ok" ? "good" : cell.state === "run" ? "acc" : "mute"}>{tx(cell.v)}</Status>{cell.s && <div className="dim" style={{ marginTop: 4 }}>{tx(cell.s)} · {fmtDay(new Date().toISOString())}</div>}</> : t("Runs when the step before it is done.")}
              <div className="dim" style={{ marginTop: 10 }}>{TPL[st.key]?.kind === "ai" ? t("Written by your Claude; you approve anything that goes out.") : TPL[st.key]?.kind === "data" ? t("Found and checked for you.") : t("Sent to the channel once the steps before it are done.")}</div></div>}
      </div>
      {a && st && cell?.state === "wait" && !ml && !ak && <div className="row" style={{ gap: 8, padding: "12px 16px", borderTop: "1px solid var(--n200)", justifyContent: "flex-end" }}><Link className="btn ghost small" href={`/abm/accounts/${a.id}?tab=research`}>{t("See research")}</Link><button className="btn primary small" onClick={() => flow.approveCell(p.id, a.id, st.key)}>{t("Approve {value}", { value: st.name.toLowerCase() })}</button></div>}
    </aside>
  );
}

// The play's ads step needs its stage's campaign running (started from the play, not a trip to Campaigns).
export function adsWaiting(s: ReturnType<typeof useAbmFlow>, p: Play) {
  if (!p.on || !p.steps.some((x) => x.key === "ads")) return null;
  if (s.campaigns.some((c) => c.stage === p.stage && !c.accountId && c.status === "live")) return null;
  return { camp: s.campaigns.find((c) => c.stage === p.stage && !c.accountId) };
}
function AdsWait({ p }: { p: Play }) {
  const s = useAbmFlow(); const w = adsWaiting(s, p); if (!w) return null;
  const c = w.camp; const cr = c && s.creatives.find((x) => x.id === c.creativeId);
  const act = !s.setup.connected.linkedin ? (isLive() ? <a className="btn small primary" href="/api/abm/linkedin/start">{t("Connect LinkedIn Ads")}</a> : <button className="btn small primary" onClick={() => flow.connect("linkedin")}>{t("Connect LinkedIn Ads")}</button>)
    : !c ? <Link className="btn small primary" href="/abm/ads?new=1">{t("Create the {value} campaign", { value: tx(STAGE_LABEL[p.stage]) })}</Link>
    : c.status === "off" || !cr ? <Link className="btn small primary" href={`/abm/ads/${c.id}`}>{t("Set up the campaign")}</Link>
    : cr.status === "waiting" || c.status === "waiting" ? <Link className="btn small primary" href={`/abm/ads/${c.id}`}>{t("Approve its ad")}</Link>
    : <button className="btn small primary" onClick={() => flow.setCampaign(c.id, "live")}>{t("Start “{name}” · ${daily} a day", { name: c.name, daily: c.daily })}</button>;
  return <div className="pl-bar selbar" role="status"><Status tone="warn">{t("Ads step waits")}</Status><span className="small">{c ? t("“{name}” isn’t running, so these accounts see no ads", { name: c.name }) : t("No {value1} campaign yet", { value1: tx(STAGE_LABEL[p.stage]) })}</span><span className="grow" />{act}</div>;
}
