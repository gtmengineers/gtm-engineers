"use client";
import { t, tx, tn } from "@/lib/i18n";

// Things you watch or manage: competitors, journalists, campaigns, plays, buying groups, connections. Each card is the
// logo, the name and domain, what we track as small labelled lines with the latest activity, a watch switch and ⋯;
// clicking opens its ThingPage. The same data as a table stays one click away ("Compare in a table").
// Tables stay for what people work through row by row (lists, keywords, prompts, pages, drafts).
import { RiMore2Fill, RiTableLine } from "@remixicon/react";
import { useState, type ComponentType, type ReactNode } from "react";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { cx } from "@/components/agent-ui/utils/cx";
import { Logo } from "../logo";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
/** `open`: the line goes straight to that part of the thing's page (its tab). */
export type EntityFact = { icon: Icon; label: string; text: string; open?: () => void };
export type Entity = {
  id: string;
  name: string;
  /** The domain under the name (and where the logo comes from). */
  domain?: string;
  /** A grey line instead of a domain (a journalist's outlet, a campaign's channel). */
  sub?: string;
  /** A face or picture instead of the logo. */
  mark?: ReactNode;
  facts: EntityFact[];
  /** Watched / on. Leave out for things that can't be switched. */
  on?: boolean;
  /** Something wrong with the last run, with its fix ("Last read failed" · Try again $0.22). */
  problem?: { text: string; action: string; price?: string; onAction?: () => void; /** What the card says once the fix started. */ done?: string };
  menu?: { label: string; onSelect?: () => void }[];
};

export function EntityCards({ items, noun, onOpen, onTable, tableLabel = t("Compare in a table"), switchLabel = t("Watch") }: {
  items: Entity[];
  noun: [string, string];
  onOpen?: (e: Entity) => void;
  onTable?: () => void;
  tableLabel?: string;
  switchLabel?: string;
}) {
  const [on, setOn] = useState<Record<string, boolean>>(() => Object.fromEntries(items.map((e) => [e.id, e.on ?? true])));
  const [fixed, setFixed] = useState<Record<string, boolean>>({});
  return (
    <div className="flex flex-col gap-2" data-entity-cards>
      <ul className="grid grid-cols-1 gap-2 md:grid-cols-2">
        {items.map((e) => {
          const off = e.on !== undefined && !on[e.id];
          return (
            <li key={e.id} className="relative">
              <div role="button" tabIndex={0} aria-label={t("Open {value1}", { value1: e.name })} onClick={() => onOpen?.(e)} onKeyDown={(k) => { if (k.key === "Enter") onOpen?.(e); }}
                className={cx("flex h-full cursor-pointer flex-col gap-3 rounded-2xl bg-background-primary-default p-4 shadow-xs ring-1 ring-inset ring-black/5 outline-none transition-colors hover:bg-background-primary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring", off && "[&_[data-facts]]:grayscale [&_[data-facts]]:opacity-70")}>
                <div className="flex items-center gap-3 pe-24">
                  {e.mark ?? <Logo name={e.name} domain={e.domain} size={36} />}
                  <div className="flex min-w-0 flex-col">
                    <span className="truncate text-[15px] leading-5 font-medium text-text-primary">{e.name}</span>
                    {(e.domain || e.sub) && <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{e.sub ?? e.domain}</span>}
                  </div>
                </div>
                <ul data-facts className="flex flex-col gap-1.5">
                  {e.facts.map((f) => (
                    <li key={f.label} className="flex min-w-0 items-center gap-2 text-[13px] leading-[18px]">
                      <f.icon className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
                      {f.open
                        ? <button type="button" aria-label={`${f.label}: ${f.text}`} onClick={(k) => { k.stopPropagation(); f.open!(); }} className="flex min-w-0 cursor-pointer items-center gap-2 text-start hover:underline"><span className="shrink-0 text-text-secondary">{tx(f.label)}</span><span className="text-text-tertiary">·</span><span className="min-w-0 truncate text-text-primary">{f.text}</span></button>
                        : <><span className="shrink-0 text-text-secondary">{tx(f.label)}</span><span className="text-text-tertiary">·</span><span className="min-w-0 truncate text-text-primary">{f.text}</span></>}
                    </li>
                  ))}
                </ul>
                {e.problem && !fixed[e.id] && (
                  <div className="flex items-center gap-2 border-t border-separator-border pt-2 text-[13px] leading-[18px]">
                    <span className="min-w-0 flex-1 text-text-secondary">{tx(e.problem.text)}</span>
                    <button type="button" onClick={(k) => { k.stopPropagation(); e.problem!.onAction?.(); setFixed((x) => ({ ...x, [e.id]: true })); }}
                      className="flex h-8 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11">
                      {tx(e.problem.action)}{e.problem.price && <span className="text-[12px] text-text-tertiary tabular-nums">{e.problem.price}</span>}
                    </button>
                  </div>
                )}
                {e.problem && fixed[e.id] && <p className="border-t border-separator-border pt-2 text-[13px] leading-[18px] text-text-secondary">{e.problem.done ? tx(e.problem.done) : t("Reading again · ready in about a minute")}</p>}
              </div>
              <div className="absolute end-3 top-3 flex items-center gap-1">
                {e.on !== undefined && <Switch size="sm" aria-label={t("{action} {name}", { action: tx(switchLabel), name: e.name })} isSelected={!!on[e.id]} onChange={(v) => setOn((x) => ({ ...x, [e.id]: v }))} />}
                <Dropdown>
                  <DropdownTrigger aria-label={t("More for {value1}", { value1: e.name })} className="flex size-8 cursor-pointer items-center justify-center rounded-full text-foreground-icon-tertiary hover:bg-background-secondary-hover max-lg:size-11"><RiMore2Fill className="size-4" aria-hidden /></DropdownTrigger>
                  <DropdownPopover aria-label={t("{value1} actions", { value1: e.name })} placement="bottom end" variant="compact" className="w-48">
                    <DropdownItem onSelect={() => onOpen?.(e)}>{t("Open")}</DropdownItem>
                    {(e.menu ?? []).map((m) => <DropdownItem key={m.label} onSelect={m.onSelect}>{tx(m.label)}</DropdownItem>)}
                  </DropdownPopover>
                </Dropdown>
              </div>
            </li>
          );
        })}
      </ul>
      {onTable && (
        <button type="button" onClick={onTable} className="flex h-9 cursor-pointer items-center gap-1.5 self-start rounded-lg px-2 text-body-medium text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary max-lg:h-11">
          <RiTableLine className="size-4" aria-hidden />{tx(tableLabel)}<span className="text-text-tertiary tabular-nums">{tn(items.length, "{count} {noun}", "{count} {noun}", { noun: tx(items.length === 1 ? noun[0] : noun[1]) })}</span>
        </button>
      )}
    </div>
  );
}
