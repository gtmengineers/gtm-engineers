"use client";
import { t, msg, tx } from "@/lib/i18n";

// Accounts side of ABM (F3, F5, F11, F12): the Accounts table (Large, tier board, saved views), one Account (Look and
// Large), the account brief (Ghost doc), Compare, Buying group (Look and the 84-person Large), People (Large), Person,
// Signals, Stage changes. Every person-level claim names the tool that knows it; companies otherwise ("someone at").
import { useState } from "react";
import { DataTable, Logo, PersonAvatar, useFrame, type Column } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Card, Done, Group, Line, Row, Skeleton, Spark, Warn } from "@/components/agent-frame/ui";
import { Act, Primary, AccountName, downloadCsv, Chips, Doc, H2, Move, P, Src, StageLine, UL, PanelTitle } from "./ui";
import { AbmTable } from "./views-table";
import { ROLES, STAGES, type Account, type Person, type Stage } from "./model";
import { useAccounts, useAcct, usePeople, usePeopleAt, useSignals, useStageChanges, useWillow } from "./use-abm";

/* ================================================================ Accounts (Large) */

const VIEWS = [msg("All"), msg("Hot this week"), msg("No buying group"), msg("Not in a live campaign"), msg("Stuck 30 days"), msg("No economic buyer"), msg("Could slip back"), msg("Waiting for the rep")];
export function AccountsView({ variant }: { variant?: string }) {
  const [view, setView] = useState(variant === "views" ? "Hot this week" : variant === "handoffs" ? "Waiting for the rep" : "All");
  const [stage, setStage] = useState<"All" | Stage>("All");
  const { state, setExpanded, openArtifact } = useFrame();
  const { rows: ACCOUNTS, summary: s } = useAccounts();
  if (variant === "tiers") return <TierBoard />;
  // Full screen ("Open table"): the shared Clay-style table, with the buying group as its linked People tab.
  if (state.expanded) return <div className="flex h-full min-h-0 flex-col"><AbmTable tab={variant?.startsWith("people") ? "people" : "accounts"} panel={variant?.includes("~") ? variant.split("~")[1]!.replace(/\./g, ":") : undefined} /></div>;
  // "handoffs": the hand-offs list (old /abm/handoffs) is the accounts with the "Waiting for the rep" view on.
  if (variant !== "views" && variant !== "huge" && variant !== "handoffs") return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Accounts")} sub={t("{total} target accounts", { total: s?.total })} right={<Primary label={t("Open table")} variant="secondary" onClick={() => setExpanded(true)} />} />
      <Group title={t("By tier")}>{s?.byTier.map(({ tier: textValue, count }) => <Row key={textValue} label={t("Tier {textValue}", { textValue: textValue })} value={count} />)}</Group>
      <Group title={t("By stage")}>{s?.byStage.map(({ stage: st, count }) => <Row key={st} label={tx(st)} value={count} />)}</Group>
    </div>
  );
  const rows = ACCOUNTS.filter((a) => (stage === "All" || a.stage === stage) && (view === "All" || (view === "Hot this week" ? a.week >= 9 : view === "No buying group" ? a.people < 2 : view === "Stuck 30 days" ? a.week === 0 : view === "No economic buyer" ? ["brightwell", "kestrel", "orchard", "meridian"].includes(a.id) : view === "Could slip back" ? a.week < 0 : view === "Waiting for the rep" ? a.stage === "Sales ready" : a.tier === 3)));
  const cols: Column<Account>[] = [
    { id: "name", label: t("Account"), cell: (a) => <AccountName id={a.id} sub={a.lastTouch === "—" ? a.icp : a.lastTouch} />, sort: (a) => a.name },
    { id: "stage", label: t("Stage"), cell: (a) => <span className="text-body-regular text-text-primary">{tx(a.stage)}{a.flag && <span className="text-text-tertiary"> · {tx(a.flag)}</span>}</span>, sort: (a) => STAGES.indexOf(a.stage) },
    { id: "score", label: t("Score"), num: true, cell: (a) => a.score, sort: (a) => a.score },
    { id: "week", label: t("This week"), num: true, cell: (a) => <Move n={a.week} unit="" />, sort: (a) => a.week },
    { id: "tier", label: t("Tier"), num: true, cell: (a) => a.tier, sort: (a) => a.tier },
    { id: "owner", label: t("Owner"), cell: (a) => a.owner, sort: (a) => a.owner },
    { id: "people", label: t("Buying group"), num: true, cell: (a) => (a.id === "willow" ? "84 found" : `${Math.min(a.people, 5)} of 5`), sort: (a) => a.people },
  ];
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Accounts")} sub={variant === "huge" ? t("1–50 of 421 target accounts") : t("{total} target accounts · {value}", { total: s?.total, value: s?.byTier.map(({ tier, count }) => `Tier ${tier} ${count}`).join(" · ") })} right={<span className="max-sm:hidden"><Primary label={t("Add accounts")} variant="secondary" onClick={() => openArtifact("candidates")} /></span>} />
      <Chips label={t("Saved views")} items={VIEWS} value={view} onChange={setView} />
      <Chips label={t("Stage")} items={[msg("All"), ...STAGES]} value={stage} onChange={(v) => setStage(v as "All" | Stage)} />
      <DataTable label={t("Target accounts")} rows={rows} columns={cols} selectable bulk={[{ label: t("Change tier") }, { label: t("Change owner") }, { label: t("Pause") }]} bulkPrimary={(s) => `Find gaps at ${s.length}`} bulkPrice={(s) => `$${(s.length * 0.4).toFixed(2)}`} minWidth="min-w-[720px]"
        mobileCard={(a) => <div className="flex items-center gap-3"><span className="min-w-0 flex-1"><AccountName id={a.id} sub={t("{stage}{value} · score {score} · Tier {tier} · {owner}", { stage: a.stage, value: a.flag ? ` · ${a.flag}` : "", score: a.score, tier: a.tier, owner: a.owner })} /></span></div>} />
      {view !== "All" && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Saved views replace the old Command Center. Things that need a button live in Work.")}</p>}
    </div>
  );
}

function TierBoard() {
  const { rows: ACCOUNTS } = useAccounts();
  const tiers: [1 | 2 | 3, string, Account[]][] = [[1, "Tier 1 · 1:1", ACCOUNTS.filter((a) => a.tier === 1)], [2, "Tier 2 · 1:few", ACCOUNTS.filter((a) => a.tier === 2)], [3, "Tier 3 · 1:many", ACCOUNTS.filter((a) => a.tier === 3)]];
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Tier board")} sub={t("Drag between tiers · research $18 → $22 a month with these tiers")} right={<Act label={t("Use these tiers")} done={t("Tiers saved")} />} />
      <div className="grid gap-3 @3xl:grid-cols-3">
        {tiers.map(([textValue, label, list]) => (
          <section key={textValue} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
            <p className="flex items-center gap-2 px-2 pt-1 text-body-medium text-text-secondary">{tx(label)}<span className="text-text-tertiary tabular-nums">{list.length}</span></p>
            {list.map((a) => (
              <div key={a.id} draggable className="flex cursor-grab items-center gap-2 rounded-xl bg-background-primary-default p-2.5 shadow-xs active:cursor-grabbing">
                <span className="min-w-0 flex-1"><AccountName id={a.id} sub={t("{size} · {owner}", { size: a.size, owner: a.owner })} /></span>
                <select aria-label={t("Move {name}", { name: a.name })} defaultValue={textValue} className="h-11 rounded-lg bg-transparent px-1 text-body-2-regular text-text-tertiary lg:hidden"><option value={1}>{t("Tier 1")}</option><option value={2}>{t("Tier 2")}</option><option value={3}>{t("Tier 3")}</option></select>
              </div>
            ))}
          </section>
        ))}
      </div>
    </div>
  );
}

/* ================================================================ One account */

export function AccountView({ id, variant }: { id: string; variant?: string }) {
  const { state, openArtifact } = useFrame();
  const acct = useAcct();
  const peopleAt = usePeopleAt();
  const { rows: WILLOW } = useWillow();
  const a0 = acct(id);
  const a: Account = variant === "interested" ? { ...a0, stage: "Interested", score: 52, engaged: 2, people: 4 } : variant === "taken" ? { ...a0, stage: "Sales ready" } : variant === "notnow" || variant === "paused" ? { ...a0, flag: "Paused" } : a0;
  const [restarted, setRestarted] = useState(false);
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={a.name} /><Skeleton rows={4} /></div>;
  const paused = a.flag === "Paused" && !restarted;
  const people = a.id === "willow" ? WILLOW.slice(0, 5) : peopleAt(a.id);
  const why = variant === "why";
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-start gap-3 px-1">
        <Logo name={a.name} size="md" />
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <h2 className="sr-only">{a.name}</h2>
          <p className="text-body-2-regular text-text-tertiary">{t("{domain} · {size} · {city} · Tier {tier} · {owner}", { domain: a.domain, size: a.size, city: a.city, tier: a.tier, owner: a.owner })}</p>
        </div>
      </div>
      {variant === "running" && <p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary"><span className="size-2 motion-safe:animate-pulse rounded-full bg-accent-500" />{"Researching Orchard Lane · 3 of 5 sources"}</p>}
      {id === "brightwell" && !variant && <Card title={"Needs you: send Brightwell's brief to Marcus"} footer={<Primary label={"Send Brightwell's brief to Marcus"} onClick={() => openArtifact("account:brightwell:waiting")} />}><Line>{t("Sales ready since Dec 5.")}</Line></Card>}
      {variant === "waiting" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{"Waiting for Marcus to take it (since Tue) · reminder Thu 9:00 · then Jordan"}</p>}
      {variant === "taken" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{"Marcus took it (10:52) · deal support starts when a deal opens"}</p>}
      {paused && (
        <Card title={variant === "notnow" ? "Marcus said Not now · Dec 2" : t("Paused · Not now (budget freeze till Q2) · since Dec 2")} footer={variant === "notnow" ? <><Act label={"Keep marketing to Bayview"} done={"Kept marketing to Bayview · emails and gifts go again"} /><Primary label={"Pause Bayview"} variant="secondary" onClick={() => openArtifact(`account:${a.id}:paused`)} /></> : <Primary label={"Restart Bayview"} onClick={() => setRestarted(true)} />}>
          <blockquote className="border-s-2 border-border-button-default ps-3 text-body-regular text-text-primary">{t("“Budget freeze till Q2.”")}</blockquote>
          <p className="pt-1 text-body-2-regular text-text-tertiary">{variant === "notnow" ? t("Emails, gifts and new hand-offs held until you decide. Ads and signals keep running.") : t("Signals still watched. Restart re-sends the brief. No hand-off before Apr 1.")}</p>
        </Card>
      )}
      {restarted && <Done onUndo={() => setRestarted(false)}>{"Restarted · brief re-sent to Marcus"}</Done>}
      {a.flag === "Open deal" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Open deal · {value} (HubSpot) · deal-support play running · awareness ads stopped", { value: a.lastTouch.replace("Deal ", "").replace(/ ·.*/, "") })}</p>}

      <Group title={t("Stage and why")}>
        <div className="flex flex-col gap-3 py-3 pe-3">
          <StageLine stage={a.stage} flag={a.flag} />
          <div className="flex items-end gap-4">
            <div className="flex flex-col"><span className="text-title-2-medium text-text-primary tabular-nums">{a.score}</span><Move n={variant === "interested" ? 18 : a.week} /></div>
            <Spark values={a.spark} className="h-10 flex-1" />
          </div>
          <p className="text-body-2-regular text-text-tertiary">{t("13 weeks · points from ads, emails, visits, forms, meetings and signals")}</p>
        </div>
        {why ? (
          <>
            <Row label={t("Rule")} sub={t("Score 40+ and 2 people engaged")} />
            <Row label={"Owen clicked an email"} sub={t("Dec 3 · HubSpot")} />
            <Row label={"Someone at Brightwell visited pricing twice"} sub={t("Dec 4 · HubSpot tracking")} />
            <Row label={"Elena opened the page"} sub={t("Dec 5 · page link")} />
            <Row label={t("Signal: new CFO")} sub={t("Nov 30 · LinkedIn")} />
            <Row label={<span className="text-accent-600">{t("Undo this move")}</span>} sub={t("Back to Aware; the score stays")} />
          </>
        ) : <Row label={t("Why")} sub={a.why ?? (a.flag === "Open deal" ? `Deal opened in HubSpot (${a.lastTouch.replace(/^Deal /, "")})` : a.flag === "Customer" ? "Won in HubSpot" : `${a.engaged} of 5 engaged · ${a.signals} signal${a.signals === 1 ? "" : "s"} in 30 days`)} />}
      </Group>

      <Group title={t("Buying group")} action={<Primary label={t("Open")} variant="ghost" onClick={() => openArtifact(a.id === "willow" ? "bg-large" : `bg:${a.id}`, a.id === "willow" ? { expand: true } : undefined)} />}>
        <Row label={t("Coverage")} value={a.id === "willow" ? "84 found · 10 picked" : `${Math.min(a.people, 5)} of 5 roles`} />
        {people.slice(0, 3).map((p) => <Row key={p.id} label={<span className="flex items-center gap-2"><PersonAvatar name={p.name} size="xs" />{p.name}</span>} sub={t("{role} · {value}", { role: p.role, value: p.engaged ?? "no activity a tool can name" })} />)}
      </Group>

      <Group title={t("What's running")}>
        {a.flag === "Open deal" ? <Row label={t("Support the deal")} sub={"Proof ads to the buying group · deal page for Marcus"} /> : <><Row label={a.tier === 1 ? t("Tier 1 ads") : a.tier === 2 ? t("Cluster ads · {cluster}", { cluster: a.cluster }) : t("Tier 3 awareness ads")} sub={a.id === "brightwell" ? t("3,420 impressions · 61 clicks · company level") : a.tier === 3 ? t("Below LinkedIn's minimum this week · company level") : t("{value} impressions · {value2} clicks · company level", { value: (a.score * 40).toLocaleString("en-US"), value2: Math.round(a.score / 2) })} />{a.tier < 3 && <Row label={t("Landing page")} sub={a.id === "brightwell" ? "try.fernway.io/brightwell · 2 views (Elena once, via the page link)" : a.tier === 1 ? t("try.fernway.io/{id} · views by company", { id: a.id }) : t("Cluster page · try.fernway.io/{value}", { value: a.cluster === "Hospital groups" ? "hospitals" : "banks" })} />}{a.tier < 3 && <Row label={t("Rep emails")} sub={paused ? t("Held while paused") : t("{value} sent from {owner} · {value2}", { value: a.engaged + 1, owner: a.owner, value2: a.engaged ? "1 reply" : "no replies yet" })} />}</>}
        {variant === "novisits" || variant === "nohubspot" ? null : <Row label={t("Spend on this account")} value={`$${a.spend}`} />}
        {variant === "nohubspot" && <Row label={t("Pipeline")} sub={t("Connect HubSpot to see deals")}><Primary label={t("Connect HubSpot")} variant="secondary" onClick={() => openArtifact("connections")} /></Row>}
        <Row label={t("Next best move")} sub={paused ? t("Restart when the freeze ends (Apr 1)") : a.flag === "Open deal" ? t("Proof ads keep running; I tell {owner} when the buying group engages", { owner: a.owner }) : a.stage === "Sales ready" ? t("Send the brief to {owner}", { owner: a.owner }) : a.id === "brightwell" ? "Send the brief to Marcus when Elena engages once more" : a.people < 3 ? t("Fill the buying group gaps") : t("Keep warming: one more engaged person makes it Sales ready")} />
      </Group>
      {variant === "novisits" && <Card title={t("Website visits aren't counted")} footer={<Primary label={t("Count website visits")} variant="secondary" onClick={() => openArtifact("visits")} />}><Line>{t("No visitor tool connected. The score uses ads, emails, forms and meetings.")}</Line></Card>}

      {state.expanded && <AccountMore a={a} timeline={variant === "timeline"} />}
    </div>
  );
}

function AccountMore({ a, timeline }: { a: Account; timeline?: boolean }) {
  const { openArtifact } = useFrame();
  const { rows: SIGNALS } = useSignals();
  const months = timeline ? ["December", "November", "October"] : ["December"];
  return (
    <div className="grid gap-4 @4xl:grid-cols-2">
      <Group title={t("Timeline")}>
        {months.map((m) => (
          <div key={m} className="contents">
            <p className="py-2 text-body-2-medium text-text-tertiary">{m}</p>
            {(a.id === "brightwell" ? [["Elena opened the page", "Dec 5 · page link"], ["Moved to Sales ready", "Dec 5 · automatic"], ["Owen clicked an email", "Dec 3 · HubSpot"], ["Gift delivered to Jo", "Nov 29 · Goody"]] : [[a.lastTouch.split(" · ")[0] ?? "Ad impressions", `${a.lastTouch.split(" · ")[1] ?? "Dec 4"} · ${a.id === "willow" ? "LinkedIn Ads" : "HubSpot"}`], ["Signals check: hiring 3 contract managers", "Dec 2 · job posts (Apollo)"], ["Moved to Aware", "Nov 28 · automatic"]]).map(([textValue, s]) => <Row key={m + textValue} label={textValue} sub={m === "December" ? s : s.replace("Dec", m.slice(0, 3)).replace("Nov", m.slice(0, 3))} />)}
          </div>
        ))}
        {timeline && <button type="button" className="min-h-11 py-2 text-start text-body-medium text-accent-600 hover:underline">{t("September")}</button>}
      </Group>
      <div className="flex flex-col gap-4">
        <Group title={t("Signals")}>{SIGNALS.filter((s) => s.account === a.id).map((s) => <Row key={s.id} label={s.text} sub={t("{date} · {source}", { date: s.date, source: s.source })}>{s.find && <Primary label={s.find.label} variant="ghost" onClick={() => openArtifact(s.find!.open)} />}</Row>)}{!SIGNALS.some((s) => s.account === a.id) && <Row label={t("None this month")} />}</Group>
        <Group title={t("Intent (4 weeks)")}><Row label={t("Contract lifecycle management")} sub={t("G2 (your key)")} value={t("rising")} /><Row label={t("Vendor risk")} sub={t("G2 (your key)")} value={t("flat")} /></Group>
        <Group title={t("Website visits")}><Row label={t("Someone at the company · /pricing ×2")} sub={t("Dec 4 · HubSpot tracking")} /><Row label={"Elena Ortiz · /brightwell"} sub={t("Dec 5 · page link (HubSpot knows her)")} /></Group>
        <Group title={t("Assets")}><Row label={t("Landing page · try.fernway.io/brightwell")} sub={t("Live")} /><Row label={"Brief for Marcus"} sub={t("Draft")} /><Row label={t("1:1 ad · two new hospitals")} sub={t("Live on LinkedIn")} /></Group>
        <Group title={t("Notes")}><Row label={"Marcus met their CFO at HLTH"} sub={t("From you · Nov 18")} /></Group>
        <Group title={t("Spend")}><Row label={t("LinkedIn ads")} value="$167" /><Row label={t("Gifts")} value="$45" /><Row label={t("Research and people")} value="$1.20" /></Group>
      </div>
    </div>
  );
}

export function BriefView({ variant }: { variant?: string }) {
  const noai = variant === "noai";
  return (
    <Doc kicker={<>{t("Account brief · Orchard Lane Bank · researched Dec 6{value}", { value: noai ? "" : " · written by your AI (Claude)" })}</>} title={"Orchard Lane Bank"}>
      {noai ? <Warn>{t("Connect your AI for the written brief; facts below.")}</Warn> : <P>{"A regional bank growing by acquisition. Two banks joined this year, so vendor contracts doubled while the legal team stayed at four. Their CPO, Tom Becker, owns the problem."}</P>}
      <H2>{t("Business")}</H2>
      <UL items={[<>{t("1,800 people, 64 branches in Ohio and Indiana")}<Src>{"orchardlanebank.com/about · Dec 6"}</Src></>, <>{t("Acquired Fairfield Savings in August")}<Src>{"American Banker · Aug 14"}</Src></>]} />
      <H2>{t("Priorities")}</H2>
      <UL items={[<>{t("Consolidating vendor contracts from the two acquired banks")}<Src>{"CEO letter · Q3 report"}</Src></>, <>{t("Ahead of a regulator vendor-risk review in 2027")}<Src>{"job post: Vendor Risk Analyst · Nov 20"}</Src></>]} />
      <H2>{t("Tech and competitors")}</H2>
      <UL items={[<>{t("Contracts in SharePoint and DocuSign")}<Src>{"BuiltWith · Dec 1"}</Src></>, <>{t("Looked at Ironclad last year")}<Src>{"G2 reviews · 2025"}</Src></>]} />
      <H2>{t("Recent changes")}</H2>
      <UL items={[<>{t("Engagement down 40% in 3 weeks (ad clicks stopped)")}<Src>{"ABM score"}</Src></>]} />
      <H2>{t("Talking points")}</H2>
      <UL items={["Two banks' contracts in one list before the review", "Renewal dates from the acquired banks' vendors, found for you", "The Pellam story: audit-ready in 6 weeks"]} />
      <p className="text-body-2-regular text-text-tertiary">{t("Couldn't read orchardlanebank.com/careers (blocked). Used their LinkedIn and news instead.")}</p>
    </Doc>
  );
}

export function CompareView() {
  const acct = useAcct();
  const A = acct("brightwell"), B = acct("ardent");
  const rows: [string, string, string][] = [["Stage", A.stage, B.stage], ["Score", `${A.score} · up ${A.week}`, `${B.score} · up ${B.week}`], ["Buying group", `${A.people} of 5 · ${A.engaged} engaged`, `${B.people} of 5 · ${B.engaged} engaged`], ["Signals", "New CFO (Nov 30)", "New GC (Dec 4)"], ["Ads", "61 clicks", "44 clicks"], ["Page", "Live · 2 views", "Not yet"], ["Spend", `$${A.spend}`, `$${B.spend}`], ["Next move", "Send the brief", "Gift to Sam"]];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={"Brightwell vs Ardent"} />
      <div className="grid grid-cols-[minmax(0,0.9fr)_minmax(0,1fr)_minmax(0,1fr)] gap-x-3 rounded-2xl bg-background-secondary-default px-3 py-1">
        <span /><span className="py-2"><AccountName id="brightwell" size="xs" sub={null} /></span><span className="py-2"><AccountName id="ardent" size="xs" sub={null} /></span>
        {rows.map(([k, x, y]) => <div key={k} className="contents"><span className="border-t border-separator-border py-2.5 text-body-2-regular text-text-tertiary">{k}</span><span className="border-t border-separator-border py-2.5 text-body-regular text-text-primary tabular-nums">{x}</span><span className="border-t border-separator-border py-2.5 text-body-regular text-text-primary tabular-nums">{y}</span></div>)}
      </div>
    </div>
  );
}

/* ================================================================ Buying group */

export function BuyingGroupView({ id, variant }: { id: string; variant?: string }) {
  const acct = useAcct();
  const peopleAt = usePeopleAt();
  const a = acct(id);
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("{name} · buying group", { name: a.name })} /><Skeleton rows={5} /></div>;
  const empty = variant === "empty";
  const people = empty ? [] : peopleAt(id).filter((p) => variant === "gap" ? p.id !== "elena" : true);
  const filled = new Set(people.map((p) => p.role));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("{name} · buying group", { name: a.name })} sub={empty ? t("No one mapped yet") : t("{size} of 5 roles · {value}%", { size: filled.size, value: Math.round((filled.size / 5) * 100) })} />
      <Group title={t("People by role")}>
        {ROLES.map((r) => {
          const ps = people.filter((p) => p.role === r);
          if (!ps.length) return <Row key={r} label={<span className="text-text-tertiary">{t("{r}: gap", { r: r })}</span>} sub={empty ? undefined : t("Find · $0.40, no charge if not found")}>{!empty && <Act label={t("Find")} price="$0.40" variant="secondary" done={t("Looking · shows here when found")} />}</Row>;
          return ps.map((p) => (
            <Row key={p.id} label={<span className="flex items-center gap-2"><PersonAvatar name={p.name} size="xs" />{p.name}<span className="text-body-2-regular text-text-tertiary">{p.title}</span></span>} sub={t("{r} · {value} · from {source}", { r: r, value: p.engaged ?? "no activity a tool can name", source: p.source })} />
          ));
        })}
      </Group>
      <Group title={t("Activity we can't tie to a person")}>
        <Row label={t("Someone at {value} visited pricing twice", { value: a.name.split(" ")[0] })} sub={t("HubSpot tracking · Dec 4")} />
        <Row label={t("41 ad clicks this month")} sub={t("LinkedIn reports by company, never by person")} />
      </Group>
    </div>
  );
}

export function BgLarge() {
  const [div, setDiv] = useState("All");
  const [tab, setTab] = useState("People");
  const { rows: WILLOW, summary: w } = useWillow();
  const rows = WILLOW.filter((p) => div === "All" || p.division === div);
  const cols: Column<Person>[] = [
    { id: "pick", label: t("Picked"), cell: (p) => (p.picked ? <span className="text-text-primary">{t("Picked")}</span> : <span className="text-text-tertiary">—</span>), sort: (p) => (p.picked ? 1 : 0) },
    { id: "name", label: t("Name"), cell: (p) => <span className="flex items-center gap-2"><PersonAvatar name={p.name} size="xs" />{p.name}</span>, sort: (p) => p.name },
    { id: "title", label: t("Title"), cell: (p) => p.title, sort: (p) => p.title },
    { id: "div", label: t("Division"), cell: (p) => p.division, sort: (p) => p.division ?? "" },
    { id: "role", label: t("Role"), cell: (p) => p.role, sort: (p) => p.role },
    { id: "sen", label: t("Seniority"), cell: (p) => p.seniority },
    { id: "email", label: t("Email"), cell: () => <span className="whitespace-nowrap text-text-tertiary">{t("not looked up")}</span> },
    { id: "eng", label: t("Engaged"), cell: (p) => <span className="text-text-secondary">{p.engaged ?? "—"}</span> },
  ];
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={"Willow Creek Hospital Group · buying group"} sub={t("84 found · 10 picked · 4 divisions · 18,000 people (searched by role titles only)")} right={<Act label={t("Find emails for 10 picked")} price={t("$0.40 each · $4.00")} done={t("Finding emails for 10 picked")} />} />
      <Chips label={t("View")} items={[msg("People"), msg("Groups by division")]} value={tab} onChange={setTab} />
      {tab === "People" ? (
        <>
          <div className="flex flex-wrap items-center gap-2"><Chips label={t("Division")} items={[msg("All"), msg("Finance"), msg("Legal"), msg("Cardiology"), msg("IT")]} value={div} onChange={setDiv} /><Act label={t("Pick VPs and above in Finance and Legal")} variant="ghost" done={t("Picked VPs and above in Finance and Legal")} /></div>
          <DataTable label={"Willow Creek people"} rows={rows.slice(0, 50)} columns={cols} selectable bulk={[{ label: t("Pick") }, { label: t("Unpick") }, { label: t("Change role") }]} bulkPrimary={(s) => `Find emails for ${s.length}`} bulkPrice={(s) => `$${(s.length * 0.4).toFixed(2)}`} minWidth="min-w-[960px]"
            mobileCard={(p) => <span className="flex items-center gap-2.5"><PersonAvatar name={p.name} size="sm" /><span className="flex min-w-0 flex-col"><span className="text-body-medium text-text-primary">{p.name}{p.picked && <span className="ms-2 text-body-2-regular text-text-tertiary">{t("Picked")}</span>}</span><span className="text-body-2-regular text-text-tertiary">{p.title} · {p.division} · {p.role}</span></span></span>} />
          <p className="px-1 text-body-2-regular text-text-tertiary">{t("1–50 of {value} · the other 74 stay without emails until a play needs them", { value: div === "All" ? w?.total : w?.byDivision.find((x) => x.division === div)?.people })}</p>
        </>
      ) : (
        <div className="grid gap-3 @3xl:grid-cols-2">
          {w?.byDivision.map((d) => (
            <Group key={d.division} title={t("{division} · {people} people", { division: d.division, people: d.people })}><Row label={t("Coverage")} value={`${d.roles} of 5 roles`} /><Row label={t("Picked")} value={String(d.picked)} /><Row label={t("Engaged")} value={String(d.engaged)} /></Group>
          ))}
        </div>
      )}
    </div>
  );
}

export function PeopleView() {
  const [f, setF] = useState("Everyone");
  const { state, setExpanded } = useFrame();
  const { rows: PEOPLE, summary: ps } = usePeople();
  const acct = useAcct();
  if (state.expanded) return <div className="flex h-full min-h-0 flex-col"><AbmTable tab="people" /></div>;
  if (f === "Everyone") return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("People")} sub={t("Everyone in every buying group · {total} people", { total: ps?.total })} right={<span className="flex flex-wrap gap-1"><Primary label={t("Open table")} variant="secondary" onClick={() => setExpanded(true)} /><Primary label={t("Missing roles")} variant="ghost" onClick={() => setF("Missing roles")} /></span>} />
      <Group title={t("By role")}>{ps?.byRole.map(({ role: r, count }) => <Row key={r} label={r} value={count} />)}</Group>
    </div>
  );
  const rows = PEOPLE.filter((p) => f === "Everyone" || (f === "Engaged this month" ? !!p.engaged : f === "Champions not engaged in 30 days" ? p.role === "Champion" && !p.engaged : false));
  const cols: Column<Person>[] = [
    { id: "name", label: t("Name"), cell: (p) => <span className="flex items-center gap-2"><PersonAvatar name={p.name} size="xs" />{p.name}</span>, sort: (p) => p.name },
    { id: "acct", label: t("Account"), cell: (p) => acct(p.account).name, sort: (p) => acct(p.account).name },
    { id: "role", label: t("Role"), cell: (p) => p.role, sort: (p) => p.role },
    { id: "title", label: t("Title"), cell: (p) => p.title },
    { id: "eng", label: t("Engaged"), cell: (p) => <span className="text-text-secondary">{p.engaged ?? "—"}</span> },
    { id: "last", label: t("Last activity"), cell: (p) => p.touch, sort: (p) => p.touch },
  ];
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("People")} sub={t("Everyone in every buying group · 74 people at 21 accounts")} right={<span className="max-sm:hidden"><Primary label={t("Export CSV")} variant="secondary" onClick={() => downloadCsv("people.csv", [["Name", "Account", "Role", "Title", "Engaged", "Last activity"], ...rows.map((p) => [p.name, acct(p.account).name, p.role, p.title, p.engaged ?? "", p.touch])])} /></span>} />
      <Chips label={t("Show")} items={[msg("Everyone"), msg("Engaged this month"), msg("Champions not engaged in 30 days"), msg("Missing roles")]} value={f} onChange={setF} />
      {f === "Missing roles" ? <Group>{[["Brightwell Health", "Economic buyer"], ["Kestrel Logistics", "Economic buyer, Procurement"], ["Orchard Lane Bank", "Technical evaluator, User"], ["Meridian Health", "Economic buyer"]].map(([a, r]) => <Row key={a} label={<AccountName name={a} sub={r} />}><Act label={t("Find")} price={t("$0.40 each")} variant="secondary" done={t("Looking")} /></Row>)}</Group>
        : <DataTable label={t("People")} rows={rows} columns={cols} minWidth="min-w-[820px]" mobileCard={(p) => <span className="flex items-center gap-2.5"><PersonAvatar name={p.name} /><span className="flex min-w-0 flex-col"><span className="text-body-medium text-text-primary">{p.name}</span><span className="text-body-2-regular text-text-tertiary">{p.role} · {acct(p.account).name} · {p.engaged ?? t("no activity")}</span></span></span>} />}
    </div>
  );
}

export function PersonView() {
  const [told, setTold] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-3 px-1"><PersonAvatar name="Elena Ortiz" size="md" /><div className="flex flex-col"><h2 className="sr-only">{"Elena Ortiz"}</h2><p className="text-body-2-regular text-text-tertiary">{"Chief Financial Officer · Brightwell Health · Economic buyer"}</p></div></div>
      <Group title={t("Contact")}><Row label={t("Email")} sub={t("verified by Prospeo · Dec 6")} value="elena.ortiz@brightwellhealth.org" /><Row label="LinkedIn" sub={t("CFO since Nov 30")} /></Group>
      <Group title={t("Last 30 days (what a tool names)")}><Row label={"Opened the Brightwell page"} sub={t("Dec 5 · page link, HubSpot knows her")} /><Row label={t("Started as CFO")} sub={t("Nov 30 · LinkedIn")} /></Group>
      <Card title={"Tell Marcus"} footer={told ? <Done>{"Told Marcus by email"}</Done> : <><Primary label={"Tell Marcus"} onClick={() => setTold(true)} /><Act label={t("Don't contact")} variant="ghost" done={"Marked Don't contact · no emails or gifts to Elena"} /><Act label={t("Left the company")} variant="ghost" done={"Marked as left · her role at Brightwell is a gap again"} /></>}><Line>{"That Elena opened the page and what she read."}</Line></Card>
    </div>
  );
}

/* ================================================================ Signals, stage changes */

export function SignalsView({ variant }: { variant?: string }) {
  const { openArtifact } = useFrame();
  const [textValue, setT] = useState("All");
  const [hid, setHid] = useState<Set<string>>(new Set(variant === undefined ? [] : []));
  const { rows: SIGNALS } = useSignals();
  const acct = useAcct();
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Signals")} /><Skeleton rows={5} /></div>;
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Signals")} sub={t("This week")} /><p className="px-1 py-10 text-center text-body-regular text-text-secondary">{t("No signals yet. The first check runs tomorrow at 6:00.")}</p></div>;
  const list = SIGNALS.filter((s) => textValue === "All" || s.type === textValue);
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Signals")} sub={t("This week · all accounts · each with its source")} />
      <Chips label={t("Type")} items={[msg("All"), msg("Find"), msg("Leadership change"), msg("Hiring"), msg("Website visit"), msg("Email"), msg("Ad"), msg("Tech change"), msg("Intent topic"), msg("Funding")]} value={textValue} onChange={setT} />
      <Group>
        {list.map((s) => (
          <Row key={s.id} label={<span className={cx(hid.has(s.id) && "text-text-tertiary line-through")}>{s.text}</span>} sub={<span className="flex flex-wrap items-center gap-x-1.5"><Logo name={acct(s.account).name} size="xs" />{acct(s.account).name} · {s.type} · {s.date} · {s.source} · {s.strength}</span>}>
            {s.find && <Primary label={s.find.label} variant="ghost" onClick={() => openArtifact(s.find!.open)} />}
            {s.id === "s7" ? <span className="text-body-2-regular text-text-tertiary">{t("Dropped · from 2023")}</span> : <span className="flex gap-1"><Primary label={t("Not useful")} variant="ghost" onClick={() => setHid(new Set([...hid, s.id]))} /></span>}
          </Row>
        ))}
      </Group>
    </div>
  );
}

export function ChangesView() {
  const [by, setBy] = useState("All");
  const [undone, setUndone] = useState<Set<string>>(new Set());
  const { rows: CHANGES } = useStageChanges();
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Stage changes")} sub={t("Last 2 weeks")} />
      <Chips label={t("By")} items={[msg("All"), msg("Automatic"), msg("By a person"), msg("From HubSpot")]} value={by} onChange={setBy} />
      <Group>
        {CHANGES.filter((c) => by === "All" || c.by === by).map((c) => (
          <Row key={c.id} label={<AccountName id={c.account} sub={t("{from} → {to} · {when} · {by} · {why}", { from: c.from, to: c.to, when: c.when, by: c.by, why: c.why })} />}>
            {c.by === "From HubSpot" ? <span className="text-body-2-regular text-text-tertiary">{t("From HubSpot")}</span> : undone.has(c.id) ? <span className="text-body-2-regular text-text-tertiary">{t("Undone")}</span> : <Primary label={t("Undo")} variant="ghost" onClick={() => setUndone(new Set([...undone, c.id]))} />}
          </Row>
        ))}
      </Group>
    </div>
  );
}

