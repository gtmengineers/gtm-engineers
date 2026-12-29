"use client";
// The kit cards every flow is built from (flows.md §0.1): decision, stop, connect, flow (steps), needs-you, hear line,
// add money, weekly review, results, "closest flows". Data-driven, so every state in flows.md is one entry in scenes.ts.
import { StepsCard } from "./steps-card";
import { shownPrice } from "@/lib/job-price";
import { RiCheckLine, RiCloseCircleLine, RiLoader4Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { CardActions, NeedsList, StepLine, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { walletOn } from "@/lib/mode";
import { useRouter } from "next/navigation";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { decideWork, liveCompany, useWork } from "./frame-api";
import type { ChiefAsk, ClaudeUsage, GoalPlan, PlanQuestion, PlanSkip, WorkRow } from "@/contracts/frame";
import { ChoicesCard, PlanCard, SkipCard } from "./plan-card";
import { ToolAskCard } from "./added-tools";
import { runAction } from "@/components/agent-ui/kit";
import { agentOf, flowById, type AgentKey } from "./registry";
import { runFlowAnywhere } from "./flows-library";
import { AgentTag, Card, DemoAct, Done, Line, Primary, ToolLogo, Warn } from "./ui";
import { FirstRun } from "./live-first-run";
import { CHIP } from "./chip";
import { BudgetStop } from "./budget-stop";
import { ForToday } from "./suggestions-panel";
import { stopAsk } from "./ask";
import { t, tx } from "@/lib/i18n";

export type Step = { name: string; price?: string; s?: "done" | "now" | "todo" | "fail" };
export type CardSpec =
  | { k: "decide"; title: string; line?: ReactNode; price?: string; primary?: string; secondary?: string; third?: string; result?: string; state?: "waiting" | "done" | "declined" | "readonly" | "sent" | "off"; warn?: string; from?: AgentKey; rows?: [string, string][]; open?: string; meta?: string }
  | { k: "stop"; job: string; reason: string; fix: string; fixPrice?: string; alt?: string; altPrice?: string; from?: AgentKey; open?: string; /** The second button opens this artifact (e.g. "Check your AI" opens ai-connect). */ altOpen?: string }
  | { k: "connect"; tool: string; waiting?: string; line?: string; key?: boolean; signin?: boolean; from?: AgentKey; error?: string; state?: "waiting" | "done" | "setting-up" | "code"; who?: string }
  | { k: "flow"; from: AgentKey; name: string; steps: Step[]; line: string; meta?: string; open?: string }
  /** Chief of staff's home: today's suggestions from Chief and the agents (suggestions-panel.tsx), in place of Needs you. */
  | { k: "today" }
  | { k: "needs"; ids?: string[]; more?: number; empty?: string; grouped?: boolean; teammate?: boolean; fading?: string }
  | { k: "hear"; text: string }
  /** What an answer did so far, or did (steps-card.tsx). */
  | { k: "steps"; items: string[] }
  | { k: "money"; need?: string; have?: string; state?: "pick" | "adding" | "added" | "failed" | "off" | "big" | "teammate" | "low"; why?: string }
  | { k: "review"; state?: "ready" | "numbers" | "failed" | "partial" }
  | { k: "results"; noCrm?: boolean }
  | { k: "closest"; flows: string[]; line?: string }
  | { k: "thinking"; slow?: boolean }
  | { k: "setup-left" }
  /** A new company's first open: the Chief of staff's questions, one at a time. */
  | { k: "first-run"; chat?: string }
  | { k: "welcome"; name: string; can: string }
  | { k: "facts"; n: number }
  | { k: "brand-check" }
  | { k: "skeleton" }
  | { k: "chips" }
  | { k: "suggest"; items: string[]; /** Asks the same question once more: the button says so, never the question again. */ again?: boolean }
  /** A running answer's Stop, or a stopped one's Continue (the chat sends it). */
  | { k: "run"; id: string; act: "stop" | "continue" }
  /** A send that didn't go through: the exact words, why, and Retry (same send id) or Discard. */
  | { k: "not-sent"; text: string; reason?: string; onRetry: () => void; onDiscard: () => void }
  /** A change an agent wants to make through a tool the team added: Approve / Not now. */
  | { k: "tool-ask"; a: NonNullable<ChiefAsk["approve"]>; from?: AgentKey }
  /** Your AI couldn't answer (signed out, or its plan limit): the one next step, as a button. */
  | { k: "ai-fix"; why: "account" | "limit" }
  /** The person's own Claude account said something about its usage (extra usage, credits, its limit):. */
  | { k: "claude-usage"; why: ClaudeUsage; /** The other AI that answered instead. */ by?: string }
  /** A monthly budget stopped it: ask for more, or use another. */
  | { k: "budget" }
  /** Notes the AI kept in this answer: "Noted · Undo" (Undo forgets it). */
  | { k: "noted"; notes: { id: string; text: string }[] }
  /** The Chief runs a goal: the plan card, and the tap-to-answer question before it. */
  | { k: "plan"; plan: GoalPlan }
  | { k: "choices"; q: PlanQuestion; open: boolean }
  /** A repeating plan's run that didn't start because the last one isn't finished: the choices. */
  | { k: "skip"; s: PlanSkip };

export function CardView({ c }: { c: CardSpec }) {
  switch (c.k) {
    case "decide": return <Decide c={c} />;
    case "stop": return <Stop c={c} />;
    case "connect": return <Connect c={c} />;
    case "flow": return <FlowCard c={c} />;
    case "needs": return <NeedsCard c={c} />;
    case "today": return <ForToday fallback={<NeedsCard c={{ k: "needs" }} />} />;
    case "hear": return <p className="ps-1 text-body-2-regular text-text-tertiary">{c.text}</p>;
    case "steps": return <StepsCard items={c.items} />;
    case "money": return walletOn() ? <Money c={c} /> : null;
    case "review": return <ReviewCard c={c} />;
    case "results": return <ResultsCard noCrm={c.noCrm} />;
    case "closest": return <Closest c={c} />;
    case "thinking": return <Thinking slow={c.slow} />;
    case "setup-left": return <SetupLeft />;
    case "first-run": return <FirstRun />;
    case "welcome": return <Card title={t("Welcome, {name}", { name: c.name })} from="chief"><Line>{tx(c.can)}</Line></Card>;
    case "facts": return <Decide c={{ k: "decide", title: t("{count} new facts from your site", { count: c.n }), line: t("Your pricing page changed and a new customer story is up. Nothing changes what agents believe until you keep them."), primary: t("Keep all"), secondary: t("Review"), result: t("Kept {count} facts", { count: c.n }), open: "company:knowledge" }} />;
    case "brand-check": return <Decide c={{ k: "decide", title: t("Check your brand"), line: t("From fernway.io: logo, 4 colors, Inter Tight and Inter."), primary: t("Looks right"), secondary: t("Edit"), result: t("Brand confirmed"), open: "company:brand" }} />;
    case "chips": return <Chips />;
    case "suggest": return <Suggest items={c.items} again={c.again} />;
    // Keyed by what it does: Stop pressed hides that button, and the Continue that takes its place is a new one.
    case "run": return <RunButton key={`${c.id}:${c.act}`} id={c.id} act={c.act} />;
    case "not-sent": return <NotSent c={c} />;
    case "tool-ask": return <ToolAskCard a={c.a} from={c.from} />;
    case "ai-fix": return <AiFix why={c.why} />;
    case "claude-usage": return <ClaudeUsageCard why={c.why} by={c.by} />;
    case "budget": return <BudgetStop />;
    case "noted": return <>{c.notes.map((n) => <Noted key={n.id} n={n} />)}</>;
    case "plan": return <PlanCard p={c.plan} />;
    case "choices": return <ChoicesCard q={c.q} open={c.open} />;
    case "skip": return <SkipCard s={c.s} />;
    case "skeleton": return <div className="h-24 w-full animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading")} />;
  }
}

function Decide({ c }: { c: Extract<CardSpec, { k: "decide" }> }) {
  const { openArtifact } = useFrame();
  const [st, setSt] = useState(c.state ?? "waiting");
  const open = c.open ? () => openArtifact(c.open!) : undefined;
  return (
    <Card title={c.title} meta={c.meta} from={c.from}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        {c.rows && <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2">{c.rows.map(([k, v]) => <div key={k} className="flex gap-3 text-body-2-regular"><dt className="w-28 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-text-primary">{v}</dd></div>)}</dl>}
        {c.warn && <Warn>{tx(c.warn)}</Warn>}
        {st === "done" ? <Done onUndo={() => setSt("waiting")}>{c.result ?? t("Done")}</Done>
          : st === "declined" ? <Done onUndo={() => setSt("waiting")}>{t("Not now")}</Done>
          : st === "sent" ? <p className="text-body-2-regular text-text-tertiary">{c.result ?? t("Sent")}</p>
          : st === "readonly" ? <p className="text-body-2-regular text-text-tertiary">{c.result ?? t("Sarah decides this")}</p>
          : st === "off" ? <p className="text-body-2-regular text-text-tertiary" title={t("Ask your GTM Engineers team")}>{t("Turned off for your workspace")}</p>
          : (
            <CardActions
              primary={c.primary ? { label: c.primary, price: c.price, onClick: () => (open && /^(Open|Review|Edit|Decide|Answer)/.test(c.primary!) ? open() : setSt("done")) } : undefined}
              secondary={[
                ...(c.secondary ? [{ label: c.secondary, onClick: () => (open && /^(Open|Review|Edit|Why)/.test(c.secondary!) ? open() : setSt("declined")) }] : []),
                ...(c.third ? [{ label: c.third, tone: "quiet" as const, onClick: () => (open ? open() : setSt("declined")) }] : []),
              ]} />
          )}
      </div>
    </Card>
  );
}

function Stop({ c }: { c: Extract<CardSpec, { k: "stop" }> }) {
  const [st, setSt] = useState<"open" | "trying" | "gone">("open");
  const { openArtifact } = useFrame();
  return (
    <Card tone="stop" label={t("Stopped")} title={t("Stopped: {job}", { job: c.job })} from={c.from}>
      <div className="flex flex-col gap-2">
        <Line>{tx(c.reason)}</Line>
        {st === "open" ? (
          <CardActions
            primary={{ label: c.fix, price: c.fixPrice, onClick: () => (c.open && /Add money|Reconnect|Connect|Fix/.test(c.fix) ? openArtifact(c.open) : setSt("trying")) }}
            secondary={[...(c.alt ? [{ label: c.alt, price: c.altPrice, onClick: () => (c.altOpen ? openArtifact(c.altOpen) : setSt("trying")) }] : []), { label: t("Dismiss"), tone: "quiet" as const, onClick: () => setSt("gone") }]} />
        ) : st === "trying" ? <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Running again. I'll post here when it's done.")}</p>
          : <p className="text-body-2-regular text-text-tertiary">{t("Dismissed. It stays in Activity.")}</p>}
      </div>
    </Card>
  );
}

function Connect({ c }: { c: Extract<CardSpec, { k: "connect" }> }) {
  const [st, setSt] = useState(c.state ?? "waiting");
  const [later, setLater] = useState(false);
  if (st === "done") return <Card title={t("{tool} connected", { tool: c.tool })} from={c.from}><Done>{c.waiting ? t("Connected as {who} · the waiting step started", { who: c.who ?? "sarah@fernway.io" }) : t("Connected as {who} · ready", { who: c.who ?? "sarah@fernway.io" })}</Done></Card>;
  if (st === "setting-up") return (
    <Card title={t("Setting up your private computer…")} meta={t("about 15 seconds")} from={c.from}>
      <ul className="flex flex-col gap-1.5">{[t("Start a private computer"), t("Install Claude"), t("Open the sign-in page"), t("Wait for your code")].map((s, i) => (
        <li key={s} className="flex items-center gap-2 text-body-regular text-text-secondary">{i < 2 ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : i === 2 ? <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none text-foreground-icon-tertiary" aria-hidden /> : <span className="size-4 rounded-full border border-border-button-default" />}{s}</li>
      ))}</ul>
    </Card>
  );
  if (st === "code") return (
    <Card title={t("Paste the code from Claude")} from={c.from} footer={<><Primary label={t("Open sign-in page")} variant="secondary" href="https://claude.ai/login" /><Primary label={t("Connect")} onClick={() => setSt("done")} /></>}>
      <div className="flex flex-col gap-2">
        <input aria-label={t("Code")} spellCheck={false} autoCorrect="off" autoCapitalize="off" autoComplete="off" placeholder={t("Paste the code")} className="h-11 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
        {c.error && <p className="text-body-2-regular text-text-secondary">{tx(c.error)}</p>}
      </div>
    </Card>
  );
  return (
    <Card title={<span className="flex items-center gap-2"><ToolLogo name={c.tool} size={24} />{t("Connect {tool}", { tool: c.tool })}</span>} meta={c.waiting} from={c.from}>
      <div className="flex flex-col gap-2">
        {c.line && <Line>{typeof c.line === "string" ? tx(c.line) : c.line}</Line>}
        {c.error && <p className="text-body-2-regular text-text-secondary">{tx(c.error)}</p>}
        {later ? <p className="text-body-2-regular text-text-tertiary">{t("It waits in Needs you. Connect any time.")}</p> : (
          <CardActions
            primary={c.signin !== false ? { label: t("Sign in with {tool}", { tool: c.tool }), onClick: () => setSt(c.tool === "your AI" || c.tool === "Claude" ? "setting-up" : "done") } : c.key ? { label: t("Paste an API key"), onClick: () => setSt("done") } : undefined}
            secondary={[...(c.key && c.signin !== false ? [{ label: t("Paste an API key"), onClick: () => setSt("done") }] : []), { label: t("Later"), tone: "quiet" as const, onClick: () => setLater(true) }]} />
        )}
      </div>
    </Card>
  );
}

function FlowCard({ c }: { c: Extract<CardSpec, { k: "flow" }> }) {
  const { openArtifact } = useFrame();
  const at = c.steps.findIndex((s) => s.s === "now" || s.s === "fail");
  return (
    <Card title={c.name} meta={c.meta} from={c.from}
      footer={c.open ? (c.open.startsWith("/") ? <Primary label={t("Open {agent}", { agent: agentOf(c.from)?.short ?? agentOf(c.from)?.name ?? "" })} variant="secondary" href={c.open} /> : <Primary label={t("Open")} variant="secondary" onClick={() => openArtifact(c.open!)} />) : undefined}>
      <div className="flex flex-col gap-2">
        <ol className="flex flex-col gap-1.5">
          {c.steps.map((s, i) => (
            <li key={s.name} className="flex items-center gap-2">
              <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-caption-1-medium tabular-nums",
                s.s === "done" ? "bg-background-tertiary-default text-text-secondary" : s.s === "now" ? "bg-accent-500 text-white" : s.s === "fail" ? "bg-background-secondary-default text-text-secondary" : "bg-background-tertiary-default text-text-tertiary")}>
                {s.s === "done" ? <RiCheckLine className="size-3.5" aria-hidden /> : s.s === "fail" ? "!" : s.s === "now" && /…$/.test(c.line) ? <RiLoader4Line className="size-3.5 animate-spin motion-reduce:animate-none" aria-hidden /> : i + 1}
              </span>
              <span className={cx("min-w-0 flex-1 text-body-regular", s.s === "now" ? "text-text-primary" : "text-text-secondary")}>{tx(s.name)}</span>
            </li>
          ))}
        </ol>
        {at >= 0 ? <StepLine step={at + 1} total={c.steps.length} label={typeof c.line === "string" ? tx(c.line) : c.line} /> : <p className="text-body-2-regular text-text-tertiary">{typeof c.line === "string" ? tx(c.line) : c.line}</p>}
      </div>
    </Card>
  );
}

const URGENT = { stopped: 0, money: 1, reply: 2 } as const;
/** Needs you across agents: stopped jobs and money first, then replies, then oldest (chief-of-staff Q6). */
export function needsOrder(rows: WorkRow[]): WorkRow[] {
  return rows.filter((w) => w.group === "needs").sort((a, b) => (a.urgent ? URGENT[a.urgent] : 9) - (b.urgent ? URGENT[b.urgent] : 9));
}

function NeedsCard({ c }: { c: Extract<CardSpec, { k: "needs" }> }) {
  const { openArtifact } = useFrame(); const router = useRouter();
  const work = useWork();
  const all = needsOrder(work.rows);
  const items = c.ids ? all.filter((w) => c.ids!.includes(w.id)) : all.slice(0, 3);
  const more = c.more ?? (work.summary?.needs ?? 0) - items.length;
  const [gone, setGone] = useState<Set<string>>(new Set());
  if (c.empty) return <Card title={t("Nothing needs you right now.")} meta={c.empty !== "-" ? c.empty : undefined}><Line>{t("Everything running is on its way.")}</Line></Card>;
  if (c.grouped) return (
    <Card title={t("212 things need you")} meta={t("Grouped by agent")}>
      <div className="flex flex-col gap-2">
        {([["linkedin", t("12 posts to approve"), t("Approve all 12 posts")], ["search", t("48 outlines and drafts"), undefined], ["outbound", t("140 emails to approve"), undefined], ["abm", t("12 accounts to decide"), undefined]] as const).map(([a, what, bulk], i) => (
          <div key={a} className="flex flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 items-center gap-2"><AgentTag agent={a} name={false} /><span className="text-body-medium text-text-primary">{what}</span></span>
            {bulk ? <DemoAct label={bulk} variant={i ? "secondary" : "primary"} done={t("Approved 12 posts")} /> : <Primary label={t("Open")} variant="secondary" onClick={() => openArtifact("work")} />}
          </div>
        ))}
      </div>
    </Card>
  );
  // Still loading (a blank white card): the skeleton look until Work arrives; nothing waiting, no card.
  if (!c.ids && !work.summary) return <div className="h-24 w-full animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading")} />;
  if (!c.ids && !items.length && more <= 0) return null;
  // The calm opening: the kit's NeedsList (no title, at most 3 rows, the rest in Work).
  return (
    <NeedsList more={Math.max(0, more)} onMore={() => openArtifact("work")}
      rows={items.map((w, i) => ({
        id: w.id, title: w.title, done: gone.has(w.id),
        note: c.fading && i === 0 ? c.fading : c.teammate && i === 2 ? t("Sarah's · read-only") : undefined,
        // Held after a restore: each thing has its own answer, in Work.
        button: w.primary?.items ? { label: t("Review"), onClick: () => openArtifact("work") } : c.teammate && i === 2 || !w.primary ? undefined : { label: w.primary.label, price: w.primary.price, onClick: () => {
          // A card that opens something opens it; any other runs its decision on the server, like in Work.
          if (w.primary!.open) { router.push(`/agent/${w.agent}?open=${encodeURIComponent(w.primary!.open)}`); return; }
          setGone(new Set([...gone, w.id])); if (!liveCompany()) return;
          void decideWork(w.id, "primary").catch((e: Error) => { setGone((g) => { const n = new Set(g); n.delete(w.id); return n; }); toast(t("Didn't go through"), { description: e.message, status: "error" }); });
        } },
      }))} />
  );
}

function Money({ c }: { c: Extract<CardSpec, { k: "money" }> }) {
  const [st, setSt] = useState(c.state ?? "pick");
  const [amt, setAmt] = useState(99);
  const [dismissed, setDismissed] = useState(false);
  const need = c.need ?? "$0.20", have = c.have ?? "$0.04";
  if (dismissed) return <p className="ps-1 text-body-2-regular text-text-tertiary">{t("Dismissed. Nothing was added.")}</p>;
  if (st === "teammate") return <Card title={t("Not enough in your wallet")} from="chief"><Line>{t("This needs {need}, the wallet has {have}. Only owners and admins add money.", { need, have })}</Line><div className="pt-2"><DemoAct label={t("Ask Sarah to add money")} variant="secondary" done={t("Asked Sarah to add money")} /></div></Card>;
  if (st === "off") return <Card title={t("Add money")}><Line>{t("Payments aren't switched on yet. Contact your GTM Engineers team.")}</Line></Card>;
  if (st === "adding") return <Card title={t("Adding {amount}…", { amount: `$${amt}` })}><p className="flex items-center gap-2 text-body-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("This takes a few seconds. We'll tell you when it lands.")}</p></Card>;
  if (st === "added") return <Card title={t("Added {amount}", { amount: `$${amt}` })}><Done>{t("Wallet: {amount}", { amount: `$${amt}.08` })}</Done><CardActions primary={{ label: t("Try again"), price: need }} secondary={[{ label: t("Top up automatically below $10") }]} /></Card>;
  if (st === "failed") return <Card tone="stop" title={t("The payment didn't go through")} footer={<><Primary label={t("Try again")} onClick={() => setSt("pick")} /><Primary label={t("Dismiss")} variant="ghost" onClick={() => setDismissed(true)} /></>}><Line>{t("The card was declined. Nothing was added.")}</Line></Card>;
  if (st === "low") return <Card title={t("Add money: $8 left")}><Line>{t("About 2 days at this month's pace.")}</Line><div className="pt-2"><Primary label={t("Add money")} onClick={() => setSt("pick")} /></div></Card>;
  return (
    <Card title={c.why ?? t("Not enough in your wallet")}>
      <div className="flex flex-col gap-3">
        <Line>{t("This needs {need}, you have {have}. Nothing was queued.", { need, have })}</Line>
        <div className="flex flex-wrap gap-2" role="radiogroup" aria-label={t("Amount")}>
          {[49, 99, 250, 500].map((n) => (
            <button key={n} type="button" role="radio" aria-checked={amt === n} onClick={() => setAmt(n)}
              className={cx("h-11 min-w-20 cursor-pointer rounded-xl px-4 text-body-medium tabular-nums ring-1 ring-inset transition-colors lg:h-10", amt === n ? "bg-accent-500/12 text-accent-600 ring-accent-500" : "bg-background-primary-default text-text-primary ring-border-button-default hover:bg-background-primary-hover")}>${n}</button>
          ))}
          <input aria-label={t("Other amount")} placeholder={t("Other")} inputMode="numeric" className="h-11 w-24 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
        </div>
        {st === "big" && <Warn>{t("For more than $10,000, talk to us.")}</Warn>}
        <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular">
          <div className="flex gap-3"><dt className="flex-1 text-text-secondary">{t("Added to your wallet")}</dt><dd className="text-text-primary tabular-nums">${amt}.00</dd></div>
          <div className="flex gap-3" title={t("What the card processor charges: 4% + $0.40. We keep none of it.")}><dt className="flex-1 text-text-secondary">{t("Payment fee")}</dt><dd className="text-text-primary tabular-nums">${(amt * 0.04 + 0.4).toFixed(2)}</dd></div>
          <p className="text-text-tertiary">{t("4% + $0.40, what the card processor charges; we keep none. $49 minimum.")}</p>
        </dl>
        <CardActions primary={{ label: t("Add {amount}", { amount: `$${amt}` }), onClick: () => { setSt("adding"); void runAction("frame.addMoney", { amount: amt }).then(() => { setSt("added"); window.dispatchEvent(new Event("wallet:changed")); }); } }} secondary={[{ label: t("Try again"), price: need }]} />
      </div>
    </Card>
  );
}

function ReviewCard({ c }: { c: Extract<CardSpec, { k: "review" }> }) {
  const { openArtifact, openSettings } = useFrame();
  const [again, setAgain] = useState(false);
  const st = c.state ?? "ready";
  if (st === "numbers") return <Card title={t("Week of Dec 1 · $212K pipeline (+18%)")} footer={<><Primary label={t("Connect your AI")} onClick={() => openSettings("ai")} /><Primary label={t("Open the numbers")} variant="secondary" onClick={() => openArtifact("review:numbers")} /></>}><Line>{t("Here are the numbers. Connect your AI and I'll write what to do next.")}</Line></Card>;
  if (st === "failed") return <Card tone="stop" title={t("Week of Dec 1 · $212K pipeline (+18%)")} footer={again ? undefined : <><Primary label={t("Write it again")} onClick={() => setAgain(true)} /><Primary label={t("Open the numbers")} variant="secondary" onClick={() => openArtifact("review:numbers")} /></>}>{again ? <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Writing it again. I'll post here when it's done.")}</p> : <Line>{t("Your AI didn't answer. Numbers are below.")}</Line>}</Card>;
  const moves: [AgentKey, string, string, string, string][] = [
    ["search", t("Refresh the 3 pages losing clicks"), "$0.12", t("Refresh them"), t("Refreshing the 3 pages")],
    ["abm", t("Move 4 Evaluating accounts to proof ads"), "$0.30", t("Make the ads"), t("Making the ads")],
    ["outbound", t("Pause the agencies play (0.8% replies)"), "", t("Pause it"), t("Paused the agencies play")],
  ];
  return (
    <Card title={t("Week of Dec 1 · $212K pipeline (+18%)")} footer={<Primary label={t("Open the review")} variant="secondary" onClick={() => openArtifact("review")} />}>
      <div className="flex flex-col gap-3">
        {moves.map(([a, what, p, b, d], i) => (
          <div key={what} className="flex flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 items-start gap-2"><span className="pt-0.5"><AgentTag agent={a} name={false} /></span><span className="text-body-medium text-text-primary">{what}</span></span>
            <DemoAct label={b} price={p} variant={i ? "secondary" : "primary"} done={d} />
          </div>
        ))}
        <p className="text-body-2-regular text-text-tertiary">{t("One bet: a Legaltech News pitch on the Brightwell story")}{st === "partial" ? ` · ${t("LinkedIn numbers need LinkedIn analytics access (not tracked yet)")}` : ""}</p>
      </div>
    </Card>
  );
}

function ResultsCard({ noCrm }: { noCrm?: boolean }) {
  const { openArtifact } = useFrame();
  const rows = noCrm ? [[t("Clicks"), "12.4K", "+22%"], [t("AI answers share"), "24%", t("+6 pts")], [t("Replies"), "84", "+12"], [t("Spend"), "$8,420", t("84% of budget")]] : [[t("Pipeline created"), "$1.24M", "+18%"], [t("Meetings booked"), "46", "+9"], [t("Won"), "$310K", "+$42K"], [t("Cost per opportunity"), "$412", t("$38 better")]];
  return (
    <Card title={t("This quarter vs last quarter")} meta={t("Through Dec 5")} footer={<Primary label={t("Open the dashboard")} variant="secondary" onClick={() => openArtifact("results", { expand: true })} />}>
      <div className="flex flex-col">
        {rows.map(([l, v, d]) => <div key={l} className="flex min-h-9 items-center gap-3"><span className="flex-1 text-body-regular text-text-secondary">{l}</span><span className="text-body-medium text-text-primary tabular-nums">{v}</span><span className="w-24 text-end text-body-2-regular text-text-secondary tabular-nums">{d}</span></div>)}
        {noCrm && <p className="pt-1 text-body-2-regular text-text-tertiary">{t("Connect your CRM to see pipeline.")}</p>}
      </div>
    </Card>
  );
}

function Closest({ c }: { c: Extract<CardSpec, { k: "closest" }> }) {
  return (
    <Card title={c.line ?? t("These are closest")}>
      <div className="flex flex-col gap-2">
        {c.flows.map((id) => { const f = flowById(id); if (!f) return null; return (
          <div key={id} className="flex flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 items-start gap-2"><span className="pt-0.5"><AgentTag agent={f.agent} name={false} /></span><span className="flex flex-col"><span className="text-body-medium text-text-primary">{tx(f.name)}</span><span className="text-body-2-regular text-text-tertiary">{tx(agentOf(f.agent)?.name ?? "")} · {tx(f.line ?? "")}</span></span></span>
            <Primary label={t("Start")} price={f.price} variant="secondary" onClick={() => runFlowAnywhere(f, /^\/agent\/([a-z]+)/.exec(window.location.pathname)?.[1] ?? "chief")} />
          </div>
        ); })}
      </div>
    </Card>
  );
}

function Thinking({ slow: slow0 }: { slow?: boolean }) {
  const [slow, setSlow] = useState(slow0);
  return (
    <div className="flex items-center gap-2 ps-1 text-body-regular text-text-secondary">
      <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none text-foreground-icon-tertiary" aria-hidden />
      {slow ? <>{t("That took too long.")} <Primary label={t("Try again")} variant="secondary" onClick={() => setSlow(false)} /></> : <>{t("Thinking…")}<button type="button" className="ms-1 inline-flex cursor-pointer items-center gap-1 text-body-2-medium text-text-tertiary hover:text-text-secondary"><RiCloseCircleLine className="size-4" aria-hidden />{t("Stop")}</button></>}
    </div>
  );
}

function SetupLeft() {
  const { openArtifact } = useFrame();
  return (
    <Card title={t("3 things to finish setup")} meta={t("Only what your agents need next")}>
      <div className="flex flex-col gap-3">
        {([["search", t("Connect Search Console"), t("For Search: clicks and pages losing them"), ""], ["linkedin", t("Connect LinkedIn"), t("For LinkedIn: posting after you approve"), ""], ["search", t("Run your first Search keyword plan"), t("Search waits for this"), ""]] as const).map(([a, what, s, p], i) => (
          <div key={what} className="flex flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 items-start gap-2"><span className="pt-0.5"><AgentTag agent={a} name={false} /></span><span className="flex flex-col"><span className="text-body-medium text-text-primary">{what}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span></span>
            {i === 2 ? <Primary label={t("Run the keyword plan")} price={shownPrice("search.keywords")} variant="secondary" href="/agent/search?open=plan" /> : <Primary label={what} price={p} variant={i ? "secondary" : "primary"} onClick={() => openArtifact("connections")} />}
          </div>
        ))}
      </div>
    </Card>
  );
}

/** Chief of staff's panels, one tap away (only under the first greeting of a fresh chat). */
function Chips() {
  const { openArtifact } = useFrame();
  const items: [string, string, boolean?][] = [[t("Results"), "results"], [t("Board"), "board", true], [t("Activity"), "activity"], [t("Company"), "company:brain"], [t("Connections"), "connections"], [t("All plays"), "flows"]];
  return (
    <div className="flex flex-wrap gap-2 ps-1">
      {items.map(([l, id, x]) => (
        <button key={id} type="button" onClick={() => openArtifact(id, x ? { expand: true } : undefined)} className="flex min-h-11 cursor-pointer items-center rounded-full border border-separator-border bg-background-primary-default px-3.5 text-body-medium text-text-primary transition-colors hover:bg-background-primary-hover lg:min-h-9">{l}</button>
      ))}
    </div>
  );
}

/** At most 3 questions to ask, as chips (the same look as the next steps above the box). Gone once one is picked, so
 *  they never sit above the answer. */
/** Stop a running answer (it keeps what it wrote), or Continue a stopped one. */
function RunButton({ id, act }: { id: string; act: "stop" | "continue" }) {
  const [done, setDone] = useState(false);
  if (done) return null;
  const go = () => {
    setDone(true);
    if (act === "stop") void stopAsk(id).catch(() => setDone(false));
    else window.dispatchEvent(new CustomEvent("agent-frame:continue", { detail: id }));
  };
  return <div className="flex flex-wrap gap-2 ps-1"><button type="button" onClick={go} className={cx(CHIP, "px-3")}>{act === "stop" ? t("Stop") : t("Continue")}</button></div>;
}

function NotSent({ c }: { c: Extract<CardSpec, { k: "not-sent" }> }) {
  const [gone, setGone] = useState(false);
  if (gone) return null;
  return (
    <Card title={t("Not sent")} footer={<><Primary label={t("Discard")} variant="ghost" onClick={() => { setGone(true); c.onDiscard(); }} /><Primary label={t("Retry")} onClick={() => { setGone(true); c.onRetry(); }} /></>}>
      <Line>{c.text}</Line>
      {c.reason && <Warn>{tx(c.reason)}</Warn>}
    </Card>
  );
}

/** The next step when your AI couldn't answer: sign in again, or switch the model or the AI (another engine). */
function AiFix({ why }: { why: "account" | "limit" }) {
  const { openSettings } = useFrame();
  return <div className="flex flex-wrap gap-2 ps-1"><button type="button" onClick={() => openSettings("ai")} className={cx(CHIP, "px-3")}>{why === "limit" ? t("Switch model or AI") : t("Sign in to your AI")}</button></div>;
}

/** Claude's usage page, where the person sees their plan, its limit and extra usage. */
export const CLAUDE_USAGE_PAGE = "https://claude.ai/settings/usage";

/** Their own Claude account said something about its usage: whose account it is, what it means, their usage page, and how to carry on. */
function ClaudeUsageCard({ why, by }: { why: ClaudeUsage; by?: string }) {
  const { openSettings } = useFrame();
  const extra = why === "extra_usage";
  return (
    <Card title={extra ? t("Claude is using your extra usage") : t("Your Claude plan's limit is reached")} label={t("Your Claude account")}>
      <Line>{t("Chats here run on your own Claude account, not ours.")} {extra ? t("Claude now counts this app's work as extra usage, which Claude bills on top of your plan.") : t("Your plan's usage for now is used up.")}</Line>
      <Line>{extra ? t("To carry on: keep going (it uses extra usage), or turn extra usage off in Claude and wait for your plan to reset.") : by ? t("{ai} answered instead, so you can keep going. Claude is back when your plan resets.", { ai: by }) : t("To carry on: wait for it to reset, turn on extra usage in Claude, or switch to another AI.")}</Line>
      <div className="flex flex-wrap gap-2">
        <a href={CLAUDE_USAGE_PAGE} target="_blank" rel="noopener noreferrer" className={cx(CHIP, "px-3")}>{t("See your Claude usage")}</a>
        <button type="button" onClick={() => openSettings("ai")} className={cx(CHIP, "px-3")}>{t("Switch to another AI")}</button>
      </div>
    </Card>
  );
}

/** A note the AI kept: what it kept, and Undo (forgets it; it stays in history). */
function Noted({ n }: { n: { id: string; text: string } }) {
  const [st, setSt] = useState<"kept" | "busy" | "undone" | "failed">("kept");
  const undo = () => { setSt("busy"); runAction("chief.memoryForget", { id: n.id }).then(() => setSt("undone"), () => setSt("failed")); };
  return (
    <p className="flex flex-wrap items-center gap-2 ps-1 text-body-2-regular text-text-tertiary">
      <span>{st === "undone" ? t("Forgotten: {text}", { text: n.text }) : t("Noted: {text}", { text: n.text })}</span>
      {st !== "undone" && <button type="button" disabled={st === "busy"} onClick={undo} className={cx(CHIP, "px-3")}>{t("Undo")}</button>}
      {st === "failed" && <span>{t("Couldn't undo. Try again.")}</span>}
    </p>
  );
}

function Suggest({ items, again }: { items: string[]; again?: boolean }) {
  const [picked, setPicked] = useState(false);
  if (picked) return null;
  return (
    <div className="flex flex-wrap gap-2 ps-1">
      {items.slice(0, 3).map((q) => (
        <button key={q} type="button" onClick={() => { setPicked(true); window.dispatchEvent(new CustomEvent("agent-frame:ask", { detail: q })); }} title={again ? q : undefined} className={cx(CHIP, "px-3")}>{again ? t("Try again") : q}</button>
      ))}
    </div>
  );
}
