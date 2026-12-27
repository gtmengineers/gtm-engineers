"use client";
import { t, tx, msg } from "@/lib/i18n";
// Results (panel) and the executive dashboard (large view and share view) — phase-a/frame/dashboards.md. Read-only:
// no buttons that run jobs, no single-run prices, no supplier middleman (tool names as sources are fine).
import { liveCompany } from "./frame-api";
import { useResultsData, useSession } from "./frame-api";
import { RiCloseLine, RiFileCopyLine, RiLinksLine, RiMore2Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dialog } from "@/components/agent-ui/kit/a11y";
import { agentOf } from "./registry";
import { AgentTag, Bar, CopyButton, DemoAct, Done, Group, Line, Primary, Row, Spark, Toggle } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";

/* ================================================================ panel */

export function ResultsPanel({ variant }: { variant?: string }) {
  const { AGENT_CARDS, HEADLINE, HEADLINE_NO_CRM } = useResultsData();
  const { openArtifact } = useFrame();
  const noCrm = variant === "nocrm";
  const head = noCrm ? HEADLINE_NO_CRM : HEADLINE;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Results")} sub={t("This quarter vs last quarter · through Dec 5")} />
      <Group>
        {head.map((h) => <Row key={h.key} label={tx(h.label)} sub={tx(h.source)} value={<span className="flex flex-col items-end"><span>{h.value}</span><span className="text-body-2-regular gtm-gain">{h.delta}</span></span>} />)}
      </Group>
      {noCrm && <Group><Row label={t("Connect your CRM to see pipeline")} sub={t("HubSpot, Zoho or Salesforce")}><Primary label={t("Connect HubSpot")} variant="secondary" onClick={() => openArtifact("connections")} /></Row></Group>}
      <Group title={t("By agent")}>
        {AGENT_CARDS.slice(0, 5).map((c) => <Row key={c.agent} label={<AgentTag agent={c.agent} className="text-body-regular text-text-primary" />} value={c.nums[0]!.value} sub={tx(c.nums[0]!.label)} />)}
      </Group>
      <div className="px-1"><Primary label={t("Open the dashboard")} onClick={() => openArtifact("results", { expand: true })} /></div>
    </div>
  );
}

/* ================================================================ dashboard */

const SERIES = [
  ["search", msg("Search"), "var(--gtm-s1)"], ["abm", "ABM", "var(--gtm-s2)"], ["outbound", msg("Outbound"), "var(--gtm-s3)"],
  ["linkedin", "LinkedIn", "var(--gtm-s4)"], ["ads", msg("Ads"), "var(--gtm-s5)"], ["other", msg("Other"), "var(--gtm-s6)"],
] as const;

function Panel({ children, className }: { children: ReactNode; className?: string }) {
  return <section className={cx("flex min-w-0 flex-col gap-4 rounded-3xl bg-background-secondary-default p-5", className)}>{children}</section>;
}

function Headline({ noCrm, greyed, skeleton, zero, oneCurrency }: { noCrm?: boolean; greyed?: boolean; skeleton?: boolean; zero?: boolean; oneCurrency?: boolean }) {
  const { HEADLINE, HEADLINE_NO_CRM } = useResultsData();
  // Mixed currencies: cost per opportunity is hidden until there is one currency (dashboards.md §8).
  const head = (noCrm ? HEADLINE_NO_CRM : HEADLINE).filter((h) => !(oneCurrency && h.key === "cpo"));
  return (
    <div className="grid grid-cols-2 gap-x-6 gap-y-5 lg:grid-cols-4">
      {head.map((h) => (
        <div key={h.key} title={h.key === "pipeline" && oneCurrency ? t("{value1} · USD only", { value1: h.source }) : h.source} className={cx("flex min-w-0 flex-col gap-1", greyed && h.key !== "cpo" && "opacity-60")}>
          <span className="text-body-2-regular text-text-secondary">{tx(h.label)}</span>
          {skeleton ? <span className="h-8 w-28 animate-pulse rounded-lg bg-background-tertiary-default motion-reduce:animate-none" /> : (
            <span className="flex flex-wrap items-baseline gap-x-2">
              <span className="text-[28px] leading-9 font-medium tracking-tight text-text-primary tabular-nums">{zero && h.key === "pipeline" ? "$0" : h.value}</span>
              <span className="text-body-2-medium gtm-gain tabular-nums">{zero && h.key === "pipeline" ? "" : h.delta}</span>
            </span>
          )}
          {!skeleton && <Spark values={h.spark} className="max-w-40" />}
          {zero && h.key === "pipeline" && <span className="text-body-2-regular text-text-tertiary">{t("No pipeline created this week")}</span>}
        </div>
      ))}
    </div>
  );
}

function ByWeek() {
  const { BY_WEEK } = useResultsData();
  const max = Math.max(...BY_WEEK.map((w) => SERIES.reduce((n, [k]) => n + (w[k] as number), 0)));
  return (
    <div className="flex flex-col gap-3">
      <div className="flex h-48 items-end gap-2 border-b border-separator-border">
        {BY_WEEK.map((w) => (
          <div key={w.week} className="flex h-full min-w-0 flex-1 flex-col justify-end" title={`${w.week}: ${SERIES.map(([k, l]) => `${l} $${w[k]}K`).join(" · ")}`}>
            {[...SERIES].reverse().map(([k, , c]) => <span key={k} style={{ height: `${((w[k] as number) / max) * 100}%`, background: c }} className="block w-full first:rounded-t-md" />)}
          </div>
        ))}
      </div>
      <div className="flex gap-2">{BY_WEEK.map((w) => <span key={w.week} className="min-w-0 flex-1 truncate text-center text-caption-1-regular text-text-tertiary">{w.week}</span>)}</div>
      <div className="flex flex-wrap gap-x-4 gap-y-1">{SERIES.map(([k, l, c]) => <span key={k} className="flex items-center gap-1.5 text-body-2-regular text-text-secondary"><span className="size-2.5 rounded-sm" style={{ background: c }} />{tx(l)}</span>)}</div>
    </div>
  );
}

function SpendPanel() {
  const { SPEND } = useResultsData();
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-baseline justify-between gap-2"><span className="text-[28px] leading-9 font-medium text-text-primary tabular-nums">$8,420</span><span className="text-body-2-regular text-text-secondary tabular-nums">{t("of $10,000 · 84%")}</span></div>
      <Bar value={SPEND.used} max={SPEND.cap} />
      <div className="flex flex-col">
        {SPEND.rows.map((r) => (
          <div key={r.label} className="flex min-h-10 items-center gap-3 border-b border-separator-border last:border-b-0">
            <span className="w-20 shrink-0 text-body-regular text-text-secondary">{tx(r.label)}</span>
            <span className="min-w-0 flex-1">{r.cap ? <Bar value={r.used} max={r.cap} tone={r.used / r.cap > 0.95 ? "amber" : "blue"} /> : null}</span>
            <span className="shrink-0 text-end text-body-2-medium text-text-primary tabular-nums">{r.note ?? t("${value1} of ${value2}", { value1: r.used.toLocaleString(), value2: r.cap.toLocaleString() })}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function AgentCards({ phone = false }: { phone?: boolean }) {
  const { AGENT_CARDS } = useResultsData();
  const [open, setOpen] = useState<string | null>(null);
  return (
    <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
      {AGENT_CARDS.map((c) => {
        const folded = phone && open !== c.agent;
        return (
          <section key={c.agent} title={t("From {value1}", { value1: c.source })} className="flex min-w-0 flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-xs">
            <button type="button" onClick={() => setOpen(open === c.agent ? null : c.agent)} className="flex cursor-pointer items-center gap-2 text-start md:cursor-default">
              <AgentTag agent={c.agent} name={false} />
              <span className="min-w-0 flex-1 text-body-medium text-text-primary">{tx(agentOf(c.agent)?.name ?? "")}</span>
              {folded && <span className="text-body-medium text-text-primary tabular-nums">{c.nums[0]!.value}</span>}
            </button>
            {!folded && <>
              <div className="flex flex-col">
                {c.nums.map((n) => (
                  <div key={n.label} className="flex min-h-8 items-center gap-2" title={tx(n.missing ?? "")}>
                    <span className="min-w-0 flex-1 truncate text-body-2-regular text-text-secondary">{tx(n.label)}</span>
                    <span className={cx("text-body-medium tabular-nums", n.missing ? "text-text-tertiary" : "text-text-primary")}>{tx(n.missing ?? n.value)}</span>
                    {n.delta && <span className="w-20 text-end text-body-2-regular gtm-gain tabular-nums">{n.delta}</span>}
                  </div>
                ))}
              </div>
              <p className="text-body-2-regular text-text-tertiary">{c.moved}</p>
            </>}
          </section>
        );
      })}
    </div>
  );
}

function ShareDialog({ onClose }: { onClose: () => void }) {
  const [who, setWho] = useState("domain");
  const [spend, setSpend] = useState(true);
  const [adding, setAdding] = useState(false);
  const [email, setEmail] = useState("");
  const [people, setPeople] = useState<string[]>([]);
  return (
    <Dialog label={t("Share the dashboard")} onClose={onClose} overlayClassName="fixed inset-0 z-[90] flex items-end justify-center bg-black/40 p-0 sm:items-center sm:p-4" className="flex max-h-[90dvh] overscroll-contain w-full max-w-[520px] flex-col gap-4 overflow-y-auto rounded-t-3xl bg-background-full p-6 shadow-dropdown sm:rounded-3xl">
        <div className="flex items-center justify-between"><h2 className="text-title-3-medium text-text-primary">{t("Share the dashboard")}</h2><button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-8 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary"><RiCloseLine className="size-4" aria-hidden /></button></div>
        <Group>
          <Row label={t("Who can view")} sub={who === "domain" ? "People at fernway.io sign in with a work email code" : t("Anyone with the link · expires in 30 days")}>
            <SegmentedControl aria-label={t("Who can view")} selectedKeys={new Set([who])} onSelectionChange={(k) => setWho(String([...k][0]))}><SegmentedControlItem id="domain">{"fernway.io"}</SegmentedControlItem><SegmentedControlItem id="anyone">{t("Anyone")}</SegmentedControlItem></SegmentedControl>
          </Row>
          <Row label={t("Period")} sub={t("Follows today (always the current quarter)")} value="Follows today" />
          <Row label={t("Show spend")}><Toggle label={t("Show spend")} on={spend} onChange={setSpend} /></Row>
          <Row label={t("Expires")} value="90 days" />
          <Row label={t("Email it every Monday to")} sub={people.length ? people.join(", ") : t("Nobody yet · add people")}>{!adding && <Primary label={t("Add people")} variant="ghost" onClick={() => setAdding(true)} />}</Row>
          {adding && (
            <div className="flex flex-wrap items-center gap-2 py-2.5 pe-3">
              <input type="email" aria-label={t("Work email")} autoComplete="email" spellCheck={false} autoCapitalize="off" autoFocus value={email} onChange={(e) => setEmail(e.target.value)} placeholder={"name@fernway.io"} className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
              <Primary label={t("Add")} disabled={!/\S+@\S+\.\S+/.test(email)} onClick={() => { setPeople([...people, email.trim()]); setEmail(""); setAdding(false); }} />
              <Primary label={t("Cancel")} variant="ghost" onClick={() => setAdding(false)} />
            </div>
          )}
        </Group>
        <div className="flex items-center gap-2 rounded-xl bg-background-secondary-default p-2 ps-3">
          <RiLinksLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          <span className="min-w-0 flex-1 truncate text-body-regular text-text-secondary">{t("app.example.com/r/fw-q4-7k2m")}</span>
          <CopyButton label={t("Copy link")} variant="primary" text="https://app.example.com/r/fw-q4-7k2m" />
        </div>
        <Group title={t("Live links")}>
          <Row label={t("Board deck, Q4")} sub={"Sarah Kim · 14 views · opened yesterday"}><DemoAct label={t("Turn off")} done={t("Turned off")} /></Row>
          <Row label={t("Board update, December")} sub={"Sarah Kim · 31 views · last viewed today"}><DemoAct label={t("Turn off")} done={t("Turned off")} /></Row>
        </Group>
    </Dialog>
  );
}

/** The executive dashboard. `share`: the read-only share view (no agents list, no acting buttons, no connect prompts). */
export function Dashboard({ variant, share = false }: { variant?: string; share?: boolean }) {
  const { SHIPPED, WINS } = useResultsData();
  const { me: ME } = useSession();
  const { openArtifact } = useFrame();
  const [period, setPeriod] = useState("quarter");
  const [sharing, setSharing] = useState(variant === "share");
  const noCrm = variant === "nocrm";
  if (variant === "empty") return (
    <div className="mx-auto flex w-full max-w-[1200px] flex-col gap-4">
      <DashHead share={share} period={period} setPeriod={setPeriod} onShare={() => setSharing(true)} />
      <Panel>
        <p className="text-headline-medium text-text-primary">{share ? t("Nothing to show yet.") : t("Results show here once your tools are connected.")}</p>
        {!share && <Group>{[msg("HubSpot · pipeline, meetings, won"), msg("Search Console · clicks"), msg("Google Ads · spend and leads"), msg("LinkedIn Ads · ABM spend")].map((translationValue) => <Row key={translationValue} label={translationValue.split(" · ")[0]} sub={tx(translationValue.split(" · ")[1])}><Primary label={t("Connect")} variant="secondary" onClick={() => openArtifact("connections")} /></Row>)}</Group>}
      </Panel>
    </div>
  );
  return (
    <div className="mx-auto flex w-full max-w-[1200px] flex-col gap-4 pb-6">
      {sharing && <ShareDialog onClose={() => setSharing(false)} />}
      <DashHead share={share} period={period} setPeriod={setPeriod} onShare={() => setSharing(true)} variant={variant} />
      {variant === "syncing" && <Line className="px-1">{t("Reading HubSpot for the first time · usually under 10 minutes")}</Line>}
      {variant === "slow" && <Line className="px-1">{t("Still loading. The numbers are cached for 10 minutes.")}</Line>}
      {variant === "failing" && <p className="bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2 text-body-2-regular">{t("From Nov 30 · HubSpot sync failing")}{!share && <> · <button type="button" onClick={() => openArtifact("connections")} className="cursor-pointer underline">{t("Fix in Connections")}</button></>}</p>}
      {variant === "currency" && <p className="px-1 text-body-2-regular text-text-tertiary">{t("Shown in USD only; 2 deals in EUR left out. Cost per opportunity is hidden until there's one currency.")}</p>}
      <Panel>
        <p className="text-body-medium text-text-secondary">{noCrm ? t("Across agents") : t("Pipeline")}</p>
        <Headline noCrm={noCrm} greyed={variant === "failing"} skeleton={variant === "syncing" || variant === "slow"} zero={variant === "zero"} oneCurrency={variant === "currency"} />
        {noCrm && !share && <p className="text-body-2-regular text-text-tertiary">{t("Connect your CRM to see pipeline, meetings, won and cost per opportunity.")}</p>}
        {variant === "partial" && !share && <details className="text-body-2-regular text-text-tertiary"><summary className="cursor-pointer">{t("3 numbers need a connection · Show")}</summary><p className="pt-1">{t("Meetings booked needs HubSpot meetings · LinkedIn impressions need LinkedIn analytics access · Newsletter needs Mailchimp")}</p></details>}
      </Panel>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <Panel><p className="text-body-medium text-text-secondary">{t("Pipeline by week, by where it came from")}</p><ByWeek /><p className="text-caption-1-regular text-text-tertiary">{t("From HubSpot · “Original source” field")}</p></Panel>
        {(!share || variant !== "nospend") && <Panel><p className="text-body-medium text-text-secondary">{t("Spend vs budget")}</p><SpendPanel /></Panel>}
      </div>
      <Panel>
        <p className="text-body-medium text-text-secondary">{t("By agent")}</p>
        <AgentCards phone={variant === "phone"} />
      </Panel>
      <Panel>
        <p className="text-body-medium text-text-secondary">{t("Work shipped this quarter")}</p>
        <p className="text-body-regular text-text-primary">{SHIPPED}</p>
        <p className="text-body-medium text-text-secondary">{t("Wins")}</p>
        <div className="flex flex-col">
          {WINS.map((w) => <div key={w.name} className="flex min-h-10 flex-wrap items-center gap-x-3 border-b border-separator-border last:border-b-0"><span className="min-w-0 flex-1 text-body-regular text-text-primary">{w.name}</span><span className="text-body-2-regular text-text-tertiary">{t("came from {value1} · closed {value2}", { value1: w.from, value2: w.when })}</span><span className="w-16 text-end text-body-medium text-text-primary tabular-nums">{w.amount}</span></div>)}
        </div>
      </Panel>
      {share && <p className="px-1 text-center text-body-2-regular text-text-tertiary">{t("Shared by {value1} · read-only · GTM Engineers", { value1: ME.name })}</p>}
    </div>
  );
}

function DashHead({ share, period, setPeriod, variant }: { share: boolean; period: string; setPeriod: (p: string) => void; onShare: () => void; variant?: string }) {
  const { company: COMPANY } = useSession();
  const PERIODS: [string, string][] = [["week", msg("This week")], ["month", msg("This month")], ["quarter", msg("This quarter")], ["30", msg("Last 30 days")], ["90", msg("Last 90 days")], ["year", msg("This year")], ["custom", msg("Custom")]];
  return (
    <div className="flex flex-col gap-1 px-1">
      <div className="flex flex-wrap items-center gap-3">
        <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-accent-500 text-body-medium text-white">{(COMPANY.name || "?").trim().charAt(0).toUpperCase()}</span>
        <h1 className="min-w-0 flex-1 text-title-3-semibold text-text-primary">{t("{value1} · Results", { value1: COMPANY.name })}</h1>
        {share ? <span className="text-body-2-regular text-text-tertiary">{t("This quarter vs last quarter")}</span> : (
          <div className="flex flex-wrap items-center gap-2">
            <Dropdown>
              <DropdownTrigger className="flex h-10 cursor-pointer items-center gap-1.5 rounded-full bg-background-primary-default px-3.5 text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default max-lg:h-11">{PERIODS.find((p) => p[0] === period)?.[1]}</DropdownTrigger>
              <DropdownPopover aria-label={t("Period")} placement="bottom end" className="w-52">{PERIODS.map(([k, l]) => <DropdownItem key={k} selected={k === period} onSelect={() => setPeriod(k)}>{tx(l)}</DropdownItem>)}</DropdownPopover>
            </Dropdown>
            <span className="text-body-2-regular text-text-tertiary">{t("vs")}</span>
            <span className="flex h-10 items-center rounded-full bg-background-primary-default px-3.5 text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default max-lg:h-11">{t("Previous period")}</span>
            {/* No Share button until sharing exists (it opened a dialog that shared nothing). */}
            <Dropdown>
              <DropdownTrigger aria-label={t("More")} className="flex size-10 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiMore2Line className="size-5" aria-hidden /></DropdownTrigger>
              <DropdownPopover aria-label={t("More")} placement="bottom end" className="w-60">
                <DropdownItem>{t("Download PDF")}</DropdownItem><DropdownItem>{t("Email it every Monday")}</DropdownItem><DropdownItem>{t("Ask Chief of staff about this")}</DropdownItem>
              </DropdownPopover>
            </Dropdown>
          </div>
        )}
      </div>
      {/* The demo's fixed sources and date; a real company's state is in the body below. */}
      {!liveCompany() && <p className="text-body-2-regular text-text-tertiary">{"Through Dec 5 · HubSpot, Search Console, Google Ads, LinkedIn Ads · updated"} {variant === "failing" ? "Nov 30" : "2h ago"}{share && <> · <RiFileCopyLine className="inline size-3.5" aria-hidden /> {t("read-only")}</>}</p>}
    </div>
  );
}

/** Share link states that aren't a dashboard (dashboards.md §8). */
export function ShareGate({ kind }: { kind: "off" | "domain" | "missing" }) {
  const [sent, setSent] = useState(false);
  const text = kind === "off" ? ["This link was turned off.", "Ask the person who shared it for a new one."] : kind === "domain" ? ["This dashboard is for people at fernway.io.", "Sign in with your work email."] : ["Link not found.", "Check the address, or ask for a new link."];
  return (
    <div className="flex min-h-dvh items-center justify-center bg-background-secondary-default p-4">
      <div className="flex w-full max-w-[400px] flex-col items-center gap-3 rounded-3xl bg-background-primary-default p-8 text-center shadow-card">
        <span className="flex size-11 items-center justify-center rounded-2xl bg-accent-500 text-headline-medium text-white">{t("F")}</span>
        <p className="text-headline-medium text-text-primary">{tx(text[0])}</p>
        <p className="text-body-regular text-text-secondary">{tx(text[1])}</p>
        {kind === "domain" && <><input type="email" aria-label={t("Work email")} autoComplete="email" spellCheck={false} autoCapitalize="off" placeholder={"you@fernway.io"} className="h-11 w-full rounded-xl bg-background-secondary-default px-3 text-body-regular outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />{sent ? <Done>{t("Code sent. Check your email.")}</Done> : <Primary label={t("Email me a code")} onClick={() => setSent(true)} />}</>}
      </div>
    </div>
  );
}
