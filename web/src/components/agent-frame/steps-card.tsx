"use client";
// What an answer is doing, in one block while it works; once it has answered, one folded line that opens to the steps.
import { toast } from "@/components/agent-ui/base/toast/toast";
import { RiArrowDownSLine, RiCheckLine } from "@remixicon/react";
import { useEffect, useState } from "react";
import { AgentThinking } from "@/components/agent-ui/application/agent-thinking/agent-thinking";
import { everyVisible } from "@/lib/poll";
import { stopAsk } from "./ask";
import { cx } from "@/components/agent-ui/utils/cx";
import { t, tn } from "@/lib/i18n";

/** While it works only the last few show; the rest are counted. */
const LAST = 4;

function Steps({ items }: { items: string[] }) {
  return (
    <ul className="flex flex-col gap-1">
      {items.map((s) => (
        <li key={s} className="flex items-start gap-2 text-body-2-regular text-text-secondary">
          <RiCheckLine className="mt-0.5 size-3.5 shrink-0 text-foreground-icon-tertiary" aria-hidden />{s}
        </li>
      ))}
    </ul>
  );
}

/** An answer being worked on. */
export type Work = { note?: string; items: string[]; /** Its job, to stop it. */ stop?: string; /** When it was asked. */ since?: string };

const spent = (s: number) => (s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`);

/** One block while it works: what it said it's doing, the finished steps ticked, the one it's on, and Stop beside it. */
export function Working({ status, work }: { status: string; work: Work }) {
  const [stopping, setStopping] = useState(false);
  const from = work.since ? Date.parse(work.since) : 0;
  const [, tick] = useState(0);
  useEffect(() => (from ? everyVisible(() => tick((n) => n + 1), 1000 /* ui-timer: the elapsed clock */) : undefined), [from]);
  const secs = from ? Math.floor((Date.now() - from) / 1000) : 0;
  const hidden = work.items.length - LAST;
  const stop = () => { setStopping(true); void stopAsk(work.stop!).catch((e: Error) => { setStopping(false); toast(t("Didn't stop"), { description: e.message, status: "error" }); }); };
  return (
    <div data-working="" className="flex w-full max-w-[520px] flex-col gap-2 ps-1">
      {work.note && <p className="text-[14px] leading-5 text-text-primary">{work.note}</p>}
      {hidden > 0 && <p className="ps-[22px] text-body-2-regular text-text-tertiary">{tn(hidden, "{count} earlier step", "{count} earlier steps")}</p>}
      {work.items.length > 0 && <Steps items={work.items.slice(-LAST)} />}
      <div className="flex min-h-9 items-center gap-3">
        <AgentThinking variant="wave" label={status} shimmer showTimer={false} />
        {secs >= 5 && <span className="text-body-2-regular text-text-tertiary tabular-nums">{spent(secs)}</span>}
        {work.stop && <button type="button" onClick={stop} disabled={stopping} className="inline-flex h-8 cursor-pointer items-center rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover disabled:cursor-default disabled:text-text-tertiary max-lg:h-11">{t("Stop")}</button>}
      </div>
    </div>
  );
}

/** What a finished answer did: one folded line. */
export function StepsCard({ items }: { items: string[] }) {
  const [open, setOpen] = useState(false);
  return (
    <div data-steps="done" className="flex flex-col items-start gap-2 ps-1">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex cursor-pointer items-center gap-1 rounded text-body-2-regular text-text-tertiary outline-none hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:min-h-11">
        {tn(items.length, "Done in {count} step", "Done in {count} steps")}<RiArrowDownSLine className={cx("size-4 transition-transform", open && "rotate-180")} aria-hidden />
      </button>
      {open && <Steps items={items} />}
    </div>
  );
}
