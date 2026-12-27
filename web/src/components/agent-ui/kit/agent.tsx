"use client";
import { t, tx } from "@/lib/i18n";


import "./kit.css";

import { RiCheckLine, RiExpandDiagonalLine } from "@remixicon/react";
import { createContext, useContext, useState, type ComponentType, type ReactNode } from "react";

import { type ChipColor } from "@/components/agent-ui/base/badges/chip";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";

import { Status } from "./status";

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/** A bare icon control: BoardUI's message-action recipe (no fill until hovered). 44px on touch screens. */
export function BareIcon({ icon: Icon, onClick, className, ...rest }: { icon: IconComponent; onClick?: () => void; className?: string; "aria-label": string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      title={rest["aria-label"]}
      aria-label={rest["aria-label"]}
      className={cx(
        "flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-secondary transition-colors outline-none hover:bg-background-secondary-hover hover:text-foreground-icon-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:size-8",
        className,
      )}
    >
      <Icon className="size-5" aria-hidden />
    </button>
  );
}

/* ================================================================ the screen */

type WorkspaceState = { openTab: (id?: string) => void; tab: string };
const WorkspaceContext = createContext<WorkspaceState>({ openTab: () => {}, tab: "" });
/** Inside a thread: open a tab of the work panel (switches to the work view on phones). */
export const useWorkspace = () => useContext(WorkspaceContext);
export const WorkspaceProvider = WorkspaceContext.Provider;

/* ================================================================ inline blocks */

/**
 * The inline block: the same card as BoardUI's code block — a header row
 * (tag, title, meta, open) over a body. `open` names the work-panel tab it opens.
 */
/** A line that sits under the next Block's title (a flow's steps), so one job is one card (QA grades 5). Nested Blocks
 *  don't inherit it. */
export const BlockLead = createContext<{ node: ReactNode; meta?: ReactNode } | null>(null);

export function Block({
  tag,
  tagColor = "neutral",
  title,
  meta,
  open,
  children,
  footer,
  flush = false,
}: {
  tag: string;
  tagColor?: ChipColor;
  title: ReactNode;
  meta?: ReactNode;
  /** The work-panel tab this block opens. */
  open?: string;
  children?: ReactNode;
  footer?: ReactNode;
  /** Body without padding (a table runs edge to edge). */
  flush?: boolean;
}) {
  const { openTab } = useWorkspace();
  const lead = useContext(BlockLead);
  if (lead?.meta !== undefined) meta = lead.meta;
  void tagColor;
  // The bar: a light card. Title, content, at most one row of actions; no tag
  // pill, no header bar, no dividers; the "open in the panel" icon shows on hover. The tag stays as the card's name.
  return (
    <div role="group" aria-label={tag} className="group/blk flex w-full min-w-0 flex-col gap-2 rounded-2xl bg-background-primary-default px-4 py-3.5">
      <div className="flex min-h-6 items-start gap-2">
        <span className="min-w-0 flex-1 text-body-medium text-text-primary max-sm:line-clamp-2">{title}</span>
        {meta && <span className="shrink-0 pt-px text-body-2-regular text-text-tertiary tabular-nums">{meta}</span>}
        {open && <BareIcon icon={RiExpandDiagonalLine} aria-label={t("Open in the panel")} onClick={() => openTab(open)} className="-my-1 -me-2 opacity-0 transition-opacity group-hover/blk:opacity-100 focus-visible:opacity-100 [@media(hover:none)]:opacity-100" />}
      </div>
      {lead?.node && <div className="min-w-0">{lead.node}</div>}
      <BlockLead.Provider value={null}>
      {children && <div className={cx("min-w-0", flush && "-mx-3 overflow-x-auto")}>{children}</div>}
      {footer && <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:flex-wrap sm:items-center">{footer}</div>}
      </BlockLead.Provider>
    </div>
  );
}

/** What the agent did, each step with its cost; the total in the header. */
export function StepsBlock({ title, total, steps, open }: { title: string; total?: string; steps: { label: string; cost?: string }[]; open?: string }) {
  return (
    <Block tag={t("Steps")} title={title} meta={total} open={open}>
      <ul className="flex flex-col gap-2">
        {steps.map((s) => (
          <li key={s.label} className="flex items-start gap-2">
            <RiCheckLine className="mt-0.5 size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
            <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{tx(s.label)}</span>
            <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{s.cost}</span>
          </li>
        ))}
      </ul>
    </Block>
  );
}

export type DecisionBlockState = "waiting" | "done" | "declined" | "connect" | "warn";

/**
 * The decision, inline: verb + object, one line, the price, one primary + one
 * secondary. On phones the price sits on its own line above full-width buttons.
 */
export function DecisionBlock({
  title,
  line,
  price,
  primary,
  secondary,
  state: initial = "waiting",
  result,
  connect,
  warn,
  open,
  onPrimary,
  children,
}: {
  title: string;
  line: ReactNode;
  price: string;
  primary: string;
  secondary?: string;
  state?: DecisionBlockState;
  result?: string;
  connect?: string;
  warn?: ReactNode;
  open?: string;
  onPrimary?: () => void;
  children?: ReactNode;
}) {
  const [state, setState] = useState<DecisionBlockState>(initial);
  const closed = state === "done" || state === "declined";
  const priceText = state === "connect" ? t("Free to connect") : price;
  const full = "max-sm:h-11 max-sm:w-full";
  return (
    <Block
      tag={t("Needs you")}
      tagColor="blue"
      title={title}
      meta={priceText}
      open={open}
      footer={
        closed ? (
          <div className="flex items-center gap-2">
            <Status tone={state === "done" ? "good" : "neutral"}>{result ?? (state === "done" ? t("Done") : t("Not now"))}</Status>
            <Button size="small" variant="ghost" onClick={() => setState("waiting")}>
              {t("Undo")}
            </Button>
          </div>
        ) : (
          <>
            <span className="text-body-2-regular text-text-tertiary tabular-nums sm:hidden">{priceText}</span>
            {state === "connect" ? (
              <Button size="small" className={full} onClick={() => setState("waiting")}>
                {t("Connect {tool}", { tool: connect })}
              </Button>
            ) : (
              <>
                <Button
                  size="small"
                  className={full}
                  onClick={() => {
                    setState("done");
                    onPrimary?.();
                  }}
                >
                  {typeof primary === "string" ? tx(primary) : primary}
                </Button>
                {secondary && (
                  <Button size="small" variant="secondary" className={full} onClick={() => setState("declined")}>
                    {typeof secondary === "string" ? tx(secondary) : secondary}
                  </Button>
                )}
              </>
            )}
          </>
        )
      }
    >
      <div className="flex flex-col gap-2">
        <p className="text-body-regular text-text-secondary">{line}</p>
        {children}
        {state === "warn" && warn && <p className="gtm-amber rounded-xl px-3 py-2 text-body-2-regular">{warn}</p>}
        {state === "connect" && <p className="text-body-2-regular text-text-tertiary">{connect} {t("isn't connected. You sign in on")} {connect}{t("; nothing runs until you say.")}</p>}
      </div>
    </Block>
  );
}

/* ================================================================ work panel parts */

/** A labelled group inside the work panel. */
export function PanelSection({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex min-w-0 flex-col gap-2">
      <div className="flex min-h-7 items-center justify-between gap-2 px-1">
        <p className="text-body-medium text-text-secondary">{title}</p>
        {typeof action === "string" ? tx(action) : action}
      </div>
      {children}
    </section>
  );
}

export function PanelRow({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cx("flex min-w-0 items-center gap-3 rounded-2lg bg-background-inner-default p-2.5 shadow-card", className)}>{children}</div>;
}
