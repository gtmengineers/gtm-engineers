"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// Which data tools a run took, on the chat-first Search screens (SPEC decision 1).
//
// The old Search names them on the Recommendations plan line and in More tools (components/sources.tsx). Chat-first
// hid them. This names them the same way, in the BoardUI kit: a quiet summary line with the tools and the total,
// and a disclosure that lists every step — including a provider that refused and the backup that answered, each
// with its own cost.
//
// Never the gateway, treg or any reseller: nothing here reads a slug, only the tool names the run already recorded.
// `check:vendors` fails the build if one ever appears in a file a customer reads.
import { useId, useState } from "react";
import { RiArrowDownSLine } from "@remixicon/react";
import { Money, Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { sourcesTotal, toolsAnswered } from "@/lib/search-sources";
import { money } from "@/lib/money";
import type { PlanSources, SourceStep } from "@/lib/types";

const OUTCOME: Record<SourceStep["outcome"], { word: string; tone: "good" | "amber" | "neutral" }> = {
  answered: { word: msg("answered"), tone: "good" },
  refused: { word: msg("out of capacity"), tone: "amber" },
  nothing: { word: msg("found nothing"), tone: "neutral" },
  error: { word: msg("didn't answer"), tone: "amber" },
};

/** One step: the tool, what it was for, what happened, what it cost. */
function Step({ s }: { s: SourceStep }) {
  const o = OUTCOME[s.outcome];
  const what = s.outcome === "answered" && s.rows ? `${s.rows.toLocaleString("en-US")} · ${tx(s.what)}` : tx(s.what);
  return (
    <li className="flex min-h-9 items-center gap-2 rounded-xl px-3 py-1.5">
      <span className="min-w-0 shrink-0 text-body-2-medium text-text-primary">{s.provider}</span>
      <span className="min-w-0 flex-1 truncate text-body-2-regular text-text-tertiary">{tx(what)}{s.calls > 1 ? tn(s.calls, " · {count} call", " · {count} calls") : ""}{s.outcome === "refused" && s.reason ? t(" · {value1}", { value1: s.reason }) : ""}</span>
      <Status size="sm" tone={o.tone}>{tx(o.word)}</Status>
      <Money>{money(s.usd)}</Money>
    </li>
  );
}

/**
 * The summary line plus the steps. `label` says what the run was for ("The top 10", "Your keyword plan").
 * Renders nothing when a run recorded no tools (an older saved workspace, or a step with no data call).
 */
export function DataTools({ src, label = msg("This run") }: { src?: PlanSources | null; label?: string }) {
  const [open, setOpen] = useState(false);
  const id = `data-tools-${useId().replace(/:/g, "")}`;   // unique even when a screen shows several chains
  const steps = src?.steps ?? [];
  if (!steps.length) return null;
  const tools = toolsAnswered(steps);
  const total = sourcesTotal(steps);
  return (
    <div className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default p-1">
      <button
        type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}
        className="flex min-h-11 items-center gap-2 rounded-xl px-3 py-1.5 text-start hover:bg-background-tertiary-default focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-border-focus-ring lg:min-h-9"
      >
        <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">
          <span className="text-text-primary">{t("{label} ran on {value2}", { label: tx(label), value2: tools.length ? tools.join(", ") : t("your own data") })}</span>
          {src?.line ? <span className="text-text-tertiary"> · {tx(src.line)}</span> : null}
        </span>
        {total ? <Money>{t("{value1} in all", { value1: money(total) })}</Money> : null}
        <RiArrowDownSLine className={cx("size-4 shrink-0 text-foreground-icon-secondary transition-transform", open && "rotate-180")} aria-hidden />
      </button>
      {open && <ol id={id} className="flex flex-col">{steps.map((s, i) => <Step key={`${s.provider}-${s.what}-${i}`} s={s} />)}</ol>}
    </div>
  );
}
