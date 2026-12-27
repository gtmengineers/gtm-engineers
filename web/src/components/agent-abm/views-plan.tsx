"use client";
import { t, msg, tn, tx } from "@/lib/i18n";

// Plan side of ABM (F1–F4, F9 re-pick): Sample plan, ICP and ICP patterns, the ICP workbench (Large), candidate
// accounts, column mapping, the Goal, the Account plan (Ghost document), First run, Plays for a tier, one Play (Large).
import { RiCheckLine } from "@remixicon/react";
import { useState } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Logo, useFrame, RecipeEditor, type RecipeStep } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Card, Done, Group, Line, Row, Skeleton, Toggle, Warn } from "@/components/agent-frame/ui";
import { Act, Primary, AccountName, Chips, Doc, H2, KV, P, SampleTag, Src, UL, PanelTitle } from "./ui";
import { ROLES, TIER_WORDS, money, type Tier } from "./model";
import { useAccounts, useCandidates, useIcps } from "./use-abm";
import { walletOn } from "@/lib/mode";

/** A filled input (BoardUI agent profile recipe). */
export function Field({ label, value, wide }: { label: string; value: string; wide?: boolean }) {
  return (
    <label className={cx("flex min-w-0 flex-col gap-1", wide && "col-span-full")}>
      <span className="px-1 text-body-2-regular text-text-tertiary">{label}</span>
      <input defaultValue={value} className="h-11 min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
    </label>
  );
}

/* ================================================================ Sample plan */

export function SampleView() {
  return (
    <Doc kicker={<span className="flex items-center gap-2"><SampleTag />{t("A plan for a company like yours")}</span>} title={t("Q1 ABM plan · Jan 5 – Mar 31")}>
      <P>{"Goal: 3 new opportunities and $210,000 in pipeline from hospital and bank accounts. 21 target accounts, 2 reps, $500 a month."}</P>
      <H2>{t("Plays by tier")}</H2>
      <UL items={["Tier 1 (8 accounts, 1:1): ads to the buying group, a landing page per account, rep emails, a gift when Interested", "Tier 2 (12 accounts, 2 clusters): a cluster page and cluster ads", "Tier 3 (1 account): ads only"]} />
      <H2>{t("Hand-off rule")}</H2>
      <P>{"Sales ready when 2 or more of the buying group engaged and there's a signal in 14 days."}</P>
      <H2>{t("What needs your yes")}</H2>
      <P>{"Sending, publishing, spending and naming a competitor. Research, signals and scoring run by themselves."}</P>
    </Doc>
  );
}

/* ================================================================ ICP */

export function IcpView({ variant }: { variant?: string }) {
  const { rows: ICPS } = useIcps();
  const patterns = variant?.startsWith("patterns");
  if (variant === "unproven") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("ICP drafts")} sub={t("From fernway.io and 9 won deals · Unproven until 30 deals come in")} />
      {ICPS.map((i) => <Group key={i.id} title={<span>{i.name} <span className="ms-1 text-body-2-regular text-text-secondary">{t("Unproven")}</span></span>}><Row label={t("Who fits")} sub={i.who} /><Row label={t("Titles")} sub={i.titles} /><Row label={t("Size of the market")} value={i.tam.toLocaleString("en-US")} /></Group>)}
      <Card title={t("Save 2 draft ICPs")} footer={<Act label={t("Save 2 draft ICPs")} done={t("Saved 2 draft ICPs · marked Unproven")} />}><Line>{t("They're marked Unproven on every list until enough deals come in.")}</Line></Card>
    </div>
  );
  if (patterns) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("ICP patterns")} sub={t("214 deals · Jan 2025 – Nov 2026 · from HubSpot")} />
      {variant === "patterns-noai" ? <Warn>{t("Connect your AI for the written summary; the numbers still show.")}</Warn>
        : <p className="px-1 text-body-regular text-text-secondary">{t("Hospital groups and banks bring three quarters of your revenue and close fastest. Small insurers rarely buy.")}</p>}
      {[["Hospital groups · 1,000–5,000 people", "41% of revenue · 38-day cycle · win rate 34%", "1,860 such companies · you sell to 22"], ["Regional and national banks · 500–10,000", "33% of revenue · 52-day cycle · win rate 29%", "940 such companies · you sell to 14"], ["Insurers under 500 people", "6% of revenue · 120-day cycle · win rate 9%", "1,180 such companies · exclude?"]].map(([textValue, a, b], i) => (
        <Group key={textValue} title={t("Pattern {value}", { value: i + 1 })}><Row label={textValue} sub={a} /><Row label={t("Size of the market (TAM)")} sub={b} /></Group>
      ))}
    </div>
  );
  const small = variant === "small";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={small ? t("Bank procurement · New England") : t("ICPs for ABM")} sub={small ? t("Edited just now") : t("From Company › ICPs · shared with Outbound")} />
      {small && <Warn>{t("Only 38 companies fit. ABM works best with 50+. Widen size or region? · Widen to the Northeast (+64)")}</Warn>}
      {(small ? [ICPS[1]!] : ICPS).map((i) => (
        <div key={i.id} className="flex flex-col gap-3">
          <Group title={i.name}>
            <Row label={t("Who fits")} sub={i.who} />
            <Row label={t("Titles")} sub={i.titles} />
            <Row label={t("Pains")} sub={i.pains} />
            <Row label={t("Signals")} sub={i.signals} />
          </Group>
          <Group title={t("Size of the market")}>
            <Row label={t("Companies that fit (TAM)")} value={small ? "38" : i.tam.toLocaleString("en-US")} />
            <Row label={t("In your CRM")} value={String(i.crm)} />
            <Row label={t("Win rate · average deal · cycle")} value={`${i.win} · ${i.deal} · ${i.cycle}`} />
            <Row label={t("10 samples")} sub={<span className="flex flex-wrap gap-1.5 pt-1">{i.samples.map((name) => <span key={name} title={name}><Logo name={name} size="xs" /></span>)}</span>} />
          </Group>
          {!small && i.id === "hospital" && <Group title={t("Buying group roles")}>{ROLES.map((r) => <Row key={r} label={r} />)}<Row label={<span className="text-accent-600">{t("+ Add a role")}</span>} /></Group>}
        </div>
      ))}
    </div>
  );
}

/** Large: ICP workbench (pattern cards on the left, the selected one's filled form on the right). */
export function IcpBench({ variant }: { variant?: string }) {
  const [sel, setSel] = useState(0);
  const [marks, setMarks] = useState<Record<number, string>>({});
  const pats0 = [
    { n: "Hospital groups 1,000–5,000 people", line: t("41% of revenue · 38-day cycle · win rate 34%"), tam: "1,860 such companies (TAM) · you sell to 22", st: "Keep" },
    { n: "Regional and national banks", line: t("33% of revenue · 52-day cycle · win rate 29%"), tam: "940 such companies · you sell to 14", st: "Keep" },
    { n: "Insurers under 500 people", line: t("6% of revenue · 120-day cycle · win rate 9%"), tam: "1,180 such companies", st: "Exclude" },
    ...(variant === "huge" ? [
      { n: "Credit unions over 300 people", line: t("5% of revenue · 61-day cycle · win rate 21%"), tam: "610 such companies", st: "Keep" },
      { n: "Children's hospitals", line: t("4% of revenue · 44-day cycle · win rate 31%"), tam: "220 such companies", st: "Keep" },
    ] : []),
  ];
  const pats = pats0.map((x, i) => (marks[i] ? { ...x, st: marks[i]! } : x));
  const p = pats[sel]!;
  const mark = (st: string) => setMarks({ ...marks, [sel]: st });
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("ICP workbench")} sub={variant === "huge" ? t("2,000 deals read in pages · 9 patterns · Exclusions (2) removing 1,420 companies") : t("214 deals · 3 patterns · Exclusions (2) removing 1,420 companies")} right={<Act label={t("Save 2 ICPs")} done={t("Saved 2 ICPs")} />} />
      {variant === "restored" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Restored your unsaved ICP changes.")}</p>}
      <div className="grid gap-4 @3xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <div className="flex flex-col gap-2">
          {pats.map((x, i) => (
            <button key={x.n} type="button" onClick={() => setSel(i)} className={cx("flex cursor-pointer flex-col gap-1 rounded-2xl border-2 p-3 text-start transition-colors", i === sel ? "border-accent-500 bg-background-primary-default" : "border-transparent bg-background-secondary-default hover:bg-background-secondary-hover")}>
              <span className="flex items-center gap-2"><span className="min-w-0 flex-1 text-body-medium text-text-primary">{x.n}</span><span className={cx("text-body-2-regular", x.st === "Exclude" ? "text-text-secondary" : "text-text-tertiary")}>{x.st}</span></span>
              <span className="text-body-2-regular text-text-secondary">{x.line}</span>
              <span className="text-body-2-regular text-text-tertiary">{x.tam}</span>
            </button>
          ))}
          {variant === "huge" && <button type="button" className="min-h-11 cursor-pointer px-1 text-start text-body-medium text-accent-600 hover:underline">{t("Show 4 more")}</button>}
        </div>
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4">
          <div className="flex flex-wrap items-center gap-2"><p className="min-w-0 flex-1 text-headline-medium text-text-primary">{p.n}</p><Primary label={p.st === "Keep" ? t("Exclude") : t("Keep")} variant="secondary" onClick={() => mark(p.st === "Keep" ? "Exclude" : "Keep")} />{sel < pats.length - 1 && <Primary label={t("Merge with the next")} variant="ghost" onClick={() => mark("Merge with the next")} />}<Primary label={t("Split in two")} variant="ghost" onClick={() => mark("Split in two")} /></div>
          <div className="grid grid-cols-1 gap-3 @xl:grid-cols-2">
            <Field label={t("Industries")} value={sel === 1 ? "Banking, credit unions" : sel === 2 ? "Insurance" : "Hospitals and health systems"} />
            <Field label={t("Company size")} value={sel === 2 ? "Under 500" : sel === 1 ? "500–10,000" : "1,000–5,000"} />
            <Field label={t("Region")} value="United States" />
            <Field label={t("Titles")} value={sel === 1 ? "CPO, VP Procurement, GC" : "General Counsel, Director of Legal Ops, CFO"} />
            <Field label={t("Tech")} value="Uses DocuSign or no CLM" />
            <Field label={t("Signals")} value="New CFO or GC, hiring contract managers" />
            <Field label={t("Pains")} value="Contract backlog, renewal misses, audit prep" wide />
          </div>
          <div className="flex flex-col gap-1 rounded-xl bg-background-primary-default px-3 py-2">
            <KV k="Companies that fit (TAM)" v={sel === 2 ? "1,180" : sel === 1 ? "940" : "1,860"} />
            <KV k="Exclusions" v="competitors 4 · partners 6 · customers 31" />
          </div>
        </div>
      </div>
    </div>
  );
}

/* ================================================================ Candidate accounts, mapping */


export function CandidatesView({ variant }: { variant?: string }) {
  const huge = variant === "huge";
  const live = variant === "live";
  const { rows } = useCandidates(huge ? "huge" : live ? "live" : undefined);
  const { rows: all } = useCandidates();
  const [kept, setKept] = useState<Set<string>>(() => new Set(all.filter((c) => !c.flag).slice(0, 21).map((c) => c.id)));
  const [f, setF] = useState("All");
  const { openArtifact } = useFrame();
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Candidate accounts")} /><Skeleton rows={5} /></div>;
  const agree = variant === "agree";
  const shown = rows.filter((c) => f === "All" || (f === "Kept" ? kept.has(c.id) : f === "Dropped" ? !kept.has(c.id) : f === "Flagged" ? !!c.flag : true));
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Candidate accounts")} sub={huge ? t("1,240 from HubSpot · 380 fit an ICP") : live ? t("Checking fit · 18 of 25…") : t("25 found · {size} kept", { size: kept.size })} right={!live && !huge ? <Primary label={t("Keep {size}", { size: kept.size })} onClick={() => openArtifact("accounts:tiers")} /> : huge ? <Primary label={t("Keep the 380 that fit")} onClick={() => openArtifact("accounts:tiers")} /> : undefined} />
      {!live && <Chips label={t("Show")} items={huge ? [msg("All"), msg("Fit an ICP"), msg("Don't fit")] : [msg("All"), msg("Kept"), msg("Dropped"), msg("Flagged")]} value={f} onChange={setF} />}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {shown.map((c) => {
          const on = kept.has(c.id);
          return (
            <div key={c.id} className="group flex min-h-[60px] flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0 sm:flex-row sm:items-center sm:gap-3">
              <span className="flex min-w-0 flex-1 items-center gap-2.5">
                {!huge && !live && <Checkbox aria-label={t("Keep {name}", { name: c.name })} isSelected={on} onChange={(v) => { const n = new Set(kept); if (v) n.add(c.id); else n.delete(c.id); setKept(n); }} />}
                <AccountName name={c.name} sub={t("{icp} · {why}", { icp: c.icp, why: c.why })} />
              </span>
              <span className="flex min-w-0 flex-col sm:w-56 sm:text-end">
                <span className="text-body-2-regular text-text-secondary"><span className="tabular-nums">{t("Fit {fit}", { fit: c.fit })}</span>{c.flag ? <span className="text-text-secondary"> · {c.flag}</span> : ""}</span>
                <span className="truncate text-body-2-regular text-text-tertiary">{agree && c.agree ? c.agree : c.signals}</span>
              </span>
            </div>
          );
        })}
        {live && <div className="flex items-center gap-2 py-3 pe-3 text-body-2-regular text-text-tertiary"><span className="size-2 motion-safe:animate-pulse rounded-full bg-accent-500" />{t("7 more being checked")}</div>}
        {huge && <p className="py-3 pe-3 text-body-2-regular text-text-tertiary">{t("1–50 of 1,240 ·")} <button type="button" className="text-accent-600 hover:underline">{t("Next 50")}</button></p>}
      </div>
      {agree && <p className="px-1 text-body-2-regular text-text-tertiary">{"Agreement: Marcus agreed 9 · dropped 1 · Priya hasn't answered (10) ·"} <button type="button" className="text-accent-600 hover:underline">{t("Mark agreed with sales")}</button></p>}
    </div>
  );
}

export function MappingView({ variant }: { variant?: string }) {
  const none = variant === "nocolumn";
  const cols: [string, string, string][] = none ? [["Column A", "Name of the account?", "Brightwell Health System"], ["Column B", "?", "brightwellhealth.org"], ["Column C", "?", "Marcus"]] : [["Company", "Account name", "Brightwell Health System"], ["Website", "Domain", "brightwellhealth.org"], ["Owner", "Rep", "Marcus"], ["Tier", "Tier", "1"], ["Notes", "Skip", "met at HLTH"]];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Column mapping")} sub={t("targets-q1.xlsx · 136 rows")} right={<Primary label={t("Use this mapping")} disabled={none} title={none ? t("Pick the company column first") : undefined} />} />
      {none && <Warn>{t("That file has no company column. Which column is the company?")}</Warn>}
      <Group title={none ? t("Pick the company column") : t("My guess")}>
        {cols.map(([a, b, s]) => (
          <Row key={a} label={a} sub={t("e.g. {s}", { s: s })}>
            <select aria-label={t("{a} becomes", { a: a })} defaultValue={b} className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default lg:h-9">
              {["Account name", "Domain", "Rep", "Tier", "Skip", b].filter((v, i, x) => x.indexOf(v) === i).map((o) => <option key={o}>{o}</option>)}
            </select>
          </Row>
        ))}
      </Group>
      {!none && <Group title={t("Checks")}><Row label={t("Rows with a website")} value="24 of 136" /><Row label={t("Rows without one")} sub={t("Find them · $1.12 (how sure, shown per row) · or skip those rows")} value="112" /><Row label={t("Duplicates (same domain)")} value="6" /></Group>}
    </div>
  );
}

/* ================================================================ Goal */

export function GoalView({ variant }: { variant?: string }) {
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Goal")} sub={t("Q1 · Jan 5 – Mar 31")} />
      <Group title={t("Goal")}><Row label={t("Opportunities")} value="3" /><Row label={t("Pipeline")} value="$210,000" /><Row label={t("Dates")} value="Jan 5 – Mar 31" /></Group>
      <Group title={t("Budget · $500 a month")}>
        <Row label={t("Research, people, signals")} sub={walletOn() ? t("From your wallet") : t("On your own account")} value="$18" />
        <Row label={t("LinkedIn ads")} sub={walletOn() ? t("Paid to LinkedIn, not your wallet") : t("Paid to LinkedIn")} value="$400" />
        <Row label={t("Gifts, up to $60 each")} sub={t("On your Goody account")} value="$82" />
      </Group>
      <Group title={t("Channels, reps, exclusions")}>
        <Row label={t("Channels")} sub={t("LinkedIn ads, rep email, gifts")} />
        <Row label={t("Reps")} sub={"Marcus Reed (hospitals), Priya Nair (banks)"} />
        <Row label={t("Exclusions")} sub={t("Competitors 4 · partners 6 · customers 31")} />
      </Group>
      {variant === "unrealistic" ? <Warn>{t("At your rates, 21 accounts give about 1.4 opportunities. Add 24 accounts · $0.76 · Lower the goal to 2 · Keep it")}</Warn>
        : <p className="px-1 text-body-2-regular text-text-tertiary">{t("3 opportunities usually needs ~45 target accounts at your rates; you have 21.")}</p>}
    </div>
  );
}

/* ================================================================ Account plan (Ghost document, review 1) */

export function PlanView({ variant }: { variant?: string }) {
  const { state } = useFrame();
  const { rows: ACCOUNTS } = useAccounts();
  if (variant === "loading") return <Skeleton rows={6} />;
  const diff = variant === "diff";
  const huge = variant === "huge";
  const side = (
    <>
      <Group title={t("Versions")}><Row label={t("v2 · today")} sub={diff ? t("Budget $500 → $300 (not applied)") : t("Tier 3 ads added")} /><Row label={t("v1 · Dec 4")} sub={t("First draft")} /></Group>
      <Group title={t("Agreed by sales")}>{variant === "comments" ? <Row label={"Jordan Lee"} sub={t("Asked to agree · 3:10 pm")} value={t("Waiting")} /> : <Row label={t("Not agreed with sales")} sub={"Optional · Send the plan to Jordan to agree"} />}</Group>
      <Group title={t("Comments")}>{variant === "comments" ? <><Row label={"Jordan"} sub={"“Can Tier 1 include Kestrel? Marcus is close.”"} /><Row label={"Jordan"} sub={t("“Hand-off rule looks right.”")} /></> : <Row label={t("No comments yet")} />}</Group>
    </>
  );
  const hl = (on: boolean, textValue: string) => <span className={cx(on && "rounded bg-background-tertiary-hover px-0.5 underline decoration-text-tertiary underline-offset-4")}>{textValue}</span>;
  return (
    <Doc kicker={diff ? t("Account plan · showing your change (not applied)") : t("Account plan · Draft · review 1")} title={t("Q1 ABM plan · Jan 5 – Mar 31")} side={state.expanded ? side : undefined} wide>
      {variant === "connect" && <Warn>{t("LinkedIn Ads: connect when you make the first ad. The plan still approves.")}</Warn>}
      <H2>{t("Goal")}</H2>
      <P>{"3 new opportunities and $210,000 in pipeline from hospitals and banks by Mar 31."} {diff ? hl(true, "Forecast 2.1 → 1.6 opportunities.") : "Forecast 2.1 opportunities at today's rates."}</P>
      <H2>{t("Target accounts")}</H2>
      <P>{t("{value} accounts, by source: HubSpot 9 · spreadsheet 0 · found 12.", { value: huge ? "421" : "21" })}</P>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {ACCOUNTS.filter((a) => a.tier === 1).map((a) => <Row key={a.id} label={<AccountName id={a.id} sub={t("Tier 1 · {owner} · fit: {icp}", { owner: a.owner, icp: a.icp })} />} />)}
        <Row label={t("Tier 2 · Hospital groups (6)")} sub={"Harbor Point, Cedar Ridge, Northgate, Bayview, Sterling Point, +1"} />
        <Row label={t("Tier 2 · Regional banks (6)")} sub={"Summit Valley, First Fairway, Riverbend, Kestrel, Pellam, +1"} />
        <Row label={t("Tier 3 · {accounts}", { accounts: tn(huge ? 400 : 1, "{count} account", "{count} accounts") })} value={<button type="button" className="text-body-medium text-accent-600 hover:underline">{t("Show")}</button>} />
      </div>
      <H2>{t("Plays by tier")}</H2>
      <UL items={["Tier 1: ads to the buying group, a landing page per account, rep emails, a gift when Interested", "Tier 2: a cluster landing page and cluster ads", <span key="t3">{t("Tier 3:")} {diff ? hl(true, t("ads pause from Feb 1")) : t("ads only")}</span>]} />
      <H2>{t("Hand-off rule")}</H2>
      <P>{"Sales ready when 2 or more of the buying group engaged and a signal in 14 days."} <a href="?state=scoring-email&open=scoring:email&x=1" className="text-accent-600 hover:underline">{t("Scoring & stages")}</a></P>
      <H2>{t("Budget by month")}</H2>
      <div className="overflow-x-auto rounded-2xl bg-background-secondary-default px-4 py-2">
        <table className="w-full min-w-[420px] text-body-regular">
          <thead><tr className="text-body-2-regular text-text-tertiary"><th className="py-1.5 text-start font-normal">{t("Paid from")}</th>{["Jan", "Feb", "Mar"].map((m) => <th key={m} className="py-1.5 text-end font-normal">{m}</th>)}</tr></thead>
          <tbody className="tabular-nums text-text-primary">
            <tr className="border-t border-separator-border"><td className="py-2">{walletOn() ? t("Wallet (research, people, signals)") : t("Research, people, signals")}</td><td className="text-end">$18</td><td className="text-end">$18</td><td className="text-end">$18</td></tr>
            <tr className="border-t border-separator-border"><td className="py-2">{t("LinkedIn (ads)")}</td><td className="text-end">$400</td><td className="text-end">{diff ? hl(true, "$240") : "$400"}</td><td className="text-end">{diff ? hl(true, "$240") : "$400"}</td></tr>
            <tr className="border-t border-separator-border"><td className="py-2">{t("Goody (gifts)")}</td><td className="text-end">$82</td><td className="text-end">{diff ? hl(true, "$0") : "$82"}</td><td className="text-end">{diff ? hl(true, "$0") : "$82"}</td></tr>
          </tbody>
        </table>
      </div>
      <H2>{t("What needs your yes")}</H2>
      <P>{"Sending emails, publishing pages, starting or raising ad spend, gifts, and naming a competitor."}</P>
      <H2>{t("What runs by itself")}</H2>
      <P>{"Research, signals, scoring and stage moves. Each move says why and can be undone."}</P>
      {variant === "comments" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{"Jordan commented on Target accounts: “Can Tier 1 include Kestrel? Marcus is close.”"}</p>}
    </Doc>
  );
}

/* ================================================================ First run */

export function FirstRunView({ variant }: { variant?: string }) {
  const done = variant === "done";
  const steps: [string, string, boolean][] = [["Researching 21 accounts", "21 of 21", true], ["Mapping buying groups", done ? "61 of 74 found · 13 gaps" : "61 of 74", done], ["First signals check", done ? "9 signals" : "waiting", done], ["Engagement scores", done ? "21 scored" : "waiting", done], ["Stages set", done ? "11 Target · 6 Aware · 3 Interested · 1 Sales ready" : "waiting", done], ["Drafts on your AI", done ? "8 landing pages · 2 ad sets" : "waiting", done]];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("First run")} sub={done ? t("Done · $3.84") : t("Running · $2.10 so far")} />
      <Group>{steps.map(([textValue, n, d], i) => <Row key={textValue} label={<span className="flex items-center gap-2">{d ? <RiCheckLine className="size-4 text-text-tertiary" aria-hidden /> : i === 1 ? <span className="size-2 motion-safe:animate-pulse rounded-full bg-accent-500 motion-reduce:animate-none" /> : <span className="size-2 rounded-full bg-background-tertiary-hover" />}{textValue}</span>} value={<span className="text-body-2-regular text-text-secondary">{n}</span>} />)}</Group>
      <Group title={t("What's appearing")}>
        {[["brightwell", "4 of 5 buying group found · 2 signals"], ["ardent", "5 of 5 found · new GC"], ["willow", "84 people found · 10 picked"], ["meridian", "4 of 5 found · pricing visits"], ["orchard", "3 of 5 found"]].map(([id, textValue]) => <Row key={id} label={<AccountName id={id} sub={textValue} />} />)}
      </Group>
    </div>
  );
}

/* ================================================================ Plays */

export function PlaysView() {
  const { openArtifact } = useFrame();
  const plays: [string, string, string, string, boolean][] = [
    ["Ads to the buying group", "8 accounts · LinkedIn", "$40/day on LinkedIn", "You start and raise spend", true],
    ["A landing page per account", "8 pages · your AI writes", "", "You approve each page", true],
    ["Rep emails by role", "One per person · from the rep", "", "You or the rep approves", true],
    ["Gift when Interested", "Book or coffee · your Goody account", "Up to $60 each", "You approve each gift", false],
  ];
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Plays for Tier 1")} sub={t("8 accounts · open a play to change its steps, timing and messages")} right={<Primary label={t("Edit a play")} variant="secondary" onClick={() => openArtifact("play", { expand: true })} />} />
      <Group>
        {plays.map(([textValue, r, c, a, on]) => (
          <Row key={textValue} label={textValue} sub={[r, c, a].filter(Boolean).join(" · ")}><Toggle label={textValue} on={on} /></Row>
        ))}
      </Group>
    </div>
  );
}

/** A play's steps for the kit's RecipeEditor (one way to edit any recipe: steps left, settings right, test, versions). */
export const PLAY_STEPS: RecipeStep[] = [ // data-ok: the play editor's step template (product config)
  { id: "research", name: "Research", line: msg("Why now, per account"), price: "$0.12 an account", fields: [{ kind: "select", id: "depth", label: msg("Depth"), value: "News, hires and tech", options: ["News only", "News, hires and tech", "Everything, with sources"] }] },
  { id: "group", name: "Find the buying group", line: msg("Roles you pick; ABM's own tool order"), price: "$0.40 a person", fields: [{ kind: "select", id: "roles", label: msg("Roles"), value: "All 5 roles", options: ["All 5 roles", "Champion and economic buyer", "Champion only"] }] },
  { id: "ads", name: "Ads", line: msg("LinkedIn, to the buying group"), price: "$40 a day", fields: [{ kind: "select", id: "format", label: msg("Format"), value: "Single image", options: ["Single image", "Document", "Video"] }, { kind: "split", id: "msg", label: msg("Message A / Message B"), a: "Renewals without the email chase", b: "Every clause in one place", share: 50 }, { kind: "text", id: "budget", label: msg("Daily budget"), value: "$40" }] },
  { id: "page", name: "Landing page", line: msg("One page per account, your AI writes"), fields: [{ kind: "select", id: "look", label: msg("Look"), value: "Calm product page", options: ["Calm product page", "Case study", "Short form"] }] },
  { id: "email", name: "Rep email", line: msg("From the account's rep, by role"), fields: [{ kind: "spintax", id: "subject", label: msg("Subject"), value: "{A quick idea for|Renewals at} {company}" }, { kind: "spintax", id: "open", label: msg("Opening"), value: "{Hi|Hello} {first name}, {saw|noticed} {company} is hiring in legal ops." }] },
  { id: "gift", name: "Gift", line: msg("When the account turns Interested"), price: "Up to $60 each", fields: [{ kind: "select", id: "when", label: msg("When"), value: "Turns Interested", options: ["Turns Interested", "Turns Sales ready", "Never"] }, { kind: "select", id: "gift", label: msg("Gift"), value: "Book or coffee", options: ["Book or coffee", "Team lunch", "Swag box"] }] },
];

export function PlayView() {
  const { rows: ACCOUNTS } = useAccounts();
  return (
    <div className="flex flex-col gap-4">
      <RecipeEditor name="Ads to the buying group · Tier 1" steps={PLAY_STEPS} testPrice="$4.80"
        versions={[{ id: "v3", label: t("v3 · on"), when: "Dec 4", by: "Sarah" }, { id: "v2", label: t("v2"), when: "Nov 20", by: "Sarah" }, { id: "v1", label: t("v1"), when: "Nov 3", by: "Our team" }]}
        sample={ACCOUNTS.filter((a) => a.tier === 1).map((a) => a.name)} />
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Saving makes a new version; accounts already in the play move to it at their next step.")}</p>
    </div>
  );
}

/* ================================================================ Re-pick (quarter end) */

export function RepickView() {
  const [keep, setKeep] = useState<Record<string, boolean>>({});
  const { rows: ACCOUNTS } = useAccounts();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Re-pick for Q2")} sub={t("21 accounts · keep with a new angle, or drop for next quarter")} />
      <Group>
        {ACCOUNTS.filter((a) => !a.flag).slice(0, 12).map((a) => {
          const k = keep[a.id];
          return (
            <Row key={a.id} label={<AccountName id={a.id} sub={t("{stage} · score {score} · {value}", { stage: a.stage, score: a.score, value: a.score > 30 ? "keep: engaged" : "drop: nothing in 13 weeks" })} />}>
              {k === undefined ? <span className="flex gap-1"><Primary label={t("Keep")} variant="secondary" onClick={() => setKeep({ ...keep, [a.id]: true })} /><Primary label={t("Drop")} variant="ghost" onClick={() => setKeep({ ...keep, [a.id]: false })} /></span> : <Done onUndo={() => { const n = { ...keep }; delete n[a.id]; setKeep(n); }}>{k ? t("Kept") : t("Dropped")}</Done>}
            </Row>
          );
        })}
      </Group>
    </div>
  );
}

export const tierWords = (textValue: Tier) => tx(TIER_WORDS[textValue]);
export { money, Src };
