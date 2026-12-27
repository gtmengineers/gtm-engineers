"use client";
import { t, tx } from "@/lib/i18n";
// Our own cards for the media agents, in the kit's recipe (components/agent-frame/ui.tsx): a light card, title as verb +
// object, meta on the right, one blue primary with its price beside it, quiet secondaries, a calm green done line with
// Undo. Picture cards for a new chat, Waiting on you from the agent's Work, spend, connect, pick one, approve a group.
import { useShortOf } from "@/lib/wallet-guard";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { RiCheckLine, RiLoader4Line, RiLockLine } from "@remixicon/react";
import { useId, useState, type ReactNode } from "react";
import { CardActions, NeedsList, useFrame, type Intent } from "@/components/agent-ui/kit";
import { isPaid } from "@/components/agent-ui/kit/actions";
import { cx } from "@/components/agent-ui/utils/cx";
import { RiArrowRightUpLine } from "@remixicon/react";
import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { Quiet } from "@/components/agent-search/ui";
import { AgentTag, Card, Done, Line, Warn } from "@/components/agent-frame/ui";
import { CardView } from "@/components/agent-frame/cards";
import type { AgentKey } from "@/components/agent-frame/registry";
import { postMsgs, startFlow } from "./chat";
import type { MediaSpec, MMsg, MWork } from "./types";
import { useMediaHome } from "./home";

export { Card, Done, Line, Warn };

/**
 * A button with its price as small grey text beside it. Buttons keep their own width everywhere; rows wrap. One primary per card; the rest secondary or quiet.
 */
export function Primary({ label, price, onClick, href, disabled, title, variant = "primary", busy = false }: { label: string; price?: string; onClick?: () => void; href?: string; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost"; /** Working on it: spinner + the label, clicks ignored. */ busy?: boolean }) {
  // A paid button the wallet can't cover says so instead of failing (lib/wallet-guard).
  const short = useShortOf(price, !!liveCompany()); if (short) { disabled = true; title = short; }
  const reasonId = useId();
  const ext = !!href && /^https?:/.test(href);
  const cls = "max-sm:min-h-11";
  // Calm pass: the price is the button's own small muted text; free buttons show none.
  const tag = isPaid(price) ? <span className="ms-1.5 text-[12px] font-normal whitespace-nowrap tabular-nums opacity-70">{price}</span> : null;
  // Disabled with a reason, or busy: stays focusable (aria-disabled) and says why (same as the frame's Primary).
  const reason = disabled && title ? title : undefined;
  if (variant === "ghost" && !href) {
    if (!reason && !busy) return <Quiet onClick={onClick} disabled={disabled} title={title}>{tx(label)}{tag}</Quiet>;
    const blocked = disabled || busy;
    return (
      <>
        <button type="button" onClick={() => { if (!blocked) onClick?.(); }} aria-disabled={disabled || undefined} aria-busy={busy || undefined} aria-describedby={reason ? reasonId : undefined}
          {...(reason ? { "data-hint": reason, "data-hint-described": "" } : {})}
          className={cx("inline-flex min-h-11 cursor-pointer items-center justify-center rounded-lg px-2.5 text-body-medium whitespace-nowrap text-text-secondary transition-colors hover:bg-background-tertiary-default hover:text-text-primary aria-disabled:cursor-not-allowed aria-disabled:opacity-40 aria-disabled:hover:bg-transparent lg:min-h-8", busy && !disabled && "cursor-progress")}>
          {busy && <span aria-hidden className="me-1.5 inline-block size-3.5 shrink-0 rounded-full border-2 border-current border-t-transparent opacity-70 motion-safe:animate-spin motion-reduce:animate-none" />}{tx(label)}{tag}
        </button>
        {reason && <span id={reasonId} className="sr-only">{tx(reason)}</span>}
      </>
    );
  }
  return href
    ? <ButtonLink size="small" variant={variant === "ghost" ? "secondary" : variant} href={href} target={ext ? "_blank" : undefined} rel={ext ? "noreferrer" : undefined} title={title} className={cls} trailingIcon={ext ? RiArrowRightUpLine : undefined}>{tx(label)}{tag}</ButtonLink>
    : <Button size="small" variant={variant} onClick={onClick} disabled={disabled} disabledReason={reason ? tx(reason) : undefined} busy={busy} title={reason ? undefined : title} className={cls}>{tx(label)}{tag}</Button>;
}

/** A tool's own logo from public/logos (falls back to its first letter). */
const LOGO: Record<string, string> = {
  LinkedIn: "linkedin.svg", Mailchimp: "mailchimp.svg", Kit: "kit.png", beehiiv: "beehiiv.svg", Gmail: "gmail.svg", Outlook: "outlook.svg",
  "Google Ads": "google_ads.svg", Meta: "meta.svg", Claude: "claude.svg", ChatGPT: "chatgpt.svg", X: "twitter.svg", Substack: "substack.svg",
  Brevo: "brevo.svg", Instagram: "instagram.svg", Google: "google.svg", Slack: "slack.svg", "Google Drive": "google_drive.svg", MailerLite: "mailerlite.png", HubSpot: "hubspot.svg",
};
export function ToolMark({ name, size = 24 }: { name: string; size?: number }) {
  const f = LOGO[name];
  const [bad, setBad] = useState("");
  if (!f || bad === f) return <span aria-hidden className="flex shrink-0 items-center justify-center rounded-md bg-background-tertiary-default text-caption-1-medium text-text-secondary" style={{ width: size, height: size }}>{name.slice(0, 1)}</span>;
  // eslint-disable-next-line @next/next/no-img-element
  return <img src={`/logos/${f}`} onError={() => setBad(f)} alt="" aria-hidden width={size} height={size} className="shrink-0 rounded-md object-contain" style={{ width: size, height: size }} />;
}

/** Action: open an artifact, post the next messages, or just turn the card done. */
export type Act = { label: string; price?: string; open?: string; expand?: boolean; then?: MMsg[]; result?: string; flow?: string; disabled?: string };

function useAct() {
  const { openArtifact } = useFrame();
  return (a: Act | undefined, done: (r?: string) => void) => {
    if (!a) return;
    if (a.flow) { startFlow(a.flow); return; }
    if (a.open) { openArtifact(a.open, a.expand ? { expand: true } : undefined); if (!a.then && !a.result) return; }
    if (a.then) postMsgs(a.then);
    done(a.result);
  };
}

/**
 * The decision card: title, meta, a line, optional preview/rows, one primary (price beside it), up to two quiet ones,
 * "Ask a teammate" → waiting on Marcus. States: open · done (+Undo) · declined · readonly · waiting (on someone).
 */
export function Ask({ title, meta, line, children, rows: given, warn, primary, secondary, third, teammate, state: initial, result, from, waitingOn, steps }: {
  /** One card per message: a flow's step line on top (name · step N of M + slim bar), like Search's flow cards. */
  steps?: { flow: string; names: string[]; at: number };
  title: ReactNode; meta?: ReactNode; line?: ReactNode; children?: ReactNode;
  /** Label/value rows, or a hook that reads them from a view (called on every render, so it may use hooks). */
  rows?: [string, ReactNode][] | (() => [string, ReactNode][]); warn?: ReactNode;
  primary?: Act; secondary?: Act; third?: Act; teammate?: boolean | string; state?: "open" | "done" | "declined" | "readonly" | "waiting"; result?: string; from?: AgentKey; waitingOn?: string;
}) {
  const rows = typeof given === "function" ? given() : given;
  const [st, setSt] = useState(initial ?? "open");
  const [res, setRes] = useState(result);
  const act = useAct();
  const who = typeof teammate === "string" ? teammate : "Marcus";
  // Calm pass: prices live only inside paying buttons, so a price-like meta ("$0.009", "Free · your AI writes") is dropped.
  const quietMeta = typeof meta === "string" && /(^|\s)(\$\d|free\b)|^~/i.test(meta) ? undefined : meta;
  return (
    <Card title={title} meta={quietMeta} from={from}>
      <div className="flex flex-col gap-2">
        {steps && (
          <div className="order-first -mt-1 flex flex-col gap-1.5 pb-1">
            <p className="text-body-2-regular text-text-tertiary">{t("{value1} · step {value2} of {value3} · {value4}", { value1: tx(steps.flow), value2: Math.min(steps.at + 1, steps.names.length), value3: steps.names.length, value4: steps.names[steps.at] ? tx(steps.names[steps.at]!) : t("Done") })}</p>
            <span className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-text-tertiary" style={{ width: `${((steps.at + 1) / steps.names.length) * 100}%` }} /></span>
          </div>
        )}
        {line && <Line>{typeof line === "string" ? tx(line) : line}</Line>}
        {rows && <dl className="flex flex-col gap-1 rounded-xl bg-background-secondary-default px-3 py-2">{rows.map(([k, v]) => <div key={k} className="flex gap-3 text-body-2-regular"><dt className="w-28 shrink-0 text-text-tertiary">{k}</dt><dd className="min-w-0 flex-1 text-text-primary">{v}</dd></div>)}</dl>}
        {children}
        {warn && <Warn>{warn}</Warn>}
        {st === "done" ? <Done onUndo={() => setSt("open")}>{res ?? t("Done")}</Done>
          : st === "declined" ? <Done onUndo={() => setSt("open")}>{t("Not now · it waits in Work")}</Done>
          : st === "readonly" ? <p className="text-body-2-regular text-text-tertiary">{res ?? t("Sarah decides this")}</p>
          : st === "waiting" ? (
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <p className="flex-1 text-body-2-regular text-text-tertiary">{waitingOn ?? t("Waiting for {who} since 10:12 AM · reminded tomorrow 9:00", { who })}</p>
              <Primary label={t("Remind {who}", { who })} variant="secondary" onClick={() => { setRes(t("Reminded {who}", { who })); setSt("done"); }} />
              <Primary label={t("Take it back")} variant="ghost" onClick={() => setSt("open")} />
            </div>
          ) : (
            <CardActions
              primary={primary && { label: tx(primary.label), price: primary.price, disabled: !!primary.disabled, title: primary.disabled, onClick: () => act(primary, (r) => { setRes(r ?? primary.result); setSt("done"); }) }}
              secondary={[
                ...(secondary ? [{ label: tx(secondary.label), price: secondary.price, disabled: !!secondary.disabled, title: secondary.disabled, onClick: () => act(secondary.open || secondary.then || secondary.flow ? secondary : { ...secondary, result: undefined }, (r) => { if (r) { setRes(r); setSt("done"); } else setSt("declined"); }) }] : []),
                ...(third ? [{ label: tx(third.label), price: third.price, tone: "quiet" as const, onClick: () => act(third.open || third.then || third.flow ? third : { ...third }, (r) => { if (r) { setRes(r); setSt("done"); } else setSt("declined"); }) }] : []),
                ...(teammate ? [{ label: typeof teammate === "string" ? t("Ask {teammate} to approve", { teammate }) : t("Ask a teammate"), tone: "quiet" as const, onClick: () => setSt("waiting") }] : []),
              ]}
            />
          )}
      </div>
    </Card>
  );
}

/** Connect your AI (writing waits): Claude first, ChatGPT, a pasted key, Later → it waits in Work. */
export function AiConnect({ title, line = t("Your Claude or ChatGPT writes in your voice, on your plan. We never write for you."), later }: { title: string; line?: string; later: string }) {
  const [st, setSt] = useState<"open" | "later" | "setting" | "done">("open");
  if (st === "done") return <Card title={t("Claude connected")}><Done>{t("Connected as sarah@fernway.io · writing started")}</Done></Card>;
  if (st === "setting") return (
    <Card title={t("Setting up your private computer…")} meta={t("about 15 seconds")}>
      <ul className="flex flex-col gap-1.5">{[t("Start a private computer"), t("Install Claude"), t("Open the sign-in page"), t("Wait for your code")].map((s, i) => (
        <li key={s} className="flex items-center gap-2 text-body-regular text-text-secondary">{i < 2 ? <RiCheckLine className="size-4 text-text-secondary" aria-hidden /> : i === 2 ? <RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none text-foreground-icon-tertiary" aria-hidden /> : <span className="size-4 rounded-full border border-border-button-default" />}{s}</li>
      ))}</ul>
      <div className="pt-2"><Primary label={t("I signed in")} onClick={() => setSt("done")} /></div>
    </Card>
  );
  return (
    <Card title={<span className="flex items-center gap-2"><ToolMark name="Claude" />{title}</span>}>
      <div className="flex flex-col gap-2">
        <Line>{tx(line)}</Line>
        {st === "later" ? <p className="text-body-2-regular text-text-tertiary">{t("Later. Work shows “{later}”.", { later })}</p> : (
          <CardActions primary={{ label: t("Connect Claude"), onClick: () => setSt("setting") }} secondary={[{ label: t("Connect ChatGPT"), onClick: () => setSt("done") }, { label: t("Paste an API key"), tone: "quiet", onClick: () => setSt("done") }, { label: t("Later"), tone: "quiet", onClick: () => setSt("later") }]} />
        )}
      </div>
    </Card>
  );
}

/** Connect a tool when the job needs it (LinkedIn, Mailchimp, Gmail, Google Ads, Meta…). */
export function ConnectTool({ tool, title, line, alt, alt2, later = t("It waits in Work. Connect any time."), who = "sarah@fernway.io", next = t("the waiting step started"), error, verb }: { tool: string; title?: string; line: string; alt?: string; alt2?: string; later?: string; who?: string; next?: string; error?: string; verb?: "Connect" | "Reconnect" }) {
  const [st, setSt] = useState<"open" | "later" | "done">("open");
  if (st === "done") return <Card title={t("{tool} connected", { tool })}><Done>{t("Connected as {who} · {next}", { who, next })}</Done></Card>;
  return (
    <Card title={<span className="flex items-center gap-2"><ToolMark name={tool} />{title ?? t("Connect {tool}", { tool })}</span>}>
      <div className="flex flex-col gap-2">
        <Line>{tx(line)}</Line>
        {error && <Warn>{tx(error)}</Warn>}
        {st === "later" ? <p className="text-body-2-regular text-text-tertiary">{tx(later)}</p> : (
          <CardActions primary={{ label: `${verb ? tx(verb) : (/^Reconnect|signed (you|us) out/i.test(title ?? "") ? t("Reconnect") : t("Connect"))} ${tool}`, onClick: () => setSt("done") }}
            secondary={[...(alt ? [{ label: tx(alt), onClick: () => setSt("done") }] : []), ...(alt2 ? [{ label: tx(alt2), tone: "quiet" as const, onClick: () => setSt("done") }] : []), { label: t("Later"), tone: "quiet", onClick: () => setSt("later") }]} />
        )}
      </div>
    </Card>
  );
}

/** A paid step: what it makes, its price, who pays; the wallet is checked before anything is queued. */
export function Spend({ title, price, line, payFrom = t("Pay from wallet ($18.40 left)"), primary, alt, done, running }: { title: string; price: string; line?: ReactNode; payFrom?: string; primary: string; alt?: Act; done?: string; running?: string }) {
  const [st, setSt] = useState<"open" | "running" | "done">(done ? "done" : running ? "running" : "open");
  return (
    <Card title={title}>
      <div className="flex flex-col gap-2">
        {line && <Line>{typeof line === "string" ? tx(line) : line}</Line>}
        {st === "done" ? <Done onUndo={() => setSt("open")}>{done ?? t("Started")}</Done>
          : st === "running" ? <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />{running ?? t("Running…")}</p>
          : (
            <>
              <p className="text-body-2-regular text-text-tertiary">{tx(payFrom)}</p>
              <CardActions primary={{ label: tx(primary), price, onClick: () => setSt(running ? "running" : "done") }} secondary={[...(alt ? [{ label: tx(alt.label), price: alt.price, onClick: () => setSt("done") }] : []), { label: t("Not now"), tone: "quiet", onClick: () => setSt("done") }]} />
            </>
          )}
      </div>
    </Card>
  );
}

/** Pick one: a few options as rows (or picture tiles); picking moves the flow on. */
export function PickOne({ title, meta, line, options, then, tiles }: { title: string; meta?: string; line?: string; options: { label: string; sub?: string; price?: string; pic?: ReactNode }[]; then?: (label: string) => MMsg[]; tiles?: boolean }) {
  const [picked, setPicked] = useState<string | null>(null);
  return (
    <Card title={title} meta={meta}>
      <div className="flex flex-col gap-2">
        {line && <Line>{typeof line === "string" ? tx(line) : line}</Line>}
        {picked ? <Done onUndo={() => setPicked(null)}>{t("Picked: {picked}", { picked })}</Done> : (
          <div className={cx(tiles ? "grid grid-cols-2 gap-2 sm:grid-cols-4" : "flex flex-col gap-1.5")}>
            {options.map((o) => (
              <button key={o.label} type="button" onClick={() => { setPicked(o.label); if (then) postMsgs(then(o.label)); }}
                className={cx("flex min-h-12 cursor-pointer gap-3 rounded-xl px-3 py-2 text-start ring-1 ring-inset ring-border-button-default transition-colors hover:bg-background-secondary-default", tiles ? "flex-col items-stretch p-2" : "items-center")}>
                {o.pic}
                <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(o.label)}</span>{o.sub && <span className="text-body-2-regular text-text-tertiary">{tx(o.sub)}</span>}</span>
                {isPaid(o.price) && <span className="shrink-0 text-[12px] text-text-tertiary tabular-nums">{o.price}</span>}
              </button>
            ))}
          </div>
        )}
      </div>
    </Card>
  );
}

/** Waiting on you (this agent's Work › needs): top 3, "+N in Work", answer in place. */
export function NeedsCard({ spec }: { spec: Pick<MediaSpec, "work" | "key">; title?: string }) {
  const { openArtifact } = useFrame();
  const all = useMediaHome(spec).work.filter((w) => w.group === "needs");
  const [gone, setGone] = useState<Set<string>>(new Set());
  if (!all.length) return null;
  // The kit's calm Needs you list: at most 3 plain rows (title + one button), then "N more in Work".
  return (
    <NeedsList
      rows={all.map((w) => ({ id: w.id, title: tx(w.title), done: gone.has(w.id), button: w.primary && { label: tx(w.primary.label), price: w.primary.price, onClick: () => (w.primary!.open ? openArtifact(w.primary!.open) : setGone(new Set([...gone, w.id]))) } }))}
      onMore={() => openArtifact("work")}
    />
  );
}

/** "Did you mean:" (pattern 8): the 3 closest typed asks as quiet rows; tapping one runs it. */
export function DidYouMean({ items }: { items: Intent[] }) {
  return (
    <div className="flex flex-col items-start gap-1 ps-1">
      {items.map((i) => (
        <button key={i.id} type="button" onClick={i.go} className="-ms-2 flex min-h-10 cursor-pointer items-baseline gap-2 rounded-lg px-2 text-start text-body-regular text-text-primary hover:bg-background-secondary-hover">
          {tx(i.label)}{i.sub && <span className="text-body-2-regular text-text-tertiary">{tx(i.sub)}</span>}
        </button>
      ))}
    </div>
  );
}

export function WorkRowLine({ w, agent }: { w: MWork; agent: AgentKey }) {
  return <span className="flex items-center gap-2"><AgentTag agent={agent} name={false} />{tx(w.title)}</span>;
}

/** "These are closest": up to 3 of this agent's flows with their prices. */
export function Closest({ spec, ids, title = t("These are closest") }: { spec: MediaSpec; ids: string[]; title?: string }) {
  return (
    <Card title={title}>
      <div className="flex flex-col gap-2">
        {ids.map((id) => { const f = spec.flows.find((x) => x.id === id); if (!f) return null; return (
          <div key={id} className="flex flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{tx(f.name)}</span><span className="text-body-2-regular text-text-tertiary">{tx(f.line)}</span></span>
            <Primary label={t("Start")} price={f.price} variant="secondary" onClick={() => startFlow(id)} />
          </div>
        ); })}
      </div>
    </Card>
  );
}

/** A flow card: name, numbered steps (done ticked, current marked, prices beside paid steps), the step line. */
export function FlowCard({ name, steps, at, line, meta, fail, open, openLabel = t("Open") }: { name: string; steps: { name: string; price?: string }[]; at: number; line: string; meta?: string; fail?: boolean; open?: string; openLabel?: string }) {
  const { openArtifact } = useFrame();
  const running = /…$/.test(line);
  return (
    <Card title={name} meta={meta ?? (at < steps.length ? t("Step {step} of {total}", { step: at + 1, total: steps.length }) : t("Done"))} footer={open ? <Primary label={openLabel} variant="secondary" onClick={() => openArtifact(open)} /> : undefined}>
      <div className="flex flex-col gap-2">
        <ol className="flex flex-col gap-1.5">
          {steps.map((s, i) => {
            const done = i < at, cur = i === at;
            return (
              <li key={s.name} className="flex items-center gap-2">
                <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full text-caption-1-medium tabular-nums", done ? "bg-background-tertiary-default text-text-secondary" : cur && fail ? "bg-background-tertiary-default text-text-primary" : cur ? "bg-text-primary text-background-primary-default" : "bg-background-tertiary-default text-text-tertiary")}>
                  {done ? <RiCheckLine className="size-3.5" aria-hidden /> : cur && fail ? "!" : cur && running ? <RiLoader4Line className="size-3.5 animate-spin motion-reduce:animate-none" aria-hidden /> : i + 1}
                </span>
                <span className={cx("min-w-0 flex-1 text-body-regular", cur ? "text-text-primary" : "text-text-secondary")}>{tx(s.name)}</span>
                
              </li>
            );
          })}
        </ol>
        <p className="text-body-2-regular text-text-tertiary">{tx(line)}</p>
      </div>
    </Card>
  );
}

/** A stop card (one per stopped job): what stopped, why, the fix with its price, Try again carries the same price. */
export function StopCard({ job, reason, fix, fixPrice, alt, altPrice, open, need, have }: { job: string; reason: ReactNode; fix: string; fixPrice?: string; alt?: string; altPrice?: string; open?: string; need?: string; have?: string }) {
  const [st, setSt] = useState<"open" | "trying" | "gone" | "money">("open");
  const { openArtifact } = useFrame();
  if (st === "money") return <CardView c={{ k: "money", need: need ?? altPrice ?? fixPrice, have: have ?? "$0.00", why: t("Stopped: {job}", { job }) }} />;
  return (
    <Card tone="stop" label={t("Stopped")} title={<>{t("Stopped: {job}", { job })}</>}>
      <div className="flex flex-col gap-2">
        <Line>{typeof reason === "string" ? tx(reason) : reason}</Line>
        {st === "open" ? (
          <CardActions primary={{ label: tx(fix), price: fixPrice, onClick: () => (/^Add money/.test(fix) ? setSt("money") : open ? openArtifact(open) : setSt("trying")) }} secondary={[...(alt ? [{ label: tx(alt), price: altPrice, onClick: () => setSt("trying") }] : []), { label: t("Dismiss"), tone: "quiet", onClick: () => setSt("gone") }]} />
        ) : st === "trying" ? <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Running again. I'll post here when it's done.")}</p>
          : <p className="text-body-2-regular text-text-tertiary">{t("Dismissed. It stays in Activity.")}</p>}
      </div>
    </Card>
  );
}

/** Locked flow (module off for the workspace): Request access → requested. */
export function LockedCard({ name, line }: { name: string; line?: string }) {
  const [asked, setAsked] = useState(false);
  return (
    <Card title={<span className="flex items-center gap-2"><RiLockLine className="size-4 text-foreground-icon-tertiary" aria-hidden />{name} {t("isn't on for Fernway")}</span>}>
      <div className="flex flex-col gap-2">{line && <Line>{typeof line === "string" ? tx(line) : line}</Line>}{asked ? <Done>{t("Requested · we'll email you")}</Done> : <div><Primary label={t("Request access")} onClick={() => setAsked(true)} /></div>}</div>
    </Card>
  );
}

/** A plain progress line with a slim bar ("Making 6 pictures · 2 of 6 · about 30 s each"). */
export function Progress({ line, value, max }: { line: string; value: number; max: number }) {
  const pct = Math.round((value / max) * 100);
  return (
    <div className="flex flex-col gap-1.5">
      <p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />{tx(line)}</p>
      <span className="block h-1.5 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${pct}%` }} /></span>
    </div>
  );
}
