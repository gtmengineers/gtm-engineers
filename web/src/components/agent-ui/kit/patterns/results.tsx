"use client";
import { tx } from "@/lib/i18n";
// Results and analytics views: the one place number cards appear. Up to 4
// BoardUI stat cards in one row (number, label, change vs last period, a small sparkline), then a chart, then the
// breakdown table. Chats and work views never carry number boxes; they get the quiet focus line.
import type { ReactNode } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { Delta } from "../status";

export type ResultStat = {
  label: string;
  value: ReactNode;
  /** Change vs last period, in % unless suffix says otherwise. */
  change?: number;
  suffix?: string;
  /** Lower is better (position, cost per reply). */
  invert?: boolean;
  /** A few points for the small line. */
  spark?: number[];
  /** "vs last week". */
  vs?: string;
};

function Spark({ values }: { values: number[] }) {
  const max = Math.max(...values), min = Math.min(...values);
  const pts = values.map((v, i) => `${(i / Math.max(1, values.length - 1)) * 100},${26 - ((v - min) / Math.max(1e-9, max - min)) * 22}`).join(" ");
  return <svg viewBox="0 0 100 28" preserveAspectRatio="none" className="h-7 w-full text-accent-500" aria-hidden><polyline points={pts} fill="none" stroke="currentColor" strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinecap="round" strokeLinejoin="round" /></svg>;
}

export function ResultStats({ stats }: { stats: ResultStat[] }) {
  const list = stats.slice(0, 4);
  return (
    <div data-result-stats className={cx("grid gap-2", list.length >= 4 ? "grid-cols-2 lg:grid-cols-4" : list.length === 3 ? "grid-cols-2 lg:grid-cols-3" : "grid-cols-2")}>
      {list.map((s) => (
        <section key={s.label} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-primary-default p-3.5 shadow-xs ring-1 ring-inset ring-black/5">
          <p className="truncate text-body-medium text-text-secondary">{tx(s.label)}</p>
          <div className="flex min-w-0 flex-wrap items-baseline gap-x-2 gap-y-1">
            <p className="text-title-2-medium whitespace-nowrap text-text-primary tabular-nums">{s.value}</p>
            {s.change !== undefined && <Delta value={s.change} suffix={s.suffix} invert={s.invert} />}
          </div>
          {s.spark && s.spark.length > 1 && <Spark values={s.spark} />}
          {s.vs && <p className="text-body-2-regular text-text-tertiary">{s.vs}</p>}
        </section>
      ))}
    </div>
  );
}

/** A results view: the stat row, the chart, the table, with even gaps. */
export function ResultsLayout({ stats, chart, children }: { stats: ResultStat[]; chart?: ReactNode; children?: ReactNode }) {
  return <div className="flex flex-col gap-3" data-results><ResultStats stats={stats} />{chart}{children}</div>;
}
