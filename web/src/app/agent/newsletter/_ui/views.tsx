"use client";
import { msg, t, tx } from "@/lib/i18n";
// Newsletter artifacts: Issue plan, Issue (Ghost-style canvas + Issue settings), Issues, Report, Subscribers, Setup.
// Variants come from the artifact id ("issue:tofix", "report:7d") so every state has its own address.
import { RiAddLine, RiArrowLeftSLine, RiComputerLine, RiDraggable, RiLoader4Line, RiSettings3Line, RiSmartphoneLine } from "@remixicon/react";
import { useState } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { Loaded, Status, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs, Toggle } from "../../linkedin/_shared/panels";
import { Line, ToolMark, Warn } from "../../linkedin/_shared/cards";
import { IssueEmail } from "./email";
import { runFlow } from "../../linkedin/_shared/patterns";
import type { NewsletterIssueView, NewsletterIssuesView, NewsletterResultsView, NewsletterSubscribersView } from "@/contracts/newsletter";

// ------------------------------------------------------------------ Issue plan (review 1)
export function PlanView({ variant }: { variant?: string }) {
  return <Loaded q={useView("newsletter.issue")}>{(d) => <PlanBody variant={variant} d={d} />}</Loaded>;
}
function PlanBody({ variant, d }: { variant?: string; d: NewsletterIssueView }) {
  const PLAN_ITEMS = d.rows;
  const [on, setOn] = useState(PLAN_ITEMS.map((i) => i.on));
  const [ok, setOk] = useState(false);
  if (variant === "loading") return <><PanelTitle title={t("Issue #8 plan")} sub={t("Planning issue #8…")} /><Skeleton rows={5} /></>;
  const items = variant === "thin" ? PLAN_ITEMS.slice(4, 6) : variant === "max" ? [...PLAN_ITEMS, { id: "i7", t: "Q4 renewal benchmark", src: "Your plan", on: true }, { id: "i8", t: "Webinar: Renewals without surprises", src: "Your plan", on: true }] : PLAN_ITEMS;
  const n = on.filter(Boolean).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Issue #8 plan")} sub={t("The Clause · Tue Dec 15, 9:00 AM · {n} items · the first ticked one leads", { n })} right={ok ? <Done onUndo={() => setOk(false)}>{t("Approved · your AI is writing")}</Done> : <Primary label={t("Approve the plan")} onClick={() => setOk(true)} />} />
      {variant === "thin" && <p className="rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary">{t("Not much new since issue #7. Add an item, or plan it anyway.")}</p>}
      <Group title={t("In this issue")}>
        {items.map((it, i) => (
          <Row key={it.id} label={<span className="flex items-center gap-2"><RiDraggable className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />{it.t}{i === 0 && on[0] && <span className="text-body-2-regular text-text-tertiary">{t("· leads")}</span>}</span>} sub={it.src}>
            <Toggle label={it.t} on={on[i] ?? true} onChange={(v) => setOn(on.map((x, j) => (j === i ? v : x)))} />
          </Row>
        ))}
      </Group>
      {variant === "max" && <Group title={t("Next time")}><Row label={t("Year in review: 4 things we got wrong")} sub={t("Over 8 items · moved to issue #9")} /></Group>}
      <button type="button" className="mx-1 flex min-h-11 cursor-pointer items-center gap-1.5 text-body-2-medium text-accent-600 hover:underline"><RiAddLine className="size-4" aria-hidden />{t("Add my own item")}</button>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Ideas from LinkedIn, PR and Search show here unticked until you pick them.")}</p>
    </div>
  );
}

// ------------------------------------------------------------------ Issue (review 2): Ghost canvas + Issue settings
const STATUS: Record<string, string> = { default: "To approve", tofix: "To approve", blocked: "To approve", scheduled: "Scheduled in Mailchimp", sent: "Sent", draft: "Draft in Mailchimp", waiting: "Waiting for Marcus", readonly: "To approve" };

export function IssueView({ variant = "default" }: { variant?: string }) {
  return <Loaded q={useView("newsletter.issue")}>{(d) => <IssueBody variant={variant} d={d} />}</Loaded>;
}
function IssueBody({ variant, d }: { variant: string; d: NewsletterIssueView }) {
  const { nl: NL, subjects: SUBJECTS, previewText: PREVIEW_TEXT } = d.summary;
  const { state } = useFrame();
  const big = state.expanded;
  const [device, setDevice] = useState<"desktop" | "phone">(variant === "mobile" ? "phone" : "desktop");
  const [side, setSide] = useState(variant === "tofix" || variant === "blocked" || variant === "settings");
  const [subject, setSubject] = useState(0);
  const [scheduled, setScheduled] = useState(variant === "scheduled");
  const [fixed, setFixed] = useState(false);
  const [drafted, setDrafted] = useState(false);
  const [asked, setAsked] = useState(false);
  const [tested, setTested] = useState(false);
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Issue #8")} /><div className="h-[520px] animate-pulse rounded-2xl bg-background-secondary-default motion-reduce:animate-none" /></div>;
  if (variant === "writing") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Issue #8")} sub={t("The Clause · Tue Dec 15")} />
      <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-14 text-center">
        <RiLoader4Line className="size-6 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />
        <p className="text-body-medium text-text-primary">{t("Your AI is writing the issue and 3 subject lines")}</p>
        <Line>{t("Usually 1 to 3 minutes · 1 of 2 · you can leave")}</Line>
      </div>
    </div>
  );
  const toFix = (variant === "tofix" || variant === "blocked") && !fixed ? 1 : 0;
  const readonly = variant === "sent" || variant === "readonly";
  const settings = (
    <div className="flex flex-col gap-3">
      <Group title={t("Issue settings")}>
        <Row label={t("To")} sub={t("The Clause · Mailchimp")} value="4,212 people" />
        <Row label={t("From")} sub={NL.fromEmail} value={NL.from} />
        <Row label={t("Send time")} sub={t("New York")} value="Tue Dec 15, 9:00 AM" />
      </Group>
      <Group title={t("Subject · pick one")}>
        {SUBJECTS.map((s, i) => (
          <button key={s.s} type="button" onClick={() => setSubject(i)} className="flex min-h-[52px] w-full items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            <span className={cx("flex size-4 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", subject === i ? "bg-accent-500 ring-accent-500" : "ring-text-tertiary")}>{subject === i && <span className="size-1.5 rounded-full bg-white" />}</span>
            <span className="min-w-0 flex-1 text-body-regular text-text-primary">{s.s}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{s.n}</span>
          </button>
        ))}
        <Row label={t("Preview text")} sub={PREVIEW_TEXT} />
      </Group>
      <Group title={toFix ? t("Checks · 1 to fix") : t("Checks")}>
        {toFix ? <Row label={<span className="text-text-secondary">{t("A button links outside fernway.io")}</span>} sub={t("“See what's new” goes to notion.so")}><Primary label={t("Fix with your AI")} variant="secondary" onClick={() => setFixed(true)} /></Row> : null}
        <Row label={t("Length")} sub={t("300–1,000 words")} value={<Status size="sm">640</Status>} />
        <Row label={t("Subject lines")} sub={t("50 characters or fewer")} value={<Status size="sm">{t("3 of 3")}</Status>} />
        {fixed && <Row label={t("Fixed by your AI")} sub={t("“See what's new” now goes to fernway.io")}><Done onUndo={() => setFixed(false)}>{t("Fixed")}</Done></Row>}
        {!toFix && <Row label={t("Links")} sub={t("All go to fernway.io")} value={<Status size="sm">7</Status>} />}
        <Row label={t("Pictures have alt text")} value={<Status size="sm">{t("1 of 1")}</Status>} />
      </Group>
      <Group title={t("Facts used")}><Row label={t("One in five clauses no longer matched what was signed")} sub={t("Knowledge · Q4 benchmark")} /><Row label={t("Brightwell Legal: 0 missed renewals in 3 months")} sub={"fernway.io/customers/brightwell"} /></Group>
      <Group title={t("Versions")}><Row label={t("Your AI wrote it (Claude)")} sub={t("Sun 10:20 AM")} /><Row label={t("You edited the intro")} sub={t("Sun 10:31 AM")} /></Group>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3 px-1">
        <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
          <span className="flex items-center gap-1 text-body-2-regular text-text-tertiary"><RiArrowLeftSLine className="size-4" aria-hidden />Newsletter</span>
          <h2 className="text-body-medium text-text-primary">{t("Issue #{value1}", { value1: variant === "sent" ? 7 : 8 })}</h2>
          <p className="text-body-2-regular text-text-tertiary">{tx(STATUS[variant] ?? "To approve")}{toFix ? <span className="text-text-secondary">{t(" · 1 to fix")}</span> : null} · The Clause · {variant === "sent" ? "Tue Dec 1" : "Tue Dec 15, 9:00 AM"}</p>
        </div>
        {readonly ? <Status size="sm">{variant === "sent" ? t("Sent Tue Dec 1 · 4,212 people") : t("Sarah decides this")}</Status>
          : scheduled ? <Done onUndo={() => setScheduled(false)}>{t("Scheduled · Tue Dec 15, 9:00 AM")}</Done>
          : variant === "draft" ? (drafted ? <Done onUndo={() => setDrafted(false)}>{t("Saved as a draft in Mailchimp")}</Done> : <Primary label={t("Save as a draft in Mailchimp")} price="4,212 people" onClick={() => setDrafted(true)} />)
          : <Primary label={t("Schedule in Mailchimp")} price="4,212 people" disabled={!!toFix || variant === "waiting"} title={toFix ? t("Fix 1 thing first: a button links outside fernway.io") : undefined} onClick={() => setScheduled(true)} />}
      </div>
      {variant === "waiting" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Waiting for Marcus to approve the issue since Mon 10:02 AM")}</p>}
      <div className="flex flex-wrap items-center justify-between gap-2 px-1">
        <SegmentedControl aria-label={t("Preview")} selectedKeys={new Set([device])} onSelectionChange={(k) => setDevice(String([...k][0] ?? "desktop") as "desktop" | "phone")}>
          <SegmentedControlItem id="desktop"><RiComputerLine className="size-4" aria-hidden />{t("Desktop")}</SegmentedControlItem>
          <SegmentedControlItem id="phone"><RiSmartphoneLine className="size-4" aria-hidden />{t("Mobile")}</SegmentedControlItem>
        </SegmentedControl>
        <span className="flex flex-wrap items-center gap-0.5">
          {!readonly && !scheduled && variant !== "waiting" && (asked ? <Done onUndo={() => setAsked(false)}>{t("Asked Marcus to approve")}</Done> : <Quiet onClick={() => setAsked(true)}>{t("Ask a teammate")}</Quiet>)}
          {tested ? <Done>{t("Test sent to {value1}", { value1: NL.fromEmail })}</Done> : <Quiet onClick={() => setTested(true)}>{t("Send me a test")}</Quiet>}
          <Quiet onClick={() => setSide(!side)} title={t("Issue settings")}><RiSettings3Line className="size-4" aria-hidden /><span className="ms-1.5">{t("Settings")}</span></Quiet>
        </span>
      </div>
      {side && !big ? settings : (
        <div className={cx("flex min-w-0 gap-5", big ? "items-start" : "")}>
          <div className="min-w-0 flex-1"><IssueEmail device={device} edit={!readonly} blocked={variant === "blocked"} subject={SUBJECTS[subject]!.s} issue={variant === "sent" ? 7 : 8} /></div>
          {big && side && <aside className="w-[340px] shrink-0">{settings}</aside>}
        </div>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ Issues
export function IssuesView({ variant }: { variant?: string }) {
  return <Loaded q={useView("newsletter.issues")}>{(d) => <IssuesBody variant={variant} d={d} />}</Loaded>;
}
function IssuesBody({ variant, d }: { variant?: string; d: NewsletterIssuesView }) {
  const SENT = d.rows;
  const { openArtifact } = useFrame();
  const [nl, setNl] = useState("clause");
  const HUGE = ["Renewal season is coming", "The DPA inventory we wish we'd had", "SOC 2 without the evidence hunt", "What auditors read first", "Clause libraries that stay clean", "Renewals in a hiring freeze", "How legal ops buys software", "The NDA nobody reads", "Price caps, explained", "Notice windows, explained"];
  const sent = variant === "huge" ? HUGE.map((localT, i) => ({ n: 28 - i, t: localT, d: `${["Dec", "Nov", "Nov", "Oct", "Oct", "Sep", "Sep", "Aug", "Aug", "Jul"][i]} ${[1, 17, 3, 20, 6, 22, 8, 25, 11, 28][i]}`, to: 4208 - i * 60, clicks: 172 - i * 4, rate: `${(4.1 - (i % 4) * 0.2).toFixed(1)}%` })) : SENT;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Issues")} sub={nl === "clause" ? t("The Clause · Mailchimp · 4,212 people") : t("The Clause for customers · Mailchimp · 812 people")} />
      {variant === "two" && <Tabs items={[["clause", "The Clause"], ["customers", "The Clause for customers"]]} value={nl} onChange={setNl} />}
      <Group title={t("Coming up")}>
        <Row label={t("Issue #{value1} · Your clause library is lying to you", { value1: variant === "huge" ? 29 : 8 })} sub={t("Tue Dec 15, 9:00 AM · plan waiting on you")}><Primary label={t("Approve the plan")} onClick={() => openArtifact("plan")} /></Row>
        <Row label={t("Issue #{value1}", { value1: variant === "huge" ? 30 : 9 })} sub={t("Tue Dec 29 · planned on Wed Dec 23")} value={<span className="text-body-2-regular text-text-tertiary">{t("Planned")}</span>} />
      </Group>
      <Group title={t("Sent")} action={<span className="text-body-2-regular text-text-tertiary">{t("Clicked")}</span>}>
        {(variant === "huge" ? sent.slice(0, 10) : sent).map((s) => <Row key={s.d} onClick={() => openArtifact("report")} label={`#${s.n} · ${s.t}`} sub={t("{value1} · {value2} people · {value3} clicks", { value1: s.d, value2: s.to.toLocaleString("en-US"), value3: s.clicks })} value={s.rate} />)}
        {variant === "huge" && <button type="button" className="min-h-11 py-2 pe-3 text-start text-body-2-medium text-accent-600 hover:underline">{t("Show all 28")}</button>}
      </Group>
    </div>
  );
}

// ------------------------------------------------------------------ Report (click rate first)
export function ReportView({ variant }: { variant?: string }) {
  return <Loaded q={useView("newsletter.results")}>{(d) => <ReportBody variant={variant} d={d} />}</Loaded>;
}
function ReportBody({ variant, d }: { variant?: string; d: NewsletterResultsView }) {
  const LINKS = d.summary.links;
  const { state } = useFrame();
  const [when, setWhen] = useState(variant === "7d" ? "7d" : "24h");
  const [added, setAdded] = useState(false);
  if (variant === "empty") return <><PanelTitle title={t("Report")} /><Empty agent="newsletter" title={t("No issue sent yet.")} line={t("Results show the day after the first send.")} /></>;
  if (variant === "loading") return <><PanelTitle title={t("Report")} sub={t("Getting results from Mailchimp…")} /><Skeleton rows={4} /></>;
  if (variant === "failed") return <><PanelTitle title={t("Report · issue #7")} /><Warn>{t("Mailchimp didn't send results.")}<b className="font-medium">{t("Try again")}</b></Warn></>;
  const d7 = when === "7d";
  const max = Math.max(...LINKS.map((l) => l.clicks));
  const k = d7 ? 1.22 : 1;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Issue #7 · Renewal season is coming")} sub={t("Sent Tue Dec 1, 9:00 AM by Mailchimp · 4,212 people")} />
      <Tabs items={[["24h", "First 24 hours"], ["7d", "7 days"]]} value={when} onChange={setWhen} />
      <Group>
        <Row label={t("Clicked")} sub={t("{value1} people clicked a link", { value1: d7 ? 210 : 172 })} value={d7 ? "5.0%" : "4.1%"} />
        <Row label={t("Unsubscribed")} value={d7 ? "9 (0.2%)" : "6 (0.1%)"} />
        <Row label={<span title={t("Apple Mail opens every email for its users, so opens look higher than they are")}>{t("Opened")}<span className="text-text-tertiary">{t("· inflated by Apple Mail")}</span></span>} value={<span className="text-text-secondary">{d7 ? "44%" : "41%"}</span>} />
      </Group>
      <Group title={t("Clicks per link")}>
        {LINKS.map((l) => (
          <div key={l.url} className="flex min-h-[52px] flex-col justify-center gap-1.5 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="flex items-baseline gap-3"><span className="min-w-0 flex-1 truncate text-body-regular text-text-primary">{l.t}</span><span className="text-body-medium text-text-primary tabular-nums">{Math.round(l.clicks * k)}</span></span>
            <span className="flex items-center gap-3"><span className="block h-1.5 flex-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${(l.clicks / max) * 100}%` }} /></span><span className="w-40 truncate text-end text-body-2-regular text-text-tertiary">{l.url}</span></span>
          </div>
        ))}
      </Group>
      <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-3.5 sm:flex-row sm:items-center">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("Best link: the Q4 benchmark")}</span><span className="text-body-2-regular text-text-secondary">{t("64 clicks. Want it in issue #8's plan?")}</span></span>
        {added ? <Done onUndo={() => setAdded(false)}>{t("Added to issue #8's plan")}</Done> : <Primary label={t("Add to the next plan")} variant="secondary" onClick={() => setAdded(true)} />}
      </div>
      <section className="flex flex-col gap-1.5">
        <p className="px-1 text-body-medium text-text-secondary">{t("Click map")}</p>
        <div className={cx(!state.expanded && "max-h-[560px] overflow-hidden rounded-xl [mask-image:linear-gradient(to_bottom,black_85%,transparent)]")}><IssueEmail clicks issue={7} subject="Renewal season is coming" /></div>
      </section>
    </div>
  );
}

// ------------------------------------------------------------------ Subscribers
export function SubscribersView() {
  return <Loaded q={useView("newsletter.subscribers")}>{(d) => <SubscribersBody d={d} />}</Loaded>;
}
function SubscribersBody({ d }: { d: NewsletterSubscribersView }) {
  const MONTHS = d.summary.months;
  const max = Math.max(...MONTHS.map((m) => m[1]));
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Subscribers")} sub={t("The Clause · Mailchimp · counted every day")} />
      <Group><Row label={t("Today")} sub={t("+{value1} this month", { value1: d.summary.added })} value={d.summary.total.toLocaleString("en-US")} /></Group>
      <Group title={t("By month")}>
        <div className="flex h-40 items-end gap-3 py-3 pe-3">
          {MONTHS.map(([m, v]) => <span key={m} className="flex flex-1 flex-col items-center gap-1.5"><span className="text-caption-1-regular text-text-tertiary tabular-nums">{v.toLocaleString("en-US")}</span><span className="w-full rounded-t-md bg-accent-500/80" style={{ height: `${((v - 3000) / (max - 3000)) * 90}px` }} /><span className="text-caption-1-regular text-text-secondary">{m}</span></span>)}
        </div>
      </Group>
      <Group title={t("Segments")}>{d.rows.map((x) => <Row key={x.seg} label={x.seg} sub={x.rule} value={x.n.toLocaleString("en-US")} />)}</Group>
    </div>
  );
}

// ------------------------------------------------------------------ Setup (settings card's artifact)
const SECTIONS = [msg("Lead story"), msg("3 reads"), msg("Product news")];
const LENGTHS = [msg("Short: 150–300 words"), msg("Standard: 300–1,000 words"), msg("Long: 1,000–2,000 words")];
export function SetupView({ variant }: { variant?: string }) {
  const [ok, setOk] = useState(false);
  const [send, setSend] = useState(variant !== "first");
  const [sections, setSections] = useState(false);
  const [parts, setParts] = useState([true, true, true]);
  const [len, setLen] = useState(1);
  if (variant === "loading") return <><PanelTitle title="The Clause" sub={t("Reading your last 10 sends in Mailchimp…")} /><Skeleton rows={5} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title="The Clause" sub={t("From your last 10 sends in Mailchimp")} right={ok ? <Done onUndo={() => setOk(false)}>{t("Set up")}</Done> : <Primary label={t("Looks right")} onClick={() => setOk(true)} />} />
      <Group title={t("Where it goes")}>
        <Row label={<span className="flex items-center gap-2"><ToolMark name="Mailchimp" size={20} />Mailchimp</span>} sub={t("Connected as sarah@fernway.io")} value={<Quiet onClick={runFlow("newsletter", "setup")}>{t("Change")}</Quiet>} />
        <Row label={t("Audience")} sub={variant === "huge" ? t("Search 24 audiences") : "The Clause"} value="4,212" />
      </Group>
      <Group title={t("Rhythm")}>
        <Row label={t("How often")} value="Every other Tuesday" />
        <Row label={t("Time")} sub={t("New York")} value="9:00 AM" />
        <Row label={t("From")} sub="sarah@fernway.io" value="Sarah at Fernway" />
        <Row label={t("Sections")} sub={SECTIONS.filter((_, i) => parts[i]).join(" · ") || t("None picked")} value={<Quiet onClick={() => setSections(!sections)}>{sections ? t("Done") : t("Edit")}</Quiet>} />
        {sections && SECTIONS.map((x, i) => <Row key={x} label={x}><Toggle label={x} on={parts[i]!} onChange={(v) => setParts(parts.map((p, j) => (j === i ? v : p)))} /></Row>)}
        <Row label={t("Length")} sub={t("{value1} · subjects 50 characters or fewer", { value1: LENGTHS[len] })} value={<Quiet onClick={() => setLen((len + 1) % LENGTHS.length)}>{t("Change")}</Quiet>} />
        <Row label={t("Look")} sub={t("Logo and colors from Company › Brand")} />
      </Group>
      <Group><Row label={t("Send it for me on schedule")} sub={send ? t("Issues are scheduled in Mailchimp after you approve") : t("Off for issue #1: it lands as a draft in Mailchimp; you send it there")}><Toggle label={t("Send it for me on schedule")} on={send} onChange={setSend} /></Row></Group>
    </div>
  );
}
