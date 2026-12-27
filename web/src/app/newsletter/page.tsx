"use client";
// Newsletter: connect your newsletter tool → we read your last sends → confirm how often and what goes in. Then the
// Issues list: the ones coming up as rows with one button, the sent ones as a table.
import { AgentHomeHead, StartCards } from "@/components/agent-home";
import { TurnList, useTurnItems } from "@/components/turn-list";
import { PinnedBar } from "@/components/pinned-bar";
import { AgentMark } from "@/components/agent-mark";
import { ToolLogo } from "@/components/tool-logo";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { AgentPage, CaughtUp, NlSettings, SetupChecklist, STATE_TAG, useFirstVisit } from "@/components/gtm-ui";
import { AGENT_LOOK, Empty, Glyph, List, PageHeader, Row, Section, Stat, Stats, Status, Working } from "@/components/ui";
import { fromLabel, gtm, gtmSnapshot, useGtm } from "@/lib/gtm";
import { NL_TOOLS } from "@/lib/gtm-kit";
import { fmtClock } from "@/lib/dates";
import { isLive } from "@/lib/mode";
import { planItems } from "@/lib/gtm/issue";
import { takeTool, useNlAudiences, useNlSync, type NlAudiences } from "@/lib/gtm/nlsend";

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const L = AGENT_LOOK.newsletter!;
const nlDate = (d: string) => new Date(d).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
/** An issue's state as a dot and a word. */
function IssueState({ s }: { s: string }) {
  const copy = useGtm().newsletter.tool?.key === "copy";  // copy and paste: approved here, nothing scheduled
  const [label, tone] = s === "scheduled" && copy ? ["Approved", "good"] : STATE_TAG[s] ?? [s, "mute"];
  return <Status tone={tone as "good" | "warn" | "acc" | "mute"}>{s === "plan" ? "Needs you" : label}</Status>;
}

export default function Newsletter() {
  const g = useGtm();
  return <AgentPage agent="newsletter">{g.newsletter.setup === "done" ? <Suspense><Issues /></Suspense> : <Setup />}</AgentPage>;
}

function Step({ n, title, done, hint, off, children }: { n: number; title: string; done?: boolean; hint?: string; off?: boolean; children?: React.ReactNode }) {
  return (
    <section className={`step ${off ? "off" : ""}`}>
      <div className="stephd"><span className={`stepno ${done ? "done" : ""}`}>{done ? "✓" : n}</span><b className="grow">{title}</b>{hint && <span className="small dim">{hint}</span>}</div>
      {!off && children && <div className="stepbd">{children}</div>}
    </section>
  );
}

function Setup() {
  const g = useGtm(); const nl = g.newsletter;
  const connected = nl.setup !== "connect"; const [more, setMore] = useState(false);
  // Live: a Mailchimp or Kit connected on Connections moves setup on, with its real lists.
  const live = isLive(); const a = useNlAudiences();
  useEffect(() => { if (live && a?.tool && (nl.setup === "connect" || (nl.tool?.key !== "copy" && nl.tool?.key !== a.tool))) takeTool(a); }, [live, a, nl.setup, nl.tool?.key]);
  if (live) return <LiveSetup a={a} />;
  // Four common tools first; the rest under "More tools".
  const tools = more ? NL_TOOLS : NL_TOOLS.slice(0, 4);
  const avg = nl.issues.length ? Math.round(nl.issues.reduce((n, i) => n + (i.stats!.clicks / i.stats!.delivered), 0) / nl.issues.length * 1000) / 10 : 0;
  return (
    <div className="setup">
      <PageHeader icon={<AgentMark agent="newsletter" size={32} />} title="Set up Newsletter" sub="Sent from your own tool, to your own list" />
      <Step n={1} title="Connect your newsletter tool" done={connected} hint={connected ? nl.tool?.name : undefined}>
        {!connected && <List>{tools.map((t) => (
          <Row key={t.name} icon={<ToolLogo name={t.name} size={28} />} title={t.name} meta={t.note && <span title={t.note}>{t.support === "copy" ? "Copy and paste" : t.support === "partly" ? "Partly supported" : t.note.split(";")[0]}</span>}
            right={<button className={`btn small ${t.name === "Mailchimp" ? "primary" : ""}`} onClick={() => gtm.connectTool(t.name)}>{t.support === "copy" ? `Use ${t.name}` : t.how === "API key" ? `Paste a ${t.name} key` : `Connect ${t.name}`}</button>} />
        ))}{!more && NL_TOOLS.length > 4 && <div className="lrow"><button className="linkbtn small" onClick={() => setMore(true)}>More tools ({NL_TOOLS.length - 4})</button></div>}</List>}
      </Step>
      <Step n={2} title="Your newsletter" done={nl.setup === "confirm"} off={!connected} hint={nl.setup === "confirm" ? `From your last ${nl.issues.length} issues` : undefined}>
        {nl.setup === "reading" ? <div className="row small dim"><span className="spin" />Reading your last 10 sends</div> : nl.setup === "confirm" ? (
          <div className="col" style={{ gap: 12 }}>
            <Stats>
              <Stat label="Subscribers" value={nl.tool?.count.toLocaleString("en-US") ?? "–"} />
              <Stat label="Click rate" value={`${avg}%`} note="Average" />
              <Stat label="Best topic" value="Renewals" />
            </Stats>
            <List>{nl.issues.map((i) => <Row key={i.id} icon={<Glyph icon="mail" tint="var(--n500)" />} title={i.subject} meta={nlDate(i.sendAt)} right={i.stats && <span className="small dim">{(i.stats.clicks / i.stats.delivered * 100).toFixed(1)}% clicks</span>} />)}</List>
          </div>
        ) : null}
      </Step>
      <Step n={3} title="How it goes out" off={nl.setup !== "confirm"}>
        <NlSettings />
      </Step>
      {nl.setup === "confirm" && <PinnedBar><button className="btn primary" onClick={() => gtm.confirmNl()}>Looks right</button></PinnedBar>}
    </div>
  );
}

/** Live setup: Mailchimp or Kit through their own account; any other tool is copy and paste for now. */
function LiveSetup({ a }: { a: NlAudiences | null | undefined }) {
  const g = useGtm(); const nl = g.newsletter; const t = nl.tool; const [more, setMore] = useState(false);
  const tools = more ? NL_TOOLS : NL_TOOLS.slice(0, 4);
  const lists = a?.lists ?? [];
  return (
    <div className="setup">
      <PageHeader icon={<AgentMark agent="newsletter" size={32} />} title="Set up Newsletter" sub="Sent from your own tool, to your own list" />
      <Step n={1} title="Connect your newsletter tool" done={!!t} hint={t ? (t.key === "copy" ? `${t.name} · copy and paste` : t.name) : undefined}>
        {!t && <List>{tools.map((x) => {
          const sends = x.name === "Mailchimp" || x.name === "Kit";
          return <Row key={x.name} icon={<ToolLogo name={x.name} size={28} />} title={x.name} meta={sends ? (x.note ?? "Drafts, scheduling, tests and results") : <span title="We give you each issue to paste into it">Soon · copy and paste for now</span>}
            right={a === undefined && sends ? <span className="small dim">Checking…</span> : <button className={`btn small ${x.name === "Mailchimp" ? "primary" : ""}`} onClick={() => gtm.connectTool(x.name)}>{sends ? `Connect ${x.name}` : `Use ${x.name}`}</button>} />;
        })}{!more && NL_TOOLS.length > 4 && <div className="lrow"><button className="linkbtn small" onClick={() => setMore(true)}>More tools ({NL_TOOLS.length - 4})</button></div>}</List>}
        {a?.error && !t && <div className="small dim" role="alert">{a.error}</div>}
      </Step>
      <Step n={2} title="Your list" done={!!t} off={!t} hint={t?.key === "copy" ? undefined : t ? `From ${t.name}` : undefined}>
        {t?.key === "copy" ? <div className="small dim">You copy each approved issue into {t.name}. <button className="linkbtn" onClick={() => gtm.disconnectTool()}>Pick another tool</button></div>
          : t ? <div className="col" style={{ gap: 12 }}>
            <Stats><Stat label="Subscribers" value={t.count ? t.count.toLocaleString("en-US") : "–"} note={t.audience} /></Stats>
            {lists.length > 1 && <label className="row small" style={{ gap: 8 }}>List<select className="input" style={{ width: "auto" }} aria-label="List" value={t.listId ?? ""} onChange={(e) => a && takeTool(a, e.target.value)}>{lists.map((l) => <option key={l.id} value={l.id}>{l.name}{l.count !== null ? ` · ${l.count.toLocaleString("en-US")}` : ""}</option>)}</select></label>}
          </div> : null}
      </Step>
      <Step n={3} title="How it goes out" off={!t}><NlSettings /></Step>
      {nl.setup === "confirm" && t && <PinnedBar><button className="btn primary" onClick={() => gtm.confirmNl()}>Looks right</button></PinnedBar>}
    </div>
  );
}

function Issues() {
  const g = useGtm(); const nl = g.newsletter; const router = useRouter(); const first0 = useFirstVisit("newsletter"); useNlSync();
  const people = (n: number) => (n ? `${n.toLocaleString("en-US")} people` : "Your list");
  // More than one newsletter: the overview shows one at a time.
  const lists = nl.lists ?? []; const active = lists.find((x) => x.id === nl.active); const nlId = active?.id ?? "main";
  const issues = nl.issues.filter((i) => (i.nl ?? "main") === nlId); const first = first0 && !active;
  const meta = active ?? { name: nl.tool?.audience ?? "Newsletter", cadence: nl.cadence, day: nl.day, time: nl.time, count: nl.tool?.count ?? 0 };
  const open = issues.filter((i) => i.state !== "sent"); const sent = issues.filter((i) => i.state === "sent");
  const button = (s: string) => (s === "plan" ? "Pick what goes in" : s === "review" ? "Review" : "Open");
  const lead = open[0]; const needs = open.filter((i) => i.state === "plan" || i.state === "review");
  const last = sent.find((i) => i.stats); const rate = (i: typeof last) => (i?.stats ? (i.stats.clicks / i.stats.delivered) * 100 : 0);
  const avg = sent.filter((i) => i.stats).reduce((n, i) => n + rate(i), 0) / Math.max(1, sent.filter((i) => i.stats).length);
  const topLink = last?.stats?.links.slice().sort((a, b) => b.clicks - a.clicks)[0];
  const writing = open.filter((i) => i.state === "writing" || i.state === "waiting_claude");
  const verb = (i: NonNullable<typeof lead>) => `Review issue #${i.no}`;
  const startIssue = () => { gtm.planNextIssue(); const id = gtmSnapshot().newsletter.issues[0]?.id; if (id) router.push(`/newsletter/i/${id}`); };
  const askedNew = useSearchParams().get("new") === "issue";
  useEffect(() => { if (askedNew) startIssue(); }, [askedNew]); // eslint-disable-line react-hooks/exhaustive-deps
  const newIssue = (cls: string) => <button className={`btn ${cls}`} title="Plans the next issue; you pick what goes in, your Claude writes it" onClick={startIssue}>Plan next issue</button>;
  const reviewing = !!(needs[0] || (first && lead));
  const turn = useTurnItems("newsletter");
  const primary = turn.length ? null : reviewing ? <Link className="btn primary" href={`/newsletter/i/${(needs[0] ?? lead)!.id}`}>{verb((needs[0] ?? lead)!)}</Link> : newIssue("primary");
  const switcher = (
    <span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>
      {lists.length > 0 && <select className="input" style={{ width: "auto" }} aria-label="Newsletter" value={nlId} onChange={(e) => gtm.setActiveNl(e.target.value)}><option value="main">{nl.tool?.audience ?? "Main newsletter"}</option>{lists.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select>}
      {primary}
    </span>);
  const ideasOn = nl.ideas.filter((x) => x.on);
  const steps = [
    { label: `Connect ${nl.tool?.name ?? "your tool"}`, done: !!nl.tool },
    ...(isLive() ? [] : [{ label: "Read your last sends", done: sent.length > 0 }]),
    { label: "Cadence and sender", done: true },
    { label: "Approve your first issue", done: nl.issues.some((i) => i.state === "scheduled" || (i.state === "sent" && i.log.some((l) => /approv/i.test(l.text)))), href: lead ? `/newsletter/i/${lead.id}` : undefined },
  ];
  return (
    <div>
      <AgentHomeHead agent="newsletter" name={active ? active.name : "Newsletter"} extra={`${meta.cadence[0]!.toUpperCase() + meta.cadence.slice(1)} · ${DAYS[meta.day]} ${fmtClock(meta.time)}${meta.count ? ` · ${meta.count.toLocaleString("en-US")} subscribers` : nl.tool?.key === "copy" ? ` · copy into ${nl.tool.name}` : ""}`} actions={switcher} />
      <StartCards agent="newsletter" max={5} items={[
        ...(reviewing ? [{ href: "/newsletter?new=issue", icon: "pen", label: "Plan the next issue", line: "You pick what goes in", cta: "Plan", img: "/cards/nl-plan.jpg" }] : []),
        { href: "/newsletter/reports", icon: "bars", label: "See what got clicked", line: "Clicks per link, first 24 h", cta: "Open reports", img: "/cards/nl-reports.jpg" },
        { href: "/newsletter/audience", icon: "users", label: "Grow your list", line: "Subscribers and growth", cta: "Open audience", img: "/cards/nl-audience.jpg" },
        { href: "/newsletter/new", icon: "plus", label: "Start another newsletter", line: "E.g. one just for customers", cta: "Start", img: "/cards/nl-new.jpg" },
      ]} />
      <TurnList agent="newsletter" />
      {writing.map((i) => <Working key={i.id}>{i.state === "writing" ? `Your Claude is writing issue #${i.no}: 1 lead piece, ${i.plan.items.length} short item${i.plan.items.length === 1 ? "" : "s"}, 1 call to action` : `Issue #${i.no} waits for your Claude`}</Working>)}

      {first && lead ? (
        // First visit: their next issue, already planned from their own recent content.
        <Section title={<>Your next issue <span className="dim" style={{ fontWeight: 400 }}>#{lead.no} · {nlDate(lead.sendAt)}</span></>}>
          <List>
            <Row href={`/newsletter/i/${lead.id}`} icon={<Glyph icon={L.icon} tint={L.tint} />} title={lead.subject || `Issue #${lead.no}`} meta={`To ${lead.to.count ? `${lead.to.count.toLocaleString("en-US")} people · ` : ""}${lead.to.segment}`} right={<IssueState s={lead.state} />} />
            {(lead.state === "plan" && !planItems(lead).length ? ideasOn.slice(0, 3).map((x, k) => [k === 0 ? "Lead" : "Item", x.text, x.from] as const) : [["Lead", lead.plan.lead, ""] as const, ...lead.plan.items.map((t) => ["Item", t, ""] as const)]).map(([kind, text, from], k) => (
              <Row key={k} icon={<span className="tag mute" style={{ minWidth: 44, textAlign: "center" }}>{kind}</span>} title={<span className="small">{text.replace(/^(Lead|Item)\s*:\s*/i, "")}</span>} meta={from ? <span title="Why it's in: where the idea came from">{fromLabel(from)}</span> : undefined} />
            ))}
          </List>
        </Section>
      ) : (
        <Section title={<>Coming up <span className="dim" style={{ fontWeight: 400 }}>{needs.length || ""}</span></>} action={<Link href="/newsletter/issues">All issues</Link>}>
          {!open.length ? <Empty icon="mail" title="Nothing planned" text={sent.length ? "Start the next issue and pick what goes in" : "Start the first issue: pick what goes in, your Claude writes it"} action={newIssue("small")} /> : (
            <List>{open.map((i) => (
              <Row key={i.id} href={`/newsletter/i/${i.id}`} icon={<Glyph icon={L.icon} tint={L.tint} />} title={i.subject ? `#${i.no} ${i.subject}` : <>Issue #{i.no} <span className="dim" style={{ fontWeight: 400 }}>· No subject yet</span></>}
                meta={`${nlDate(i.sendAt)} · ${people(i.to.count)}`}
                right={<><IssueState s={i.state} /><Link className="btn small" href={`/newsletter/i/${i.id}`}>{button(i.state)}</Link></>} />
            ))}
            {needs.length === 0 && <CaughtUp next={lead ? `#${lead.no} goes out ${nlDate(lead.sendAt)}, ${fmtClock(nl.time)}` : undefined} />}
            </List>
          )}
        </Section>
      )}

      {!first && last && (
        <Section title={<>Last issue <span className="dim" style={{ fontWeight: 400 }}>#{last.no} · {nlDate(last.sendAt)}</span></>} action={<Link href={`/newsletter/reports?i=${last.id}`}>Report</Link>}>
          <Stats>
            <Stat label="Click rate" value={`${rate(last).toFixed(1)}%`} note={<span className={rate(last) >= avg ? "good" : "bad"} title="Against your average of the issues before">{rate(last) >= avg ? "▲" : "▼"} vs {avg.toFixed(1)}% avg</span>} href={`/newsletter/reports?i=${last.id}`} />
            <Stat label="Clicks" value={last.stats!.clicks.toLocaleString("en-US")} note={`${last.stats!.delivered.toLocaleString("en-US")} delivered`} />
            <Stat label="Unsubscribes" value={last.stats!.unsubs} />
            {topLink && <Stat label="Top link" value={<span className="small" title={topLink.url} style={{ fontWeight: 500 }}>{topLink.url.replace(/^https?:\/\//, "").slice(0, 28)}</span>} note={`${topLink.clicks} clicks`} />}
          </Stats>
        </Section>
      )}

      {!active && steps.slice(0, -1).some((s) => !s.done) && <Section title="Setup"><SetupChecklist steps={steps} /></Section>}

      {sent.length > 0 && (
        <Section title="Sent" action={<Link href="/newsletter/issues">All issues</Link>}>
          <div className="tcard"><table className="dt">
            <thead><tr><th>Issue</th><th>Sent</th><th className="num">Recipients</th><th className="num" title="Clicks are reliable; opens are inflated by Apple Mail">Click rate</th></tr></thead>
            <tbody>{sent.map((i) => (
              <tr key={i.id} className="click" onClick={() => router.push(`/newsletter/reports?i=${i.id}`)}>
                <td><Link href={`/newsletter/reports?i=${i.id}`}><b>#{i.no} {i.subject}</b></Link></td>
                <td className="dim">{nlDate(i.sendAt)}</td>
                <td className="num">{i.to.count.toLocaleString("en-US")}</td>
                <td className="num">{i.stats ? `${(i.stats.clicks / i.stats.delivered * 100).toFixed(1)}%` : "–"}</td>
              </tr>
            ))}</tbody>
          </table></div>
        </Section>
      )}
    </div>
  );
}
