"use client";
import { t, tx, msg } from "@/lib/i18n";

// Small ABM pieces on top of the frame's (Group, Row, Card, Primary): the Ghost document column, stage line, account
// line, filter chips, the "Sample" header, large-view top bar, "best on a bigger screen". The bar: soft grey groups,
// label/value rows, one blue button, tabular numbers, blue the only accent.
import { useState, type ReactNode } from "react";
import { Logo, Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { Bar, Done, Primary as FramePrimary } from "@/components/agent-frame/ui";
import { STAGES, type Stage } from "./model";
import { PanelTitle as SharedPanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { useAcct } from "./use-abm";

export { Bar };

/** Ghost-style document: one calm Inter column, plain headings, no boxes. */
export function Doc({ kicker, title, children, side, wide }: { kicker?: ReactNode; title: string; children: ReactNode; side?: ReactNode; wide?: boolean }) {
  return (
    <div className={cx("flex w-full gap-8", wide && "@4xl:px-6")}>
      <article className="mx-auto flex w-full max-w-[720px] min-w-0 flex-col gap-5 px-2 py-2">
        <header className="flex flex-col gap-2">
          {kicker && <p className="text-body-2-regular text-text-tertiary">{kicker}</p>}
          <h1 className="text-title-2-medium text-text-primary">{title}</h1>
        </header>
        {children}
      </article>
      {side && <aside className="hidden w-[280px] shrink-0 flex-col gap-4 pt-2 @4xl:flex">{side}</aside>}
    </div>
  );
}
export function H2({ children }: { children: ReactNode }) { return <h2 className="pt-2 text-headline-medium text-text-primary">{children}</h2>; }
export function P({ children, className }: { children: ReactNode; className?: string }) { return <p className={cx("text-body-regular text-text-primary", className)}>{children}</p>; }
export function UL({ items }: { items: ReactNode[] }) { return <ul className="flex list-disc flex-col gap-1.5 ps-5 text-body-regular text-text-primary marker:text-text-tertiary">{items.map((textValue, i) => <li key={i}>{textValue}</li>)}</ul>; }
/** A sourced fact inside a document: the source in grey after it. */
export function Src({ children }: { children: ReactNode }) { return <span className="text-body-2-regular text-text-tertiary"> · {children}</span>; }

/** "Sample" said once, in the artifact header (flows 0.4 Demo). */
export function SampleTag() { return <Status size="sm">{t("Sample")}</Status>; }

/** Stage in words + a slim bar ("Interested · stage 3 of 6"), never a row of pills (the bar, rule 12). */
export function StageLine({ stage, flag, className }: { stage: Stage; flag?: string; className?: string }) {
  const i = STAGES.indexOf(stage);
  return (
    <div className={cx("flex min-w-0 flex-col gap-1.5", className)}>
      <span className="text-body-medium text-text-primary">{tx(stage)}{flag && <span className="text-text-tertiary"> · {tx(flag)}</span>}<span className="ms-2 text-body-2-regular text-text-tertiary">{t("stage {value} of {length}", { value: i + 1, length: STAGES.length })}</span></span>
      <Bar value={i + 1} max={STAGES.length} />
    </div>
  );
}

/** A company with its logo tile and one quiet line. */
export function AccountName({ id, name, sub, size = "sm" }: { id?: string; name?: string; sub?: ReactNode; size?: "xs" | "sm" | "md" }) {
  const acct = useAcct();
  const a = id ? acct(id) : undefined;
  const n = name ?? a?.name ?? "";
  return (
    <span className="flex min-w-0 items-center gap-2.5">
      <Logo name={n} size={size} />
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-body-medium text-text-primary">{n}</span>
        {sub !== undefined ? sub && <span className="truncate text-body-2-regular text-text-tertiary">{sub}</span> : a && <span className="truncate text-body-2-regular text-text-tertiary">{a.domain}</span>}
      </span>
    </span>
  );
}

/** Filter chips (one row, scrolls sideways; the active one blue-tinted). */
export function Chips({ items, value, onChange, label }: { items: string[]; value: string; onChange: (v: string) => void; label: string }) {
  // Calm pass: at most 4 tabs, the rest under More; the selected one grey, never blue.
  const many = items.length > 4;
  const shown = many ? [...items.slice(0, 3), ...(items.indexOf(value) >= 3 ? [value] : [])] : items;
  const rest = many ? items.filter((x) => !shown.includes(x)) : [];
  const tab = (it: string) => cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap transition-colors max-lg:h-11", value === it ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");
  return (
    <div role="radiogroup" aria-label={label} className="flex min-w-0 flex-wrap items-center gap-1">
      {shown.map((it) => <button key={it} type="button" role="radio" aria-checked={value === it} onClick={() => onChange(it)} className={tab(it)}>{tx(it)}</button>)}
      {rest.length > 0 && (
        <Dropdown>
          <DropdownTrigger aria-label={t("More {value}", { value: label.toLowerCase() })} className={tab("__more")}>{t("More")}</DropdownTrigger>
          <DropdownPopover aria-label={label} placement="bottom start" className="w-60">
            {rest.map((it) => <DropdownItem key={it} onSelect={() => onChange(it)}>{tx(it)}</DropdownItem>)}
          </DropdownPopover>
        </Dropdown>
      )}
    </div>
  );
}

/** The step line across the top of a Large view ("Library · Format · Ads · Audience · Budget"): text tabs, never pills. */
export function StepLine({ steps, at, onPick }: { steps: string[]; at: number; onPick?: (i: number) => void }) {
  return (
    <nav aria-label={t("Steps")} className="flex min-w-0 items-center gap-1 overflow-x-auto [scrollbar-width:none]">
      {steps.map((s, i) => (
        <span key={s} className="flex shrink-0 items-center gap-1">
          {i > 0 && <span className="text-text-tertiary" aria-hidden>·</span>}
          <button type="button" aria-current={i === at ? "step" : undefined} onClick={() => onPick?.(i)}
            className={cx("flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-body-medium whitespace-nowrap max-lg:h-11", i === at ? "bg-background-secondary-hover text-text-primary" : i < at ? "text-text-secondary hover:bg-background-secondary-hover" : "text-text-tertiary hover:bg-background-secondary-hover")}>
            <span className="tabular-nums">{i + 1}</span>{tx(s)}
          </button>
        </span>
      ))}
    </nav>
  );
}

/** Phones: editing a large view is "Best on a bigger screen"; reading and deciding still work. */
export function BiggerScreen({ what }: { what: string }) {
  return <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary lg:hidden">{t("Best on a bigger screen. You can still {what} here.", { what: what })}</p>;
}

/** A label/value grid row used inside documents' side panels. */
export function KV({ k, v }: { k: ReactNode; v: ReactNode }) {
  return <div className="flex min-h-9 items-center gap-3"><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{k}</span><span className="shrink-0 text-end text-body-medium text-text-primary tabular-nums">{v}</span></div>;
}

/** "+18 this week" in calm green / red, words not arrows. */
export function Move({ n, unit = msg("this week") }: { n: number; unit?: string }) {
  if (!n) return <span className="text-body-2-regular text-text-tertiary">{t("same {unit}", { unit: tx(unit) })}</span>;
  return <span className="text-body-2-regular text-text-tertiary tabular-nums">{n > 0 ? t("up {n} {unit}", { n: Math.abs(n), unit: tx(unit) }) : t("down {n} {unit}", { n: Math.abs(n), unit: tx(unit) })}</span>;
}

/** The frame's button: the price inside the paying button as small muted text, never "Free"; one primary per card grows
 *  on a phone, secondaries and row actions (compact) stay inline (calm pass). */
export const Primary = FramePrimary;

type PrimaryProps = { label: string; price?: string; onClick?: () => void; disabled?: boolean; title?: string; variant?: "primary" | "secondary" | "ghost" | "danger" };
/** Demo (Fernway): pressed, the button gives way to what happened, with Undo. Nothing is sent from the demo. */
export function Act({ done, undo = true, ...p }: PrimaryProps & { done: ReactNode; undo?: boolean }) {
  const [on, setOn] = useState(false);
  if (on) return <Done onUndo={undo ? () => setOn(false) : undefined}>{done}</Done>;
  return <Primary {...p} onClick={() => { p.onClick?.(); setOn(true); }} />;
}
/** Copies text to the clipboard and says Copied for a moment. */
export function CopyButton({ text, label = msg("Copy"), variant = "secondary" }: { text: string; label?: string; variant?: PrimaryProps["variant"] }) {
  const [copied, setCopied] = useState(false);
  return <Primary label={copied ? t("Copied") : tx(label)} variant={variant} onClick={() => { void navigator.clipboard?.writeText(text); setCopied(true); setTimeout(() => setCopied(false), 1500 /* ui-timer: "Copied" resets */); }} />;
}
/** Downloads rows as a CSV file named `name`. */
export function downloadCsv(name: string, rows: (string | number)[][]) {
  const csv = rows.map((r) => r.map((c) => `"${String(c).replace(/"/g, '""')}"`).join(",")).join("\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  a.download = name; a.click(); URL.revokeObjectURL(a.href);
}

/** Calm pass: the panel's own header already shows one centred title, so a panel starts with its quiet line (and an
 *  action when it has one); the title stays for screen readers. */
export function PanelTitle({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  if (!sub && !right) return <h2 className="sr-only">{title}</h2>;
  return <SharedPanelTitle title={<span className="sr-only">{title}</span>} sub={sub} right={right} />;
}
