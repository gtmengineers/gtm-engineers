"use client";
// One tool in Connections: its logo, name, one line on what it brings and one button, as a card in a gallery. The same
// piece is a plain row elsewhere (Get set up › Ad accounts). A connected one says so in green and comes first.
import { createContext, useContext, useState, type ReactNode } from "react";
import type { DataTool } from "@/contracts/frame";
import { cx } from "@/components/agent-ui/utils/cx";
import { logoFile } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { runAction, useView } from "@/lib/data/hooks";
import { msg, t, tx } from "@/lib/i18n";
import { Row, ToolLogo } from "./ui";

/** Inside the gallery; `late`: past the first few, shown with Show more (a connected one always shows). */
const Gallery = createContext<{ late: boolean } | null>(null);
export const useInGallery = () => useContext(Gallery) !== null;
export function InGallery({ late = false, children }: { late?: boolean; children: ReactNode }) { return <Gallery.Provider value={{ late }}>{children}</Gallery.Provider>; }

/** Our own logo file; else the picture given; else its initials. */
export function Mark({ name, src, size = 36 }: { name: string; src?: string | null; size?: number }) {
  const [bad, setBad] = useState(false);
  if (logoFile(name) || !src || bad) return <ToolLogo name={name} size={size} />;
  return <span aria-hidden className="inline-flex shrink-0 items-center justify-center overflow-hidden rounded-lg bg-white ring-1 ring-inset ring-black/8 dark:ring-white/10" style={{ width: size, height: size }}>
    <img src={src} alt="" width={size} height={size} loading="lazy" referrerPolicy="no-referrer" onError={() => setBad(true)} className="size-[72%] object-contain" /></span>;
}

export const OnDot = () => <span aria-hidden className="me-1.5 inline-block size-2 shrink-0 rounded-full bg-green-500 align-middle" />;

export function ToolTile({ name, logo, src, line, on = false, busy = false, children, foot, below }: { name: string; logo?: string; src?: string | null; line?: ReactNode; on?: boolean; /** Mid-way (signing in, a choice to make): never tucked away. */ busy?: boolean; children?: ReactNode; /** Always there (how often it updates). */ foot?: ReactNode; /** Opened: a form, a choice. The card takes the whole width. */ below?: ReactNode }) {
  const g = useContext(Gallery);
  const said = on ? <><OnDot />{line ?? t("Connected")}</> : line;
  if (!g) return <><Row className={below ? "border-b-0" : undefined} label={<span className="flex items-center gap-2"><Mark name={logo ?? name} src={src} size={24} />{name}</span>} sub={said}>{children}</Row>{below}</>;
  return (
    <div data-tile={name} data-on={on || undefined} className={cx("min-w-0 flex-col gap-2.5 rounded-2xl bg-background-secondary-default p-3.5", g.late && !on && !busy && !below ? "hidden" : "flex", on && "-order-1", !!below && "col-span-full")}>
      <div className="flex min-h-9 items-center justify-between gap-2"><Mark name={logo ?? name} src={src} /><span className="flex min-w-0 flex-wrap items-center justify-end gap-1">{children}</span></div>
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="truncate text-body-medium text-text-primary">{name}</span>
        {said && <span className={cx("text-body-2-regular", on ? "text-text-secondary" : "text-text-tertiary", typeof line === "string" && !on && "line-clamp-2")}>{said}</span>}
      </div>
      {foot}
      {below}
    </div>
  );
}

const EVERY: [number, string][] = [[60, msg("Updates every hour")], [360, msg("Updates every 6 hours")], [720, msg("Updates every 12 hours")], [1440, msg("Updates every 24 hours")]];
/** How often a tool is updated. An older choice (2 days, a week) shows as it is until another is picked. */
export function Every({ x }: { x: Pick<DataTool, "id" | "name" | "every"> }) {
  const [picked, setPicked] = useState<number>();
  const now = picked ?? x.every ?? 1440;
  const pick = async (m: number) => {
    setPicked(m);
    try { await runAction("frame.dataEvery", { id: x.id, minutes: m }); }
    catch (e) { setPicked(undefined); toast(t("Couldn't change it"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
  };
  const older = EVERY.some(([m]) => m === now) ? [] : [[now, now % 1440 ? t("Updates every {count} hours", { count: Math.round(now / 60) }) : t("Updates every {count} days", { count: now / 1440 })] as [number, string]];
  return (
    <select aria-label={t("How often {name} is updated", { name: x.name })} value={now} onChange={(e) => void pick(Number(e.target.value))}
      className="h-8 max-w-full cursor-pointer self-start rounded-lg bg-background-primary-default px-2 text-body-2-regular text-text-secondary outline-none ring-1 ring-border-button-default focus-visible:ring-2 focus-visible:ring-accent-500 max-lg:min-h-11">
      {[...older, ...EVERY].map(([m, l]) => <option key={m} value={m}>{tx(l)}</option>)}
    </select>
  );
}
/** The same choice on the tool's own card, once the warehouse keeps it. */
export function EveryOf({ name }: { name: string }) {
  const x = useView("frame.data").data?.rows.find((r) => r.name === name || r.name === `Google ${name}`);
  return x?.every ? <Every x={x} /> : null;
}
