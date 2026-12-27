"use client";
import { t, tx } from "@/lib/i18n";
// Small Outbound pieces on top of the frame's recipes (agent-frame/ui.tsx): the empty state with Outbound's blob, the
// "For: <ICP> · change" line, the phone note for large views, a Ghost-style document column.
import { useShortOf } from "@/lib/wallet-guard";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { RiArrowDownSLine, RiArrowRightSLine, RiComputerLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { tabIndexFor, tabKeys, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Done, Empty } from "@/components/agent-frame/ui";
import { PanelTitle as SharedPanelTitle } from "@/app/agent/linkedin/_shared/panels";

export function Blank({ title, line, action, state }: { title: ReactNode; line?: ReactNode; action?: ReactNode; state?: "idle" | "off" | "waiting" | "done" }) {
  return <Empty agent="outbound" state={state} title={typeof title === "string" ? tx(title) : title} line={line} action={action} />;
}

/** "For: Legal ops · change": which ICP a list, play or campaign uses; opens Company › ICPs. */
export function ForLine({ icp, extra }: { icp?: string; extra?: ReactNode }) {
  const { openArtifact } = useFrame();
  return (
    <p className="flex flex-wrap items-center gap-x-2 gap-y-1 px-1 text-body-2-regular text-text-tertiary">
      {icp ? <>{"For:"} <button type="button" onClick={() => openArtifact("icps")} className="inline-flex min-h-11 cursor-pointer items-center gap-0.5 text-body-2-medium text-accent-600 hover:underline lg:min-h-0">{icp}<RiArrowRightSLine className="size-3.5" aria-hidden /></button></> : <>{t("Not tied to an ICP")}</>}
      {extra && <span className="before:me-2 before:content-['·']">{extra}</span>}
    </p>
  );
}

/** Large views on a phone: say what works there and offer the link by email. */
export function PhoneNote({ what = t("edit the full table") }: { what?: string }) {
  const [sent, setSent] = useState(false);
  return (
    <p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary lg:hidden">
      <RiComputerLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
      <span className="min-w-0 flex-1">{sent ? t("Sent to sarah@fernway.io.") : t("Open on a computer to {what}.", { what })}</span>
      {!sent && <button type="button" onClick={() => setSent(true)} className="min-h-11 shrink-0 cursor-pointer text-body-2-medium text-accent-600 hover:underline">{t("Email me the link")}</button>}
    </p>
  );
}

/** A calm document column (Ghost): big plain title, one quiet meta line, body 16/28. */
export function Doc({ title, meta, children, wide }: { title: ReactNode; meta?: ReactNode; children: ReactNode; wide?: boolean }) {
  return (
    <article className={cx("mx-auto flex w-full flex-col gap-5 rounded-3xl bg-background-primary-default px-5 py-6 lg:px-10 lg:py-9", wide ? "max-w-[960px]" : "max-w-[720px]")}>
      <header className="flex flex-col gap-1.5">
        <h2 className="text-[26px] leading-[34px] font-semibold tracking-tight text-text-primary">{title}</h2>
        {meta && <p className="text-body-2-regular text-text-tertiary">{meta}</p>}
      </header>
      {children}
    </article>
  );
}
export function DocH({ children }: { children: ReactNode }) { return <h3 className="pt-2 text-headline-medium text-text-primary">{children}</h3>; }
export function DocP({ children, className }: { children: ReactNode; className?: string }) { return <p className={cx("text-[16px] leading-7 text-text-primary", className)}>{children}</p>; }

/** One label/value row inside a document (calm, no box). */
export function DocRow({ k, v }: { k: ReactNode; v: ReactNode }) {
  return <div className="flex flex-col gap-0.5 border-b border-separator-border py-2.5 last:border-b-0 sm:flex-row sm:gap-4"><span className="w-40 shrink-0 text-body-2-regular text-text-tertiary">{k}</span><span className="min-w-0 flex-1 text-body-regular text-text-primary">{v}</span></div>;
}

/** Prices as shown: the usual amount only, no "~" or "About"; a range ("up to $6.12") shows the
 *  top in the hover. Returns [shown, hover]. */
export function priceParts(p?: string): [string | undefined, string | undefined] {
  if (!p) return [undefined, undefined];
  const clean = p.replace(/~\s*/g, "").replace(/\b[Aa]bout\s+/g, "");
  const up = clean.match(/^[Uu]p to (.+)$/);
  if (up) return [up[1], t("Up to {price}; you pay only for what's found", { price: up[1] })];
  return [clean, undefined];
}

/** A paying button's price, inside the button as small muted text (calm pass); never "Free". */
function PriceIn({ price }: { price?: string }) {
  const [shown, hover] = priceParts(price);
  if (!shown || /^free\b/i.test(shown)) return null;
  return <span title={hover ? tx(hover) : undefined} className="ms-1.5 shrink-0 text-[13px] font-normal whitespace-nowrap tabular-nums opacity-70">{shown}</span>;
}

/**
 * Outbound's button, the kit's card-action pattern (kit/actions.tsx): the price lives inside a paying button as small
 * muted text, never "Free"; secondaries compact; quiet ones are text; 44px tall on phones. One blue per card.
 */
export function Primary({ label, price, onClick, disabled, title, variant = "primary" }: { label: string; price?: string; onClick?: () => void; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost" | "danger" }) {
  // A paid button the wallet can't cover says so instead of failing (lib/wallet-guard).
  const short = useShortOf(price, !!liveCompany()); if (short) { disabled = true; title = short; }
  if (variant === "ghost") return (
    <button type="button" onClick={onClick} disabled={disabled} title={typeof title === "string" ? tx(title) : title}
      className="inline-flex min-h-11 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary disabled:cursor-default disabled:opacity-50 lg:min-h-8">{tx(label)}<PriceIn price={price} /></button>
  );
  return <Button size="small" variant={variant} onClick={onClick} disabled={disabled} title={typeof title === "string" ? tx(title) : title} className="shrink-0 max-lg:min-h-11">{tx(label)}<PriceIn price={price} /></Button>;
}

/** Status words in lists are plain grey text (calm pass: blue only for actions, no coloured status). */
export function Status({ children }: { tone?: string; size?: string; children: ReactNode }) {
  return <span className="text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums">{children}</span>;
}

/** A value that happens to be money (spent, wallet): plain grey text, never a price tag beside a button. */
export function Money({ children }: { children: ReactNode; className?: string }) {
  return <span className="text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums">{children}</span>;
}

// The panel's own title is the frame's centred header (calm pass), so a panel opens on its one focus line.
const HEADER_LABELS = new Set(["Lists", "Plays", "Replies", "Meetings", "Results", "Sending health", "Accounts & People", "Saved AI columns", "Find leads", "Import a list", "ICPs", "Offers & proof", "Never contact", "Work · Outbound", "Outbound flows", "Admin · Outbound", "Legal ops Q1", "Mid-size carriers", "Webinar leads Nov", "Legal ops heads · Dec 6", "Brightwell Health", "Anika Rao", "Sending", "Sending plan", "Drafts", "Campaign plan", "Import", "List plan", "List plans", "Segments", "Add column", "Edit column", "Admin", "Outbound", "Work"]);
/** The panel's focus: a title only when it says more than the header, one grey line under it. */
export function PanelTitle({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  const dup = typeof title === "string" && (HEADER_LABELS.has(title) || [...HEADER_LABELS].some((label) => tx(label) === title));
  if (dup && !sub && !right) return <h2 className="sr-only">{title}</h2>;
  return <SharedPanelTitle title={dup ? <span className="sr-only">{title}</span> : title} sub={sub} right={right} />;
}

/** The panel's one focus (BoardUI): a small grey label, one big number, one grey line. */
export function Focus({ label, value, note }: { label: ReactNode; value: ReactNode; note?: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 px-1">
      <p className="text-body-regular text-text-tertiary">{typeof label === "string" ? tx(label) : label}</p>
      <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1"><span className="text-[34px] leading-10 font-medium tracking-tight text-text-primary tabular-nums">{value}</span>{note && <span className="text-body-regular text-text-secondary">{typeof note === "string" ? tx(note) : note}</span>}</p>
    </div>
  );
}

/** Tabs: at most 4 (the rest under More), the selected one grey; they scroll with a fade if a panel is narrow. */
export function Tabs({ items, value, onChange }: { items: [string, string][]; value: string; onChange: (v: string) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  const measure = () => { const el = ref.current; if (el) setMore(el.scrollWidth - el.scrollLeft - el.clientWidth > 4); };
  useEffect(() => { measure(); const el = ref.current; if (!el) return; const ro = new ResizeObserver(measure); ro.observe(el); return () => ro.disconnect(); }, [value]);
  const shown = items.length > 4 ? items.slice(0, 3) : items;
  const rest = items.length > 4 ? items.slice(3) : [];
  const inRest = rest.find(([k]) => k === value);
  const tab = (on: boolean) => cx("flex h-9 shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 text-body-medium whitespace-nowrap transition-colors max-lg:h-11", on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");
  return (
    <div ref={ref} onScroll={measure} className={cx("flex min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none]", more && "pe-8 [mask-image:linear-gradient(to_right,black_calc(100%-40px),transparent)]")}>
      <div role="tablist" aria-label={t("Views")} onKeyDown={tabKeys} className="flex shrink-0 gap-1">
        {shown.map(([k, l], i) => <button key={k} type="button" role="tab" aria-selected={value === k} tabIndex={tabIndexFor(value === k, i === 0, shown.some(([x]) => x === value))} onClick={() => onChange(k)} className={tab(value === k)}>{tx(l)}</button>)}
      </div>
      {rest.length > 0 && (
        <Dropdown>
          <DropdownTrigger aria-label={t("More tabs")} className={tab(!!inRest)}>{inRest ? tx(inRest[1]) : t("More")}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
          <DropdownPopover aria-label={t("More")} placement="bottom start" className="w-52">
            {rest.map(([k, l]) => <DropdownItem key={k} selected={value === k} onSelect={() => onChange(k)}>{tx(l)}</DropdownItem>)}
          </DropdownPopover>
        </Dropdown>
      )}
    </div>
  );
}

/** Quiet text suggestions (calm pass): at most 3, no chips, no pictures. */
export function Suggest({ items, onPick }: { items: string[]; onPick: (t: string) => void }) {
  return (
    <div className="flex flex-col items-start gap-1 ps-1">
      {items.slice(0, 3).map((t) => (
        <button key={t} type="button" onClick={() => onPick(t)} className="-ms-2 min-h-10 cursor-pointer rounded-lg px-2 text-start text-body-regular text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary">{tx(t)}</button>
      ))}
    </div>
  );
}

type PrimaryProps = { label: string; price?: string; onClick?: () => void; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost" | "danger" };
/** Demo (Fernway): pressed, the button gives way to what happened, with Undo. Nothing is sent from the demo. */
export function Act({ done, undo = true, ...p }: PrimaryProps & { done: ReactNode; undo?: boolean }) {
  const [on, setOn] = useState(false);
  if (on) return <Done onUndo={undo ? () => setOn(false) : undefined}>{typeof done === "string" ? tx(done) : done}</Done>;
  return <Primary {...p} onClick={() => { p.onClick?.(); setOn(true); }} />;
}
/** Copies text to the clipboard and says Copied for a moment. */
export function CopyButton({ text, label = t("Copy"), variant = "secondary" }: { text: string; label?: string; variant?: PrimaryProps["variant"] }) {
  const [copied, setCopied] = useState(false);
  return <Primary label={copied ? t("Copied") : label} variant={variant} onClick={() => { void navigator.clipboard?.writeText(text); setCopied(true); setTimeout(() => setCopied(false), 1500 /* ui-timer: "Copied" resets */); }} />;
}
/** Downloads rows as a CSV file named `name`. */
export function downloadCsv(name: string, rows: (string | number)[][]) {
  const csv = rows.map((r) => r.map((c) => `"${String(c).replace(/"/g, '""')}"`).join(",")).join("\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  a.download = name; a.click(); URL.revokeObjectURL(a.href);
}
