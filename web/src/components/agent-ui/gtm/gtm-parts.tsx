"use client";
import { t } from "@/lib/i18n";


import { RiCheckLine, RiExternalLinkLine } from "@remixicon/react";
import type { ComponentType, ReactNode } from "react";

import { LogRow, ShimmerText, useLogMotion } from "@/components/agent-ui/application/agent-log/agent-log";
import { Chip, type ChipColor } from "@/components/agent-ui/base/badges/chip";
import { Button, ButtonLink } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";

/**
 * Small GTM pieces composed from BoardUI recipes. Nothing here invents a new
 * surface: cards are the chart-card surface (rounded-2xl secondary), tiles are
 * the stat-card footer band (inner + shadow-card), and cards inside a chat
 * panel use the chat's own raised recipe (primary + shadow-card, rounded-2xl).
 */

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/** The chart-card surface, with a label row. */
export function Card({
  title,
  action,
  children,
  className,
}: {
  title?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={cx("flex min-w-0 flex-col gap-3 rounded-2xl bg-background-secondary-default p-2", className)}>
      {(title || action) && (
        <div className="flex min-h-8 items-center justify-between gap-2 px-2 pt-1">
          <p className="text-body-medium text-text-secondary">{title}</p>
          {action}
        </div>
      )}
      {children}
    </section>
  );
}

/** The stat-card footer band: an inner tile on the card surface. */
export function Tile({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cx("flex w-full items-center gap-3 rounded-2lg bg-background-inner-default p-2.5 shadow-card", className)}>
      {children}
    </div>
  );
}

/** A raised card inside a chat panel (the user bubble's surface). */
export function ChatCard({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cx("flex w-full flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-card", className)}>
      {children}
    </div>
  );
}

/** Money before it's spent: once, small, grey. */
export function Money({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={cx("text-body-2-regular text-text-tertiary tabular-nums", className)}>{children}</span>;
}

const ICP_COLORS: Record<string, ChipColor> = {
  "Legal ops": "blue",
  Procurement: "purple",
  Founders: "orange",
};

export function IcpChip({ name, variant = "subtle" }: { name: string; variant?: "bold" | "subtle" | "caption" }) {
  return (
    <Chip variant={variant} color={ICP_COLORS[name] ?? "neutral"}>
      {name}
    </Chip>
  );
}

export function SourceLink({ href = "#", children = t("View source") }: { href?: string; children?: ReactNode }) {
  return (
    <a
      href={href}
      onClick={(e) => e.preventDefault()}
      className="inline-flex items-center gap-1 rounded-sm text-body-2-medium whitespace-nowrap text-accent-600 underline-offset-3 hover:underline"
    >
      {children}
      <RiExternalLinkLine className="size-3.5 shrink-0" aria-hidden />
    </a>
  );
}

export type Step = { label: string; detail?: string; running?: boolean };

/**
 * An agent's steps on BoardUI's Agent Log machinery: each row blurs in with
 * its curved guide; a running row shimmers.
 */
export function StepLog({ steps, className }: { steps: Step[]; className?: string }) {
  const reduce = useLogMotion();
  return (
    <ul className={cx("flex flex-col", className)}>
      {steps.map((step, i) => (
        <LogRow key={step.label} first={i === 0} last={i === steps.length - 1} reduce={reduce}>
          <div className="flex items-start gap-1.5 py-1">
            {step.running ? null : (
              <RiCheckLine className="mt-0.5 size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
            )}
            <span className="text-body-regular text-text-secondary">
              {step.running ? <ShimmerText>{step.label}</ShimmerText> : step.label}
              {step.detail && <span className="text-text-tertiary"> · {step.detail}</span>}
            </span>
          </div>
        </LogRow>
      ))}
    </ul>
  );
}

/** An agent's turn label: icon tile + name, above its text. */
export function AgentByline({ icon: Icon, name, time }: { icon: IconComponent; name: string; time?: string }) {
  return (
    <div className="flex items-center gap-2 px-1">
      <span className="flex items-center rounded-md bg-stat-card-icon-background p-1">
        <Icon className="size-4 shrink-0 text-foreground-icon-primary" aria-hidden />
      </span>
      <span className="text-body-medium text-text-primary">{name}</span>
      {time && <span className="text-caption-1-regular text-text-tertiary">{time}</span>}
    </div>
  );
}

/**
 * The one "needs you" card in every chat: icon, what it is, why (meta), tags,
 * optional preview, then ONE primary button, an optional secondary, and the
 * price (or "Free") on the right. Pass `focus` on the card the thread opens on.
 */
export function ReviewCard({
  icon: Icon,
  title,
  meta,
  chips,
  cost,
  cta,
  ctaIcon,
  href,
  onCta,
  more,
  focus,
  done,
  children,
  className,
}: {
  icon?: IconComponent;
  title: ReactNode;
  meta?: ReactNode;
  chips?: ReactNode;
  /** Price before the paid step, e.g. "About $0.80" or "Free". */
  cost?: ReactNode;
  cta: ReactNode;
  ctaIcon?: IconComponent;
  href?: string;
  onCta?: () => void;
  /** Secondary actions (secondary or ghost buttons). */
  more?: ReactNode;
  /** The card the thread scrolls to on open. */
  focus?: boolean;
  /** Once acted on: a green chip in place of the buttons (e.g. "Sent to Marcus"). */
  done?: ReactNode;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <div data-thread-focus={focus ? "" : undefined} className={cx("flex w-full scroll-mb-4 flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-card", className)}>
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
        {chips && <div className="flex shrink-0 flex-wrap justify-end gap-1.5">{chips}</div>}
      </div>
      {children}
      {done ? (
        <Chip variant="subtle" color="lime" className="w-fit">
          {done}
        </Chip>
      ) : (
      <div className="flex flex-wrap items-center gap-x-2 gap-y-2">
        {href ? (
          <ButtonLink href={href} leadingIcon={ctaIcon}>
            {cta}
          </ButtonLink>
        ) : (
          <Button leadingIcon={ctaIcon} onClick={onCta}>
            {cta}
          </Button>
        )}
        {more}
        {cost && <Money className="ms-auto">{cost}</Money>}
      </div>
      )}
    </div>
  );
}

/** Inside a table body: the same line, no surface (tables already have one). */
export function TableEmpty({ children = t("Nothing here yet") }: { children?: ReactNode }) {
  return <div className="flex h-32 items-center justify-center px-4 text-center text-body-medium text-text-tertiary">{children}</div>;
}

/** The one empty state: icon tile, a short line, an optional hint and one action, on the card surface. */
export function EmptyState({
  icon: Icon,
  title,
  hint,
  action,
  className,
}: {
  icon: IconComponent;
  title: ReactNode;
  hint?: ReactNode;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("flex flex-col items-center justify-center gap-3 rounded-2xl bg-background-secondary-default px-4 py-12 text-center", className)}>
      <span className="flex items-center rounded-md bg-stat-card-icon-background p-1.5">
        <Icon className="size-5 shrink-0 text-foreground-icon-primary" aria-hidden />
      </span>
      <div className="flex flex-col gap-0.5">
        <p className="text-body-medium text-text-primary">{title}</p>
        {hint && <p className="text-body-2-regular text-text-tertiary">{hint}</p>}
      </div>
      {action}
    </div>
  );
}
