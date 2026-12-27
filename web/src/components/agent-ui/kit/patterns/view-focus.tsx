"use client";
// The top of a full-width view: one quiet line of facts under the breadcrumb, every number worked out
// from the table's own rows, then one row of actions (one primary, the rest quiet). No stat boxes, no second title.
import type { ReactNode } from "react";

export function ViewFocus({ facts, actions }: { facts: (string | false | null | undefined)[]; actions?: ReactNode }) {
  return (
    <div data-view-focus className="flex flex-col gap-3 pb-3">
      <p className="text-[14px] leading-5 text-text-secondary tabular-nums">{facts.filter(Boolean).join(" · ")}</p>
      {actions && <div className="flex flex-wrap items-center gap-1">{actions}</div>}
    </div>
  );
}
