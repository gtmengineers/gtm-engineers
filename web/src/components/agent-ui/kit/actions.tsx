"use client";
import { tx } from "@/lib/i18n";
// Card actions, one pattern for every agent (phase-a/screens-frame.md › Card actions). Desktop and phone alike: ONE
// primary (blue, or red for a destructive confirm) with its price as the button's own small muted text (never "Free",
// never above it), and secondary actions as compact inline buttons. On a phone the primary grows to fill its row (tap ≥ 44px);
// secondaries stay compact and wrap.
import { RiArrowRightUpLine } from "@remixicon/react";
import type { ReactNode } from "react";

import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";

export type CardAction = {
  label: string;
  /** "$0.04", "Free", "$40/day". The usual range goes in `priceHint` (hover). */
  price?: string;
  priceHint?: string;
  onClick?: () => void;
  href?: string;
  /** "danger" for delete / remove / disconnect confirms. "quiet" for a text-only action (Dismiss, Later, Undo). */
  tone?: "danger" | "quiet";
  disabled?: boolean;
  title?: string;
};

/** The price sits inside its paying button as small muted text (calm pass); never "Free" (free buttons show none). */
export const isPaid = (p?: string) => !!p && !/^free$/i.test(p.trim());
function Price({ a }: { a: CardAction }) {
  if (!isPaid(a.price)) return null;
  return <span title={a.priceHint} className="ms-1.5 shrink-0 text-[13px] font-normal whitespace-nowrap tabular-nums opacity-70">{a.price}</span>;
}

export function CardActions({ primary, secondary = [], children, className }: { primary?: CardAction; secondary?: CardAction[]; children?: ReactNode; className?: string }) {
  return (
    <div className={cx("flex min-w-0 flex-wrap items-center gap-x-2 gap-y-2 pt-1", className)}>
      {primary && (
        <span className="flex min-w-0 items-center gap-2 max-sm:w-full">
          {primary.href ? (
            <ButtonLink size="small" href={primary.href} title={primary.title} trailingIcon={/^https?:/.test(primary.href) ? RiArrowRightUpLine : undefined} className="max-sm:h-11 max-sm:flex-1">{tx(primary.label)}<Price a={primary} /></ButtonLink>
          ) : (
            <Button size="small" variant={primary.tone === "danger" ? "danger" : "primary"} onClick={primary.onClick} disabled={primary.disabled} disabledReason={primary.disabled ? primary.title : undefined} title={primary.disabled ? undefined : primary.title} className="max-sm:h-11 max-sm:flex-1">{tx(primary.label)}<Price a={primary} /></Button>
          )}
        </span>
      )}
      {secondary.map((s) => (
        <span key={s.label} className="flex items-center gap-1.5">
          {s.tone === "quiet" ? (
            // A reason keeps it focusable (aria-disabled) and says why on hover and to screen readers.
            <button type="button" onClick={s.disabled ? undefined : s.onClick} disabled={s.disabled && !s.title} aria-disabled={s.disabled && s.title ? true : undefined}
              title={s.disabled ? undefined : s.title} aria-description={s.disabled ? s.title : undefined} {...(s.disabled && s.title ? { "data-hint": s.title, "data-hint-described": "" } : {})}
              className="inline-flex min-h-11 cursor-pointer items-center rounded-lg px-2 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary disabled:opacity-50 aria-disabled:cursor-default aria-disabled:opacity-50 lg:min-h-8">{tx(s.label)}<Price a={s} /></button>
          ) : s.href ? (
            <ButtonLink size="small" variant="secondary" href={s.href} className="max-sm:h-11">{tx(s.label)}<Price a={s} /></ButtonLink>
          ) : (
            <Button size="small" variant={s.tone === "danger" ? "danger" : "secondary"} onClick={s.onClick} disabled={s.disabled} disabledReason={s.disabled ? s.title : undefined} title={s.disabled ? undefined : s.title} className="max-sm:h-11">{tx(s.label)}<Price a={s} /></Button>
          )}
        </span>
      ))}
      {children}
    </div>
  );
}
