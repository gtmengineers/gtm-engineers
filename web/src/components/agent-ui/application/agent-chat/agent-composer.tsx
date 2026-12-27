"use client";

import { useTemplateCopy } from "@/components/agent-ui/foundations/template-copy/template-copy";

import {
  RiAddLine,
  RiArrowUpLine,
  RiAttachment2,
  RiInfinityLine,
  RiSparklingLine,
  RiStopFill,
} from "@remixicon/react";
import { useLayoutEffect, useRef, type FormEvent, type KeyboardEvent, type ReactNode } from "react";

import { ComposerLoader } from "@/components/agent-ui/application/composer-loader/composer-loader";
import { cx } from "@/components/agent-ui/utils/cx";
import { t, tn } from "@/lib/i18n";

/**
 * The free composer: a 52px pill with a text field and circular controls,
 * plus the thin status row beneath it.
 *
 * It matches the proportions of the Pro composer on purpose, so a starter
 * looks like it belongs to the same product — the fixed-height pill, 8px
 * padding with 36px circles sitting flush inside it, and the 10px gap rhythm
 * across the row. What it deliberately does NOT carry is the paid work in
 * `composer`: the liquid-glass surfaces behind the controls, the model and
 * effort menus, the attachment plugin panel, and the voice equalizer. Those
 * are the reason someone buys that component, so this one leaves the slots
 * present but plain.
 *
 * The status row shows what is actually true of the running app — which
 * provider answered, which model, how many messages are in the thread —
 * rather than decorative chrome, so it stays honest in a deployed starter.
 */

export interface AgentComposerProps {
  value: string;
  onValueChange: (value: string) => void;
  onSubmit: () => void;
  onStop: () => void;
  busy: boolean;
  /** Model id reported by the runtime, e.g. "openai/gpt-5-nano". */
  model?: string | null;
  provider?: string | null;
  messageCount: number;
  /** Field placeholder. */
  placeholder?: string;
  /** Replaces the status row's leading item (e.g. a mode picker). */
  statusStart?: ReactNode;
  /** Replaces the status row's trailing item (e.g. a scope picker). */
  statusEnd?: ReactNode;
  /** Controls between the field and send, in place of the static model chip (e.g. an agent picker and a mic). */
  actions?: ReactNode;
  /**
   * Two rows in one rounded card: the field on top, then "+", `leading`
   * (e.g. a permission chip) and `actions` + send below. The status row is
   * not shown in this layout.
   */
  stacked?: boolean;
  /** Stacked layout: controls right after the "+" button. */
  leading?: ReactNode;
  /** Stacked layout: what "+" does, and its name (GTM: start a flow). */
  onAdd?: () => void;
  addLabel?: string;
  /** Stacked layout: attachment chips above the field (BoardUI's composer attachments). */
  attachments?: ReactNode;
  className?: string;
}

export function AgentComposer({
  value,
  onValueChange,
  onSubmit,
  onStop,
  busy,
  model,
  provider,
  messageCount,
  placeholder = t("Ask me anything"),
  statusStart,
  statusEnd,
  actions,
  stacked = false,
  leading,
  onAdd,
  addLabel = t("Add"),
  attachments,
  className,
}: AgentComposerProps) {
  const localize = useTemplateCopy();
  const inputRef = useRef<HTMLInputElement>(null);
  const areaRef = useRef<HTMLTextAreaElement>(null);
  // Where the browser can't size the box to its text (field-sizing), it follows the text's height.
  useLayoutEffect(() => {
    const el = areaRef.current;
    if (!el || (typeof CSS !== "undefined" && CSS.supports?.("field-sizing", "content"))) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 220)}px`;
  }, [value]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      onSubmit();
    }
  };

  if (stacked) {
    return localize((
      <ComposerLoader active={busy} radius={20} className={cx("w-full", className)}>
        <form
          onSubmit={submit}
          className={cx("flex w-full flex-col gap-3.5 rounded-[20px] p-2.5", busy ? "bg-transparent" : "bg-background-primary-default shadow-xs")}
        >
          {attachments}
          <label className="sr-only" htmlFor="agent-composer-input">
            {t("Message")}
          </label>
          {/* Grows with what you type or paste, up to about ten lines, then scrolls (an 8,700-character
              paste stayed one line, scrolling sideways). Enter sends, Shift+Enter is a new line. */}
          <textarea
            id="agent-composer-input"
            ref={areaRef}
            rows={1}
            value={value}
            onChange={(event) => onValueChange(event.target.value)}
            onKeyDown={onKeyDown}
            placeholder={placeholder}
            autoComplete="off"
            className="block max-h-[220px] min-h-8 min-w-0 resize-none overflow-y-auto bg-transparent px-1.5 py-1.5 text-[14px] leading-5 text-text-primary caret-text-primary outline-none [field-sizing:content] placeholder:text-text-tertiary"
          />
          <div className="flex min-w-0 items-center gap-2">
            {onAdd && (
              <button
                type="button"
                aria-label={addLabel}
                data-hint={addLabel}
                onClick={onAdd}
                className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default p-2 text-foreground-icon-primary outline-none transition-colors duration-150 ease hover:bg-background-tertiary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:size-11"
              >
                <RiAddLine className="size-5" aria-hidden />
              </button>
            )}
            <div className="flex min-w-0 flex-1 items-center gap-2 overflow-x-auto [scrollbar-width:none]">{leading}</div>
            <div className="flex shrink-0 items-center gap-2">
              {actions}
              {busy ? (
                <button
                  type="button"
                  onClick={onStop}
                  aria-label={t("Stop generating")}
                  className="flex size-9 cursor-pointer items-center justify-center rounded-full bg-background-secondary-default text-foreground-icon-secondary transition-colors hover:bg-background-secondary-hover max-lg:size-11"
                >
                  <RiStopFill className="size-5" aria-hidden />
                </button>
              ) : (
                <button
                  type="submit"
                  aria-label={t("Send message")}
                  data-hint={t("Send")}
                  // Nothing to send: it looks it. An attachment alone can still go.
                  disabled={value.trim().length === 0 && !attachments}
                  className="flex size-9 cursor-pointer items-center justify-center rounded-full bg-button-primary p-2 text-white outline-none transition-opacity focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-border-focus-ring disabled:cursor-default disabled:opacity-40 max-lg:size-11"
                >
                  <RiArrowUpLine className="size-5" aria-hidden />
                </button>
              )}
            </div>
          </div>
        </form>
      </ComposerLoader>
    ));
  }

  return localize((
    <div className={cx("flex w-full flex-col gap-2.5", className)}>
      {/* radius omitted: ComposerLoader defaults to a full pill, matching the form. */}
      <ComposerLoader active={busy}>
        {/* The pill sits one step lighter than the chat surface behind it in
            both themes (white on neutral-100 in light, neutral-800 on
            neutral-900 in dark), so a single token works without a dark
            override. Its controls then step back down to secondary. */}
        <form
          onSubmit={submit}
          className={cx(
            "flex h-[52px] w-full items-center gap-2.5 rounded-full p-2",
            // ComposerLoader paints its own pill surface and runs the light
            // behind its children, so an opaque form would cover the light
            // entirely. While busy the form steps aside and lets it show.
            busy ? "bg-transparent" : "bg-background-primary-default shadow-xs",
          )}
        >
          {/* Attachment slot. Plain on purpose — the plugin panel behind this
              button in the Pro composer is part of what that component sells. */}
          {/* Shares the Pro composer's add-button tokens so the two read as the
              same control. They resolve one step lighter than the pill in dark
              and one step darker in light, which is why a single pair works for
              both themes without a dark: override. */}
          <button
            type="button"
            aria-label={t("Add attachment")}
            className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-ai-chat-composer-add-background text-foreground-icon-primary transition-colors duration-150 ease hover:bg-ai-chat-composer-add-hover-background"
          >
            <RiAttachment2 className="size-5" aria-hidden />
          </button>

          <label className="sr-only" htmlFor="agent-composer-input">
            {t("Message")}
          </label>
          <input
            id="agent-composer-input"
            ref={inputRef}
            type="text"
            value={value}
            onChange={(event) => onValueChange(event.target.value)}
            onKeyDown={onKeyDown}
            placeholder={placeholder}
            autoComplete="off"
            className="h-5 min-w-0 flex-1 bg-transparent text-body-regular text-text-primary caret-text-primary outline-none placeholder:text-text-tertiary"
          />

          {actions ? (
            <div className="flex shrink-0 items-center gap-1.5">{actions}</div>
          ) : model ? (
            <span
              // Static where the Pro composer puts its model picker: the model
              // is set by an env var, so there is nothing to switch at runtime.
              className="flex h-8 shrink-0 items-center gap-1 rounded-xl py-1.5 pe-2 ps-2 text-body-2-medium text-text-secondary"
            >
              <RiSparklingLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
              <span className="hidden max-w-[13ch] truncate sm:inline">{shortModel(model)}</span>
            </span>
          ) : null}

          <div className="flex shrink-0 items-center gap-2 ps-1.5">
            {busy ? (
              <button
                type="button"
                onClick={onStop}
                aria-label={t("Stop generating")}
                className="flex size-9 cursor-pointer items-center justify-center rounded-full bg-background-secondary-default text-foreground-icon-secondary transition-colors hover:bg-background-secondary-hover"
              >
                <RiStopFill className="size-5" aria-hidden />
              </button>
            ) : (
              <button
                type="submit"
                aria-label={t("Send message")}
                  data-hint={t("Send")}
                disabled={value.trim().length === 0}
                className="flex size-9 cursor-pointer items-center justify-center rounded-full bg-button-primary text-white transition-opacity disabled:cursor-not-allowed disabled:opacity-40"
              >
                <RiArrowUpLine className="size-5" aria-hidden />
              </button>
            )}
          </div>
        </form>
      </ComposerLoader>

      <div className="flex h-[26px] w-full items-center justify-between">
        <div className="flex items-center gap-3">
          {statusStart ?? <StatusItem icon={RiInfinityLine} label={provider ?? t("Not configured")} />}
        </div>
        <div className="flex items-center gap-3">
          {statusEnd ?? (
            <StatusItem
              icon={RiSparklingLine}
              label={messageCount === 0 ? t("New chat") : tn(messageCount, "{count} message", "{count} messages")}
            />
          )}
        </div>
      </div>
    </div>
  ));
}

function StatusItem({
  icon: Icon,
  label,
}: {
  icon: typeof RiInfinityLine;
  label: string;
}) {
  const localize = useTemplateCopy();
  return localize((
    <span className="flex items-center gap-1">
      <Icon className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
      <span className="whitespace-nowrap text-body-2-medium text-text-secondary">{label}</span>
    </span>
  ));
}

/** "openai/gpt-5-nano" reads better in a 13ch slot as "gpt-5-nano". */
function shortModel(model: string) {
  const slash = model.lastIndexOf("/");
  return slash === -1 ? model : model.slice(slash + 1);
}
