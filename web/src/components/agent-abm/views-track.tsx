"use client";
import { t, msg, tx } from "@/lib/i18n";

// Track side of ABM (F9, F10, F14) and the frame pieces: Monday review, Results (panel rows; Large = the dashboard with
// 4 tiles, Q5), Scoring & stages (Large, email weights, preview, versions, undo), Website visits, Work (ABM), Flows
// (ABM), the ABM profile, notifications.
import { RiArrowRightSLine, RiBriefcase4Line, RiFileCopyLine, RiFundsLine, RiPulseLine, RiWallet3Line } from "@remixicon/react";
import { useState } from "react";
import { AgentAvatar, ChartCard, RunningDot, StatCard, useFrame, scheduleFrom, ScheduleEditor } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Card, Done, Empty, Group, Line, Row, Skeleton, Toggle, Warn } from "@/components/agent-frame/ui";
import { Act, CopyButton, Primary, AccountName, Chips, PanelTitle } from "./ui";
import { ABM_FLOWS, money, type WorkGroup } from "./model";
import { useAccounts, useConnections, usePlays, useResults, useScoring, useSpend, useWork } from "./use-abm";
import { walletOn } from "@/lib/mode";

/* ================================================================ Monday review */

export function MondayView({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Monday review")} /><Empty agent="abm" title={t("Your first Monday review comes Dec 14")} line="After a full week of signals." /></div>;
  const tasks = variant?.startsWith("tasks");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Monday review · Dec 7")} sub={t("Week 14 · Sep 1 – Dec 6")} right={<Primary label={t("Open the dashboard")} variant="ghost" onClick={() => openArtifact("results", { expand: true })} />} />
      {!tasks && <>
        <Group title={t("What moved")}>
          <Row label={t("Forward 2")} sub={t("Brightwell → Sales ready · Ardent → Interested")} />
          <Row label={t("Back 1")} sub={t("Orchard Lane → Interested (under 70 for 21 days)")} />
          <Row label={t("Stuck 3")} sub={t("Kestrel, Granite State, Copper Hill (Target 30+ days)")} />
          <Row label={t("Opportunity opened")} sub={t("Cedar Ridge · $72,000 (HubSpot)")} />
        </Group>
        <Group title={t("Spend this week vs plan")}>
          <Row label={walletOn() ? t("Wallet (research, people, signals)") : t("Research, people, signals")} value="$4.80 of $5" />
          <Row label={t("LinkedIn ads")} value="$318 of $350" />
          <Row label={t("Gifts (Goody)")} sub={t("One $45 book over the week's share; the month stays in budget")} value={<span className="flex flex-col items-end"><span>{t("$90 of $82")}</span><span className="text-body-2-regular text-text-secondary">{t("$8 over")}</span></span>} />
        </Group>
        <Group title={t("How ABM is doing")}>
          <Row label={t("Drafts approved without edits")} value="7 of 9" />
          <Row label={t("Signals marked useful")} value="80%" />
          <Row label={t("Cost per Sales-ready account")} value="$96" />
        </Group>
      </>}
      <Group title={t("Tasks for Tuesday's sales meeting")}>
        {[["Marcus: call Elena at Brightwell", "Sales ready · brief sent"], ["Priya: gift for Sam at Ardent", "Interested"], ["Priya: re-engage Tom at Orchard Lane", "Going cold"], ["Jordan: decide on Bayview after Q2", "Paused"]].map(([textValue, s]) => <Row key={textValue} label={textValue} sub={s} />)}
        <Row label={<span className="text-accent-600">{t("+ Add a task")}</span>} />
      </Group>
      {variant === "tasks-sent" ? <p className="px-1 text-body-2-regular text-text-tertiary">{t("Notes sent to Marcus and Priya · Priya read them")}</p> : tasks ? <div><Act label={t("Send notes to Marcus and Priya")} done={t("Notes sent to Marcus and Priya")} /></div> : null}
    </div>
  );
}

/* ================================================================ Results (panel) and the dashboard (Large) */

export function ResultsView({ variant }: { variant?: string }) {
  const { state, openArtifact } = useFrame();
  const { summary: acc } = useAccounts();
  if (state.expanded) return <Dashboard variant={variant} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("ABM results")} sub={t("Sep 1 – Dec 6 · week 14 · 24 target accounts")} right={<Primary label={t("Open the dashboard")} variant="secondary" onClick={() => openArtifact("results", { expand: true })} />} />
      <Group>
        <Row label={t("Pipeline from target accounts")} sub={t("54% of all pipeline · HubSpot")} value="$512,000" />
        <Row label={t("Opportunities")} sub={t("3 won")} value="8 of 12 goal" />
        <Row label={t("Engagement")} sub={t("Since the program started · others +5%")} value="+47%" />
        <Row label={t("Spend")} sub={t("$480 per opportunity")} value="$3,840 of $6,000" />
      </Group>
      <Group title={t("Where accounts are now")}>
        {acc?.byStage.map(({ stage: s, count: n }) => <Row key={s} label={s} value={n} />)}
        <Row label={t("Moved forward · back · stuck 30+ days")} value="19 · 2 · 3" />
      </Group>
    </div>
  );
}

function Dashboard({ variant }: { variant?: string }) {
  const [share, setShare] = useState(variant === "share");
  const { openArtifact } = useFrame();
  const { summary: acc } = useAccounts();
  const { rows: ENGAGEMENT } = useResults();
  const { rows: WHAT_WORKED } = usePlays();
  const { rows: SPEND_ROWS } = useSpend();
  if (variant === "loading") return <Skeleton rows={6} />;
  const nohub = variant === "nohubspot";
  const huge = variant === "huge";
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-2 @2xl:flex-row @2xl:flex-wrap @2xl:items-center">
        <div className="flex min-w-0 flex-1 flex-col"><p className="text-body-2-regular text-text-tertiary">{t("Sep 1 – Dec 6 · week 14 · {value} target accounts", { value: huge ? "400" : "24" })}</p></div>
        <Chips label={t("Filters")} items={[msg("Since Sep 1"), msg("All tiers"), msg("All ICPs")]} value="Since Sep 1" onChange={() => {}} />
        <span><Primary label={t("Share")} variant="secondary" onClick={() => setShare(!share)} /></span>
      </div>
      {variant === "stale" && <Warn>{t("Deals last synced 3 days ago (HubSpot: token expired). Reconnect HubSpot.")}</Warn>}
      {share && (
        <Card title={t("Share a read-only link")} footer={<><CopyButton label={t("Copy link")} variant="primary" text="https://app.example.com/r/fw-abm-q4-8d2k" /><Primary label={t("Stop sharing")} variant="ghost" onClick={() => setShare(false)} /></>}>
          <div className="flex flex-col gap-2"><Line>{t("Anyone with the link sees this dashboard; nothing can be changed.")}</Line><label className="flex items-center gap-2 text-body-regular text-text-primary"><Toggle label={t("Show account names")} on />{t("Show account names")}</label><p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary"><RiFileCopyLine className="size-4" aria-hidden />{t("app.example.com/r/fw-abm-q4-8d2k")}</p></div>
        </Card>
      )}
      <div className="grid grid-cols-1 gap-3 @xl:grid-cols-2 @4xl:grid-cols-4">
        <StatCard icon={RiFundsLine} label={t("Pipeline from target accounts")} value={nohub ? "—" : "$512,000"} caption={nohub ? t("Needs HubSpot, or deals marked by hand") : t("54% of all pipeline")} />
        <StatCard icon={RiBriefcase4Line} label={t("Opportunities")} value={nohub ? "—" : "8 of 12"} caption={nohub ? t("Connect HubSpot") : t("3 won")} />
        <StatCard icon={RiPulseLine} label={t("Engagement")} value="+47%" caption={t("vs +5% for everyone else")} />
        <StatCard icon={RiWallet3Line} label={t("Spend")} value="$3,840" caption={t("of $6,000 · $480 per opportunity")} />
      </div>
      <section className="flex flex-col gap-2">
        <div className="flex flex-col gap-0.5 px-1 @2xl:flex-row @2xl:items-baseline @2xl:gap-2"><p className="min-w-0 flex-1 text-body-medium text-text-secondary">{t("Where accounts are now")}</p><p className="text-body-2-regular text-text-tertiary">{t("moved forward 19 · back 2 · stuck 30+ days 3")}</p></div>
        <p className="flex flex-wrap items-baseline gap-x-2 gap-y-1 rounded-2xl bg-background-secondary-default px-4 py-3 text-body-regular text-text-primary">
          {(acc?.byStage ?? []).map(({ stage: st, count: n }, k) => (
            <span key={st} className="inline-flex items-baseline gap-2">
              {k > 0 && <span className="text-text-tertiary" aria-hidden>·</span>}
              <button type="button" className="cursor-pointer tabular-nums hover:text-accent-600 hover:underline">{st} {huge ? Math.round(n * 16.7) : n}</button>
            </span>
          ))}
        </p>
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Bayview is paused (shown in Interested) · each number opens the accounts behind it")}</p>
      </section>
      <section className="flex flex-col gap-2">
        <p className="px-1 text-body-medium text-text-secondary">{t("Target accounts vs everyone else")}</p>
        <div className="overflow-x-auto rounded-2xl bg-background-secondary-default px-4 py-1">
          <table className="w-full min-w-[560px] text-body-regular">
            <thead><tr className="text-body-2-regular text-text-tertiary"><th className="py-2 text-start font-normal"> </th><th className="py-2 text-end font-normal">{t("Target accounts")}</th><th className="py-2 text-end font-normal">{t("Everyone else")}</th><th className="py-2 text-end font-normal">{t("Difference")}</th></tr></thead>
            <tbody className="tabular-nums">
              {[["Opportunities", "8", "11", "3x the rate"], ["Pipeline", "$512,000", "$436,000", "+$76,000"], ["Win rate", "38%", "24%", "+14 pts"], ["Deal size", "$71,000", "$39,000", "+82%"], ["Days to close", "41", "58", "17 faster"]].map(([k, a, b, d]) => (
                <tr key={k} className="border-t border-separator-border"><td className="py-2.5 text-text-secondary">{k}</td><td className="text-end text-text-primary">{nohub && k !== "Days to close" ? "—" : a}</td><td className="text-end text-text-primary">{nohub && k !== "Days to close" ? "—" : b}</td><td className="text-end text-text-secondary">{nohub ? "" : d}</td></tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
      <ChartCard title={t("Engagement by week")} value="+47%" caption={t("Target accounts vs others · 13 weeks")} data={ENGAGEMENT} series={[{ key: "target", label: t("Target accounts"), color: "blue" }, { key: "others", label: t("Everyone else"), color: "grey" }]} className="h-[280px]" />
      <section className="flex flex-col gap-2">
        <p className="px-1 text-body-medium text-text-secondary">{t("What worked")}</p>
        <div className="overflow-x-auto rounded-2xl bg-background-secondary-default px-4 py-1">
          <table className="w-full min-w-[640px] text-body-regular">
            <thead><tr className="text-body-2-regular text-text-tertiary"><th className="py-2 text-start font-normal">{t("Play")}</th><th className="py-2 text-start font-normal">{t("Channel")}</th><th className="py-2 text-end font-normal">{t("Accounts reached")}</th><th className="py-2 text-end font-normal">{t("Moved a stage")}</th><th className="py-2 text-end font-normal">{t("Spend")}</th><th className="py-2 text-end font-normal">{t("Cost per move")}</th></tr></thead>
            <tbody className="tabular-nums">{WHAT_WORKED.slice(0, huge ? 6 : 6).map((w) => <tr key={w.id} className="border-t border-separator-border"><td className="py-2.5 text-text-primary">{w.play}</td><td className="text-text-secondary">{w.channel}</td><td className="text-end">{w.reached}</td><td className="text-end">{w.moved}</td><td className="text-end">{money(w.spend)}</td><td className="text-end">{w.per ? money(w.per) : "—"}</td></tr>)}</tbody>
          </table>
        </div>
      </section>
      <section className="flex flex-col gap-2">
        <div className="flex items-center px-1"><p className="min-w-0 flex-1 text-body-medium text-text-secondary">{t("Spend")}</p><Primary label={t("Move budget")} variant="ghost" onClick={() => openArtifact("goal")} /></div>
        <div className="overflow-x-auto rounded-2xl bg-background-secondary-default px-4 py-1">
          <table className="w-full min-w-[520px] text-body-regular">
            <thead><tr className="text-body-2-regular text-text-tertiary"><th className="py-2 text-start font-normal">{t("Channel and tier")}</th><th className="py-2 text-end font-normal">{t("Committed")}</th><th className="py-2 text-end font-normal">{t("Spent")}</th><th className="py-2 text-end font-normal">{t("Left")}</th></tr></thead>
            <tbody className="tabular-nums">{SPEND_ROWS.map((s) => <tr key={s.id} className="border-t border-separator-border"><td className="py-2.5 text-text-primary">{s.what}</td><td className="text-end">{money(s.committed)}</td><td className="text-end">{money(s.spent)}</td><td className="text-end">{money(s.left)}</td></tr>)}</tbody>
          </table>
        </div>
        {huge && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Tables show the top 10 ·")} <button type="button" className="text-accent-600 hover:underline">{t("All 400 accounts")}</button></p>}
      </section>
    </div>
  );
}

/* ================================================================ Scoring & stages (Large) */

export function ScoringView({ variant }: { variant?: string }) {
  const changed = variant === "changed";
  const ro = variant === "readonly";
  const [pts, setPts] = useState<Record<string, number>>(changed || variant === "restored" ? { p1: 15 } : variant === "many" ? { p7: 25 } : {});
  const [applied, setApplied] = useState<string | null>(null);
  const [rolled, setRolled] = useState<string | null>(null);
  const { rows: POINTS, summary: sc } = useScoring();
  const { rows: ACCOUNTS } = useAccounts();
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Scoring & stages")} /><Skeleton rows={6} /></div>;
  const dirty = Object.keys(pts).length > 0 && !applied;
  const many = variant === "many";
  const fail = variant === "fail";
  const huge = variant === "huge";
  const notConnected = (id: string) => variant === "connect" && (id === "p9" || id === "e1" || id === "e2");
  const table = (email: boolean) => (
    <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
      {POINTS.filter((p) => !!p.email === email).map((p) => (
        <div key={p.id} className={cx("flex min-h-[56px] flex-wrap items-center gap-x-3 gap-y-1 border-b border-separator-border py-2 pe-3 last:border-b-0", (pts[p.id] !== undefined || (variant === "email" && email)) && "bg-accent-500/[0.04]")}>
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="text-body-regular text-text-primary">{p.signal}</span>
            <span className={cx("text-body-2-regular", notConnected(p.id) ? "text-text-secondary" : "text-text-tertiary")}>{notConnected(p.id) ? t("Not connected · Connect HubSpot · counts 0 in the preview") : t("from {from} · counts at {value} level", { from: p.from, value: p.at.toLowerCase() })}</span>
          </span>
          <input aria-label={t("{signal} points", { signal: p.signal })} inputMode="numeric" disabled={ro} value={pts[p.id] ?? p.points} onChange={(e) => setPts({ ...pts, [p.id]: Number(e.target.value.replace(/\D/g, "")) || 0 })}
            className={cx("h-11 w-16 rounded-xl bg-background-primary-default text-center text-body-medium tabular-nums text-text-primary ring-1 ring-inset outline-none focus:ring-2 focus:ring-border-focus-ring disabled:opacity-60 lg:h-9", pts[p.id] !== undefined ? "ring-accent-500" : "ring-border-button-default")} />
          {pts[p.id] !== undefined && <span className="w-20 text-body-2-regular text-text-tertiary tabular-nums">{t("was {points}", { points: p.points })}</span>}
        </div>
      ))}
    </div>
  );
  return (
    <div className="flex flex-col gap-5">
      <PanelTitle title={t("Scoring & stages")} sub={ro ? t("Read-only · Only Admin or Marketing can change scoring.") : variant === "defaults" ? t("Defaults: change any number.") : t("v{value} · changed by Sarah · no sales sign-off needed", { value: applied ? 4 : 3 })} right={!ro && (applied ? <Done onUndo={() => setApplied(null)}>{t("Applied {applied}", { applied: applied })}</Done> : <span className="flex flex-col gap-2 sm:flex-row"><Primary label={t("Discard")} variant="ghost" onClick={() => setPts({})} /><Primary label={dirty ? (many ? "Apply · 14 accounts move" : "Apply · 2 accounts move") : t("Apply")} disabled={!dirty || fail} title={fail ? t("Preview first") : !dirty ? t("Change a number first") : undefined} onClick={() => { setApplied("v4"); setRolled(null); }} /></span>)} />
      {variant === "restored" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Kept your unapplied change from earlier (pricing visit 10 → 15).")}</p>}
      <div className="grid gap-5 @4xl:grid-cols-[minmax(0,1fr)_340px]">
        <div className="flex min-w-0 flex-col gap-5">
          <section className="flex flex-col gap-2"><p className="px-1 text-body-medium text-text-secondary">{t("Points")}</p>{table(false)}</section>
          <section className="flex flex-col gap-2">
            <p className="px-1 text-body-medium text-text-secondary">{t("Email")} <span className="text-text-tertiary">{t("· counts in the score, machine opens left out")}</span></p>
            {table(true)}
            <p className="px-1 text-body-2-regular text-text-tertiary">{t("Not counted: opens within 60 seconds of delivery (security scanners), Apple Mail Privacy opens, opens the tool flags as machine, and every link clicked within 5 seconds. Opens: once per person per email, at most 6 points per account a week. Opens alone can lift an account to Aware, never further. Out-of-office replies are 0; “not interested” is 0 and stops emails to that person.")}</p>
          </section>
          <section className="flex flex-col gap-2">
            <p className="px-1 text-body-medium text-text-secondary">{t("Decay")}</p>
            <Group><Row label={t("Full points for")} value="7 days" /><Row label={t("Half points at")} value="30 days" /><Row label={t("Zero at")} value="90 days" /><Row label={t("Back a stage")} sub={t("If under 15 points for 21 days")} /></Group>
          </section>
          <section className="flex flex-col gap-2">
            <p className="px-1 text-body-medium text-text-secondary">{t("Stages")}</p>
            <Group>{sc?.rules.map(({ stage: s, rule: r }) => <Row key={s} label={s} sub={r} />)}</Group>
          </section>
        </div>
        <aside className="flex flex-col gap-4 @4xl:sticky @4xl:top-0 @4xl:self-start">
          <Group title={t("Preview")}>
            {fail ? <div className="py-3 pe-3"><Warn>{t("Couldn't preview (couldn't read last 90 days of signals). Try again")}</Warn></div>
              : variant === "checking" ? <Row label={<span className="flex items-center gap-2"><RunningDot />{t("Checking 21 accounts…")}</span>} />
              : many ? <><Row label={t("If you apply: 14 move up, 0 back")} /><div className="py-2 pe-3"><Warn>{t("This moves 14 accounts and starts 6 hand-offs. Apply · Apply without starting hand-offs")}</Warn></div></>
              : dirty || changed ? <><Row label={t("If you apply: 2 move up, 0 back")} /><Row label={<AccountName id="ardent" size="xs" sub={t("Aware → Interested")} />} /><Row label={<AccountName id="meridian" size="xs" sub={t("Aware → Interested")} />} /></>
              : huge ? <><Row label={t("If you apply: 42 move up, 3 back")} sub={t("Top 10 shown")} />{ACCOUNTS.slice(0, 4).map((a) => <Row key={a.id} label={<AccountName id={a.id} size="xs" sub={t("Aware → Interested")} />} />)}<Row label={t("and 32 more")} /></>
              : <Row label={t("Change a number to see who would move")} />}
          </Group>
          <Group title={t("What would have happened last quarter")}><Row label={t("Sales-ready accounts")} value={dirty || changed ? "9 (was 8)" : "8"} /><Row label={t("Of those, opened a deal")} value={dirty || changed ? "6 of 9" : "6 of 8"} /></Group>
          <Group title={t("Versions")}>{(sc?.versions ?? []).filter(({ v }) => v !== "v4" || applied).map(({ v, what: w, by: b }) => { const now = rolled ?? (applied ? "v4" : "v3"); return <Row key={v} label={t("{v} · {w}{value}", { v: v, w: w, value: v === now ? " · now" : "" })} sub={b}>{v !== now && !ro && <Primary label={t("Roll back to {v}", { v: v })} variant="ghost" onClick={() => { setRolled(v); setPts({}); }} />}</Row>; })}</Group>
          {variant === "undo-sent" && <Warn>{t("Undo puts v3 back. 2 briefs already went to Marcus; they stay sent.")}</Warn>}
        </aside>
      </div>
    </div>
  );
}

/* ================================================================ Website visits */

const SNIPPET = `<script async src="https://try.fernway.io/v.js"\n  data-site="fw_7k2m"></script>`;

export function VisitsView({ variant }: { variant?: string }) {
  const [copied, setCopied] = useState(false);
  const { openArtifact } = useFrame();
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Website visits")} /><Skeleton rows={4} /></div>;
  if (variant === "empty" || variant === "off") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Website visits")} sub={variant === "off" ? t("Off") : t("Not counted yet")} />
      <Card title={t("Website visits aren't counted")} footer={<Primary label={t("Count website visits")} variant="secondary" onClick={() => openArtifact("visits:install")} />}><Line>{variant === "off" ? t("No visitor tool connected. Account pages say so; the score uses ads, emails, forms and meetings.") : t("Pick your own tool (best), or switch on a company visitor tag with a cap.")}</Line></Card>
    </div>
  );
  if (variant === "install") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Install the company visitor tag")} sub={t("All pages of fernway.io · served from try.fernway.io")} right={<span className="flex flex-wrap gap-1"><Act label={t("Check it's installed")} done={t("Found the tag on fernway.io")} /><Primary label={t("Send to a teammate")} variant="secondary" href={`mailto:?subject=${encodeURIComponent("Please add this tag to fernway.io")}&body=${encodeURIComponent(`Add this to every page, just before </head>:\n\n${SNIPPET}`)}`} /></span>} />
      <Group title={t("Copy the snippet")}>
        <div className="flex flex-col gap-2 py-3 pe-3">
          <pre className="overflow-x-auto rounded-xl bg-[#111827] p-3 text-[12px] leading-5 text-[#e5e7eb]">{SNIPPET}</pre>
          {copied ? <Done>{t("Copied")}</Done> : <Primary label={t("Copy")} variant="secondary" onClick={() => { void navigator.clipboard?.writeText(SNIPPET); setCopied(true); }} />}
        </div>
      </Group>
      <Group title={t("Or")}><Row label={t("Google Tag Manager")} sub={t("New tag › Custom HTML › paste › All pages › Publish")} /><Row label={t("WordPress")} sub={t("Plugins › Add new › “Header scripts” › paste")} /></Group>
    </div>
  );
  const cap = variant === "cap";
  const huge = variant === "huge";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Website visits")} sub={t("Companies only · a person is named only when your own tool knows them")} right={cap ? <Act label={t("Raise the cap to $75")} price={t("+$25 this month")} done={t("Cap raised to $75 · identifying again")} /> : undefined} />
      <Group title={t("Source")}>
        <Row label={t("HubSpot tracking")} sub={t("Companies and the contacts HubSpot knows")} value={<span className="text-body-2-regular text-text-secondary">{t("On")}</span>} />
        <Row label={t("Company visitor tag")} sub={cap ? t("Cap reached Dec 20 · identifying stops until Jan 1") : huge ? t("1,240 companies identified · $50.00 of $50") : t("142 companies identified this month · $35.50 of $50")} value={<span className={cx("text-body-2-regular", cap ? "text-text-secondary" : "text-text-secondary")}>{cap ? t("At cap") : t("On")}</span>} />
      </Group>
      {huge && <Chips label={t("Show")} items={[msg("Target accounts"), msg("All visitors")]} value="Target accounts" onChange={() => {}} />}
      <Group title={t("Target accounts that visited")}>
        {[["ardent", "Someone at Ardent · /pricing ×2", "Dec 4 · HubSpot tracking"], ["brightwell", "Elena Ortiz · /brightwell", "Dec 5 · page link, HubSpot knows her"], ["meridian", "Someone at Meridian · /pricing, /security", "Dec 4 · company visitor tag"], ["fairway", "Someone at First Fairway · /demo", "Dec 5 · company visitor tag"]].map(([id, textValue, s]) => <Row key={id} label={<AccountName id={id} sub={null} />} sub={t("{textValue} · {s}", { textValue: textValue, s: s })} />)}
      </Group>
      <Group title={t("Settings")}>
        <Row label={t("Match minimum")} sub={t("Under it: “Is this Brightwell? It's them · Not them”")} value="70%" />
        <Row label={t("Monthly cap")} sub={t("Charged once per company a month")} value={cap ? "$50 · reached" : "$50"} />
        <Row label={t("Pause the tag")}><Toggle label={t("Pause the tag")} on={false} /></Row>
        <Row label={t("Switch the tag off")} />
      </Group>
    </div>
  );
}

/* ================================================================ Work (ABM) */

const GROUPS: [WorkGroup, string][] = [["needs", msg("Needs you")], ["running", msg("Running")], ["waiting", msg("Waiting on someone")], ["scheduled", msg("Scheduled")], ["done", msg("Done this week")]];

export function AbmWorkView({ variant }: { variant?: string }) {
  const [shut, setShut] = useState<Set<WorkGroup>>(new Set(variant === "done" ? [] : ["done"]));
  const [doneIds, setDoneIds] = useState<Set<string>>(new Set());
  const [stopped, setStopped] = useState<Set<string>>(new Set());
  const { rows, summary: ws } = useWork(variant);
  const count = (g: WorkGroup) => ws?.[g] ?? 0;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Work")} sub={t("{value} need you · {value2} running", { value: count("needs"), value2: count("running") })} />
      <Chips label={t("Filter")} items={[msg("All accounts"), msg("All kinds"), msg("Owner: anyone")]} value="All accounts" onChange={() => {}} />
      {GROUPS.map(([g, label]) => {
        const list = rows.filter((w) => w.group === g);
        const open = !shut.has(g);
        return (
          <section key={g} className="flex flex-col gap-1.5">
            <button type="button" aria-expanded={open} onClick={() => { const s = new Set(shut); if (open) s.add(g); else s.delete(g); setShut(s); }} className="flex min-h-11 cursor-pointer items-center gap-1.5 px-1 text-start text-body-medium text-text-secondary lg:min-h-9">
              <RiArrowRightSLine className={cx("size-4 transition-transform", open && "rotate-90")} aria-hidden />{tx(label)}<span className="text-text-tertiary tabular-nums">{count(g)}</span>
            </button>
            {open && (list.length ? (
              <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
                {list.map((w) => g === "scheduled" ? (
                  // Scheduled jobs are the kit's ScheduleEditor (one way per task): when, how often, on/off, Run now.
                  <div key={w.id} className="py-1 pe-3"><ScheduleEditor name={w.title} price={w.sub.split(" · ")[1]?.includes("$") ? w.sub.split(" · ")[1] : undefined} value={scheduleFrom(w.sub.split(" · ")[0] ?? "")} /></div>
                ) : (
                  <div key={w.id} className="flex min-w-0 items-center gap-3 border-b border-separator-border py-3 pe-3 last:border-b-0">
                    <span className="flex min-w-0 flex-1 items-start gap-2.5">
                      <span className="pt-0.5"><AgentAvatar tint="blue" size="xs" state={g === "running" ? "thinking" : g === "waiting" ? "waiting" : g === "done" ? "done" : g === "needs" ? "needs" : "idle"} /></span>
                      <span className="flex min-w-0 flex-col"><span className="text-body-medium text-text-primary">{w.title}</span><span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary">{g === "running" && <RunningDot />}{w.sub}</span></span>
                    </span>
                    {doneIds.has(w.id) ? <Done onUndo={() => { const n = new Set(doneIds); n.delete(w.id); setDoneIds(n); }}>{t("Done")}</Done> : (
                      <span className="flex shrink-0 items-center gap-1">
                        {g === "needs" && w.primary && <Primary compact variant="secondary" label={w.primary} price={w.price} onClick={() => setDoneIds(new Set([...doneIds, w.id]))} />}
                        {g === "running" && (stopped.has(w.id) ? <><span className="text-body-2-regular text-text-secondary">{t("Stopped")}</span><Primary label={t("Start again")} variant="ghost" onClick={() => { const n = new Set(stopped); n.delete(w.id); setStopped(n); }} /></> : <Primary label={t("Stop")} variant="ghost" onClick={() => setStopped(new Set([...stopped, w.id]))} />)}
                        {g === "waiting" && <Act label={t("Remind {who}", { who: w.who })} variant="secondary" done={t("Reminded {who}", { who: w.who })} />}

                      </span>
                    )}
                  </div>
                ))}
              </div>
            ) : g === "needs" ? <Empty agent="abm" title={t("Nothing needs you right now.")} line={`${count("running")} running. Everything running is on its way.`} /> : <p className="px-1 text-body-2-regular text-text-tertiary">{t("Nothing here.")}</p>)}
          </section>
        );
      })}
    </div>
  );
}

/* ================================================================ Flows (ABM) */

export function AbmFlowsView({ onRun }: { onRun: (id: string) => void }) {
  
  const [q, setQ] = useState("");
  const list = ABM_FLOWS.filter((f) => `${f.name} ${f.line}`.toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays")} sub={t("Run one and I walk it with you in the chat, step by step.")} />
      <input aria-label={t("Search flows")} placeholder={t("Search flows")} value={q} onChange={(e) => setQ(e.target.value)} className="mx-1 h-11 rounded-full bg-background-primary-default px-4 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
      <div className="grid grid-cols-1 gap-x-6 gap-y-3 @3xl:grid-cols-2">
        {(["Plan", "Reach", "People", "Track"] as const).map((g) => { const rows = list.filter((f) => f.group === g); if (!rows.length) return null; /* not-a-count: hide an empty flow group */ return (
          <section key={g} className="flex flex-col">
            <h3 className="px-1 pb-0.5 text-caption-1-medium tracking-wide text-text-tertiary uppercase">{g}</h3>
            {rows.map((f) => (
              <button key={f.id} type="button" onClick={() => onRun(f.id)} className="group flex min-h-12 items-center gap-3 rounded-xl px-1 py-1.5 text-start hover:bg-background-tertiary-default">
                <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(f.name)}</span><span className="truncate text-body-2-regular text-text-tertiary">{f.line}</span></span>
                {f.price && <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{f.price}</span>}
                <span className="shrink-0 text-body-2-medium text-accent-600 group-hover:underline">{t("Run")}</span>
              </button>
            ))}
          </section>
        ); })}
      </div>
    </div>
  );
}

/* ================================================================ ABM profile */

export function AbmProfile({ needs, running }: { needs: number; running: number }) {
  const [paused, setPaused] = useState(false);
  const { openArtifact } = useFrame();
  const { rows: ABM_CONNECTIONS } = useConnections();
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col items-center gap-2 py-2 text-center">
        <AgentAvatar tint="blue" size="lg" state={paused ? "off" : needs ? "needs" : running ? "thinking" : "idle"} count={needs} />
        <p className="text-headline-medium text-text-primary">ABM</p>
        <p className="max-w-sm text-body-2-regular text-text-secondary">{t("ABM runs your target-account program: research, buying groups, signals, engagement, plays, hand-offs.")}</p>
        <p className="text-body-2-regular text-text-tertiary">{paused ? t("Paused") : t("{needs} need you · {running} running", { needs: needs, running: running })}</p>
      </div>
      <Group title={t("What ABM does by itself")}>
        <Row label={t("Research, signals, scoring, stage moves")} value={t("Runs itself")} />
        <Row label={t("Finding contacts")} sub={t("Within this month's contact budget")} value={t("Within $60")} />
        <Row label={t("Sending emails, hand-offs, gifts")} value={t("Always asks")} />
        <Row label={t("Spending (ads, raising caps)")} sub={t("With the amount, every time")} value={t("Asks first")} />
        <Row label={t("Tell the rep when a named person opens a page")} sub={t("At most once a week per account")} value={t("By itself")} />
        <Row label={t("Naming a competitor")} value={t("Asks")} />
      </Group>
      <Group title={t("Budget")}>
        <Row label={t("ABM monthly budget (wallet)")} sub={t("Research, people, the visitor tag · $41 used")} value="$150" />
        <Row label={t("LinkedIn ad budget")} sub={walletOn() ? t("Paid to LinkedIn, not your wallet") : t("Paid to LinkedIn")} value={t("$400 a month")} />
        <Row label={t("Gifts")} sub={t("On your Goody account")} value={t("Up to $60 each")} />
      </Group>
      <Group title={t("Schedules")}>
        <Row label={t("Signals check")} sub={t("Daily 6:00 · $0.42 a run")}><Toggle label={t("Signals check")} on /></Row>
        <Row label={t("Research")} sub={t("Mondays 6:30 · $0.84 a run")}><Toggle label={t("Research")} on /></Row>
        <Row label={t("Monday review")} sub={t("Mondays 9:00 New York")}><Toggle label={t("Monday review")} on /></Row>
        <Row label={t("Friday report")} sub={t("Off by default")}><Toggle label={t("Friday report")} on={false} /></Row>
      </Group>
      <Group title={t("Hand-off")}>
        <Row label={t("Mode")} value={t("Marketing checks first")} />
        <Row label={t("Reminder, then escalation")} sub={t("2 working days, then Jordan Lee")} />
        <Row label={t("Open hand-offs per rep")} value="5" />
        <Row label={t("Who approves rep emails")} sub={t("You before the hand-off; the rep after he takes the account")} />
        {/* The rep's own page was URL-only. */}
        <Row label={t("What reps see")} sub={t("The page a rep gets for a handed-off account")}><Primary label={t("See what reps see")} variant="secondary" onClick={() => window.location.assign("/agent/abm/rep")} /></Row>
      </Group>
      <Group title={t("Contact limits")}>
        <Row label={t("Emails per person")} value="2 a week" />
        <Row label={t("Outbound and ABM")} sub={t("Outbound skips people in an ABM buying group")} />
        <Row label={t("Quiet hours")} value={t("Weekends")} />
      </Group>
      <Group title={t("Website visits")}>
        <Row label={t("HubSpot tracking")} value={t("On")} />
        <Row label={t("Company visitor tag")} sub={t("$0.25 a company identified · cap $50/month")} value={t("On")} />
        <Row label={t("Match minimum")} value="70%" />
      </Group>
      <Group title={t("Signals")}>
        <Row label={t("Job changes, hiring, funding, tech changes, news")} value={t("On")} />
        <Row label={t("Intent topics")} sub={t("Intent needs your 6sense, G2 or Bombora key.")}><Primary label={t("Add a key")} variant="ghost" onClick={() => openArtifact("connections")} /></Row>
        <Row label={t("LinkedIn pages watched")} sub={t("Fernway + 4 competitors · company level")} />
      </Group>
      <Group title={t("Connections it uses")}>{ABM_CONNECTIONS.map((c) => <Row key={c.tool} label={c.tool} sub={c.line} value={<span className={cx("text-body-2-regular", c.state === "on" ? "text-text-secondary" : "text-text-tertiary")}>{c.state === "on" ? t("Connected") : t("Not connected")}</span>} />)}</Group>
      <Group title={t("Team")}><Row label={"Sarah Kim"} sub={t("Owner · Marketing · approves spend")} /><Row label={t("Marcus Reed, Priya Nair")} sub={t("Reps · answer hand-offs by email")} /><Row label={"Jordan Lee"} sub={t("Sales lead · escalations")} /></Group>
      <Group><Row label={t("Pause ABM")} sub={t("Running LinkedIn campaigns: asks whether to pause them too")}><Toggle label={t("Pause ABM")} on={paused} onChange={setPaused} /></Row></Group>
    </div>
  );
}

/* ================================================================ Notifications */

export function NotifyView() {
  const { openArtifact, openSettings } = useFrame();
  const items: [string, string, string | undefined, () => void][] = [["Brightwell is ready for Marcus", "Send brief", "", () => openArtifact("account:brightwell")], ["Tier 1 ads stopped at the $500 cap", "Raise to $700", "+$200", () => openArtifact("ads:cap")], ["Marcus said Not now on Bayview", "Keep or pause", undefined, () => openArtifact("account:bayview:notnow")], ["Monday review: 3 moves", "Open", undefined, () => openArtifact("monday")], ["Stopped: signals check (wallet)", "Add money", undefined, () => openSettings("wallet")]];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Notifications")} sub={t("Phone and email · only things that need you · buttons work from the email")} />
      <Group>{items.map(([textValue, b, p, go]) => <Row key={textValue} label={<span className="flex items-center gap-2"><AgentAvatar tint="blue" size="xs" state="needs" />{textValue}</span>}><Primary label={b} price={p} variant="secondary" onClick={go} /></Row>)}</Group>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Never for a stage move, a running job, a scheduled check or an FYI signal.")}</p>
    </div>
  );
}


/** History: one thread per job (setup, plan, each Tier 1 account that needs attention, ads, each page, Monday review). */
export function HistoryView({ threads }: { threads: { t: string; when: string; href: string }[] }) {
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("History")} sub={t("One chat per job")} />
      <Group>{threads.map((x) => <Row key={x.t} label={<a href={x.href} className="hover:underline">{x.t}</a>} value={<span className="text-body-2-regular text-text-tertiary">{x.when}</span>} />)}</Group>
    </div>
  );
}
