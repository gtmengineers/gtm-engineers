"use client";
import { t, tx } from "@/lib/i18n";

// Small pieces the table and its side panels share: the panel shell, grey label-value groups, a paying button with
// its price inside (never "Free"), a switch row, a quiet text button. BoardUI tokens only (14/20 text).
import { RiCloseLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { cx } from "@/components/agent-ui/utils/cx";

export function Pay({ label, price, hint, onClick, variant = "primary", disabled }: { label: string; price?: string; hint?: string; onClick?: () => void; variant?: "primary" | "secondary" | "danger"; disabled?: boolean }) {
  const paid = !!price && !/^free/i.test(price);
  return (
    <Button size="small" variant={variant} onClick={onClick} disabled={disabled} disabledReason={disabled ? hint : undefined} title={disabled ? undefined : hint} className="shrink-0 max-lg:min-h-11">
      {label}{paid && <span className="ms-1.5 text-[12px] font-normal tabular-nums opacity-70">{price}</span>}
    </Button>
  );
}

export function Quiet({ children, onClick, className, title, autoFocus }: { children: ReactNode; onClick?: () => void; className?: string; title?: string; autoFocus?: boolean }) {
  return <button type="button" onClick={onClick} title={title} autoFocus={autoFocus} className={cx("inline-flex min-h-11 shrink-0 cursor-pointer items-center gap-1.5 rounded-lg px-2 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary lg:min-h-8", className)}>{children}</button>;
}

export function Side({ title, sub, onClose, children, footer }: { title: ReactNode; sub?: ReactNode; onClose: () => void; children: ReactNode; footer?: ReactNode }) {
  return (
    <aside aria-label={typeof title === "string" ? title : t("Details")} className="flex h-full min-h-0 w-full flex-col bg-background-primary-default lg:w-[380px] lg:shrink-0 lg:border-s lg:border-border-table">
      <div className="flex shrink-0 items-start gap-2 px-4 pt-3 pb-2">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5"><p className="text-body-medium text-text-primary">{title}</p>{sub && <p className="text-body-2-regular text-text-tertiary">{sub}</p>}</div>
        <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiCloseLine className="size-5" aria-hidden /></button>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 pb-4">{children}</div>
      {footer && <div className="flex shrink-0 flex-wrap items-center gap-2 border-t border-border-table px-4 py-3">{footer}</div>}
    </aside>
  );
}

export function Grp({ title, action, children }: { title?: ReactNode; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex min-w-0 flex-col gap-1.5">
      {(title || action) && <div className="flex min-h-6 items-center justify-between gap-2 px-1">{title && <p className="text-body-2-medium text-text-secondary">{title}</p>}{action}</div>}
      <div className="flex min-w-0 flex-col rounded-2xl bg-background-secondary-default ps-3">{children}</div>
    </section>
  );
}

export function Rw({ label, sub, value, onClick, children }: { label: ReactNode; sub?: ReactNode; value?: ReactNode; onClick?: () => void; children?: ReactNode }) {
  const inner = (
    <>
      <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{label}</span>{sub && <span className="text-body-2-regular text-text-tertiary">{sub}</span>}</span>
      {value !== undefined && <span className="shrink-0 text-end text-body-regular text-text-secondary tabular-nums">{value}</span>}
      {children}
    </>
  );
  const cls = "flex min-h-11 w-full min-w-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-separator-border py-2 pe-3 text-start last:border-b-0";
  return onClick ? <button type="button" onClick={onClick} className={cx(cls, "cursor-pointer hover:bg-background-secondary-hover/50")}>{inner}</button> : <div className={cls}>{inner}</div>;
}

export function Toggle({ label, on, onChange }: { label: string; on: boolean; onChange?: (v: boolean) => void }) {
  return <Switch aria-label={label} isSelected={on} onChange={onChange} />;
}

export function Field({ label, value, onChange, placeholder }: { label: string; value?: string; onChange?: (v: string) => void; placeholder?: string }) {
  return (
    <label className="flex flex-col gap-1">
      <span className="px-1 text-body-2-medium text-text-secondary">{label}</span>
      <input value={value} onChange={(e) => onChange?.(e.target.value)} placeholder={placeholder} className="h-10 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
    </label>
  );
}

export function Select({ label, value, options, onChange }: { label: string; value: string; options: string[]; onChange: (v: string) => void }) {
  return (
    <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} className="h-10 min-w-0 rounded-xl bg-background-secondary-default px-2 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11">
      {options.map((o) => <option key={o} value={o}>{tx(o)}</option>)}
    </select>
  );
}
