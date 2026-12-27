"use client";
import { t, tx } from "@/lib/i18n";


import { useId, useMemo, useState, type ComponentType, type ReactNode } from "react";
import { Area, ComposedChart, Line, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";

import { Button } from "@/components/agent-ui/base/buttons/button";
import { LinkButton } from "@/components/agent-ui/base/buttons/link-button";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Table, TableBody, TableCell, TableColumn, TableHeader, TableRow } from "@/components/agent-ui/base/table/table";
import { ChevronSortDown } from "@/components/agent-ui/foundations/icons/chevrons";
import { TableEmpty } from "@/components/agent-ui/gtm/gtm-parts";
import { NUM_CLASS } from "@/components/agent-ui/gtm/table-align";
import { cx } from "@/components/agent-ui/utils/cx";

import { Money } from "./status";

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/* ------------------------------------------------------------------ stats */

export type StatProps = { icon: IconComponent; label: string; value: ReactNode; delta?: ReactNode; caption?: ReactNode; className?: string };

/** BoardUI's plain stat card: icon tile, label, value, a calm delta, a caption that wraps to two lines (never cut with an ellipsis). */
export function StatCard({ icon: Icon, label, value, delta, caption, className }: StatProps) {
  return (
    <section className={cx("flex min-w-0 flex-col items-start gap-2 rounded-2xl bg-background-secondary-default p-3", className)}>
      <span className="flex items-center gap-2">
        <span className="flex items-center rounded-md bg-stat-card-icon-background p-1"><Icon className="size-4 shrink-0 text-foreground-icon-primary" aria-hidden /></span>
        <span className="line-clamp-2 text-body-medium text-text-secondary">{label}</span>
      </span>
      <div className="flex w-full min-w-0 flex-col gap-0.5">
        <div className="flex w-full min-w-0 flex-wrap items-baseline gap-x-2">
          <p className="text-title-2-medium whitespace-nowrap text-text-primary tabular-nums">{value}</p>
          {delta && <span className="min-w-0 shrink">{delta}</span>}
        </div>
        {caption && <p className="line-clamp-2 text-body-2-regular break-words text-text-tertiary">{caption}</p>}
      </div>
    </section>
  );
}

export function StatGrid({ stats }: { stats: StatProps[]; /** Unused: the rows sit in one soft grey section. */ cardClassName?: string }) {
  // The bar: numbers as quiet label/value rows in one soft section, not a row of stat boxes.
  return (
    <div className="flex flex-col rounded-2xl bg-background-secondary-default px-4 py-1">
      {stats.map((x) => (
        <div key={x.label} className="flex min-h-11 items-center gap-3 border-b border-separator-border py-2 last:border-b-0">
          <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{x.label}</span>
          <span className="text-body-medium text-text-primary tabular-nums">{x.value}</span>
          {x.delta && <span className="flex w-20 justify-end">{x.delta}</span>}
        </div>
      ))}
    </div>
  );
}

/* ------------------------------------------------------------------ chart */

export type Series = { key: string; label: string; color: "blue" | "sky" | "indigo" | "grey" };
const SERIES_VAR: Record<Series["color"], string> = {
  blue: "var(--color-chart-6-active)",
  sky: "var(--color-chart-4-active)",
  indigo: "var(--color-chart-9)",
  grey: "var(--color-text-tertiary)",
};
const SERIES_DOT: Record<Series["color"], string> = { blue: "bg-chart-6-active", sky: "bg-chart-4-active", indigo: "bg-chart-9", grey: "bg-text-tertiary" };

/** ChartCard's frame in blues; a grey series is always the dashed comparison. */
export function ChartCard({
  title,
  value,
  delta,
  caption,
  data,
  series,
  money = false,
  className = "h-[300px]",
}: {
  title: string;
  value: ReactNode;
  delta?: ReactNode;
  caption?: ReactNode;
  data: Record<string, string | number>[];
  series: Series[];
  money?: boolean;
  className?: string;
}) {
  const gid = useId();
  const max = Math.max(...data.flatMap((d) => series.map((s) => Number(d[s.key]) || 0)));
  const raw = (max * 1.1) / 3;
  const pow = Math.pow(10, Math.floor(Math.log10(raw || 1)));
  const step = [1, 2, 2.5, 3, 4, 5, 6, 8, 10].map((m) => m * pow).find((s) => s >= raw) ?? raw;
  const ticks = [0, step, step * 2, step * 3];
  const fmt = (v: number) => `${money ? "$" : ""}${Math.abs(v) >= 1000 ? `${+(v / 1000).toFixed(1)}k` : v}`;
  const first = series[0];
  return (
    <section className={cx("flex min-w-0 flex-col gap-6 rounded-2xl bg-background-secondary-default px-4 pt-4 pb-3", className, "max-lg:min-h-[320px]")}>
      <div className="flex w-full flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="text-body-medium text-text-secondary">{title}</p>
          <div className="flex items-center gap-2">
            <p className="text-title-1-medium whitespace-nowrap text-text-primary tabular-nums">{value}</p>
            {delta}
          </div>
          {caption && <p className="text-body-2-medium text-text-tertiary">{caption}</p>}
        </div>
        <dl className="flex shrink-0 flex-wrap items-center gap-4 text-body-2-medium text-text-secondary">
          {series.map((s) => (
            <div key={s.key} className="flex items-center gap-1.5">
              <span className={cx("size-2 rounded-full", SERIES_DOT[s.color])} aria-hidden />
              <dt>{tx(s.label)}</dt>
            </div>
          ))}
        </dl>
      </div>
      <div className="min-h-0 w-full flex-1">
        <ResponsiveContainer width="100%" height="100%">
          <ComposedChart data={data} margin={{ top: 10, right: 6, bottom: 0, left: 0 }}>
            <defs>
              <linearGradient id={gid} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor={SERIES_VAR[first.color]} stopOpacity={0.18} />
                <stop offset="100%" stopColor={SERIES_VAR[first.color]} stopOpacity={0} />
              </linearGradient>
            </defs>
            <YAxis width={44} domain={[0, ticks[3]]} ticks={ticks} interval={0} tickFormatter={fmt} tickLine={false} axisLine={false} tick={{ fontSize: 13, fill: "var(--color-text-tertiary)" }} />
            <XAxis dataKey="label" tickLine={false} axisLine={false} tickMargin={12} interval="preserveStartEnd" minTickGap={28} tick={{ fontSize: 13, fill: "var(--color-text-tertiary)" }} />
            <Tooltip
              cursor={{ stroke: "var(--color-chart-cursor)", strokeWidth: 1, strokeDasharray: "4 4" }}
              contentStyle={{ background: "var(--color-background-primary-default)", border: "1px solid var(--color-border-button-default)", borderRadius: 12, fontSize: 13 }}
              labelStyle={{ color: "var(--color-text-tertiary)" }}
            />
            <Area type="monotone" dataKey={first.key} stroke="none" fill={`url(#${gid})`} isAnimationActive={false} />
            {series.map((s) => (
              <Line
                key={s.key}
                type="monotone"
                dataKey={s.key}
                name={s.label}
                stroke={SERIES_VAR[s.color]}
                strokeWidth={s === first ? 2.5 : 2}
                strokeDasharray={s.color === "grey" ? "5 5" : undefined}
                dot={false}
                isAnimationActive={false}
              />
            ))}
          </ComposedChart>
        </ResponsiveContainer>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ table */

export type Column<T> = {
  id: string;
  label: string;
  cell: (row: T) => ReactNode;
  /** Sort value; the column is sortable when given. */
  sort?: (row: T) => number | string;
  num?: boolean;
  className?: string;
};

/** Rows drawn at a time; the rest come with "Show more" (a list of 2,000 accounts stays quick). */
const ROWS = 200;

/** A bulk action: onSelected gets the chosen rows' ids, then the selection clears. */
export type BulkAction = { label: string; onClick?: () => void; onSelected?: (ids: string[]) => void };

/**
 * One table: sortable headers (the data-table chevron), optional row select
 * with a bulk bar (actions + total price + one primary), an empty line, and
 * grey rows that a tool can't report (`muted`).
 */
export function DataTable<T extends { id: string }>({
  label,
  rows,
  columns,
  toolbar,
  selectable = false,
  bulk,
  bulkPrimary,
  bulkPrice,
  muted,
  mutedNote,
  empty = t("Nothing here yet"),
  minWidth = "min-w-[760px]",
  mobileCard,
}: {
  /** Phones: each row as a stacked card instead of the table. */
  mobileCard?: (row: T) => ReactNode;
  label: string;
  rows: T[];
  columns: Column<T>[];
  toolbar?: ReactNode;
  selectable?: boolean;
  bulk?: BulkAction[];
  /** The one primary for the selection, e.g. "Find emails for 3". */
  bulkPrimary?: (selected: T[]) => string;
  /** Total price for the selection, shown beside the primary. */
  bulkPrice?: (selected: T[]) => string;
  muted?: (row: T) => boolean;
  mutedNote?: string;
  empty?: string;
  minWidth?: string;
}) {
  const [sort, setSort] = useState<{ id: string; dir: "asc" | "desc" } | null>(null);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [upTo, setUpTo] = useState(ROWS);
  const sorted = useMemo(() => {
    const col = columns.find((c) => c.id === sort?.id);
    if (!col?.sort || !sort) return rows;
    return [...rows].sort((a, b) => {
      if (muted?.(a) !== muted?.(b)) return muted?.(a) ? 1 : -1;
      const x = col.sort!(a);
      const y = col.sort!(b);
      return (x < y ? -1 : x > y ? 1 : 0) * (sort.dir === "asc" ? 1 : -1);
    });
  }, [rows, columns, sort, muted]);
  const shown = sorted.length > upTo ? sorted.slice(0, upTo) : sorted;
  const selected = rows.filter((r) => sel.has(r.id));
  const allOn = rows.length > 0 && rows.every((r) => sel.has(r.id));

  return (
    <section className={cx("@container flex w-full flex-col overflow-hidden rounded-2xl bg-background-secondary-default", toolbar && "pt-2")}>
      {toolbar && <div className="flex w-full flex-wrap items-center gap-2 px-3 py-1">{toolbar}</div>}
      {selectable && selected.length > 0 && (
        <div className="mx-3 mt-2 flex flex-wrap items-center gap-2 rounded-2lg bg-background-secondary-default px-3 py-2 max-sm:fixed max-sm:inset-x-3 max-sm:bottom-3 max-sm:z-30 max-sm:mx-0 max-sm:bg-background-primary-default max-sm:p-3 max-sm:shadow-dropdown">
          <span className="text-body-medium text-text-primary">{t("{count} selected", { count: selected.length })}</span>
          <LinkButton size="small" onClick={() => setSel(new Set())}>
            {t("Clear")}
          </LinkButton>
          {bulk?.map((b) => (
            <Button key={b.label} size="small" variant="ghost" onClick={() => { if (b.onSelected) { b.onSelected(selected.map((r) => r.id)); setSel(new Set()); } else b.onClick?.(); }}>
              {tx(b.label)}
            </Button>
          ))}
          {bulkPrimary && (
            <div className="ms-auto flex items-center gap-2">
              {bulkPrice && <Money>{bulkPrice(selected)}</Money>}
              <Button size="small">{bulkPrimary(selected)}</Button>
            </div>
          )}
        </div>
      )}
      {mobileCard && (
        // Phone rows: a divided list inside the table's card, not cards inside a card (QA2).
        <div className="flex flex-col divide-y divide-border-table @lg:hidden">
          {shown.map((r) => (
            <div key={r.id} className={cx("px-3 py-2.5", muted?.(r) && "opacity-60")}>
              {mobileCard(r)}
            </div>
          ))}
        </div>
      )}
      {/* No gap above the header unless a toolbar sits there (QA2: an empty strip above "Biggest moves"). */}
      <div className={cx(toolbar && "mt-2", mobileCard && "hidden @lg:block")}>
        <Table aria-label={label} size="sm" selectionMode="none" className={minWidth}>
          <TableHeader>
            {[
              ...(selectable
                ? [
                    <TableColumn key="__sel" id="__sel" className="w-10">
                      <Checkbox
                        slot={null}
                        aria-label={t("Select all")}
                        isSelected={allOn}
                        isIndeterminate={selected.length > 0 && !allOn}
                        onChange={(v) => setSel(v ? new Set(rows.map((r) => r.id)) : new Set())}
                      />
                    </TableColumn>,
                  ]
                : []),
              ...columns.map((c, i) => (
                <TableColumn key={c.id} id={c.id} isRowHeader={i === 0} className={cx(c.className, c.num && NUM_CLASS)}>
                  {c.sort ? (
                    <button
                      type="button"
                      onClick={() => setSort({ id: c.id, dir: sort?.id === c.id && sort.dir === "desc" ? "asc" : "desc" })}
                      className="group/sort inline-flex h-5 cursor-pointer items-center gap-0.5 rounded-sm align-middle outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring"
                    >
                      {!c.num && c.label}
                      <ChevronSortDown
                        className={cx("-my-1 size-6 shrink-0 transition-[transform,color,opacity] duration-150", sort?.id === c.id && sort.dir === "asc" && "rotate-180", sort?.id === c.id ? "text-text-secondary" : "text-text-tertiary opacity-0 group-hover/sort:opacity-100 group-focus-visible/sort:opacity-100")}
                      />
                      {c.num && c.label}
                    </button>
                  ) : (
                    c.label
                  )}
                </TableColumn>
              )),
            ]}
          </TableHeader>
          <TableBody renderEmptyState={() => <TableEmpty>{tx(empty)}</TableEmpty>}>
            {shown.map((r) => {
              const m = muted?.(r);
              return (
                <TableRow key={r.id} id={r.id}>
                  {[
                    ...(selectable
                      ? [
                          <TableCell key="__sel">
                            <Checkbox
                              slot={null}
                              aria-label={t("Select row")}
                              isSelected={sel.has(r.id)}
                              onChange={(v) => {
                                const next = new Set(sel);
                                if (v) next.add(r.id);
                                else next.delete(r.id);
                                setSel(next);
                              }}
                            />
                          </TableCell>,
                        ]
                      : []),
                    ...columns.map((c, i) => (
                      <TableCell key={c.id} className={cx(c.className, c.num && NUM_CLASS, m && i > 0 && "text-text-tertiary")}>
                        {m && i > 0 && c.num ? (
                          <span className="text-text-tertiary">—</span>
                        ) : (
                          <>
                            {c.cell(r)}
                            {m && i === 0 && mutedNote && <span className="block text-caption-1-regular text-text-tertiary">{typeof mutedNote === "string" ? tx(mutedNote) : mutedNote}</span>}
                          </>
                        )}
                      </TableCell>
                    )),
                  ]}
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      </div>
      {shown.length < sorted.length && (
        <div className="px-3 py-2">
          <LinkButton size="small" onClick={() => setUpTo(upTo + ROWS)}>{t("Show {value1} more", { value1: Math.min(ROWS, sorted.length - shown.length) })}</LinkButton>
        </div>
      )}
    </section>
  );
}
