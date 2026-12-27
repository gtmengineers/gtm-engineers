"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM screens: Home, Command Center, the Stage card and Journey on the account page, Stage changes, Hand-offs, and
// Journey stages (the rules, preview, a test on last quarter, versions). Everything reads lib/abm-engine.ts.
import { AbmNextBar, AbmWorking } from "./next-step";
import Link from "next/link";
import { Fragment, useEffect, useState } from "react";
import { Icon } from "@/components/icons";
import { isLive } from "@/lib/mode";
import { Empty, Glyph, List, Row, Section, Stat, Stats, Status } from "@/components/ui";
import { STAGES, STAGE_LABEL, STAGE_RULE, WEEKS, handoffBrief, handoffLine, justStarted, quarterWeek, counts, daysInStage, fmtDay, fmtWhen, isStuck, missingRoles, movedIn, movedThisWeek, pipeline, rolesFilled, type Account, type AbmFlow, type Stage } from "@/lib/abm-flow";
import { KIND_LABEL, backtest, closeToMoving, couldSlipIn, heat, heatWord, lines, preview, score, scoreWord, toMoveOn, whyHere, type Cond, type Rules } from "@/lib/abm-engine";
import { spendPace } from "./ads";
import { flow, unseen, useAbmFlow } from "@/lib/abm-flow-store";
import { FirstSteps } from "./tour";
import { KV } from "./account";
import { Frame, Logo, SourceLink, Src, StagePill } from "./ui";
import { AgentHomeHead, type StartCard } from "@/components/agent-home";
import { TurnList } from "@/components/turn-list";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";

const TICK: Record<Cond["state"], [string, string]> = { ok: ["✓", "var(--ok)"], half: ["◐", "var(--wn)"], no: ["○", "var(--n400)"] };
const CondRow = ({ c }: { c: Cond }) => <div className="row small" style={{ gap: 8, flexWrap: "nowrap", alignItems: "baseline" }}><b style={{ color: TICK[c.state][1], width: 12, flex: "none" }}>{TICK[c.state][0]}</b><span style={{ flex: 1, minWidth: 0 }}>{tx(c.text)}{c.note && <span className="dim"> · {tx(c.note)}</span>}</span></div>;
const Name = ({ a, tab }: { a: Account; tab?: string }) => <span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo a={a} /><Link className="lnk" href={`/abm/accounts/${a.id}${tab ? `?tab=${tab}` : ""}`}>{a.name}</Link></span>;

/** Pace to the quarter's goal: one rule everywhere. Ahead of the line is on pace; behind it is "too early
 *  to tell" while more than half the quarter is left, and "behind" after that. */
export function pace(s: AbmFlow) {
  const c = counts(s); const have = c.opportunity + c.won, goal = s.plan.goal.opps, week = quarterWeek(s), should = (goal * week) / WEEKS;
  const left = Math.max(0, goal - have), wl = WEEKS - week, every = Math.max(1, Math.round(wl / Math.max(1, left)));
  const state: "on" | "early" | "behind" = have >= goal || have >= Math.floor(should) ? "on" : justStarted(s) || wl * 2 > WEEKS ? "early" : "behind";
  const word = state === "on" ? t("On pace") : state === "early" ? t("Too early to tell") : t("Behind pace");
  const tone = state === "on" ? ("good" as const) : state === "behind" ? ("bad" as const) : undefined;
  if (justStarted(s)) return { have, goal, ok: state !== "behind", state, word, tone, note: t("Started this week · {left} to go by {to}", { left, to: s.plan.to }) };
  return { have, goal, ok: state !== "behind", state, word, tone, note: t("{word} · {value2} · week {week} of {WEEKS}", { word, value2: left ? t("{left} more in {wl} weeks, about {value3}", { left, wl, value3: every === 1 ? "1 a week" : `1 every ${every} weeks` }) : "goal reached", week, WEEKS }) };
}
export function Pace() { const s = useAbmFlow(); const p = pace(s);
  if (!p.goal) return <Stat label={t("Opportunities against the goal")} value={p.have} note={t("No goal set yet")} href="/abm/setup" />;
  return <Stat label={t("Opportunities against the goal")} value={`${p.have} of ${p.goal}`} note={p.note} tone={p.tone} href="/abm/results" />; }

// Home: the title says what needs you, the numbers under it, the picture cards one row of 5 (done ones hidden), then
// Your turn and Hot this week side by side, all on the first screen.
type AbmCard = StartCard & { done?: (s: AbmFlow) => boolean };
// In the order a program runs: each card says its step; done ones fold away. No two cards open the same page.
const ABM_START: AbmCard[] = [
  { href: "/abm/list", icon: "target", label: msg("Plan your accounts"), line: msg("Find companies, agree them with sales"), cta: msg("Add accounts"), img: "/cards/abm-accounts.jpg" },   // always here: the list is planned and topped up from it
  { href: "/abm/people?show=missing", icon: "users", label: msg("Complete buying committees"), line: msg("Find the missing decision-makers"), cta: msg("Find people"), img: "/cards/abm-committee.jpg", done: (s) => s.accounts.length > 0 && s.accounts.every((a) => missingRoles(a).length === 0) },
  { href: "/abm/ads?new=1", icon: "megaphone", label: msg("Launch LinkedIn ABM ads"), line: msg("One campaign per buying stage"), cta: msg("Set up ads"), img: "/cards/abm-ads.jpg", done: (s) => s.campaigns.some((c) => c.status === "live") },
  { href: "/abm/creatives", icon: "image", label: msg("Make personalized ads"), line: msg("One-to-one ads for your biggest accounts"), cta: msg("Make ads"), img: "/cards/abm-personal-ads.jpg", done: (s) => s.accounts.filter((a) => a.priority === "1:1").every((a) => s.creatives.some((c) => c.accountId === a.id)) && s.accounts.some((a) => a.priority === "1:1") },
  { href: "/abm/pages/new", icon: "globe", label: msg("Build one-to-one pages"), line: msg("A page for each top account"), cta: msg("Build pages"), img: "/cards/abm-pages.jpg", done: (s) => s.accounts.filter((a) => a.priority === "1:1").every((a) => s.pages.some((p) => p.accountId === a.id)) && s.accounts.some((a) => a.priority === "1:1") },
  { href: "/abm/plays", icon: "zap", label: msg("Check what the plays do"), line: msg("The steps ABM runs at each stage"), cta: msg("Open plays"), img: "/cards/abm-plays.jpg", done: (s) => s.plays.some((p) => p.on) },
  { href: "/abm/handoffs", icon: "send", label: msg("Hand hot accounts to sales"), line: msg("Briefs ready for your reps"), cta: msg("Open hand-offs"), img: "/cards/abm-handoffs.jpg", done: (s) => !s.accounts.some((a) => a.handoff && !a.handoff.accepted) && !s.accounts.some((a) => a.stage === "sales" && !a.handoff) },
  { href: "/abm/weekly", icon: "calendar", label: msg("Run the weekly ABM review"), line: msg("What moved, what's stuck"), cta: msg("Start review"), img: "/cards/abm-weekly.jpg" },   // always here: Weekly review lives on Overview
];
export function AbmToday() {
  const s = useAbmFlow(); const r = s.rules!;
  // Worth acting on: real findings only, never "a research check ran".
  // Only facts from the last 90 days, never "who we found" lines.
  const real = (f?: Account["findings"][number]) => !!f && Date.now() - new Date(f.at).getTime() < 90 * 864e5 && !/^Research check from|^First research check done|^Found |^No .* found/.test(f.title);
  const worth = s.accounts.filter((a) => unseen(a) > 0 && real(a.findings[0])).slice(0, 3);
  const jobs = s.accounts.flatMap((a) => a.people.filter((p) => p.joined && p.role !== "Champion" && Date.now() - new Date(p.joined.at).getTime() < 45 * 864e5).map((p) => ({ a, p })));
  const p = pace(s); const sp = spendPace(s);
  const hot = s.accounts.filter((a) => heat(r, a).hot).sort((x, y) => heat(r, y).now - heat(r, x).now);
  const [allCards, setAllCards] = useState(false);
  const open = ABM_START.filter((c) => !c.done?.(s)); const doneN = ABM_START.length - open.length;
  const cards = allCards ? ABM_START : open.slice(0, 5);
  const more = allCards ? 0 : ABM_START.length - cards.length;
  return (
    <div className="abmhome">
      <AgentHomeHead agent="abm" name="ABM" idle={t("ABM is working on your {length} accounts", { length: s.accounts.length })} clear={t("Anything that needs you shows up here")} />
      <AbmNextBar />
      <AbmWorking />
      {cards.length > 0 && <section className="ah-sec" aria-label={t("Start something")}>
        <div className="ah-lab"><h2>{t("Start something")}</h2><span className="row small" style={{ gap: 12 }}>{doneN > 0 && !allCards && <span className="dim">{t("{doneN} done, hidden", { doneN })}</span>}
          {(more > 0 || allCards) && <button className="linkbtn small" aria-expanded={allCards} onClick={() => setAllCards(!allCards)}>{allCards ? t("Show fewer") : t("Show {more} more", { more })}</button>}</span></div>
        <ul className="ah-grid">{cards.map((a) => (
          <li key={a.href + a.label} className="ah-tc">
            <Link href={a.href} className="ah-tclink">
              <span className="ah-tcpic ah-scpic" style={{ ["--t" as string]: "var(--ag-abm)" }}>{a.img ? <img src={a.img} alt="" /> : <Icon name={a.icon} size={26} />}<i className="ah-stepno" title={t("Step in an ABM program")}>{ABM_START.indexOf(a) + 1}</i></span>
              <span className="ah-tcbody"><b title={tx(a.label)}>{tx(a.label)}</b><small title={tx(a.line)}>{tx(a.line)}</small><span className="ah-go">{a.cta ? tx(a.cta) : t("Start")}</span></span>
            </Link>
          </li>))}
        </ul>
      </section>}
      {/* The same order as every Overview: cards, the shared Your turn list, then the numbers. */}
      <TurnList agent="abm" max={4} />
      <Stats>
        <Stat label={t("Plays running")} value={s.plays.filter((x) => x.on).length} note={tn(s.accounts.length, "{count} account on the list", "{count} accounts on the list")} href="/abm/plays" />
        <Stat label={t("Campaigns live")} value={s.campaigns.filter((c) => c.status === "live").length} note={sp.state === "ok" ? t("${value1} of ${value2}", { value1: sp.spend.toLocaleString("en-US"), value2: sp.budget.toLocaleString("en-US") }) : t("{value1} pace: ${value2} of ${value3}", { value1: sp.state === "under" ? "Under" : "Over", value2: sp.spend.toLocaleString("en-US"), value3: sp.budget.toLocaleString("en-US") })} tone={sp.state === "ok" ? undefined : "bad"} href="/abm/ads" />
        <Stat label={t("Opportunities")} value={`${p.have} of ${p.goal}`} note={t("{word} · ${value2}k pipeline", { word: p.word, value2: Math.round(pipeline(s) / 1000) })} tone={p.tone} href="/abm/results" />
        <Stat label={t("Moved this week")} value={s.accounts.filter(movedThisWeek).length} note={t("accounts moved a stage")} href="/abm/changes" />
      </Stats>
      <FirstSteps />
      {hot.length > 0 && <div className="abmhome-2">
        <Section title={<>{t("Hot this week")} {hot.length > 0 && <span className="dim" style={{ fontWeight: 400 }}>{hot.length}</span>}</>} action={<Link className="lnk small" href="/abm/accounts?show=hot">{t("See all")}</Link>}>
          {hot.length ? <List>{hot.slice(0, 4).map((a) => <Row key={a.id} icon={<Logo a={a} size={20} />} title={<>{a.name} <span className="dim" style={{ fontWeight: 400 }}>· {tx(STAGE_LABEL[a.stage])}</span></>} meta={heatWord(heat(r, a))} href={`/abm/accounts/${a.id}?tab=journey`} right={<Link className="lnk small" href={`/abm/accounts/${a.id}?tab=journey`}>{t("See why")}</Link>} />)}</List>
            : null}
        </Section>
      </div>}
      <div className="col" style={{ gap: 24, marginTop: 24 }}>
        {sp.state !== "ok" && <Section title={t("Budget")}><List><Row icon={<Status tone="warn">{""}</Status>} title={t("Ad spend is {state} pace", { state: sp.state })} meta={t("${value1} spent, ${value2} expected by now · live campaigns spend ${daily} a day", { value1: sp.spend.toLocaleString("en-US"), value2: sp.expected.toLocaleString("en-US"), daily: sp.daily })} href="/abm/ads" right={<Link className="btn small" href="/abm/ads">{t("Open campaigns")}</Link>} /></List></Section>}
        {(worth.length > 0 || jobs.length > 0) && <Section title={<>{t("Worth acting on")} <span className="dim" style={{ fontWeight: 400 }}>{worth.length + jobs.length}</span></>}><List>
          {jobs.map(({ a, p: x }) => <Row key={x.id} icon={<Logo a={a} size={20} />} title={t("{name} joined {nameValue} from {from}", { name: x.name, nameValue: a.name, from: x.joined!.from })} meta={x.joined!.usedUs ? t("Used you there · people who used you before often become champions") : t("New in the buying group")} href={`/abm/people/${x.id}`} right={<Link className="btn small" href={`/abm/people/${x.id}`}>{t("Open")}</Link>} />)}
          {worth.map((a) => <Row key={a.id} icon={<Src k={a.findings[0]!.source} sm />} title={`${a.name}: ${a.findings[0]!.title}`} meta={a.findings[0]!.why || a.findings[0]!.detail || ""} href={`/abm/accounts/${a.id}?tab=research`} right={<span className="row" style={{ gap: 8 }}><SourceLink url={a.findings[0]!.url} /><Link className="btn small" href={`/abm/accounts/${a.id}?tab=research`}>{t("Open")}</Link></span>} />)}</List></Section>}
      </div>
    </div>
  );
}

// ---- Command Center: the stages, then what needs doing in the one you pick ---------------------------------------------
type Card = { n: number; title: string; d: string; ids: string[]; btn: string; href?: string; act?: () => void };
function cardsFor(s: ReturnType<typeof useAbmFlow>, st: Stage, owner = "all"): Card[] {
  const r = s.rules!; const L = s.accounts.filter((a) => a.stage === st && (owner === "all" || a.owner === owner)); const ids = (xs: Account[]) => xs.map((a) => a.id);
  const hot = L.filter((a) => heat(r, a).hot);
  const hotCard: Card = { n: hot.length, title: t("Hot this week"), d: t("Twice their usual weekly engagement, with or without a stage move."), ids: ids(hot), btn: "" };
  const noGroup = L.filter((a) => rolesFilled(a) === 0), noEb = L.filter((a) => missingRoles(a).includes("Economic buyer"));
  const stuck = L.filter(isStuck), close = L.filter((a) => closeToMoving(r, a));
  const inLive = new Set(s.campaigns.filter((c) => c.status === "live").flatMap((c) => (c.accountId ? [c.accountId] : s.accounts.filter((a) => a.stage === c.stage).map((a) => a.id))));
  const notAds = L.filter((a) => !inLive.has(a.id));
  const find = (xs: Account[]) => () => xs.forEach((a) => { const m = missingRoles(a)[0]; if (m) flow.findPerson(a.id, m); });
  switch (st) {
    case "target": return [hotCard, { n: noGroup.length, title: t("No buying group yet"), d: t("The play finds 3–5 people per account."), ids: ids(noGroup), btn: t("Find people"), act: find(noGroup) },
      { n: notAds.length, title: t("Not in a live campaign"), d: t("Their stage’s campaign isn’t running."), ids: ids(notAds), btn: t("Open campaigns"), href: "/abm/ads" },
      { n: L.filter((a) => !(a.signals ?? []).length).length, title: t("No signal yet"), d: t("Decide at next quarter's list review."), ids: ids(L.filter((a) => !(a.signals ?? []).length)), btn: t("Plan the next list"), href: "/abm/list" }];
    case "aware": return [hotCard, { n: L.filter((a) => (a.signals ?? []).length <= 1).length, title: t("Only one person engaged"), d: t("More people means it moves faster."), ids: ids(L.filter((a) => (a.signals ?? []).length <= 1)), btn: t("Find people"), act: find(L.filter((a) => (a.signals ?? []).length <= 1)) },
      { n: stuck.length, title: t("Stuck: 30 days without moving"), d: t("The play isn’t landing."), ids: ids(stuck), btn: t("Open the play"), href: "/abm/plays" },
      { n: close.length, title: t("Close to Interested"), d: t("One condition left."), ids: ids(close), btn: t("See why"), href: close[0] ? `/abm/accounts/${close[0].id}` : undefined }];
    case "interested": return [hotCard, { n: close.length, title: t("Close to Sales working"), d: t("One condition left each."), ids: ids(close), btn: t("See why"), href: close[0] ? `/abm/accounts/${close[0].id}` : undefined },
      { n: noEb.length, title: t("No economic buyer"), d: t("The role most often missing before Sales working."), ids: ids(noEb), btn: t("Find people"), act: find(noEb) },
      { n: L.filter((a) => (couldSlipIn(r, a) ?? 99) < 14).length, title: t("Could slip back to Aware"), d: t("Within two weeks if nothing happens."), ids: ids(L.filter((a) => (couldSlipIn(r, a) ?? 99) < 14)), btn: t("Open the play"), href: "/abm/plays" },
      { n: notAds.length, title: t("Not in a live campaign"), d: t("Their stage’s campaign isn’t running."), ids: ids(notAds), btn: t("Open campaigns"), href: "/abm/ads" }];
    case "sales": { const wait = L.filter((a) => a.handoff && !a.handoff.accepted), quiet = L.filter((a) => a.handoff?.accepted && daysInStage(a) >= 10);
      return [{ n: wait.length, title: t("Waiting for the rep to accept"), d: t("Reps accept within 1 working day."), ids: ids(wait), btn: t("Open hand-offs"), href: "/abm/handoffs" },
        { n: quiet.length, title: t("Going quiet with sales"), d: t("No sales touch in 10+ days."), ids: ids(quiet), btn: t("Open hand-offs"), href: "/abm/handoffs" },
        { n: L.filter((a) => missingRoles(a).length > 0).length, title: t("Buying group not complete"), d: t("Marketing keeps finding people."), ids: ids(L.filter((a) => missingRoles(a).length > 0)), btn: t("Find people"), act: find(L.filter((a) => missingRoles(a).length > 0)) }]; }
    case "opportunity": return [{ n: L.filter((a) => rolesFilled(a) < 4).length, title: t("Buying group under 4 of 5"), d: t("Deals with more roles close more often."), ids: ids(L.filter((a) => rolesFilled(a) < 4)), btn: t("Find people"), act: find(L.filter((a) => rolesFilled(a) < 4)) },
      { n: notAds.length, title: t("“Help close” not running"), d: t("Its campaign isn’t live."), ids: ids(notAds), btn: t("Open campaigns"), href: "/abm/ads" }];
    default: return [{ n: L.length, title: t("Ready for a case study"), d: t("Ask the customer once they’re live."), ids: ids(L), btn: "" }];
  }
}
export function AbmCommand() {
  const s = useAbmFlow(); const r = s.rules!; const c = counts(s), mv = movedIn(s);
  const [st, setSt] = useState<Stage>("interested"); const [owner, setOwner] = useState("all");
  const cards = cardsFor(s, st, owner).filter((k) => k.n > 0);
  const all = `/abm/accounts?stage=${st}${owner !== "all" ? `&owner=${encodeURIComponent(owner)}` : ""}`;
  const list = (k: Card) => `/abm/accounts?stage=${st}&ids=${k.ids.join(",")}&label=${encodeURIComponent(k.title)}`;
  const inStage = s.accounts.filter((a) => a.stage === st && (owner === "all" || a.owner === owner)).length;
  return (
    <Frame tabs="results" title={t("Command Center")} sub={tn(s.accounts.length, "{count} account · pick a stage to see what needs doing", "{count} accounts · pick a stage to see what needs doing")} actions={<Link className="btn" href="/abm/settings?tab=stages">{t("How stages work")}</Link>}>
      <div className="col" style={{ gap: 24 }}>
        <div className="stats" style={{ gridTemplateColumns: "repeat(6, minmax(0, 1fr))" }}>{STAGES.map((x) => { const cl = s.accounts.filter((a) => a.stage === x && closeToMoving(r, a)).length;
          return <button key={x} className="stat click" title={tx(STAGE_RULE[x])} onClick={() => setSt(x)} style={{ textAlign: "left", border: 0, cursor: "pointer", font: "inherit", ...(st === x ? { boxShadow: "0 0 0 2px var(--acc)" } : {}) }}>
            <span className="stl"><StagePill s={x} /></span><span className="stv">{c[x]}</span><span className={`stn ${mv[x] ? "good" : ""}`}>{[cl ? t("{cl} close to moving", { cl }) : "", mv[x] ? t("+{value1} this week", { value1: mv[x] }) : ""].filter(Boolean).join(" · ") || "—"}</span></button>; })}</div>
        <Section title={<>{tx(STAGE_LABEL[st])} · {inStage} <span className="dim" style={{ fontWeight: 400 }}>{tx(STAGE_RULE[st])}</span></>} action={<div className="chips">{["all", ...s.plan.reps].map((o) => <button key={o} className={owner === o ? "on" : ""} onClick={() => setOwner(o)}>{o === "all" ? t("All owners") : o.split(" ")[0]}</button>)}</div>}>
          {cards.length > 0 ? <List>{cards.map((k) => <Row key={k.title} icon={<b style={{ fontSize: "var(--t-lg)", minWidth: 20, textAlign: "center" }}>{k.n}</b>} title={k.title} href={list(k)}
            meta={<span className="row" style={{ gap: 6 }}>{tx(k.d)}<span className="row" style={{ gap: 3 }}>{k.ids.slice(0, 6).map((id) => <Logo key={id} a={s.accounts.find((x) => x.id === id)!} size={14} />)}</span></span>}
            right={<span className="row" style={{ gap: 6 }}>{!k.btn && <Link className="btn ghost small" href={list(k)}>{t("See {value}", { value: k.n === 1 ? "it" : t("the {n}", { n: k.n }) })}</Link>}{k.act && k.btn ? <button className="btn small" onClick={(e) => { e.preventDefault(); e.stopPropagation(); k.act!(); }}>{tx(k.btn)}</button> : k.href && k.btn ? <Link className="btn small" href={k.href}>{tx(k.btn)}</Link> : null}</span>} />)}</List>
            : <Empty icon="check2" title={inStage ? t("Nothing needs doing in {value1}", { value1: tx(STAGE_LABEL[st]) }) : t("No accounts in {value1}{value2} yet", { value1: tx(STAGE_LABEL[st]), value2: owner !== "all" ? t(" for {owner}", { owner }) : "" })} text={st === "opportunity" && !inStage ? t("Accounts get here when a deal opens in HubSpot.") : t("Accounts arrive as they meet the rules.")} />}
          {inStage > 0 && <div style={{ marginTop: 10 }}><Link className="lnk small" href={all}>{t("All {inStage} {value} accounts →", { inStage, value: tx(STAGE_LABEL[st]) })}</Link></div>}
        </Section>
      </div>
    </Frame>
  );
}

type Cat = "all" | "web" | "ads" | "email" | "research" | "crm";
const CATS: [Cat, string][] = [["all", msg("All")], ["web", msg("Website")], ["ads", msg("LinkedIn ads")], ["email", msg("Email")], ["research", msg("Research")], ["crm", "HubSpot"]];
const catOf = (src: string): Cat => (src === "web" ? "web" : src === "ads" ? "ads" : src === "person" ? "email" : "research");

// ---- Account › Stage card --------------------------------------------------------------------------------------------
export function StageCard({ a }: { a: Account }) {
  const s = useAbmFlow(); const r = s.rules!;
  const [moving, setMoving] = useState(false); const [to, setTo] = useState<Stage>(a.stage); const [why, setWhy] = useState("");
  const last = a.history[a.history.length - 1]; const m = toMoveOn(r, a); const sl = couldSlipIn(r, a);
  const lc = (itemText: string) => itemText.charAt(0).toLowerCase() + itemText.slice(1);
  const route = (m.all ?? m.only ?? []).filter((c) => c.state !== "ok");
  const say = a.stage === "sales" ? t("With {owner} now. Next is a deal in HubSpot.", { owner: a.owner }) : a.stage === "opportunity" ? t("A deal is open. Marketing keeps the buying group warm.") : m.next
    ? t("To reach {value1}: {value2}{value3}", { value1: tx(STAGE_LABEL[m.next]), value2: route.map((c) => lc(c.text) + (c.state === "half" && c.note ? ` (${c.note})` : "")).join(" and "), value3: m.any ? ". A demo request or a reply moves it straight away." : "." }) : "";
  return (
    <div className="card">
      <div className="spread"><span className="row" style={{ gap: 8 }}><StagePill s={a.stage} /><b>{tn(daysInStage(a), "for {count} day", "for {count} days")}</b>
        <span className="small dim">{last ? `${last.by === "You" && a.history.length === 1 ? t("Added by you") : t("{value1} moved it", { value1: last.by === "Agent" || last.by === "Engine" ? "ABM" : last.by })} ${fmtDay(last.at)}` : ""}{a.lockUntil && a.lockUntil > new Date().toISOString() ? t(" · kept here until {value1}", { value1: fmtDay(a.lockUntil) }) : ""}</span></span>
        <span className="row" style={{ gap: 6 }}><button className="btn small" onClick={() => setMoving(!moving)}>{t("Move by hand")}</button><Link className="btn ghost small" href={`/abm/accounts/${a.id}?tab=journey`}>{t("See journey")}</Link></span></div>
      {say && <div style={{ fontSize: "var(--t-lg)", margin: "12px 0 4px" }}>{tx(say)}</div>}
      {moving && <div className="row" style={{ gap: 8, marginTop: 12 }}>
        <select className="input acctsel" style={{ width: 170 }} value={to} onChange={(e) => setTo(e.target.value as Stage)} aria-label={t("Move to")}>{STAGES.filter((x) => x !== "opportunity" && x !== "won").map((x) => <option key={x} value={x}>{tx(STAGE_LABEL[x])}</option>)}</select>
        <input className="input" placeholder={t("Why (required)")} value={why} onChange={(e) => setWhy(e.target.value)} style={{ flex: 1 }} aria-label={t("Why")} />
        <button className="btn small" disabled={!why.trim() || to === a.stage} onClick={() => { flow.moveStage(a.id, to, why.trim()); setMoving(false); setWhy(""); }}>{t("Move and keep it 14 days")}</button></div>}
      <table className="dt" style={{ marginTop: 12 }}><tbody>
        <tr><td className="sub" style={{ width: 110, verticalAlign: "top" }}>{t("Why here")}</td><td className="wrap"><div className="col" style={{ gap: 4 }}>{whyHere(r, a).map((c, i) => <CondRow key={i} c={c} />)}</div></td></tr>
        {m.next && <tr><td className="sub" style={{ verticalAlign: "top" }}>{t("To move on")}</td><td className="wrap"><div className="col" style={{ gap: 4 }}>{m.only?.map((c, i) => <CondRow key={i} c={c} />)}{m.any?.map((c, i) => <CondRow key={"a" + i} c={c} />)}{m.any && m.all && <span className="tiny dim">{t("or all of these:")}</span>}{m.all?.map((c, i) => <CondRow key={"b" + i} c={c} />)}</div></td></tr>}
        <tr><td className="sub" style={{ verticalAlign: "top" }}>{t("Could slip")}</td><td className="wrap small">{a.stage === "sales" ? t("Back to Interested if the rep says Not now, or after 14 days with no sales touch and no new signal. It goes to the weekly review first.")
          : sl !== undefined ? <>{t("If nothing happens for")} <b>{t("about {sl} days", { sl: sl })}</b>{t(", it goes back a stage. You’ll see a warning here and on Home a week before.")}</> : t("It doesn’t slip back from here.")}</td></tr>
      </tbody></table>
    </div>
  );
}

// ---- Account › Journey ---------------------------------------------------------------------------------------------
export function JourneyTab({ a }: { a: Account }) {
  const s = useAbmFlow(); const r = s.rules!; const L = lines(r, a); const sc = score(r, a);
  const [fix, setFix] = useState<string | null>(null); const [why, setWhy] = useState("");
  useEffect(() => { flow.markFirst("journey"); }, []);
  const what = fix ? (() => { const b = { ...a, signals: (a.signals ?? []).map((x) => (x.id === fix ? { ...x, ignored: { by: "you", why: "preview" } } : x)) }; return score(r, b); })() : 0;
  const [undo, setUndo] = useState(false); const [uwhy, setUwhy] = useState("");
  const last = a.history[a.history.length - 1];
  // One dated timeline: every signal, plus what sales logged in HubSpot; filtered by where it came from.
  const [only, setOnly] = useState<Cat>("all");
  const sales = a.sales.filter((itemText) => new Date(itemText.at).getTime() <= Date.now());
  // Seeing ads adds nothing to the score, so its days are summed into one row a week (LinkedIn has them by day).
  const seenWeeks = new Map<string, { at: string; n: number; days: number }>();
  for (const l of L) if (l.s.kind === "seen") { const d = new Date(l.s.at); const mon = new Date(d); mon.setDate(d.getDate() - ((d.getDay() + 6) % 7)); const k = mon.toISOString().slice(0, 10); const w = seenWeeks.get(k) ?? { at: l.s.at, n: 0, days: 0 }; w.n += Number(l.s.what.match(/\d+/)?.[0] ?? 0); w.days++; if (l.s.at > w.at) w.at = l.s.at; seenWeeks.set(k, w); }
  const rows: ({ at: string; l: (typeof L)[number] } | { at: string; t: (typeof sales)[number] } | { at: string; w: { n: number; days: number; from: string } })[] = [...L.filter((l) => l.s.kind !== "seen").map((l) => ({ at: l.s.at, l })), ...sales.map((itemText) => ({ at: itemText.at, t: itemText })), ...[...seenWeeks].map(([from, w]) => ({ at: w.at, w: { n: w.n, days: w.days, from } }))]
    .filter((x) => only === "all" || ("t" in x ? only === "crm" : "w" in x ? only === "ads" : catOf(x.l.s.source) === only)).sort((x, y) => (x.at < y.at ? 1 : -1));
  const n = (c: Cat) => (c === "crm" ? sales.length : L.filter((l) => catOf(l.s.source) === c).length);
  return (
    <div className="col" style={{ gap: 20 }}>
      <Section title={<>{t("What happened")} <span className="dim" style={{ fontWeight: 400 }}>{t("engagement is {value} · hover a row to see what it adds", { value: scoreWord(sc) })}</span></>}>
        <div className="chips" style={{ marginBottom: 12 }}>{CATS.filter(([k]) => k === "all" || n(k) > 0).map(([k, l]) => <button key={k} className={only === k ? "on" : ""} onClick={() => setOnly(k)}>{tx(l)}{k !== "all" && <span className="dim"> {k === "ads" ? L.filter((l) => l.s.source === "ads" && l.s.kind !== "seen").length + seenWeeks.size : n(k)}</span>}</button>)}</div>
        {!rows.length ? <Empty icon="zap" title={t("Nothing yet")} text={t("The play is working on it.")} /> : (
          <div className="tcard"><table className="dt ah"><thead><tr><th>{t("When")}</th><th>{t("What happened")}</th><th>{t("Who")}</th><th /></tr></thead>
            <tbody>{rows.map((x) => { if ("w" in x) return <tr key={`w${x.w.from}`}><td className="sub">{fmtDay(x.at)}</td><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Src k="ads" sm />{t("Saw your ads {n} times", { n: x.w.n })} <span className="sub">{tn(x.w.days, "· week of {value}, {count} day", "· week of {value}, {count} days", { value: fmtDay(x.w.from) })}</span></span></td><td>{a.name} <span className="sub">{t("· by company")}</span></td><td /></tr>;
              if ("t" in x) return <tr key={`t${x.at}${x.t.text}`}><td className="sub">{fmtDay(x.at)}</td><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Glyph icon="building" tint="#e5683c" size={22} />{tx(x.t.text)}</span></td><td>{a.owner} <span className="sub">{t("· HubSpot")}</span></td><td /></tr>;
              const l = x.l; const off = !!l.s.ignored || (l.s.match !== undefined && l.s.match < r.matchMin && !l.s.confirmed);
              return <tr key={l.s.id} className={`abmhov${off ? " muted" : ""}`}><td className="sub">{fmtDay(l.s.at)}</td><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }} title={l.adds ? t("Adds {adds} to engagement: {base} points ({value3}) × {mult} {value5} × {value6}% still counts{value7}", { adds: l.adds, base: l.base, value3: tx(KIND_LABEL[l.s.kind]), mult: l.mult, value5: l.mult === r.role ? "buying role" : l.mult === r.anonymous ? "anonymous" : "no role", value6: Math.round(l.still * 100), value7: l.capped ? " · weekly limit reached" : "" }) : t("Adds nothing to engagement")}><Src k={l.s.source} sm />{tx(l.s.what)}{l.s.url && <SourceLink url={l.s.url} />}</span></td><td>{l.s.who}{l.s.role && l.s.role !== "none" && l.s.role !== "anonymous" ? <span className="sub"> · {tx(l.s.role)}</span> : ""}</td>
                <td className="num">{l.s.ignored ? <button className="btn ghost small" onClick={() => flow.countSignal(a.id, l.s.id)}>{t("Count it")}</button>
                  : l.s.match !== undefined && l.s.match < r.matchMin && !l.s.confirmed ? <span className="row" style={{ gap: 6, justifyContent: "flex-end" }}><button className="btn ghost small" onClick={() => flow.confirmMatch(a.id, l.s.id, false)}>{t("Not them")}</button><button className="btn small" onClick={() => flow.confirmMatch(a.id, l.s.id, true)}>{t("It’s them")}</button></span>
                  : <button className="btn ghost small abmhov-btn" onClick={() => { setFix(l.s.id); setWhy(""); }}>{t("Ignore")}</button>}</td></tr>; })}</tbody></table></div>)}
        {fix && <div className="flag amber" style={{ marginTop: 12 }}><span className="small">{t("Ignore this signal? Engagement goes from {value} ({sc}) to {value2} ({what}).", { value: scoreWord(sc), sc, value2: scoreWord(what), what: what })}</span>
          <span className="row" style={{ gap: 6 }}><input className="input" aria-label={t("Why ignore this signal")} placeholder={t("Why")} value={why} onChange={(e) => setWhy(e.target.value)} style={{ width: 260 }} />
            <button className="btn ghost small" onClick={() => setFix(null)}>{t("Cancel")}</button><button className="btn primary small" disabled={!why.trim()} onClick={() => { flow.ignoreSignal(a.id, fix, why.trim()); setFix(null); }}>{t("Ignore it")}</button></span></div>}
      </Section>
      <Section title={t("Stage moves")} action={a.history.length > 1 && last?.by !== "HubSpot" ? <button className="btn ghost small" onClick={() => setUndo(!undo)}>{t("Undo the last move")}</button> : undefined}>
        {undo && <div className="flag amber" style={{ marginBottom: 12 }}><span className="small">{t("Back to")} <b>{tx(STAGE_LABEL[a.history[a.history.length - 2]!.to])}</b>{t(", kept there 14 days.{value}", { value: last?.to === "sales" && a.handoff ? t(" {to} is told it was taken back.", { to: a.handoff.to }) : "" })}</span>
          <span className="row" style={{ gap: 6 }}><input className="input" aria-label={t("Why undo the last move")} placeholder={t("Why")} value={uwhy} onChange={(e) => setUwhy(e.target.value)} style={{ width: 240 }} /><button className="btn primary small" disabled={!uwhy.trim()} onClick={() => { flow.undoMove(a.id, uwhy.trim()); setUndo(false); setUwhy(""); }}>{t("Undo")}</button></span></div>}
        <List>{[...a.history].reverse().map((h, i) => <Row key={i} icon={<StagePill s={h.to} />} title={h.why} meta={`${fmtDay(h.at)} · ${h.by === "Agent" ? "ABM" : h.by}`} muted={h.why.startsWith("Undone")} />)}</List>
      </Section>
    </div>
  );
}

// ---- Insights › Stage changes ------------------------------------------------------------------------------------------
export function AbmChanges() {
  const s = useAbmFlow(); const [f, setF] = useState<"all" | "engine" | "person" | "hubspot">("all");
  const rows = s.accounts.flatMap((a) => a.history.slice(1).map((h, i) => ({ a, h, prev: a.history[i]!, last: i === a.history.length - 2 }))).sort((x, y) => (x.h.at < y.h.at ? 1 : -1))
    .filter((x) => Date.now() - new Date(x.h.at).getTime() < 14 * 864e5);
  const kind = (by: string) => (by === "HubSpot" ? "hubspot" : by === "Agent" || by === "Engine" ? "engine" : "person");
  const shown = rows.filter((x) => f === "all" || kind(x.h.by) === f);
  const unsure = s.accounts.reduce((n, a) => n + (a.signals ?? []).filter((x) => x.match !== undefined && x.match < s.rules!.matchMin && !x.confirmed && !x.ignored).length, 0);
  return (
    <Frame tabs="results" title={t("Stage changes")} sub={<span className="row" style={{ gap: 12 }}>{t("Every move in the last 2 weeks")}{isLive() ? (([["tag", t("Website")], ["hubspot", "HubSpot"], ["linkedin", "LinkedIn Ads"]] as const).filter(([k]) => s.setup.connected?.[k]).map(([k, n]) => <Status key={k} tone="good">{t("{n} connected", { n })}</Status>)) : <><Status tone="good">{t("Website 4 min ago")}</Status><Status tone="good">{t("HubSpot 12 min ago")}</Status><Status tone="good">{t("LinkedIn Ads 1 h ago")}</Status></>}{unsure > 0 && <Status tone="warn">{t("{unsure} visitor{value} to check", { unsure, value: unsure > 1 ? "s" : "" })}</Status>}</span>}
      actions={<Link className="btn" href="/abm/settings?tab=stages">{t("How moves work")}</Link>}>
      <div className="chips" style={{ marginBottom: 16 }}>{([["all", t("All")], ["engine", t("Automatic")], ["person", t("By a person")], ["hubspot", t("From HubSpot")]] as const).map(([k, l]) => <button key={k} className={f === k ? "on" : ""} onClick={() => setF(k)}>{tx(l)} <span className="dim">{rows.filter((x) => k === "all" || kind(x.h.by) === k).length}</span></button>)}</div>
      {!shown.length ? <Empty icon="history" title={t("No moves in the last 2 weeks")} /> : <div className="tcard"><table className="dt ah"><thead><tr><th>{t("When")}</th><th>{t("Account")}</th><th>{t("Move")}</th><th>{t("Why")}</th><th>{t("By")}</th><th /></tr></thead>
        <tbody>{shown.map(({ a, h, prev, last }, i) => <tr key={i} className={h.why.startsWith("Undone") ? "muted" : ""}><td className="sub">{fmtDay(h.at)}</td><td><Name a={a} tab="journey" /></td>
          <td className="nowrap"><StagePill s={prev.to} /> <span className="dim">→</span> <StagePill s={h.to} /></td><td title={h.why} style={{ maxWidth: 280 }}>{h.why}</td><td className="sub">{h.by === "Agent" ? t("Automatic") : h.by}</td>
          <td className="num">{kind(h.by) === "hubspot" ? <span className="sub">{t("from HubSpot")}</span> : last ? <Link className="btn ghost small" href={`/abm/accounts/${a.id}?tab=journey`}>{t("Undo")}</Link> : null}</td></tr>)}</tbody></table></div>}
    </Frame>
  );
}

// ---- Insights › Hand-offs ------------------------------------------------------------------------------------------------
/** The brief, to read and edit before it goes to the rep. */
function BriefPanel({ a, close }: { a: Account; close: () => void }) {
  const [itemText, setT] = useState(() => handoffBrief(a, true).replace(/\*/g, ""));
  return (
    <div className="col" style={{ gap: 8, padding: "8px 0" }}>
      <b className="small">{t("Brief for {to}", { to: a.handoff!.to })}</b>
      <textarea className="input" rows={7} value={itemText} onChange={(e) => setT(e.target.value)} aria-label={t("Brief for {name}", { name: a.name })} style={{ width: "100%", fontFamily: "inherit" }} />
      <span className="row" style={{ gap: 8 }}>
        <button className="btn primary small" onClick={() => { flow.saveBrief(a.id, itemText); flow.sendHandoffNow(a.id); close(); }}>{t("Send brief to {to}", { to: a.handoff!.to })}</button>
        <button className="btn small" onClick={() => flow.saveBrief(a.id, itemText)}>{t("Save brief")}</button>
        <button className="btn ghost small" onClick={close}>{t("Close")}</button>
      </span>
    </div>
  );
}
export function AbmHandoffs() {
  const s = useAbmFlow();
  const [open, setOpen] = useState<string | null>(null);
  // "Check briefs" links here with ?brief=<account>: open that brief.
  useEffect(() => { const id = new URLSearchParams(window.location.search).get("brief"); if (id) setOpen(id); }, []);
  const L = s.accounts.filter((a) => a.handoff).sort((x, y) => (x.handoff!.at < y.handoff!.at ? 1 : -1));
  const hs = s.handoffSet!;
  const fast = L.filter((a) => a.handoff!.accepted && new Date(a.handoff!.accepted).getTime() - new Date(a.handoff!.at).getTime() < 864e5).length;
  return (
    <Frame title={t("Hand-offs")} sub={t("Every hand-off and what sales did since, from HubSpot · reps never log in")} actions={<Link className="btn" href="/abm/settings?tab=handoff">{t("Hand-off rules")}</Link>}>
      <div className="col" style={{ gap: 20 }}>
        <Stats>
          <Stat label={t("Accepted within 1 working day")} value={`${fast} of ${L.length}`} />
          {s.plan.reps.map((r) => { const k = s.accounts.filter((a) => a.owner === r && (a.stage === "sales" || a.stage === "opportunity")).length; return <Stat key={r} label={r} value={`${k} of ${hs.repCap}`} note={k >= hs.repCap ? t("Full: new ones queue") : t("slots with sales")} tone={k >= hs.repCap ? "bad" : undefined} />; })}
        </Stats>
        {!L.length ? <Empty icon="send" title={t("No hand-offs yet")} text={t("An account goes to its owner when it reaches Sales working.")} /> : (
          <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Account")}</th><th>{t("Owner")}</th><th>{t("Hand-off")}</th><th>{t("Last sales touch")}</th><th>{t("Stage")}</th><th className="num">{t("With sales")}</th></tr></thead>
            <tbody>{L.map((a) => { const h = a.handoff!; const quiet = a.stage === "sales" && daysInStage(a) >= 10;
              const itemText = a.sales.find((x) => new Date(x.at).getTime() <= Date.now()); const up = a.sales.find((x) => new Date(x.at).getTime() > Date.now());
              const sent = handoffLine(h, s.setup.connected.slack || !isLive());
              return <Fragment key={a.id}><tr><td><Name a={a} /></td><td>{h.to}{!h.accepted && !h.notNow && <div className={`tiny ${sent.ok ? "dim" : "warnt"}`}>{tx(sent.text)}</div>}</td>
                <td>{h.notNow ? <span className="tag mute">{t("Not now · “{notNow}”", { notNow: h.notNow })}</span> : h.accepted ? <Took h={h} /> : h.holdUntil ? <span className="row" style={{ gap: 6 }}><Status tone="acc">{t("Marketing checking the brief")}</Status><button className="btn small" aria-expanded={open === a.id} onClick={() => setOpen(open === a.id ? null : a.id)}>{open === a.id ? t("Hide brief") : t("Read brief")}</button></span>
                  : <span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><Status tone="warn">{t("Waiting since {value}", { value: fmtWhen(h.at) })}</Status><button className="btn small" title={t("As {to}, from Slack", { to: h.to })} onClick={() => flow.acceptHandoff(a.id)}>{t("Accept")}</button>
                    <select className="input acctsel" style={{ width: 110 }} value="" onChange={(e) => e.target.value && flow.notNow(a.id, e.target.value)} aria-label={t("Not now reason")}><option value="">{t("Not now…")}</option>{hs.reasons.map((x) => <option key={x.text} value={x.text}>{x.text}</option>)}</select></span>}</td>
                <td className={quiet ? "warnt" : ""} style={{ maxWidth: 300 }}>{itemText ? `${fmtDay(itemText.at)} · ${itemText.text}` : a.latest}{up && <div className="tiny dim">{t("Next: {text} · {value}", { text: tx(up.text), value: fmtDay(up.at) })}</div>}</td><td className="nowrap"><StagePill s={a.stage} days={daysInStage(a)} /></td><td className="num sub">{t("{value} d", { value: Math.max(0, Math.floor((Date.now() - new Date(h.at).getTime()) / 864e5)) })}</td></tr>
                {open === a.id && !h.accepted && <tr><td colSpan={6}><BriefPanel a={a} close={() => setOpen(null)} /></td></tr>}</Fragment>; })}</tbody></table></div>)}
      </div>
    </Frame>
  );
}

// ---- Settings › Journey stages (the rules) ---------------------------------------------------------------------------
export function RulesEditor() {
  const s = useAbmFlow(); const cur = s.rules!; const d = s.ruleDraft ?? cur; const editing = !!s.ruleDraft;
  const P = (k: keyof Rules) => (e: React.ChangeEvent<HTMLInputElement>) => flow.draftRules({ [k]: +e.target.value } as Partial<Rules>);
  const In = (k: keyof Rules, w = 56) => <input className="input" type="number" style={{ width: w, padding: "2px 6px", display: "inline-block", ...(d[k] !== cur[k] ? { boxShadow: "0 0 0 2px var(--wn)" } : {}) }} value={d[k] as number} onChange={P(k)} aria-label={String(k)} />;
  const pv = editing ? preview(cur, d, s) : []; const bt = backtest(d), bt0 = backtest(cur);
  const handoffChanged = editing && (d.salesScore !== cur.salesScore || d.salesPricing !== cur.salesPricing || d.salesRoles !== cur.salesRoles);
  const salesSigned = d.signed?.some((x) => x.by === s.plan.salesLead);
  return (
    <div className="acctgrid" style={{ gridTemplateColumns: "minmax(0,1fr) 320px" }}>
      <div className="col" style={{ gap: 20 }}>
        <Section title={<>{t("When an account moves")} <span className="dim" style={{ fontWeight: 400 }}>{t("everything on a line must be true, in the last 30 days")}</span></>}>
          <div className="tcard"><table className="dt ah"><tbody>
            <tr><td><b>{t("Target → Aware")}</b></td><td className="wrap">{t("Any engagement: an ad click, a visit or content")}</td><td /></tr>
            <tr><td><b>{t("Aware → Interested")}</b></td><td className="wrap">{t("Score ≥")} {In("interestedScore")} {t("and (")}{In("interestedPeople", 48)} {t("people engaged or one strong action)")}</td><td /></tr>
            <tr><td><b>{t("Interested → Sales working")}</b></td><td className="wrap">{t("A buying signal · or score ≥")} {In("salesScore")} {t("+ a known person on pricing")} {In("salesPricing", 48)}× + {In("salesRoles", 48)} {t("buying roles engaged")}</td><td><span className="tag warn">{t("Hand-off")}</span></td></tr>
            <tr><td><b>{t("Sales working → Opportunity")}</b></td><td>{t("A deal opened in HubSpot")}</td><td className="sub">CRM</td></tr>
            <tr><td><b>{t("Back a stage")}</b></td><td className="wrap">{t("Score under")} {In("backScore")} {t("for")} {In("backDays")} {t("days")}</td><td /></tr>
            <tr><td><b>{t("Stuck")}</b></td><td>{In("stuckDays")} {t("days without moving: to the weekly review")}</td><td /></tr></tbody></table></div>
        </Section>
        <div className="grid2">
          <Section title={t("Points")}><div className="tcard"><table className="dt ah"><tbody>
            {(Object.keys(KIND_LABEL) as (keyof Rules["points"])[]).map((k) => <tr key={k}><td>{tx(KIND_LABEL[k])}</td><td className="num"><input className="input" type="number" style={{ width: 64, padding: "2px 6px", ...(d.points[k] !== cur.points[k] ? { boxShadow: "0 0 0 2px var(--wn)" } : {}) }} value={d.points[k] ?? 0} aria-label={tx(KIND_LABEL[k])} onChange={(e) => flow.draftRules({ points: { ...d.points, [k]: +e.target.value } })} /></td></tr>)}</tbody></table></div></Section>
          <Section title={t("How much each signal counts")}><div className="card"><KV rows={[[msg("Buying role"), `× ${d.role}`], [msg("No role"), `× ${d.noRole}`], [msg("Anonymous"), `× ${d.anonymous}`], [msg("Older signals"), t("count fully for {fullDays} days, half at {halfDays}, not at all after {goneDays}", { fullDays: d.fullDays, halfDays: d.halfDays, goneDays: d.goneDays })], [msg("Limit"), t("one kind adds at most {weeklyCap} a week", { weeklyCap: d.weeklyCap })], [msg("Unsure visitors"), t("under {value1}% sure it’s the company: asks you first", { value1: Math.round(d.matchMin * 100) })]]} /></div></Section>
        </div>
      </div>
      <aside className="acctside">
        <div className="card" style={{ padding: 16 }}>
          {!editing ? <><b className="small">{t("Rules v{version}", { version: cur.version })}</b><div className="small dim" style={{ marginTop: 4 }}>{t("Change any number to start a draft. Nothing moves until it’s applied.")}</div></> : <>
            <b className="small">{tn(pv.length, "Preview: {count} account would move", "Preview: {count} accounts would move")}</b>
            {pv.map(({ a, from, to }) => <div key={a.id} className="row small" style={{ gap: 8, padding: "6px 0", flexWrap: "nowrap" }}><Logo a={a} /><span><b>{a.name}</b><div className="dim">{tx(STAGE_LABEL[from])} → {tx(STAGE_LABEL[to])}{to === "sales" ? t(" · handed to {owner}", { owner: a.owner }) : ""}</div></span></div>)}
            <div className="small" style={{ marginTop: 8, paddingTop: 8, borderTop: "1px solid var(--n150)" }}><b>{t("Tested on last quarter:")}</b> {t("these rules would have handed off {caught} of the {of} accounts that became deals, {earlier} days earlier on average, with {falseAlarms} false alarms. Today’s: {caught2} of {of2}, {falseAlarms2} false alarms.", { caught: bt.caught, of: bt.of, earlier: bt.earlier, falseAlarms: bt.falseAlarms, caught2: bt0.caught, of2: bt0.of, falseAlarms2: bt0.falseAlarms })}</div>
            {handoffChanged && <div className="small warnt" style={{ margin: "8px 0" }}>{t("Changes the hand-off, so {salesLead} signs again.{value}", { salesLead: s.plan.salesLead, value: salesSigned ? t(" Signed ✓") : "" })}</div>}
            <div className="row" style={{ gap: 6, marginTop: 10 }}><ConfirmButton label={t("Discard draft")} question={t("Discard the draft?")} yes={t("Discard")} onConfirm={() => flow.discardDraft()} />
              {handoffChanged && !salesSigned && <button className="btn small" onClick={() => flow.signDraft(s.plan.salesLead)}>{t("Sign as {value}", { value: s.plan.salesLead.split(" ")[0] })}</button>}
              <button className="btn primary small" disabled={handoffChanged && !salesSigned} onClick={() => flow.applyRules()}>{t("Apply")}</button></div></>}
        </div>
        <Section title={t("Versions")}><List>
          <Row icon={<Icon name="history" size={16} />} title={`v${cur.version}`} meta={cur.note ?? t("current")} right={<Status tone="good">{t("Live")}</Status>} />
          {(s.ruleVersions ?? []).map((v) => <Row key={v.version} icon={<Icon name="history" size={16} />} title={`v${v.version}`} meta={v.note} right={<button className="btn ghost small" onClick={() => flow.rollback(v.version)}>{t("Roll back")}</button>} />)}</List></Section>
      </aside>
    </div>
  );
}

/** How long the rep took to accept, so the late ones are visible: within 1 day is the agreement. */
function Took({ h }: { h: { at: string; accepted?: string } }) {
  const hrs = Math.max(0, Math.round((new Date(h.accepted!).getTime() - new Date(h.at).getTime()) / 36e5)); const late = hrs >= 24;
  return <Status tone={late ? "warn" : "good"}>{t("Accepted {value} · {value2}", { value: fmtDay(h.accepted!), value2: hrs < 24 ? t("in {value1} h", { value1: Math.max(1, hrs) }) : t("after {value1} d", { value1: Math.round(hrs / 24) }) })}</Status>;
}
