"use client";
import { t, msg, tx } from "@/lib/i18n";

// The Help chat: Support opens a small floating chat, BoardUI chat style, bottom-left above Support
// (a bottom sheet on phones). It answers how-to questions from the intent registry (pattern 8): the steps in plain
// words, "Take me there" (opens the exact screen) and "Do it for me" (when it can start the flow). Unknown asks get the
// 3 closest and "Contact our team". Support's own links stay at the bottom.
import { RiArrowUpLine, RiCloseLine, RiCustomerServiceLine } from "@remixicon/react";
import { useEffect, useRef, useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { doItOf, routeAsk, stepsOf, type Intent } from "./registry";

export type HelpLink = { label: string; href?: string; onSelect?: () => void };
type Msg = { from: "you" | "help"; text?: string; steps?: string[]; intent?: Intent; closest?: Intent[]; contact?: boolean };

export const HELP_SUGGESTIONS = [msg("How do I track competitors?"), msg("Where are my schedules?"), msg("How do I add many AI prompts?"), msg("How do I invite a teammate?")];
const EMAIL = "hello@gtmengineers.si";

/** The steps for an intent (every registered intent has them; see addIntents). */
export function stepsFor(i: Intent): string[] {
  const own = stepsOf(i); if (own.length) return own;
  const where = i.sub && /tool/i.test(i.sub) ? t("Open Plays (the grid button), then Tools") : i.sub && /library/i.test(i.sub) ? t("Open Library in the sidebar, then {value1}", { value1: i.sub.replace(/^Library ›\s*/i, "") }) : t("Open Flows (the store button)");
  return [t("{where} and pick “{value2}”.", { where: where, value2: i.label }), t("Or just type it in any chat; anything that costs money asks you first.")];
}

export function HelpChat({ open, onClose, links = [] }: { open: boolean; onClose: () => void; links?: HelpLink[] }) {
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [input, setInput] = useState("");
  const scroller = useRef<HTMLDivElement>(null);
  useEffect(() => { scroller.current?.scrollTo({ top: scroller.current.scrollHeight }); }, [msgs.length]);
  useEffect(() => { if (!open) return; const k = (e: KeyboardEvent) => e.key === "Escape" && onClose(); document.addEventListener("keydown", k); return () => document.removeEventListener("keydown", k); }, [open, onClose]);
  if (!open) return null;
  const ask = (q: string) => {
    const item = q.trim(); if (!item) return; setInput("");
    const r = routeAsk(item.replace(/^(how (do|can) i|where (is|are)( my)?|how to)\s+/i, ""));
    const hit = r.hit ?? routeAsk(item).hit;
    setMsgs((m) => [...m, { from: "you", text: item }, hit ? { from: "help", text: hit.label, steps: stepsFor(hit), intent: hit } : { from: "help", text: t("I'm not sure which one you mean. Closest:"), closest: r.closest, contact: true }]);
  };
  const quiet = "flex h-8 cursor-pointer items-center rounded-full px-3 text-[13px] leading-[18px] font-medium ring-1 ring-inset ring-border-button-default max-lg:h-11";
  return (
    <div role="dialog" aria-label={t("Help")} data-help
      className="fixed inset-x-0 bottom-0 z-[95] flex h-[min(520px,85dvh)] flex-col overflow-hidden rounded-t-3xl bg-background-primary-default shadow-dropdown ring-1 ring-black/5 lg:inset-x-auto lg:bottom-[120px] lg:left-5 lg:h-[520px] lg:w-[360px] lg:rounded-3xl">
      <div className="flex shrink-0 items-center gap-2 px-4 pt-4 pb-2">
        <span className="flex size-7 items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary"><RiCustomerServiceLine className="size-4" aria-hidden /></span>
        <h2 className="flex-1 text-[15px] leading-5 font-semibold text-text-primary">{t("Help")}</h2>
        <button type="button" aria-label={t("Close help")} data-hint={t("Close")} onClick={onClose} className="flex size-7 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover max-lg:size-11"><RiCloseLine className="size-4" aria-hidden /></button>
      </div>
      <div ref={scroller} className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pb-3">
        <p className="w-fit max-w-[300px] rounded-[18px] bg-background-tertiary-default px-3 py-2 text-[14px] leading-5 text-text-primary">{t("I'm here to help you find your way around and get things done.")}</p>
        {msgs.length === 0 && (
          <div className="flex flex-col items-start gap-1.5">
            {HELP_SUGGESTIONS.map((s) => <button key={s} type="button" onClick={() => ask(s)} className="cursor-pointer rounded-full bg-background-secondary-default px-3 py-1.5 text-start text-[13px] leading-[18px] text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary">{tx(s)}</button>)}
          </div>
        )}
        {msgs.map((m, i) => m.from === "you" ? (
          <p key={i} className="ms-auto w-fit max-w-[280px] rounded-[18px] bg-background-secondary-hover px-3 py-2 text-[14px] leading-5 text-text-primary">{m.text}</p>
        ) : (
          <div key={i} className="flex max-w-[300px] flex-col gap-2 rounded-[18px] bg-background-tertiary-default px-3 py-2.5">
            {m.text && <p className="text-[14px] leading-5 font-medium text-text-primary">{tx(m.text)}</p>}
            {m.steps && <ol className="flex list-decimal flex-col gap-1 ps-4 text-[14px] leading-5 text-text-secondary">{m.steps.map((s) => <li key={s}>{tx(s)}</li>)}</ol>}
            {m.intent && (
              <div className="flex flex-wrap gap-2 pt-1">
                <button type="button" onClick={() => m.intent!.go()} className={cx(quiet, "bg-background-primary-default text-text-primary hover:bg-background-primary-hover")}>{t("Take me there")}</button>
                {doItOf(m.intent) && <button type="button" onClick={() => doItOf(m.intent!)!()} className={cx(quiet, "bg-linear-to-b from-accent-500 to-accent-600 text-white ring-0")}>{t("Do it for me")}</button>}
              </div>
            )}
            {m.closest && (
              <div className="flex flex-col items-start gap-1">
                {m.closest.map((c) => <button key={c.id} type="button" onClick={() => ask(c.label)} className="cursor-pointer text-start text-[14px] leading-5 text-text-primary underline decoration-text-tertiary underline-offset-2 hover:decoration-text-primary">{tx(c.label)}{c.sub ? <span className="text-text-tertiary no-underline"> · {tx(c.sub)}</span> : null}</button>)}
              </div>
            )}
            {m.contact && <p className="text-[13px] leading-[18px] text-text-tertiary">{t("Or contact our team:")} {EMAIL}</p>}
          </div>
        ))}
      </div>
      <form className="flex shrink-0 items-center gap-2 px-3 pb-2" onSubmit={(e) => { e.preventDefault(); ask(input); }}>
        <input aria-label={t("Ask for help")} autoFocus value={input} onChange={(e) => setInput(e.target.value)} placeholder={t("Ask how to do something")} className="h-10 min-w-0 flex-1 rounded-full bg-background-secondary-default px-4 text-[14px] text-text-primary outline-none placeholder:text-text-tertiary focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
        <button type="submit" aria-label={t("Ask")} data-hint={t("Ask")} disabled={!input.trim()} className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full bg-linear-to-b from-accent-500 to-accent-600 text-white disabled:from-background-tertiary-default disabled:to-background-tertiary-default disabled:text-text-tertiary max-lg:size-11"><RiArrowUpLine className="size-4" aria-hidden /></button>
      </form>
      {links.length > 0 && (
        <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t border-separator-border px-4 py-2.5 pb-[max(0.625rem,env(safe-area-inset-bottom))]">
          {links.map((l) => l.href ? <a key={l.label} href={l.href} className="text-[13px] leading-[18px] text-text-secondary hover:text-text-primary hover:underline">{tx(l.label)}</a>
            : <button key={l.label} type="button" onClick={l.onSelect} className="cursor-pointer text-[13px] leading-[18px] text-text-secondary hover:text-text-primary hover:underline">{tx(l.label)}</button>)}
        </div>
      )}
    </div>
  );
}
