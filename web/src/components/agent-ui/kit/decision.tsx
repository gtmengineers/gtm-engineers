"use client";
import { t, tx } from "@/lib/i18n";


import { RiErrorWarningLine, RiLinksLine } from "@remixicon/react";
import { useState, type ComponentType, type ReactNode } from "react";

import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";

import { Money, Status } from "./status";

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/**
 * States: `waiting` (needs your yes), `done` (calm green), `declined` and
 * `paused` (grey), `connect` (the primary becomes "Connect X"), `warn`
 * (asks first, with the reason in amber).
 */
export type DecisionState = "waiting" | "done" | "declined" | "paused" | "connect" | "warn";

export type DecisionProps = {
  icon?: IconComponent;
  /** Verb + object: "Hand Brightwell to Marcus". */
  title: ReactNode;
  /** One line: what happens. */
  meta?: ReactNode;
  /** Beside the buttons: "$1.92", "$40/day", "Free". */
  price?: ReactNode;
  primary: string;
  href?: string;
  secondary?: string;
  state?: DecisionState;
  /** For `connect`: the tool to connect. */
  connect?: string;
  /** For `warn`: why it asks first. */
  warn?: ReactNode;
  /** The result line once done / declined / paused. */
  result?: ReactNode;
  /** Let the demo buttons change state. */
  interactive?: boolean;
  focus?: boolean;
  children?: ReactNode;
  className?: string;
};

/** The one decision card: icon, title, what happens, price beside ONE primary + one secondary. */
export function DecisionCard({
  icon: Icon,
  title,
  meta,
  price,
  primary,
  href,
  secondary,
  state: initial = "waiting",
  connect,
  warn,
  result,
  interactive = true,
  focus,
  children,
  className,
}: DecisionProps) {
  const [state, setState] = useState<DecisionState>(initial);
  const closed = state === "done" || state === "declined" || state === "paused";
  return (
    <div
      data-thread-focus={focus ? "" : undefined}
      className={cx("flex w-full scroll-mb-4 flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-card", className)}
    >
      <div className="flex items-start gap-3">
        {Icon && (
          <span className="flex items-center rounded-md bg-stat-card-icon-background p-1.5">
            <Icon className="size-5 shrink-0 text-foreground-icon-primary" aria-hidden />
          </span>
        )}
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <p className="text-headline-medium text-text-primary">{title}</p>
          {meta && <div className="text-body-2-regular text-text-secondary">{meta}</div>}
        </div>
      </div>
      {children}
      {state === "warn" && warn && (
        <div className="gtm-amber flex items-start gap-2 rounded-xl px-3 py-2 text-body-2-regular">
          <RiErrorWarningLine className="mt-0.5 size-4 shrink-0" aria-hidden />
          <span>{warn}</span>
        </div>
      )}
      {state === "connect" && (
        <div className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">
          <RiLinksLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          {t("{tool} isn't connected. You sign in on {tool}; nothing runs until you say.", { tool: connect })}
        </div>
      )}
      {closed ? (
        <div className="flex flex-wrap items-center gap-2">
          <Status tone={state === "done" ? "good" : "neutral"}>
            {result ?? (state === "done" ? t("Done") : state === "paused" ? t("Paused") : t("Not now"))}
          </Status>
          {interactive && (
            <Button size="small" variant="ghost" onClick={() => setState("waiting")}>
              {t("Undo")}
            </Button>
          )}
        </div>
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          {state === "connect" ? (
            <Button onClick={() => interactive && setState("waiting")}>{t("Connect {tool}", { tool: connect })}</Button>
          ) : href ? (
            <ButtonLink href={href}>{typeof primary === "string" ? tx(primary) : primary}</ButtonLink>
          ) : (
            <Button onClick={() => interactive && setState("done")}>{typeof primary === "string" ? tx(primary) : primary}</Button>
          )}
          {secondary && (
            <Button variant="secondary" onClick={() => interactive && setState("declined")}>
              {typeof secondary === "string" ? tx(secondary) : secondary}
            </Button>
          )}
          {price && <Money className="ms-auto">{state === "connect" ? t("Free to connect") : price}</Money>}
        </div>
      )}
    </div>
  );
}

/** The same decision as a bar pinned to the bottom of a MAKE flow. */
export function DecisionBar({
  title,
  summary,
  price,
  primary,
  done,
  onPrimary,
}: {
  title: ReactNode;
  summary: ReactNode;
  price?: ReactNode;
  primary: string;
  done?: ReactNode;
  onPrimary?: () => void;
}) {
  return (
    <div className="sticky bottom-0 z-10 bg-background-full pt-2 pb-1">
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 rounded-2xl bg-background-primary-default p-3 ps-4 shadow-card">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-headline-medium text-text-primary">{title}</span>
          <span className="truncate text-body-2-regular text-text-secondary">{typeof summary === "string" ? tx(summary) : summary}</span>
        </div>
        <div className="flex items-center gap-3">
          {done ? (
            <Status tone="good">{typeof done === "string" ? tx(done) : done}</Status>
          ) : (
            <>
              {price && <Money>{price}</Money>}
              <Button onClick={onPrimary}>{typeof primary === "string" ? tx(primary) : primary}</Button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
