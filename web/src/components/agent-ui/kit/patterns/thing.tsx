"use client";
import { t, tx } from "@/lib/i18n";

// Pattern 4 · A thing's own page (a competitor, a keyword, a page, an account, a person): the header (logo or face,
// name, one grey line, actions), every section as a tab (no More), each tab's content below. It lives in the
// frame's right panel and expands to full screen like any artifact; tables inside are the shared table.
import { RiArrowRightSLine } from "@remixicon/react";
import { Children, useEffect, useRef, useState, type ReactNode } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { tabIndexFor, tabKeys } from "../a11y";

export type ThingTab = { id: string; label: string; content: ReactNode | ((go: (tab: string) => void) => ReactNode) };
export type ThingPageProps = {
  title: string;
  sub?: string;
  /** A logo or a face in front of the name. */
  mark?: ReactNode;
  /** Buttons on the right of the header (Track it, Run…). */
  actions?: ReactNode;
  tabs: ThingTab[];
  initialTab?: string;
};

// Every section is in the tab row: no More menu. When they
// don't fit the panel the row scrolls sideways with a fade on the side that has more; full width shows them all.
export function ThingPage({ title, sub, mark, actions, tabs, initialTab }: ThingPageProps) {
  const [on, setOn] = useState(initialTab ?? tabs[0]?.id);
  const row = useRef<HTMLDivElement>(null);
  const [fade, setFade] = useState({ l: false, r: false });
  const measure = () => { const el = row.current; if (!el) return; setFade({ l: el.scrollLeft > 2, r: el.scrollLeft + el.clientWidth < el.scrollWidth - 2 }); };
  useEffect(() => { measure(); const el = row.current; if (!el) return; const ro = new ResizeObserver(measure); ro.observe(el); return () => ro.disconnect(); }, []);
  const go = (id: string) => { setOn(id); requestAnimationFrame(() => row.current?.querySelector<HTMLElement>(`[data-tab="${id}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" })); };
  const tab = "flex h-8 shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 text-body-medium whitespace-nowrap transition-colors outline-none max-lg:h-11";
  const mask = fade.l && fade.r ? "[mask-image:linear-gradient(to_right,transparent,black_24px,black_calc(100%-24px),transparent)]" : fade.r ? "[mask-image:linear-gradient(to_right,black_calc(100%-24px),transparent)]" : fade.l ? "[mask-image:linear-gradient(to_right,transparent,black_24px)]" : "";
  const current = tabs.find((t) => t.id === on)?.content;
  return (
    <div className="flex min-h-0 flex-col gap-3" data-thing>
      <div className="flex flex-wrap items-center gap-3">
        {mark}
        <div className="flex min-w-0 flex-1 flex-col">
          <h2 className="truncate text-[16px] leading-6 font-semibold text-text-primary">{title}</h2>
          {sub && <p className="truncate text-[13px] leading-[18px] text-text-tertiary">{sub}</p>}
        </div>
        {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
      </div>
      <div ref={row} role="tablist" aria-label={title} onScroll={measure} onKeyDown={tabKeys} className={cx("flex min-w-0 gap-0.5 overflow-x-auto [scrollbar-width:none]", mask)}>
        {tabs.map((item, i) => <button key={item.id} data-tab={item.id} type="button" role="tab" aria-selected={on === item.id} tabIndex={tabIndexFor(on === item.id, i === 0, tabs.some((x) => x.id === on))} onClick={() => go(item.id)} className={cx(tab, on === item.id ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(item.label)}</button>)}
      </div>
      {/* Keyed by tab: each tab's table starts from its own rows, never the last tab's state. */}
      <div key={on} className="min-h-0">{typeof current === "function" ? current(go) : current}</div>
    </div>
  );
}

/** A section header the BoardUI Marketplace way: the title and its quiet meta above the card, "View all ›" on the same
 *  line, right-aligned to the card's edge. Used by ThingSection and Flows › Discover. */
export function SectionHeader({ title, meta, onAll }: { title: string; meta?: string; onAll?: () => void }) {
  return (
    <div className="flex min-h-8 items-baseline gap-2 ps-2 pt-1.5">
      <h3 className="shrink-0 text-[14px] leading-5 font-medium text-text-primary">{title}</h3>
      {meta && <span className="min-w-0 truncate text-[14px] leading-5 text-text-tertiary tabular-nums">· {meta}</span>}
      {onAll && <button type="button" onClick={onAll} className="ms-auto flex shrink-0 cursor-pointer items-center gap-0.5 self-center text-[14px] leading-5 font-medium text-text-secondary hover:text-text-primary max-lg:min-h-11"><span className="px-0.5">{t("View all")}</span><RiArrowRightSLine className="size-4" aria-hidden /></button>}
    </div>
  );
}

/** One short section of a thing's Overview: the header above, the card below holding only the rows. */
export function ThingSection({ title, count, onAll, note, children }: { title: string; count?: string; onAll?: () => void; note?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <SectionHeader title={title} meta={count} onAll={onAll} />
      {/* Nothing to list ("none running"): the header says it, no empty card. */}
      {(Children.count(children) > 0 || note) && <div className="rounded-xl bg-background-primary-default px-3 py-1 ring-1 ring-inset ring-black/5">
        {Children.count(children) > 0 && <ul className="flex flex-col">{children}</ul>}
        {note && <p className={cx("py-2 text-[13px] leading-[18px] text-text-tertiary", Children.count(children) > 0 && "border-t border-separator-border")}>{note}</p>}
      </div>}
    </section>
  );
}
/** A 32px line in a ThingSection: the text, an optional quiet value on the right. */
export function ThingLine({ children, value }: { children: ReactNode; value?: ReactNode }) {
  return <li className="flex min-h-8 min-w-0 items-center gap-2 text-[13px] leading-[18px]"><span className="min-w-0 flex-1 truncate text-text-primary">{children}</span>{value !== undefined && <span className="shrink-0 text-text-tertiary tabular-nums">{value}</span>}</li>;
}
