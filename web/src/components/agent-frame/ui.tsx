"use client";
import { t, tx } from "@/lib/i18n";
// Small shared pieces for the shared frame (Chief of staff, its panels, the placeholder agents). Same recipes as the
// chat-first Search (the bar, references/search-chat-first/SPEC.md §4): soft grey grouped sections, label/value rows,
// one blue primary per card, prices beside the buttons, tabular numbers.
import { useShortOf } from "@/lib/wallet-guard";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { useEffect, useId, useState, type ComponentType, type ReactNode } from "react";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { RiArrowDownSLine, RiCheckLine, RiErrorWarningLine } from "@remixicon/react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { AgentAvatar, type BlobState } from "@/components/agent-ui/kit";
import { logoFile, priceLine, ToolLogoMark } from "@/components/agent-ui/kit";
import { Skeleton as BuiSkeleton, SkeletonText } from "@/components/agent-ui/base/skeleton/skeleton";
import { cx } from "@/components/agent-ui/utils/cx";
import { tabIndexFor, tabKeys } from "@/components/agent-ui/kit/a11y";
import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { agentOf, type AgentKey } from "./registry";

/** The frame's button, in the shared card-actions pattern (kit/actions.tsx): its price is small grey text right beside
 *  it (never centred above it). On phones a primary grows to fill its row; secondary and quiet ones stay compact
 *  inline. "danger" is BoardUI's red button for delete / remove / disconnect confirms.
 *  `busy`: a small spinner before the label (the label stays), clicks ignored. `disabled` + `title`: the title is the
 *  reason; the button stays focusable (aria-disabled), ignores clicks, and says why on hover and to screen readers. */
export function Primary({ label, price, onClick, href, disabled, title, variant = "primary", compact = false, busy = false }: { label: string; price?: string; onClick?: () => void; href?: string; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost" | "danger"; /** A row in a list (Work, Needs you): stays compact on phones too. */ compact?: boolean; /** Working on it: spinner + the same label. */ busy?: boolean }) {
  // A paid button the wallet can't cover says so instead of failing (lib/wallet-guard).
  const short = useShortOf(price, !!liveCompany()); if (short) { disabled = true; title = short; }
  const reasonId = useId();
  const grow = !compact && (variant === "primary" || variant === "danger");
  // The price lives inside its paying button as small muted text; free buttons show none (calm pass).
  const tag = price && !/^free$/i.test(price.trim()) ? <span {...priceLine(price)} className="ms-1.5 text-[13px] font-normal whitespace-nowrap tabular-nums opacity-70">{price}</span> : null;
  const reason = disabled && title ? title : undefined;
  if (variant === "ghost" && !href) {
    const soft = !!reason || busy; const blocked = disabled || busy;
    return (
      <>
        <button type="button" onClick={() => { if (!blocked) onClick?.(); }} disabled={soft ? undefined : disabled} title={reason ? undefined : title ? tx(title) : undefined}
          aria-disabled={soft && disabled ? true : undefined} aria-busy={busy || undefined} aria-describedby={reason ? reasonId : undefined}
          {...(reason ? { "data-hint": tx(reason), "data-hint-described": "" } : {})}
          className={cx("inline-flex min-h-11 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary disabled:cursor-default disabled:opacity-50 aria-disabled:cursor-default aria-disabled:opacity-50 aria-disabled:hover:bg-transparent lg:min-h-8", busy && !disabled && "cursor-progress")}>
          {busy && <BusyDot />}{tx(label)}
        </button>
        {reason && <span id={reasonId} className="sr-only">{tx(reason)}</span>}
      </>
    );
  }
  const cls = cx("max-sm:h-11", grow && "max-sm:flex-1");
  return (
    // Never narrower than its label (a longer language would cut the label off): what's beside it wraps instead.
    <span className={cx("flex min-w-max items-center gap-2", grow && "max-sm:w-full max-sm:min-w-0")}>
      {href ? <ButtonLink size="small" variant={variant === "ghost" ? "secondary" : variant === "danger" ? "primary" : variant} href={href} title={title ? tx(title) : undefined} className={cls} {...(/^https?:/.test(href) ? { target: "_blank", rel: "noreferrer" } : {})}>{tx(label)}{tag}</ButtonLink>
        : <Button size="small" variant={variant} onClick={onClick} disabled={disabled} disabledReason={reason ? tx(reason) : undefined} busy={busy} title={reason ? undefined : title ? tx(title) : undefined} className={cls}>{tx(label)}{tag}</Button>}
    </span>
  );
}
/** The small working spinner inside a button (still under reduced motion: it just doesn't turn). */
function BusyDot() {
  return <span aria-hidden className="me-1.5 inline-block size-3.5 shrink-0 rounded-full border-2 border-current border-t-transparent opacity-70 motion-safe:animate-spin" />;
}
export { PanelHeader as PanelTitle } from "@/components/agent-ui/kit";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/** xs blob + the agent's name: on Work rows, decision cards' "from" line, Board cards. */
export function AgentTag({ agent, state = "idle", name = true, className }: { agent: AgentKey; state?: BlobState; name?: boolean; className?: string }) {
  const a = agentOf(agent);
  if (!a) return null;
  return (
    <span className={cx("inline-flex min-w-0 items-center gap-1.5 text-body-2-regular text-text-tertiary", className)}>
      <AgentAvatar tint={a.tint} size="xs" state={state} />
      {name && <span className="truncate">{tx(a.short ?? a.name)}</span>}
    </span>
  );
}

/** A soft grey group of rows (BoardUI's agent profile recipe). */
export function Group({ title, action, children, className }: { title?: ReactNode; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={cx("flex min-w-0 flex-col gap-1.5", className)}>
      {(title || action) && (
        <div className="flex min-h-7 items-center justify-between gap-2 px-1">
          {title && <p className="text-body-medium text-text-secondary">{title}</p>}
          {action}
        </div>
      )}
      <div className="flex min-w-0 flex-col rounded-2xl bg-background-secondary-default ps-3">{children}</div>
    </section>
  );
}

/** One label/value row inside a Group; rows divide themselves. */
export function Row({ label, sub, value, icon: I, children, className, onClick }: { label: ReactNode; sub?: ReactNode; value?: ReactNode; icon?: Icon; children?: ReactNode; className?: string; onClick?: () => void }) {
  // A row that names a tool ("HubSpot", "Smartlead · warm-up") shows its logo.
  const tool = typeof label === "string" ? toolIn(label) : undefined;
  const inner = (
    <>
      {I ? <I className="size-5 shrink-0 text-foreground-icon-secondary" aria-hidden /> : tool && <ToolLogoMark name={tool} size={24} />}
      <span className="flex min-w-[9rem] flex-1 flex-col">
        <span className="text-body-regular text-text-primary">{label}</span>
        {sub && <span className="text-body-2-regular text-text-tertiary">{sub}</span>}
      </span>
      {value !== undefined && <span className="shrink-0 text-end text-body-medium text-text-primary tabular-nums">{value}</span>}
      {children}
    </>
  );
  const cls = cx("flex min-h-[52px] w-full min-w-0 flex-wrap items-center gap-x-3 gap-y-2 border-b border-separator-border py-2.5 pe-3 text-start last:border-b-0", className);
  return onClick ? <button type="button" onClick={onClick} className={cx(cls, "cursor-pointer hover:bg-background-secondary-hover/50")}>{inner}</button> : <div className={cls}>{inner}</div>;
}

/** A light card in the thread: title (verb + object), meta on the right (price/count), body, one row of buttons. */
export function Card({ title, meta, children, footer, tone: _tone, className, label }: {
  title: ReactNode; meta?: ReactNode; from?: AgentKey; children?: ReactNode; footer?: ReactNode; tone?: "stop" | "done" | "warn"; className?: string; label?: string;
}) {
  return (
    <div role="group" aria-label={label ?? (typeof title === "string" ? title : undefined)}
      className={cx("flex w-full min-w-0 flex-col gap-2 rounded-2xl bg-background-primary-default px-4 py-3.5", className)}>
      <div className="flex min-h-6 items-start gap-2">
        <span className="min-w-0 flex-1 text-body-medium text-text-primary">{title}</span>
        {meta && <span className="shrink-0 pt-px text-body-2-regular text-text-tertiary tabular-nums">{meta}</span>}
      </div>
      {children && <div className="min-w-0">{children}</div>}
      {footer && <div className="flex flex-wrap items-center gap-2 pt-1">{footer}</div>}
    </div>
  );
}

/** Waiting for data: a short wait shows nothing, a longer one (past 300 ms) the content's shape. Never "Loading…"
 *  text. */
export function Waiting({ lines = 3, className }: { lines?: number; className?: string }) {
  const [show, setShow] = useState(false);
  useEffect(() => { const t = setTimeout(() => setShow(true), 300); return () => clearTimeout(t); }, []);
  return <div aria-busy="true" className={cx("px-1", className)}>{show && <SkeletonText lines={lines} lineClassName="h-3.5" />}</div>;
}

export function Line({ children, className }: { children: ReactNode; className?: string }) {
  return <p className={cx("text-body-regular text-text-secondary", className)}>{children}</p>;
}

/** The calm green "done" line, the grey "not now", the amber warning. */
export function Done({ children, onUndo }: { children: ReactNode; onUndo?: () => void }) {
  return (
    <div role="status" className="flex items-center gap-2">
      {/* Calm pass: done is said in grey words with a tick; colour is for actions and characters. */}
      <span className="flex items-start gap-1.5 text-body-2-medium text-text-secondary"><RiCheckLine className="mt-0.5 size-4 shrink-0" aria-hidden />{children}</span>
      {onUndo && <Primary label={t("Undo")} variant="ghost" onClick={onUndo} />}
    </div>
  );
}
/** Copies text and says "Copied" for a moment. */
export function CopyButton({ text, label = t("Copy"), variant = "ghost" }: { text: string; label?: string; variant?: "primary" | "secondary" | "ghost" }) {
  const [copied, setCopied] = useState(false);
  return <Primary label={copied ? t("Copied") : label} variant={variant} onClick={() => { void navigator.clipboard?.writeText(text).then(() => { setCopied(true); setTimeout(() => setCopied(false), 2000 /* ui-timer: "Copied" resets */); }, () => {}); }} />;
}
/** Demo screens only (Fernway): the button is replaced by what happened, with Undo. Never on a real company's screen. */
export function DemoAct({ label, done, variant = "ghost", price }: { label: string; done: ReactNode; variant?: "primary" | "secondary" | "ghost" | "danger"; price?: string }) {
  const [on, setOn] = useState(false);
  return on ? <Done onUndo={() => setOn(false)}>{done}</Done> : <Primary label={tx(label)} price={price} variant={variant} onClick={() => setOn(true)} />;
}
/** Demo screens only: a row of choices; picking one shows what happened, with Undo. */
export function DemoChoice({ options }: { options: { label: string; done: ReactNode; variant?: "primary" | "secondary" | "ghost" | "danger"; price?: string }[] }) {
  const [picked, setPicked] = useState<number | null>(null);
  if (picked !== null) return <Done onUndo={() => setPicked(null)}>{options[picked]!.done}</Done>;
  return <>{options.map((o, i) => <Primary key={o.label} label={o.label} price={o.price} variant={o.variant ?? (i ? "secondary" : "primary")} onClick={() => setPicked(i)} />)}</>;
}
/** Something went wrong or needs fixing: quiet (no red block), but announced and marked with a small warning icon so
 *  it never reads as a grey note. */
export function Warn({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="flex items-start gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">
      <RiErrorWarningLine className="mt-px size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
      <span className="min-w-0">{typeof children === "string" ? tx(children) : children}</span>
    </p>
  );
}
/** A status line that is always in the page and only swaps its words, so screen readers read it:
 *  `<Status className="…">{say}</Status>` instead of `{say && <span role="status">{say}</span>}`. */
export { LiveStatus as Status } from "@/components/agent-ui/kit/a11y";

/** A labelled on/off switch (BoardUI Switch). */
export function Toggle({ label, on, onChange, disabled }: { label: string; on: boolean; onChange?: (v: boolean) => void; disabled?: boolean }) {
  return <Switch aria-label={label ? tx(label) : undefined} isSelected={on} onChange={onChange} isDisabled={disabled} />;
}

/** A thin progress bar with its words ("41 of 60"). */
export function Bar({ value, max, tone = "blue", className }: { value: number; max: number; tone?: "blue" | "amber" | "red" | "good"; className?: string }) {
  const pct = max ? Math.min(100, Math.round((value / max) * 100)) : 0;
  const fill = tone === "amber" ? "bg-text-tertiary" : tone === "good" ? "bg-text-tertiary" : tone === "red" ? "bg-red-500" : "bg-accent-500";
  return <span className={cx("block h-1.5 w-full overflow-hidden rounded-full bg-background-tertiary-default", className)}><span className={cx("block h-full rounded-full", fill)} style={{ width: `${pct}%` }} /></span>;
}

/** Big empty state: lg blob (idle) + one line + one button (flows.md §0.2 Empty). */
export function Empty({ agent = "chief", state = "idle", title, line, action }: { agent?: AgentKey; state?: BlobState; title: ReactNode; line?: ReactNode; action?: ReactNode }) {
  const a = agentOf(agent)!;
  return (
    <div className="flex flex-col items-center gap-3 px-6 py-10 text-center">
      <AgentAvatar tint={a.tint} size="lg" state={state} />
      <p className="text-headline-medium text-text-primary">{title}</p>
      {line && <p className="max-w-sm text-body-regular text-text-secondary">{typeof line === "string" ? tx(line) : line}</p>}
      {action}
    </div>
  );
}

/** The one "couldn't load" look: a failed answer is never shown as an empty list. One line + Try again. */
export function LoadFailed({ what, onRetry, className }: { what?: string; onRetry?: () => void; className?: string }) {
  return (
    <div role="alert" className={cx("flex items-center gap-3 rounded-2xl bg-background-secondary-default px-4 py-3", className)}>
      <p className="min-w-0 flex-1 text-body-regular text-text-secondary">{what ? t("Couldn't load {what}", { what }) : t("Couldn't load this")}</p>
      {onRetry && <Button size="small" variant="secondary" onClick={onRetry}>{t("Try again")}</Button>}
    </div>
  );
}

/** Skeleton rows (first paint): shapes, never a flash of empty text. The one loading look. */
export function Skeleton({ rows = 3, className }: { rows?: number; className?: string }) {
  return (
    <div role="status" className={cx("flex flex-col gap-2", className)} aria-busy aria-label={t("Loading")}>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex h-14 items-center gap-3 rounded-2xl bg-background-secondary-default px-3">
          <BuiSkeleton shape="circle" className="size-8" />
          <span className="flex flex-1 flex-col gap-1.5"><BuiSkeleton className="h-3 w-2/3" /><BuiSkeleton className="h-2.5 w-1/3" /></span>
        </div>
      ))}
    </div>
  );
}

/** A small text tab strip (Company sections, Settings on phones). */
/** Tabs, at most 4 in view (calm pass): with more, the first 3 show and the rest sit under More. */
export function Tabs({ items, value, onChange, label }: { items: [string, string][]; value: string; onChange: (v: string) => void; /** The strip's name for screen readers. */ label?: string }) {
  const shown = items.length > 4 ? items.slice(0, 3) : items;
  const rest = items.length > 4 ? items.slice(3) : [];
  const inRest = rest.find(([k]) => k === value);
  const any = shown.some(([k]) => k === value);
  // Only tabs inside the tablist (arrow keys walk them; More sits beside it, a menu of its own).
  return (
    <div className="flex min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none]">
      <div role="tablist" aria-label={label ? tx(label) : undefined} onKeyDown={tabKeys} className="flex shrink-0 gap-1">
        {shown.map(([k, l], i) => (
          <button key={k} type="button" role="tab" aria-selected={value === k} tabIndex={tabIndexFor(value === k, i === 0, any)} onClick={() => onChange(k)}
            className={cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap transition-colors max-lg:h-11", value === k ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>
            {tx(l)}
          </button>
        ))}
      </div>
      {rest.length > 0 && (
        <Dropdown>
          <DropdownTrigger className={cx("flex h-9 shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 text-body-medium whitespace-nowrap outline-none max-lg:h-11", inRest ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>
            {inRest ? tx(inRest[1]) : t("More")}<RiArrowDownSLine className="size-4" aria-hidden />
          </DropdownTrigger>
          <DropdownPopover aria-label={t("More")} placement="bottom start" className="w-52">
            {rest.map(([rk, rl]) => <DropdownItem key={rk} selected={rk === value} onSelect={() => onChange(rk)}>{tx(rl)}</DropdownItem>)}
          </DropdownPopover>
        </Dropdown>
      )}
    </div>
  );
}

/** A tool's logo tile: the first letter on a soft tile (demo domains never call the logo service). */
export function ToolLogo({ name, size = 32 }: { name: string; size?: number }) {
  // The real logo when we have it (kit/logo.tsx), else initials.
  return <ToolLogoMark name={name} size={size} />;
}

/** A tiny sparkline (hairline, blue). */
export function Spark({ values, className }: { values: number[]; className?: string }) {
  const max = Math.max(...values), min = Math.min(...values);
  const pts = values.map((v, i) => `${(i / (values.length - 1)) * 100},${28 - ((v - min) / Math.max(1, max - min)) * 24}`).join(" ");
  return <svg viewBox="0 0 100 30" preserveAspectRatio="none" className={cx("h-7 w-full text-accent-500", className)} aria-hidden><polyline points={pts} fill="none" stroke="currentColor" strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinecap="round" strokeLinejoin="round" /></svg>;
}

/** The tool a label starts with, when we have its logo ("HubSpot or Salesforce list" → HubSpot). */
function toolIn(label: string): string | undefined {
  const words = label.split(/[\s·,:(]+/).filter(Boolean);
  for (const n of [3, 2, 1]) { const name = words.slice(0, n).join(" "); if (words.length >= n && logoFile(name)) return name; }
  return undefined;
}
