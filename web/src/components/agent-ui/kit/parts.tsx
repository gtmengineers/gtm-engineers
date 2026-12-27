"use client";
import { t, tx } from "@/lib/i18n";


import { RiCheckLine, RiLinksLine, RiSearchLine } from "@remixicon/react";
import type { ComponentType, ReactNode } from "react";
import type { Key } from "react-aria-components";

import { Button } from "@/components/agent-ui/base/buttons/button";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { ComboBox, ComboBoxItem } from "@/components/agent-ui/base/combobox/combobox";
import { Drawer, DrawerBody, DrawerFooter, DrawerHeader } from "@/components/agent-ui/base/drawer/drawer";
import { InputBase } from "@/components/agent-ui/base/input/input";
import { Tab, TabList, TabPanel, Tabs } from "@/components/agent-ui/base/tabs/tabs";
import { cx } from "@/components/agent-ui/utils/cx";

import { SourceTag } from "./status";

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/* ------------------------------------------------------------- step tabs */

export type StepDef = { id: string; label: string; done?: boolean; content: ReactNode };

/** A MAKE flow: numbered tabs, a check on the steps that are done. */
export function StepTabs({ steps, defaultStep, label = t("Steps") }: { steps: StepDef[]; defaultStep?: string; label?: string }) {
  return (
    <Tabs defaultSelectedKey={defaultStep ?? steps[0].id} className="min-w-0">
      <TabList aria-label={label}>
        {steps.map((s, i) => (
          <Tab key={s.id} id={s.id} icon={s.done ? RiCheckLine : undefined}>
            {`${i + 1} ${s.label}`}
          </Tab>
        ))}
      </TabList>
      {steps.map((s) => (
        <TabPanel key={s.id} id={s.id} className="pt-4">
          {s.content}
        </TabPanel>
      ))}
    </Tabs>
  );
}

/* ------------------------------------------------------------- picker */

export type PickItem = { id: string; src: string; title: string; meta: string; tags?: ReactNode };

/**
 * Pick-several grid: whole images in a masonry of columns, the checkbox in
 * the caption, and the picked state drawn INSIDE the card (border, never an
 * outside ring that a scroll edge can clip).
 */
export function PickerGrid({ items, picked, onToggle, columns = "columns-3" }: { items: PickItem[]; picked: Set<string>; onToggle: (id: string) => void; columns?: string }) {
  return (
    <div className={cx("gap-3", columns)}>
      {items.map((it) => {
        const on = picked.has(it.id);
        return (
          <div
            key={it.id}
            onClick={() => onToggle(it.id)}
            className={cx(
              "mb-3 flex break-inside-avoid cursor-pointer flex-col gap-2 rounded-2xl border-2 bg-background-secondary-default p-2 transition-colors hover:bg-background-secondary-hover",
              on ? "border-accent-500" : "border-transparent",
            )}
          >
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={it.src} alt="" className="w-full rounded-xl bg-background-tertiary-default" loading="lazy" />
            <div className="flex min-w-0 items-start gap-2 px-1 pb-1">
              <span onClick={(e) => e.stopPropagation()} className="pt-0.5">
                <Checkbox aria-label={t("Pick {value1}", { value1: it.title })} isSelected={on} onChange={() => onToggle(it.id)} />
              </span>
              <div className="flex min-w-0 flex-1 flex-col gap-1">
                <span className="truncate text-body-2-medium text-text-primary">{it.title}</span>
                <div className="flex items-center gap-1.5">
                  <span className="min-w-0 flex-1 truncate text-caption-1-regular text-text-tertiary">{it.meta}</span>
                  {it.tags}
                </div>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
}

/* ------------------------------------------------------------- filters */

/** Several picks shown as removable chips, with search (BoardUI's ComboBox, multiple). */
export function MultiSelect({ label, options, value, onChange, placeholder = t("Add") }: { label: string; options: string[]; value: string[]; onChange: (v: string[]) => void; placeholder?: string }) {
  return (
    <ComboBox label={label} size="small" selectionMode="multiple" placeholder={placeholder} value={value} onChange={(v) => onChange((v as Key[]).map(String))}>
      {options.map((o) => (
        <ComboBoxItem key={o} id={o} textValue={o}>
          {o}
        </ComboBoxItem>
      ))}
    </ComboBox>
  );
}

/** Search + filters + a count, above a table or grid. */
export function FilterBar({ query, onQuery, children, count }: { query: string; onQuery: (q: string) => void; children?: ReactNode; count?: ReactNode }) {
  return (
    <div className="flex w-full flex-wrap items-center gap-2">
      <InputBase
        aria-label={t("Search")}
        placeholder={t("Search")}
        leadingIcon={RiSearchLine}
        value={query}
        onChange={(e) => onQuery(e.target.value)}
        fieldClassName="w-[180px] rounded-full bg-background-secondary-default"
        className="text-body-medium"
      />
      {children}
      {count && <span className="ms-auto text-body-2-regular text-text-tertiary">{count}</span>}
    </div>
  );
}

/* ------------------------------------------------------------- empty + connect */

export function EmptyState({ icon: Icon, title, hint, action }: { icon: IconComponent; title: ReactNode; hint?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-2xl bg-background-secondary-default px-4 py-12 text-center">
      <span className="flex items-center rounded-md bg-stat-card-icon-background p-1.5">
        <Icon className="size-5 shrink-0 text-foreground-icon-primary" aria-hidden />
      </span>
      <div className="flex flex-col gap-0.5">
        <p className="text-body-medium text-text-primary">{title}</p>
        {hint && <p className="text-body-2-regular text-text-tertiary">{typeof hint === "string" ? tx(hint) : hint}</p>}
      </div>
      {action}
    </div>
  );
}

/** A connection asked for at the step that needs it. */
export function ConnectState({ tool, why, onConnect }: { tool: string; why: ReactNode; onConnect?: () => void }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-2xl bg-background-secondary-default p-4">
      <span className="flex items-center rounded-md bg-stat-card-icon-background p-1.5">
        <RiLinksLine className="size-5 shrink-0 text-foreground-icon-primary" aria-hidden />
      </span>
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="text-body-medium text-text-primary">{t("{tool} isn't connected", { tool })}</span>
        <span className="text-body-2-regular text-text-tertiary">{typeof why === "string" ? tx(why) : why}</span>
      </div>
      <Button variant="ghost">{t("Not now")}</Button>
      <Button onClick={onConnect}>{t("Connect {tool}", { tool })}</Button>
    </div>
  );
}

/* ------------------------------------------------------------- evidence drawer */

/**
 * "Why": the rule, the evidence (each with its source), and a footer that
 * never clips: the wide drawer, a secondary and one primary.
 */
export function EvidenceDrawer({
  open,
  onClose,
  title,
  description,
  rule,
  check,
  evidence,
  secondary,
  primary,
  onPrimary,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  rule: ReactNode;
  check?: ReactNode;
  evidence: { what: string; when: string; source: string }[];
  secondary?: string;
  primary: string;
  onPrimary?: () => void;
}) {
  return (
    <Drawer isOpen={open} onOpenChange={(o) => !o && onClose()} size="lg" aria-label={title}>
      <DrawerHeader title={title} description={description} />
      <DrawerBody className="flex flex-col gap-4">
        <div className="flex flex-col gap-1 rounded-2lg bg-background-secondary-default p-3">
          <p className="text-body-2-regular text-text-tertiary">{t("The rule")}</p>
          <p className="text-body-medium text-text-primary">{typeof rule === "string" ? tx(rule) : rule}</p>
          {check && <p className="text-body-2-regular text-text-secondary">{typeof check === "string" ? tx(check) : check}</p>}
        </div>
        <div className="flex flex-col gap-2">
          <p className="text-body-2-medium text-text-secondary">{t("The evidence")}</p>
          {evidence.map((e) => (
            <div key={e.what} className="flex items-start gap-3 rounded-2lg bg-background-inner-default p-2.5 shadow-card">
              <div className="flex min-w-0 flex-1 flex-col">
                <span className="text-body-medium text-text-primary">{e.what}</span>
                <span className="text-body-2-regular text-text-tertiary">{e.when}</span>
              </div>
              <SourceTag>{e.source}</SourceTag>
            </div>
          ))}
        </div>
      </DrawerBody>
      <DrawerFooter>
        {secondary && <Button variant="secondary">{typeof secondary === "string" ? tx(secondary) : secondary}</Button>}
        <Button onClick={onPrimary}>{typeof primary === "string" ? tx(primary) : primary}</Button>
      </DrawerFooter>
    </Drawer>
  );
}
