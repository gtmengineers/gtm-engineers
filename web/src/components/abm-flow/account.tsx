"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM › an account: back link, logo, name and links; the chips row; tabs on the left, Research and Details cards on the
// right. Tabs: Stage, Journey, Research, Committee, Activity (with notes and @mentions), Assets, Ads.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import { Empty, List, Row, Section } from "@/components/ui";
import { ReportView } from "@/components/research-report";
import { isLive } from "@/lib/mode";
import {
  ROLES, SCHEDULES, SOURCES, STAGE_LABEL, fmtDay, fmtWhen, handoffLine, lastCheck, missingRoles, nextCheckLabel, rolesFilled, scheduleFor, scheduleKey, scheduleLabel,
  type Account, type Person, type Role,
} from "@/lib/abm-flow";
import { accById, campaignFor, flow, me, unseen, useAbmFlow } from "@/lib/abm-flow-store";
import { AccountHead, Av, SourceLink, Src, type AcctTab } from "./ui";
import { AccountAds, AccountAssets } from "./ads";
import { JourneyTab, StageCard } from "./engine-ui";
import { fmtClock } from "@/lib/dates";
import { useUndo } from "@/components/agent-ui/kit/a11y";
import { Toaster } from "@/components/agent-ui/base/toast/toast";

/** The shared key–value list (acctdl), as on the account page's right-hand cards. */
export const KV = ({ rows }: { rows: [string, ReactNode][] }) => <dl className="acctdl">{rows.map(([k, v], i) => <div key={`${k}-${i}`}><dt>{tx(k)}</dt><dd>{v}</dd></div>)}</dl>;

export function AbmAccount({ id }: { id: string }) {
  const s = useAbmFlow(); const sp = useSearchParams(); const router = useRouter();
  const tab = (sp.get("tab") === "journey" ? "activity" : sp.get("tab") ?? "overview") as AcctTab;   // the old Journey tab opens Activity
  const a = accById(s, id);
  if (!a) return <Empty icon="building" title={t("Account not found")} text={t("It may have left the list.")} action={<Link className="btn small" href="/abm/accounts">{t("Target accounts")}</Link>} />;
  const onTab = (itemText: AcctTab) => router.replace(`/abm/accounts/${a.id}${itemText === "overview" ? "" : `?tab=${itemText}`}`, { scroll: false });
  return (
    <div className="acct">
      <Toaster position="top-end" />
      <AccountHead a={a} tab={tab} onTab={onTab} actions={a.handoff && !a.handoff.accepted && !a.handoff.notNow ? <button className="btn small" onClick={() => flow.acceptHandoff(a.id)}>{t("Mark hand-off accepted")}</button> : undefined} />
      <div className="acctgrid">
        <div style={{ minWidth: 0 }}>
          {tab === "overview" ? <Overview a={a} /> : tab === "research" ? <Research a={a} /> : tab === "buying" ? <Committee a={a} />
            : tab === "ads" ? <AccountAds a={a} /> : tab === "assets" ? <AccountAssets a={a} /> : <Activity a={a} />}
        </div>
        <Side a={a} />
      </div>
    </div>
  );
}

/** The right-hand cards: Research (newest findings, when it last looked) and Details. */
function Side({ a }: { a: Account }) {
  const s = useAbmFlow(); const last = lastCheck(a); const src = (k: string) => SOURCES.find((x) => x.key === k)?.label.split(" ")[0] ?? k;
  return (
    <aside className="acctside">
      <div className="card" style={{ padding: 16 }}>
        <div className="spread" style={{ marginBottom: 8 }}><b className="small">{t("Research")}</b><span className="tiny dim">{last ? t("Checked {value1}", { value1: fmtDay(last.at) }) : t("Not checked yet")}</span></div>
        {a.findings.length ? <KV rows={a.findings.slice(0, 3).map((f) => [src(f.source), <>{f.title}{f.url && <> <SourceLink url={f.url} /></>}</>] as [string, ReactNode])} /> : <div className="small dim">{t("Hiring, news, posts and ads show here.")}</div>}
        {(a.report?.angle?.text ?? a.research.help[0]?.fit) && <div className="small" style={{ marginTop: 10 }}><span className="dim">{a.report?.angle?.text ? t("Angle · ") : t("How we help · ")}</span>{a.report?.angle?.text ?? a.research.help[0]!.fit}</div>}
        <Link className="small" href={`/abm/accounts/${a.id}?tab=research`} style={{ display: "inline-block", marginTop: 8 }}>{unseen(a) ? tn(unseen(a), "{count} new finding", "{count} new findings") : t("All research")}</Link>
      </div>
      <div className="card" style={{ padding: 16 }}>
        <b className="small">{t("Details")}</b>
        <KV rows={[[msg("Industry"), a.industry], [msg("Employees"), a.employees], [msg("Location"), a.place], [msg("Tier"), a.priority ?? "–"], [msg("Owner"), a.owner], [msg("On the list"), fmtDay(a.history[0]?.at)], [msg("Next check"), nextCheckLabel(scheduleFor(s, a))]]} />
      </div>
      <AdsCard a={a} />
    </aside>
  );
}

/** LinkedIn ads for this company: LinkedIn's per-company results for 30 days (approximate, 12–24 h late) and the
 *  campaign it's in. Never per person. */
function AdsCard({ a }: { a: Account }) {
  const s = useAbmFlow(); const ad = a.ads; const c = (ad && s.campaigns.find((x) => x.id === ad.campaignId)) ?? campaignFor(s, a);
  const head = <div className="spread" style={{ marginBottom: 8 }}><b className="small">{t("LinkedIn ads")}</b><span className="tiny dim" title={t("LinkedIn reports results per company, 12–24 hours behind, and leaves out companies with very few events")}>{t("Last 30 days · approximate")}</span></div>;
  const body = !s.setup.connected.linkedin ? <><div className="small dim">{t("LinkedIn Ads isn’t connected.")}</div><Link className="small" href="/abm/connections#linkedin">{t("Connect LinkedIn Ads")}</Link></>
    : !c || c.status !== "live" ? <><div className="small dim">{t("No ads running · {value}", { value: c ? t("“{name}” isn’t live", { name: c.name }) : t("no campaign for {value1} yet", { value1: STAGE_LABEL[a.stage] }) })}</div><Link className="small" href={c ? `/abm/ads/${c.id}` : "/abm/ads?new=1"}>{c ? t("Open the campaign") : t("New campaign")}</Link></>
    : !ad || ad.impressions + ad.clicks < 3 ? <div className="small dim">{t("Too few to show yet · LinkedIn leaves out companies with very few views.")}</div>
    : <>
      <div className="row" style={{ gap: 8 }}>{([[t("Impressions"), ad.impressions.toLocaleString("en-US")], [t("Clicks"), ad.clicks], [t("Spend"), `$${ad.spend}`]] as const).map(([l, v]) => <div key={l} className="col" style={{ gap: 0, flex: 1, background: "var(--n25)", borderRadius: 8, padding: "6px 8px" }}><b>{v}</b><span className="tiny dim">{tx(l)}</span></div>)}</div>
      <div style={{ marginTop: 8 }}><KV rows={[[msg("Campaign"), <Link key="c" href={`/abm/ads/${c.id}`}>{c.name}{c.lookalikes?.length ? t(" (with {length} look-alikes)", { length: c.lookalikes.length }) : ""}</Link>], [msg("Updated"), t("{value1} 06:30 · LinkedIn is 12–24 h behind", { value1: fmtDay(ad.at) })]]} /></div></>;
  return <div className="card" style={{ padding: 16 }}>{head}{body}</div>;
}

// ---- Stage: the stage card, then what's next for marketing and the latest from sales ----------------------------------
function Overview({ a }: { a: Account }) {
  const s = useAbmFlow();
  const waiting = s.plays.flatMap((p) => Object.entries(p.cells[a.id] ?? {}).filter(([, c]) => c.state === "wait").map(([k]) => ({ p, step: p.steps.find((x) => x.key === k)! })));
  const miss = missingRoles(a);
  return (
    <div className="col" style={{ gap: 20 }}>
      <StageCard a={a} />
      {a.handoff && !a.handoff.accepted && !a.handoff.notNow && <div className="flag amber small"><span><b>{t("Handed off to {to}", { to: a.handoff.to })}</b> {t("{value} · {text} · waiting for them to accept", { value: fmtWhen(a.handoff.at), text: tx(handoffLine(a.handoff, s.setup.connected.slack || !isLive()).text) })}</span></div>}
      <Section title={t("Next for marketing")}>
        <List>
          {miss.length > 0 && <Row icon={<Icon name="users" size={16} />} title={t("Find {value1} {value2}", { value1: /^[aeiou]/i.test(miss[0]!) ? "an" : "a", value2: miss[0]!.toLowerCase() })} meta={miss.length === 1 ? t("The only buying role missing") : tn(miss.length, "{count} buying role missing", "{count} buying roles missing")} right={<button className="btn small" onClick={() => flow.findPerson(a.id, miss[0]!)}>{t("Find person")}</button>} />}
          {waiting.map(({ p, step }) => <Row key={p.id + step.key} icon={<Icon name="check2" size={16} />} title={step.name} meta={t("{name} · waiting for you", { name: p.name })} right={<Link className="btn small" href={`/abm/plays/${p.id}?account=${a.id}&step=${step.key}`}>{t("Review")}</Link>} />)}
          <Row icon={<Icon name="zap" size={16} />} title={a.next.who === "marketing" ? a.next.text : t("Keep the buying group warm")} meta={t("From the “{value1}” play", { value1: s.plays.find((p) => p.stage === a.stage)?.name ?? "stage" })} />
        </List>
      </Section>
      <Section title={<>{t("Latest from sales")} <span className="dim" style={{ fontWeight: 400 }}>{t("from HubSpot")}</span></>}>
        {a.sales.length ? <List>{a.sales.slice(0, 3).map((x, i) => <Row key={i} icon={<Icon name="send" size={16} />} title={x.text} meta={fmtDay(x.at)} />)}</List>
          : <div className="small dim">{t("Nothing yet. Sales gets this account at")} <b>{t("Sales working")}</b>.</div>}
      </Section>
    </div>
  );
}

// ---- Research --------------------------------------------------------------------------------------------------------
type RTab = "summary" | "new" | "history" | "company" | "presence" | "people" | "notes";
function Research({ a }: { a: Account }) {
  const s = useAbmFlow();
  const [itemText, setT] = useState<RTab>("summary");
  const sched = scheduleFor(s, a); const last = lastCheck(a); const n = unseen(a);
  // Opening What's new marks the findings as seen.
  useEffect(() => { if (itemText === "new" && n) { const x = setTimeout(() => flow.markSeen(a.id), 1500); return () => clearTimeout(x); } }, [itemText, n, a.id]);
  // Live or with a research report: the report, what's new, earlier reports and notes. The demo keeps its own tabs.
  const rep = a.report; const real = !!rep || isLive();
  const menu: [RTab, string, number?][] = real ? [["summary", t("Report")], ["new", t("What’s new"), n], ["history", t("Earlier reports"), a.reports?.length], ["notes", t("Notes"), a.notes.length]]
    : [["summary", t("Summary")], ["new", t("What’s new"), n], ["company", t("Company")], ["presence", t("Online presence")], ["people", t("People")], ["notes", t("Notes"), a.notes.length]];
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="covmeter">
        <span className="small"><b>{t("Last check")}</b> {last ? t("{value1} · {length} sources", { value1: fmtWhen(last.at), length: SOURCES.length }) : t("not yet")} <span className="dim">{t("· next {value}", { value: nextCheckLabel(sched) })}</span></span>
        <span className="grow" />
        <select className="input acctsel" style={{ width: "auto", minWidth: 200 }} value={scheduleKey(sched)} onChange={(e) => { const x = SCHEDULES.find((y) => y.key === e.target.value); if (x) flow.setSchedule(a.id, x.s); }} aria-label={t("Research schedule")} title={a.schedule ? t("Set for this account") : t("From the plan, for this stage")}>
          {SCHEDULES.map((x) => <option key={x.key} value={x.key}>{scheduleLabel(x.s)}</option>)}
          {scheduleKey(sched) === "custom" && <option value="custom">{scheduleLabel(sched)}</option>}
        </select>
        <button className="btn small" onClick={() => flow.runCheck(a.id)}>{t("Run now")}</button>
      </div>
      <div className="chips" role="group" aria-label={t("Research")}>{menu.map(([k, l, c]) => <button key={k} className={itemText === k ? "on" : ""} onClick={() => setT(k)}>{tx(l)}{c ? <span className="dim"> {c}</span> : null}</button>)}</div>
      {!a.checks.length && <Empty icon="search" title={t("First check runs {value1}", { value1: sched.kind === "daily" ? t("at {value1} tomorrow", { value1: fmtClock(sched.time) }) : nextCheckLabel(sched).replace(", ", " at ") })} text={t("It looks at {length} sources: their site, LinkedIn, Instagram, jobs, news, ads, reviews and people.", { length: SOURCES.length })} action={<button className="btn small" onClick={() => flow.runCheck(a.id)}>{t("Run it now")}</button>} />}
      {itemText === "summary" && (rep ? <div className="card" style={{ padding: 16 }}><ReportView r={rep} angle={rep.angle ?? null} isNew={rep.changes ?? []}
          foot={<span className="tiny dim">{t("{value} · {length} sources · updated {value2}{value3}", { value: rep.length === "full" ? msg("Full") : msg("Short"), length: rep.citations.length, value2: fmtWhen(rep.at), value3: rep.changes?.length ? t(" · {length} new since the last check", { length: rep.changes.length }) : "" })}</span>} /></div>
        : a.checkAsked ? <div className="small dim">{t("Checking now · the report lands in a minute or two.")}</div> : !real && <RSummary a={a} go={() => setT("new")} />)}
      {itemText === "history" && <RHistory a={a} />}
      {itemText === "new" && <RNew a={a} />}
      {itemText === "company" && <RCompany a={a} />}
      {itemText === "presence" && <RPresence a={a} />}
      {itemText === "people" && <RPeople a={a} />}
      {itemText === "notes" && <RNotes a={a} />}
    </div>
  );
}
function FindingRow({ a, f, fresh }: { a: Account; f: Account["findings"][number]; fresh?: boolean }) {
  return <Row icon={<Src k={f.source} sm />} title={<>{f.title}{fresh && <span className="tag acc" style={{ marginLeft: 6 }}>{t("New")}</span>}</>}
    meta={<>{f.detail ? `${f.detail} · ` : ""}{f.why ? <span><b>{t("Why it matters:")}</b> {f.why}</span> : fmtDay(f.at)}</>}
    right={<><SourceLink url={f.url} /><span className="small dim">{fmtDay(f.at)}</span>{f.used ? <span className="small dim">{t("In the play")}</span> : <button className="btn ghost small" onClick={() => flow.useFinding(a.id, f.id)}>{t("Use in the play")}</button>}</>} />;
}
function RSummary({ a, go }: { a: Account; go: () => void }) {
  const r = a.research;
  const glance: [string, string][] = [[t("Sells"), r.sells[0]?.[1] ?? "–"], [t("Positions as"), r.position.now], [t("Sells through"), r.howSell.map((x) => x[1]).slice(0, 2).join(" · ")], ...r.doing.slice(0, 2), [t("Shows up on"), r.channels.slice(0, 3).map((c) => `${c.name} ${c.followers !== "–" ? c.followers : ""}`.trim()).join(" · ")]];
  return (
    <>
      <div className="card"><div className="small dim">{t("Their goal right now")}</div><div style={{ fontSize: "var(--t-lg)", fontWeight: 600, margin: "6px 0" }}>{r.goal}</div><div className="small dim">{r.goalFrom}</div></div>
      <Section title={<>{t("How we can help")} <span className="dim" style={{ fontWeight: 400 }}>{t("goes to {owner} and into the plays", { owner: a.owner })}</span></>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Who")}</th><th>{t("Their goal")}</th><th>{t("How we fit")}</th><th>{t("Proof")}</th></tr></thead>
          <tbody>{r.help.map((h) => <tr key={h.who}><td><b>{h.who}</b></td><td className="wrap">{h.goal}</td><td className="wrap">{h.fit}</td><td className="wrap">{h.proof}</td></tr>)}</tbody></table></div>
      </Section>
      <Section title={t("Latest findings")} action={<button className="btn ghost small" onClick={go}>{t("All findings")}</button>}>
        {a.findings.length ? <List>{a.findings.slice(0, 3).map((f) => <FindingRow key={f.id} a={a} f={f} />)}</List> : <div className="small dim">{t("Nothing yet. Run a check.")}</div>}
      </Section>
      <Section title={t("At a glance")}><div className="card"><KV rows={glance} /></div></Section>
    </>
  );
}
function RHistory({ a }: { a: Account }) {
  const h = a.reports ?? [];
  return h.length ? <List>{h.map((x, i) => <Row key={`${x.at}-${i}`} icon={<Icon name="history" size={16} />} title={fmtWhen(x.at)} meta={x.changes.length ? x.changes.join(" · ") : x.summary}
    right={<span className={`tag ${x.changes.length ? "good" : ""}`}>{x.changes.length ? `+${x.changes.length}` : t("No change")}</span>} />)}</List>
    : <Empty icon="history" title={t("No reports yet")} text={t("The first one comes with the first check.")} />;
}
function RNew({ a }: { a: Account }) {
  const fresh = new Set(a.findings.filter((f) => f.at > a.seenAt).map((f) => f.id));
  return (
    <>
      <Section title={<>{t("Findings")} <span className="dim" style={{ fontWeight: 400 }}>{t("newest first · public sources only")}</span></>}>
        {a.findings.length ? <List>{a.findings.map((f) => <FindingRow key={f.id} a={a} f={f} fresh={fresh.has(f.id)} />)}</List> : <Empty icon="search" title={t("No findings yet")} text={t("Run a check.")} />}
      </Section>
      <Section title={t("Checks")}><List>{a.checks.map((c) => <Row key={c.id} icon={<Icon name="history" size={16} />} title={fmtWhen(c.at)} meta={tn(SOURCES.length, "{count} source", "{count} sources")} right={<span className="small dim">{c.found ? t("{found} new", { found: c.found }) : t("Nothing new")}</span>} />)}</List></Section>
    </>
  );
}
function RCompany({ a }: { a: Account }) {
  const r = a.research;
  return (
    <div className="grid2">
      <div className="card"><b className="small">{t("What they sell")}</b><KV rows={r.sells} /></div>
      <div className="card"><b className="small">{t("How they position")}</b>{r.position.changed && <span className="tiny dim"> {t("· changed {value}", { value: fmtDay(r.position.changed) })}</span>}
        <div style={{ fontWeight: 500, margin: "8px 0 4px" }}>{r.position.now}</div>{r.position.was && <div className="small dim" style={{ textDecoration: "line-through" }}>{r.position.was}</div>}<div className="small dim" style={{ marginTop: 6 }}>{r.position.read}</div></div>
      <div className="card"><b className="small">{t("How they sell")}</b><KV rows={r.howSell} /></div>
      <div className="card"><b className="small">{t("What they’re doing")}</b><KV rows={r.doing} /></div>
    </div>
  );
}
function RPresence({ a }: { a: Account }) {
  const r = a.research;
  return (
    <>
      <Section title={<>{t("Channels")} <span className="dim" style={{ fontWeight: 400 }}>{t("followers change: last 30 days")}</span></>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>{t("Channel")}</th><th className="num">{t("Followers")}</th><th className="num">{t("30 days")}</th><th>{t("Posts")}</th><th>{t("About")}</th><th>{t("Last post")}</th></tr></thead>
          <tbody>{r.channels.map((c) => <tr key={c.name}><td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Src k={c.src} sm /><span className="col" style={{ gap: 0 }}><b>{c.name}</b><span className="sub">{c.handle}</span></span></span></td><td className="num">{c.followers}</td><td className="num" style={{ color: "var(--ok)" }}>{c.change}</td><td>{c.posts}</td><td>{c.about}</td><td className="sub">{c.last}</td></tr>)}</tbody></table></div>
      </Section>
      <Section title={<>{t("Ads they run")} <span className="dim" style={{ fontWeight: 400 }}>{t("from the ad libraries")}</span></>}>
        <div className="tcard"><table className="dt ah"><tbody>{r.ads.map(([k, v, w]) => <tr key={k}><td><b>{tx(k)}</b></td><td>{v}</td><td className="wrap">{w}</td></tr>)}</tbody></table></div>
      </Section>
    </>
  );
}
function RPeople({ a }: { a: Account }) {
  const ppl = a.research.people.length ? a.research.people : a.people.map((p) => ({ name: p.name, title: p.title, what: "–", about: t("No public activity in 30 days"), at: "" }));
  return <Section title={<>{t("Their people on LinkedIn")} <span className="dim" style={{ fontWeight: 400 }}>{t("public posts and comments, last 30 days")}</span></>}>
    <List>{ppl.map((p, i) => <Row key={`${p.name}-${i}`} icon={<span className="ob-av">{p.name.split(" ").map((x) => x[0]).join("").slice(0, 2)}</span>} title={<>{p.name} <span className="dim" style={{ fontWeight: 400 }}>· {p.title}</span></>} meta={`${p.what} · ${p.about}`} right={<span className="small dim">{p.at ? fmtDay(p.at) : "–"}</span>} />)}</List>
  </Section>;
}
function RNotes({ a }: { a: Account }) {
  const [itemText, setT] = useState("");
  return (
    <Section title={t("What we’ve learned")}>
      <div className="row" style={{ gap: 8, marginBottom: 12 }}><input className="input" placeholder={t("Add what you learned")} value={itemText} onChange={(e) => setT(e.target.value)} style={{ flex: 1 }} aria-label={t("Note")} />
        <button className="btn small" disabled={!itemText.trim()} onClick={() => { flow.addNote(a.id, itemText); setT(""); }}>{t("Add note")}</button></div>
      {a.notes.length ? <List>{a.notes.map((n) => <Row key={n.id} icon={<span className={`tag ${n.kind === "sales" ? "good" : n.kind === "agent" ? "mute" : "acc"}`}>{n.kind === "agent" ? t("Agent") : n.kind === "sales" ? t("Sales") : t("Marketing")}</span>} title={n.text} meta={`${n.by} · ${fmtDay(n.at)}`} />)}</List> : <Empty icon="file" title={t("No notes yet")} />}
    </Section>
  );
}

// ---- Committee: one slot per buying role ----------------------------------------------------------------------------
function Committee({ a }: { a: Account }) {
  const [adding, setAdding] = useState<Role | "" | null>(null);
  const filled = ROLES.filter((r) => a.people.some((p) => p.role === r));
  const others = a.people.filter((p) => !p.role);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="covmeter" title={t("Roles with someone: {value1}", { value1: filled.join(", ") || "none" })}>
        <span className="small"><b>{t("{value} of 5 roles", { value: rolesFilled(a) })}</b> {t("covered")}</span>
        <span className="covbar">{ROLES.map((r) => <i key={r} className={filled.includes(r) ? "on" : ""} title={tx(r)} />)}</span>
        <span className="grow" />
        <button className="btn small" disabled={!missingRoles(a).length} onClick={() => { const m = missingRoles(a)[0]; if (m) flow.findPerson(a.id, m); }}>{t("Find people")}</button>
        <button className="btn small" onClick={() => setAdding("")}><Icon name="plus" size={14} />{t("Add person")}</button>
      </div>
      {adding !== null && <AddPerson a={a} role={adding || undefined} close={() => setAdding(null)} />}
      {/* One compact row per role: role | person | latest signal | menu. */}
      <div className="tcard"><table className="dt ah abmbg">
        <thead><tr><th>{t("Role")}</th><th>{t("Person")}</th><th>{t("Latest signal")}</th><th /></tr></thead>
        <tbody>{ROLES.flatMap((r) => { const ps = a.people.filter((p) => p.role === r);
          return ps.length ? ps.map((p) => <PersonRow key={p.id} a={a} p={p} role={r} />)
            : [<tr key={r}><td>{tx(r)}</td><td><span className="tiny warnt">{t("Missing")}</span></td><td className="sub">—</td>
              <td className="num"><span className="row" style={{ gap: 6, justifyContent: "flex-end" }}><button className="btn small" onClick={() => flow.findPerson(a.id, r)}>{t("Find person")}</button><button className="btn ghost small" onClick={() => setAdding(r)}>{t("Add")}</button></span></td></tr>]; })}</tbody>
      </table></div>
      {others.length > 0 && <Section title={<>{t("No role yet")} <span className="dim" style={{ fontWeight: 400 }}>{others.length}</span></>}><div className="tcard"><table className="dt ah abmbg"><tbody>{others.map((p) => <PersonRow key={p.id} a={a} p={p} />)}</tbody></table></div></Section>}
      {a.others.length > 0 && <Section title={<>{t("Others at {name}", { name: a.name })} <span className="dim" style={{ fontWeight: 400 }}>{a.others.length}</span></>}>
        <List>{a.others.map((p) => <Row key={p.id} icon={<Av name={p.name} />} title={p.name} meta={`${p.title}${p.latest ? ` · ${p.latest}` : ""}`} right={<button className="btn ghost small" onClick={() => flow.promote(a.id, p.id, missingRoles(a)[0])}>{t("Add to the buying group")}</button>} />)}</List></Section>}
    </div>
  );
}
function PersonRow({ a, p, role }: { a: Account; p: Person; role?: Role }) {
  const undoable = useUndo(); const [gone, setGone] = useState(false);
  if (gone) return null;
  return (
    <tr>
      <td>{role ?? <span className="sub">{t("No role")}</span>}</td>
      <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Av name={p.name} /><Link className="lnk" href={`/abm/people/${p.id}`}>{p.name}</Link><span className="sub">{p.title}</span>{p.joined && <span className="tag acc" title={t("Joined from {from}", { from: p.joined.from })}>{t("New job")}</span>}</span></td>
      <td className="small">{p.latest ?? <span className="sub">—</span>}</td>
      <td className="num"><details className="abmmenu"><summary aria-label={t("More for {name}", { name: p.name })}>⋯</summary>
        <div className="abmmenu-pop"><label className="small">{t("Role")}<select className="input acctsel" aria-label={t("Role for {name}", { name: p.name })} value={tx(p.role ?? "") ?? ""} onChange={(e) => flow.setRole(a.id, p.id, (e.target.value || undefined) as Role | undefined)}><option value="">{t("No role")}</option>{ROLES.map((r) => <option key={r} value={r}>{tx(r)}</option>)}</select></label>
          <button type="button" className="btn ghost small" onClick={() => { setGone(true); undoable({ message: t("{name} removed from the buying group", { name: p.name }), run: () => flow.removePerson(a.id, p.id), onUndo: () => setGone(false) }); }}>{t("Remove from the buying group")}</button></div></details></td>
    </tr>
  );
}
/** Add a person inline: paste their LinkedIn and the name fills in; role and email optional. */
function AddPerson({ a, role, close }: { a: Account; role?: Role; close: () => void }) {
  const [li, setLi] = useState(""); const [name, setName] = useState(""); const [title, setTitle] = useState(""); const [r, setR] = useState<Role | "">(role ?? ""); const [email, setEmail] = useState("");
  const found = /linkedin\.com\/in\/[a-z0-9]+-[a-z0-9]+/i.test(li);
  useEffect(() => { if (!found || name) return; const sl = li.split("/in/")[1]!.split(/[/?]/)[0]!.split("-").filter((x) => x && !/\d/.test(x)); setName(sl.slice(0, 2).map((x) => x[0]!.toUpperCase() + x.slice(1)).join(" ")); }, [li, found, name]);
  return (
    <div className="card row" style={{ padding: 12, gap: 8, flexWrap: "wrap" }}>
      <input className="input" style={{ width: 200 }} aria-label={t("LinkedIn profile")} placeholder={t("LinkedIn URL (fills the name)")} value={li} onChange={(e) => setLi(e.target.value)} autoFocus />
      <input className="input" style={{ width: 150 }} aria-label={t("Name")} placeholder={t("Name")} value={name} onChange={(e) => setName(e.target.value)} />
      <input className="input" style={{ width: 160 }} aria-label={t("Title")} placeholder={t("Title")} value={title} onChange={(e) => setTitle(e.target.value)} />
      <input className="input grow" style={{ minWidth: 150 }} aria-label={t("Email")} placeholder={t("Email (optional)")} value={email} onChange={(e) => setEmail(e.target.value)} />
      <select className="input acctsel" aria-label={t("Role")} value={r} onChange={(e) => setR(e.target.value as Role | "")}><option value="">{t("Role")}</option>{ROLES.map((x) => <option key={x} value={x}>{x}</option>)}</select>
      <button className="btn small" disabled={!name.trim()} onClick={() => { flow.addPerson(a.id, { name: name.trim(), title: title.trim(), role: r || undefined, email: email.trim() || undefined, linkedin: found ? li.replace(/^https?:\/\//, "") : undefined, by: me() }); close(); }}>{t("Add person")}</button>
      <button className="btn ghost small" onClick={close}>{t("Cancel")}</button>
    </div>
  );
}

// ---- Activity: everything that happened, filterable; notes with @mentions beside it --------------------------------
function Activity({ a }: { a: Account }) {
  type Ev = { at: string; kind: string; who: string; text: string; url?: string };
  const s = useAbmFlow();
  const ev: Ev[] = [
    ...a.history.map((m) => ({ at: m.at, kind: msg("Stage"), who: m.by, text: `${STAGE_LABEL[m.to]} · ${m.why}` })),
    ...a.sales.filter((x) => new Date(x.at).getTime() <= Date.now()).map((x) => ({ at: x.at, kind: msg("Sales"), who: "HubSpot", text: x.text })),
    ...a.notes.filter((n) => !n.text.startsWith("Moved to")).map((n) => ({ at: n.at, kind: n.kind === "agent" ? t("Research") : t("Note"), who: n.by, text: n.text })),
    ...a.findings.map((f) => ({ at: f.at, kind: msg("Research"), who: t("Agent"), text: f.title, url: f.url })),
    ...(a.handoff ? [{ at: a.handoff.at, kind: msg("Sales"), who: t("Hand-off"), text: t("Handed off to {to} · {text}{value3}", { to: a.handoff.to, text: tx(handoffLine(a.handoff, s.setup.connected.slack || !isLive()).text), value3: a.handoff.accepted ? " · accepted" : "" }) }] : []),
  ].sort((x, y) => (x.at < y.at ? 1 : -1));
  const kinds = [...new Set(ev.map((x) => x.kind))]; const [k, setK] = useState<string>(msg("All"));
  const shown = ev.filter((x) => k === "All" || x.kind === k);
  // The signals timeline and stage moves come first; notes, research and hand-offs follow.
  const other = ev.filter((x) => x.kind !== "Stage" && !(x.kind === "Sales" && x.who === "HubSpot"));
  return (
    <div className="col" style={{ gap: 20 }}>
      <Talk a={a} />
      <JourneyTab a={a} />
      {other.length > 0 && <Section title={t("Notes, research and hand-offs")}><List>{other.slice(0, 40).map((x, i) => <Row key={i} icon={<span className="tag mute">{tx(x.kind)}</span>} title={x.text} meta={`${fmtDay(x.at)} · ${x.who}`} right={<SourceLink url={x.url} />} />)}</List></Section>}
      <div hidden>
        <div className="chips" role="group" aria-label={t("Filter")} style={{ marginBottom: 12 }}>{[msg("All"), ...kinds].map((x) => <button key={x} className={k === x ? "on" : ""} onClick={() => setK(x)}>{x}</button>)}</div>
        {shown.length ? <List>{shown.slice(0, 80).map((x, i) => <Row key={i} icon={<span className="tag mute">{tx(x.kind)}</span>} title={x.text} meta={`${fmtDay(x.at)} · ${x.who}`} />)}</List> : <Empty icon="history" title={t("Nothing yet")} />}
      </div>
    </div>
  );
}
function Talk({ a }: { a: Account }) {
  const [itemText, setT] = useState("");
  const cm = a.comments ?? [];
  return (
    <Section title={<>{t("Notes")} <span className="dim" style={{ fontWeight: 400 }}>{t("@ someone and they get it in Slack; replies come back here and onto HubSpot")}</span></>}>
      {cm.length > 0 && <List>{cm.map((c) => <Row key={c.id} icon={<Av name={c.by} />} title={<span>{c.text.split(/(@[A-Z][a-z]+ [A-Z]\.)/).map((x, i) => (x.startsWith("@") ? <b key={i} style={{ color: "var(--acc-ink)" }}>{x}</b> : x))}</span>} meta={`${c.by} · ${fmtWhen(c.at)}${c.from ? t(" · from {from}", { from: c.from }) : ""}`} />)}</List>}
      <div className="row" style={{ gap: 8, marginTop: cm.length ? 12 : 0 }}><input className="input" placeholder={t("Write a note")} value={itemText} onChange={(e) => setT(e.target.value)} style={{ flex: 1 }} aria-label={t("Note")} onKeyDown={(e) => { if (e.key === "Enter" && itemText.trim()) { flow.comment(a.id, itemText); setT(""); } }} />
        <button className="btn small" disabled={!itemText.trim()} onClick={() => { flow.comment(a.id, itemText); setT(""); }}>{t("Post")}</button></div>
    </Section>
  );
}
