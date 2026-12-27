"use client";
// An agent typing: three dots for a moment (longer for a longer message), then the words a few at a time. Only for a
// message that arrives while the person is watching; history renders at once, and so does everything for anyone who
// asks for less motion. Screen readers hear it once, whole: the moving copy is hidden from them, and the parent swaps in
// the plain message (Said, or the kit's bubble) when it's done. A click finishes it at once.
import { useEffect, useRef, useState } from "react";
import { t } from "@/lib/i18n";
import { cx } from "@/components/agent-ui/utils/cx";
import { Markdown } from "@/components/agent-ui/kit/markdown";

/** The agent's soft grey bubble (the same look as the kit's AgentMsg). */
export const bubble = "flex w-fit max-w-[520px] flex-col gap-3 rounded-[20px] bg-background-tertiary-default p-3";
export const bubbleText = "text-[14px] leading-5 break-words text-text-primary";

export function reducedMotion() {
  return typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

/** Three dots in a bubble: the agent is typing. */
export function TypingDots() {
  return (
    <div className={bubble} aria-hidden title={t("Typing")}>
      <span className="flex h-5 items-center gap-1" aria-hidden>
        {[0, 1, 2].map((i) => <span key={i} className="size-1.5 animate-bounce rounded-full bg-text-tertiary motion-reduce:animate-none" style={{ animationDelay: `${i * 140}ms`, animationDuration: "900ms" }} />)}
      </span>
    </div>
  );
}

const WORD_MS = 25;
const dotsFor = (n: number) => Math.min(900, Math.max(500, 450 + n * 4));

/** Dots, then the text word by word, then onDone. `instant` (or reduced motion) shows it whole at once; `noDots` skips
 *  the dots (the wait was already shown, e.g. by Thinking). */
export function Typed({ text, instant, noDots, onDone, onTick }: { text: string | string[]; instant?: boolean; noDots?: boolean; onDone?: () => void; /** Each step (to keep the newest line in view). */ onTick?: () => void }) {
  const paras = (Array.isArray(text) ? text : [text]).filter((x) => x.trim());
  const key = paras.join("\n\n");
  const words = key.split(/(\s+)/);
  const total = words.length;
  const now = instant || reducedMotion();
  const [shown, setShown] = useState(now ? total : -1);   // -1: the dots
  const done = useRef(onDone); done.current = onDone;
  const tick = useRef(onTick); tick.current = onTick;
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const finish = () => { clearTimeout(timer.current); setShown(total); tick.current?.(); done.current?.(); };
  useEffect(() => {
    if (now) { finish(); return; }
    setShown(-1);
    let n = 0;
    const step = () => {
      n = Math.min(total, n + 2);   // a word and the space after it
      setShown(n); tick.current?.();
      if (n < total) timer.current = setTimeout(step, WORD_MS); /* ui-timer: the next word */ else done.current?.();
    };
    timer.current = setTimeout(step, noDots ? 0 : dotsFor(key.length)); /* ui-timer: the typing dots */
    return () => clearTimeout(timer.current);
  }, [key, now]);   // eslint-disable-line react-hooks/exhaustive-deps
  if (shown < 0) return <div onClick={finish}><TypingDots /></div>;
  return (
    <div className={cx(bubble, shown < total && "cursor-pointer")} aria-hidden onClick={shown < total ? finish : undefined}>
      <Markdown text={words.slice(0, shown).join("")} className={bubbleText} />
    </div>
  );
}

/** A message already said: the bubble, no animation. */
export function Said({ text }: { text: string | string[] }) {
  const paras = (Array.isArray(text) ? text : [text]).filter((x) => x.trim());
  return <div className={bubble}>{paras.map((p, i) => <Markdown key={i} text={p} className={bubbleText} />)}</div>;
}
