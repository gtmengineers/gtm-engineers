"use client";
import { t, tx } from "@/lib/i18n";

// The calm pieces every agent repeats. Greeting, NeedsList, StepLine, PanelHeader.
// npm run check:calm fails on hand-made versions of these (scripts/check-calm.ts). Usage: phase-a/screens-frame.md.
import { RiCheckLine } from "@remixicon/react";
import type { ReactNode } from "react";

import { Button } from "@/components/agent-ui/base/buttons/button";
import { priceLine } from "./hint";
import { cx } from "@/components/agent-ui/utils/cx";

import { greetingLine } from "./greeting";
export { dayPart, greetingLine } from "./greeting";

/** The opening as a grey bubble, for pages that render it directly. */
export function Greeting({ first, needs = 0, now, className }: { first: string; needs?: number; now?: Date; className?: string }) {
  return <p className={cx("w-fit max-w-[520px] rounded-[20px] bg-background-tertiary-default p-3 text-[14px] leading-5 text-text-primary", className)}>{greetingLine(first, needs, now)}</p>;
}

export type NeedsRow = { /** Why it's here (hover). */ why?: string; /** What pressing the button does (hover). */ next?: string;
  id: string; title: string;
  /** One button: the first row's is blue, the others white. Its price sits inside it (never "Free"). */
  button?: { label: string; price?: string; onClick?: () => void };
  /** A quiet second line, only when needed ("Done by Marcus", "Sarah's · read-only"). */
  note?: string;
  done?: boolean;
};
const paid = (p?: string) => !!p && !/^free$/i.test(p.trim());

/** Needs you: no title, at most 3 plain rows (title + one button), then "N more in Work" as a quiet link. */
export function NeedsList({ rows, more = 0, onMore }: { rows: NeedsRow[]; more?: number; onMore?: () => void }) {
  const shown = rows.slice(0, 3);
  const rest = more + Math.max(0, rows.length - 3); // not-a-count: rows handed in beyond the 3 shown
  return (
    <div className="flex w-full flex-col gap-2">
      <div role="group" aria-label={t("Needs you")} className="flex w-full flex-col rounded-2xl bg-background-primary-default px-4">
        {shown.map((r, i) => (
          <div key={r.id} className={cx("flex min-h-16 flex-wrap items-center gap-x-4 gap-y-2 border-b border-separator-border py-3 transition-opacity last:border-b-0", r.done && "opacity-50")}>
            <span className="min-w-0 flex-1 text-[14px] leading-5 text-text-primary">
              {tx(r.title)}
              {r.note && <span className="block text-body-2-regular text-text-tertiary">{tx(r.note)}</span>}
            </span>
            {r.done ? <span className="flex items-center gap-1.5 text-body-2-medium text-text-secondary"><RiCheckLine className="size-4" aria-hidden />{t("Done")}</span>
              : r.button && (
                <Button size="small" variant={i === 0 ? "primary" : "secondary"} onClick={r.button.onClick} className="max-sm:h-11">
                  {tx(r.button.label)}{paid(r.button.price) && <span {...priceLine(r.button.price)} className="ms-1.5 text-[13px] font-normal tabular-nums opacity-70">{r.button.price}</span>}
                </Button>
              )}
          </div>
        ))}
      </div>
      {rest > 0 && <button type="button" onClick={onMore} className="w-fit cursor-pointer ps-1 text-body-regular text-text-secondary underline decoration-border-button-default underline-offset-4 hover:text-text-primary">{t("See {count} more in Work", { count: rest })}</button>}
    </div>
  );
}

/** A flow's step line: "Step 3 of 6 · You approve the outline" over a slim bar. */
export function StepLine({ step, total, label, className }: { step: number; total: number; label?: string; className?: string }) {
  return (
    <div className={cx("flex min-w-0 flex-col gap-1.5", className)}>
      <span className="truncate text-body-2-regular text-text-tertiary tabular-nums">{label ? t("Step {step} of {total} · {label}", { step, total, label: tx(label) }) : t("Step {step} of {total}", { step, total })}</span>
      <span aria-hidden className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${Math.min(100, (step / Math.max(1, total)) * 100)}%` }} /></span>
    </div>
  );
}

/** A panel's own header: the thing's name, one quiet line, an optional control on the right. */
export function PanelHeader({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-start gap-3 px-1">
      <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
        <h2 className="text-title-3-semibold text-text-primary">{title}</h2>
        {sub && <p className="text-body-2-regular text-text-tertiary">{sub}</p>}
      </div>
      {right}
    </div>
  );
}
