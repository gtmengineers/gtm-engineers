"use client";
import { t, tn } from "@/lib/i18n";
// Results (the one thing to fix first, then label/value numbers; large = breakdowns by week, segment, campaign),
// Sending health (planner and domain checks now; mailboxes and ramp once a sending tool exists), Accounts & People
// (kept records, bulk Send to a play / Add to ABM) and one Record with its timeline. flows.md F14–F16.
import { RiCheckLine, RiCloseLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { PersonAvatar, scheduleFrom, ScheduleEditor, useFrame, useThing, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Group, Line, Row, Toggle, Warn, Skeleton } from "@/components/agent-frame/ui";
import { ExportButtons } from "./cards";
import { CompanyTile } from "./grid";
import { Act, Blank, downloadCsv, PanelTitle, PhoneNote, Primary, Status, Tabs } from "./ui";

/* ------------------------------------------------------------------ Results */


export function ResultsView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const [period, setPeriod] = useState("30");
  const { openArtifact } = useFrame();
  const d = useView("outbound.results").data;
  if (variant === "cl") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={t("Starts when sending is connected (coming soon)")} />
      <Group title={t("Until then")}><Row label={t("Lists")} value="6" /><Row label={t("People with a verified email")} value="1,182" /><Row label={t("Drafts approved")} value="198" /></Group>
      <Line>{t("Open rate is never shown: tracking stays off for cold email.")}</Line>
    </div>
  );
  if (variant === "early") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={t("Too early to tell")} />
      <Group><Row label={t("Emailed so far")} value="140" sub={t("Judged after 500")} /><Row label={t("Replies")} value="3" /><Row label={t("Bounce rate")} value="0.7%" /></Group>
    </div>
  );
  if (!d) return <Skeleton rows={4} />;
  const RESULTS = d.summary;
  const good = variant === "good";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={period === "7" ? t("Last 7 days · Dec 1 – Dec 7") : period === "30" ? t("Last 30 days · Nov 8 – Dec 7") : t("Last 90 days · Sep 9 – Dec 7")} right={
        <div role="radiogroup" aria-label={t("Period")} className="flex gap-1 rounded-full bg-background-tertiary-default p-1">
          {[["7", t("7 days")], ["30", t("30 days")], ["90", t("90 days")]].map(([k, l]) => <button key={k} type="button" role="radio" aria-checked={period === k} onClick={() => setPeriod(k!)} className={cx("h-8 cursor-pointer rounded-full px-3 text-body-2-medium max-lg:h-10", period === k ? "bg-background-primary-default text-text-primary shadow-xs" : "text-text-secondary")}>{l}</button>)}
        </div>
      } />
      <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default px-4 py-3.5">
        <p className="text-body-2-regular text-text-tertiary">{t("The one thing to fix")}</p>
        <p className="text-body-medium text-text-primary">{good ? t("Nothing broken · 1 lead per 127 people: scale it") : `${RESULTS.fix.title}: ${RESULTS.fix.line}`}</p>
        <div>{good ? <Act label="Scale Mid-size carriers" price="$4.80" done="Scaling Mid-size carriers" /> : <Primary label={RESULTS.fix.action} price="" onClick={() => openArtifact(/offer/i.test(RESULTS.fix.action) ? "offers" : "campaign")} />}</div>
      </div>
      <Group>{(good ? RESULTS.goodStats : period === "7" ? RESULTS.weekStats : RESULTS.stats).map(([k, v]) => <Row key={k} label={k} value={v} />)}</Group>
      <Group title={t("By offer")}>{RESULTS.byOffer.map((o) => <Row key={o.name} label={o.name} sub={t("{sent} emailed · {pos} positive", { sent: o.sent, pos: o.pos })} value={o.reply} />)}</Group>
      {expanded ? (
        <>
          <Group title={t("By week")}>
            <div className="flex h-40 items-end gap-3 py-3 pe-3">
              {RESULTS.weeks.map((w) => (
                <div key={w.w} className="flex flex-1 flex-col items-center gap-1">
                  <div className="flex w-full items-end justify-center gap-1" style={{ height: 110 }}>
                    <span className="w-1/3 rounded-t-md bg-accent-500/30" style={{ height: `${(w.sent / 212) * 100}%` }} title={t("{sent} emailed", { sent: w.sent })} />
                    <span className="w-1/3 rounded-t-md bg-accent-500" style={{ height: `${(w.rep / 9) * 100}%` }} title={tn(w.rep, "{count} reply", "{count} replies")} />
                  </div>
                  <span className="text-caption-1-regular text-text-tertiary tabular-nums">{w.w}</span>
                </div>
              ))}
            </div>
            <p className="pb-2 text-body-2-regular text-text-tertiary">{t("Light: emailed · dark: replies")}</p>
          </Group>
          <BreakTable title={t("By segment")} head={["Segment", "Emailed", "Reply rate", "Positive", "People per lead", "Meetings"]} rows={d.rows.map((s) => [<span key="n">{s.name}{s.paused && <span className="block text-caption-1-regular text-text-tertiary">{s.paused}</span>}</span>, s.sent, s.reply, s.pos, s.ppl || "—", s.meet])} />
          <BreakTable title={t("By offer")} head={["Offer", "Emailed", "Reply rate", "Positive", "People per lead"]} rows={RESULTS.byOffer.map((o) => [o.name, o.sent, o.reply, o.pos, o.ppl ?? "—"])} />
          <BreakTable title={t("By campaign")} head={["Campaign", "Emailed", "Reply rate", "Positive"]} rows={RESULTS.byCampaign.map((c) => [c.name, c.sent, c.reply, c.pos])} />
          <Line>{t("Others like you: 2.4% reply rate for US legal-tech senders this month (shown when shared data exists).")}</Line>
          <PhoneNote what={t("see the breakdowns")} />
        </>
      ) : (
        <Line>{t("Open rate is never shown: tracking stays off for cold email.")}</Line>
      )}
    </div>
  );
}

function BreakTable({ title, head, rows }: { title: string; head: string[]; rows: (string | number | ReactNode)[][] }) {
  return (
    <section className="flex flex-col gap-1.5">
      <p className="px-1 text-body-medium text-text-secondary">{title}</p>
      <div className="overflow-x-auto rounded-2xl bg-background-primary-default shadow-xs ring-1 ring-inset ring-black/5">
        <table className="w-full min-w-[560px] border-separate border-spacing-0 text-body-2-regular">
          <thead><tr>{head.map((h, i) => <th key={h} className={cx("border-b border-border-table px-3 py-2 font-normal text-text-tertiary", i ? "text-end" : "text-start")}>{h}</th>)}</tr></thead>
          <tbody>{rows.map((r, k) => <tr key={k}>{r.map((c, i) => <td key={i} className={cx("border-b border-border-table px-3 py-2.5 text-text-primary", i ? "text-end tabular-nums" : "")}>{c}</td>)}</tr>)}</tbody>
        </table>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ Sending health */

export function SendingView({ variant }: { variant?: string }) {
  const [tab, setTab] = useState(variant === "planner" ? "planner" : variant === "domains" ? "domains" : "mailboxes");
  const [copied, setCopied] = useState(false);
  const { openArtifact } = useFrame();
  const sending = useView("outbound.sending").data;
  // Sending is "connect later" in this phase: only the later-phase state ("later") shows connected mailboxes.
  const cl = variant !== "later";
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Sending health")} right={<Primary label={t("Plan my mailboxes")} onClick={() => openArtifact("sending:planner")} />} /><Blank title={t("No sending domains yet.")} line={t("Plan them now: domains take 2–3 weeks to warm up.")} /></div>;
  if (!sending) return <Skeleton rows={4} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Sending health")} sub={cl ? t("Planner and domain checks work now · mailboxes once a sending tool is connected") : t("Later phase · 3 Smartlead mailboxes on fernway-mail.com · checked 05:30")} />
      <Tabs items={[["mailboxes", t("Mailboxes")], ["ramp", t("Ramp")], ["domains", t("Domain checks")], ["planner", t("Planner")]]} value={tab} onChange={setTab} />
      {tab === "mailboxes" && (cl ? <Blank title={t("Mailboxes and warm-up show here once Smartlead or Instantly is connected.")} line={t("Coming soon. Instantly users can paste their own key now.")} state="waiting" /> : (
        <Group>{sending.rows.map((m) => <Row key={m.id} label={m.who} sub={`${m.warm} · ${m.cap} · ${m.ramp}`} value={<Status tone={m.status === "Sending" ? "good" : m.status.startsWith("Paused") ? "amber" : "neutral"} size="sm">{m.status}</Status>} />)}</Group>
      ))}
      {tab === "ramp" && (cl ? <Blank title={t("The ramp starts once a sending tool is connected.")} state="waiting" /> : (
        <>
          <Group title={t("Ramp")}><div className="py-1 pe-3"><ScheduleEditor name="Warm-up ramp step" value={scheduleFrom("Daily 6:00")} /></div><Row label={t("Today")} value="30 a mailbox" sub={t("Day 21 · reply rate steady")} /><Row label={t("Steps back by itself")} sub={t("If the reply rate halves, with Undo")} /></Group>
        </>
      ))}
      {tab === "domains" && (
        <>
          <Group title={t("Daily at 05:30")}>
            {sending.summary.domains.map((d) => (
              <Row key={d.d} label={d.d} sub={<span className="flex flex-wrap gap-x-3">{(["mx", "spf", "dkim", "dmarc", "redirect"] as const).map((k) => <span key={k} className={cx("inline-flex items-center gap-0.5", d[k] ? "text-text-tertiary" : "text-text-primary")}>{d[k] ? <RiCheckLine className="size-3.5" aria-hidden /> : <RiCloseLine className="size-3.5" aria-hidden />}{k.toUpperCase()}</span>)}</span>}
                value={d.dmarc ? <Status tone="good" size="sm">{t("Pass")}</Status> : <Status tone="red" size="sm">{t("DMARC missing")}</Status>} />
            ))}
          </Group>
          <div className="flex flex-col gap-2 rounded-2xl bg-background-primary-default px-4 py-3">
            <p className="text-body-medium text-text-primary">{t("fernway-mail.com has no DMARC record")}</p>
            <code className="rounded-lg bg-background-secondary-default px-3 py-2 text-body-2-regular break-all text-text-primary">{t("v=DMARC1; p=none; rua=mailto:dmarc@fernway.io")}</code>
            <div className="flex flex-wrap items-center gap-2">{copied ? <Done>{t("Copied")}</Done> : <Primary label={t("Copy the record")} onClick={() => { void navigator.clipboard?.writeText("v=DMARC1; p=none; rua=mailto:dmarc@fernway.io"); setCopied(true); }} />}<Act label={t("Check again")} variant="secondary" done={t("Checked just now · DMARC still missing")} undo={false} /></div>
          </div>
        </>
      )}
      {tab === "planner" && (
        <>
          <Group title={t("300 emails a day")}>
            <Row label={t("Mailboxes")} value="20 Google" />
            <Row label={t("Domains")} value="7" />
            <Row label={t("Ready")} value="Dec 21" sub={t("15-day warm-up")} />
            <Row label={t("Monthly cost")} value="$180" sub={t("At Smartlead and Google Workspace prices; paid to them, not us")} />
          </Group>
          <Line>{t("Change the number: \"plan 500 a day\".")}</Line>
        </>
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ Accounts & People, Record */

export function RecordsView({ variant, expanded }: { variant?: string; expanded: boolean }) {
  const { openArtifact } = useFrame();
  const [tab, setTab] = useState("accounts");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const rec = useView("outbound.records", variant === "replied" ? { variant } : undefined).data;
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Accounts & People")} /><Blank title={t("Kept rows from your lists land here.")} line={t("Keep rows in a list, or turn on a play.")} /></div>;
  if (!rec) return <Skeleton rows={4} />;
  const rows = rec.rows;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Accounts & People")} sub={variant === "replied" ? t("Legal ops · replied · 3 accounts · 6 people") : variant === "huge" ? t("48,000 people · 9,200 accounts · filter first") : t("1,182 people · 420 accounts · shared with ABM")} />
      <Tabs items={[["accounts", t("Accounts")], ["people", t("People")]]} value={tab} onChange={setTab} />
      {sel.size > 0 && (
        <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2">
          <span className="text-body-2-medium text-text-primary tabular-nums">{t("{value1} selected", { value1: sel.size })}</span>
          <span className="ms-auto flex flex-wrap items-center gap-2"><Act label={t("Add to ABM")} variant="ghost" done={t("Added {size} to ABM", { size: sel.size })} /><Primary label={t("Export")} variant="ghost" onClick={() => downloadCsv("accounts.csv", [["Company", "ICP", "People", "Stage", "Last"], ...rows.filter((a) => sel.has(a.id)).map((a) => [a.company, a.icp, a.people, a.stage, a.last])])} /><Primary label={t("Send {size} to a play", { size: sel.size })} onClick={() => openArtifact("plays")} /></span>
        </div>
      )}
      <Group>
        {tab === "accounts" ? rows.slice(0, expanded ? 12 : 8).map((a) => (
          <Row key={a.id} onClick={() => openArtifact("record:account")} label={<span className="flex items-center gap-2"><span onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()} role="presentation"><Checkbox slot={null} aria-label={t("Select {company}", { company: a.company })} isSelected={sel.has(a.id)} onChange={(v) => { const n = new Set(sel); if (v) n.add(a.id); else n.delete(a.id); setSel(n); }} /></span><CompanyTile name={a.company} />{a.company}{a.customer && <Status size="sm">{t("Customer")}</Status>}</span>}
            sub={`${a.icp} · ${a.people} ${a.people === 1 ? "person" : "people"} · ${a.last}`} value={<Status tone={a.stage === "Meeting booked" ? "good" : a.stage === "Replied" ? "blue" : "neutral"} size="sm">{a.stage}</Status>} />
        )) : rec.summary.people.slice(0, expanded ? 12 : 8).map((l) => (
          <Row key={l.id} onClick={() => openArtifact("record:person")} label={<span className="flex items-center gap-2"><PersonAvatar name={l.name} size="xs" />{l.name}</span>} sub={`${l.title} · ${l.company}`} value={<span className="text-body-2-regular text-text-tertiary">{l.emailState === "verified" ? t("Verified") : l.emailState === "risky" ? t("Risky") : t("No email")}</span>} />
        ))}
      </Group>
      <ExportButtons n={rec.summary.accounts} />
    </div>
  );
}

export function RecordView({ variant }: { variant?: string }) {
  const [cust, setCust] = useState(false);
  const [never, setNever] = useState(false);
  const { openArtifact } = useFrame();
  const person = variant === "person";
  const l = useThing("outbound.person", "p1").data?.summary.person;
  if (!l) return <Skeleton rows={4} />;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={person ? l.name : l.company} sub={person ? `${l.title} · ${l.company}` : t("{domain} · {value} people · {city}", { domain: l.domain, value: l.employees.toLocaleString("en-US"), city: l.city })} right={<span className="flex flex-wrap items-center gap-2">{person ? <Primary label={t("Email {name}", { name: "Anika" })} onClick={() => window.location.assign(`mailto:${l.email}`)} /> : <><Primary label={t("Send to a play")} onClick={() => openArtifact("plays")} /><Act label={t("Add to ABM")} variant="secondary" done={t("Added {company} to ABM", { company: l.company })} /></>}</span>} />
      {person ? (
        <Group>
          <Row label={t("Email")} value={<span className="text-body-regular">{l.email}</span>} sub={t("Verified · found by Blitz, checked by MillionVerifier")} />
          <Row label="LinkedIn" value={<span className="text-body-regular text-accent-600">linkedin.com/in/anikarao</span>} />
          <Row label={t("Lists")} value="Legal ops Q1, Mid-size carriers" />
        </Group>
      ) : (
        <Group>
          <Row label={t("Fit")} value={<Status tone="good" size="sm">{t("Keep")}</Status>} sub={l.fitWhy} />
          <Row label="ICP" value="Legal ops" />
          <Row label={t("Customer")} sub={t("Customers are never emailed by Outbound")}><Toggle label={t("Customer")} on={cust} onChange={setCust} /></Row>
          <Row label={t("Never contact")} sub={t("Outbound and ABM")}><Toggle label={t("Never contact")} on={never} onChange={setNever} /></Row>
          <Row label={t("People")} value="Anika Rao, Mark Ellis" />
        </Group>
      )}
      <Group title={t("Timeline")}>
        {[["Today 10:05", "Anika replied: interested"], ["Dec 2", "Emailed · Carriers Q1 variant A"], ["Nov 28", "Found by Hiring-signal outbound (hiring Contract Manager)"], ["Nov 28", "Email verified · Blitz"]].map(([d, textValue]) => <Row key={d + textValue} label={textValue} sub={d} />)}
      </Group>
      {cust && <Warn>Marked as a customer. Outbound will never email Brightwell Health.</Warn>}
    </div>
  );
}
