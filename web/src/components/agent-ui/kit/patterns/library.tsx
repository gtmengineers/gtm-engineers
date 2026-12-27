"use client";
import { runAction } from "@/lib/data/hooks";
import { t, msg, tx } from "@/lib/i18n";

// Pattern 1 · Library: saved things, one click from the sidebar (Library, under Work), whichever agent made them.
// Full screen, tabs Lists · Accounts · People · Keywords · AI prompts · Pages · Creatives (the rest under More); each
// item opens in the shared table. Agents fill it with addLibraryItems() (registry.ts).
import { RiArrowDownSLine, RiArrowLeftSLine } from "@remixicon/react";
import { useContext, useState } from "react";
import { useRouter } from "next/navigation";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { cx } from "@/components/agent-ui/utils/cx";
import { tabIndexFor, tabKeys } from "../a11y";
import { ClayTable } from "../table/table";
import { LIBRARY_KINDS, libraryItem, type LibraryKind } from "./registry";
import { FrameResolveContext, landingPanels, useFrame } from "../frame";
import { Logo } from "../logo";
import type { LibraryIndexRow } from "@/contracts/frame";
import { ScheduleEditor, scheduleLine } from "./schedule";
import type { ListId, Params, TablePage } from "@/contracts/shape";
import { cellText, type TableSpec } from "../table/types";
import { useAction, useList, useView } from "@/lib/data/hooks";
import { Loaded } from "./loaded";
import { whenLine } from "@/lib/playbooks";
import { AGENT_NAMES } from "@/lib/any-goal";

export function LibraryView({ initial: asked }: { initial?: string }) {
  // "Scheduled" became "Schedules & triggers": old links still land there.
  const initial = asked === "Scheduled" ? SCHED : asked;
  // The index endpoint lists every saved thing with its count (frame.library), whichever agent made it; the
  // registry only adds each item's UI extras (views, bulk actions) when it opens.
  const index = useView("frame.library").data;
  const entries = index?.rows ?? [];
  const kinds = [...LIBRARY_KINDS, ...[...new Set(entries.map((i) => i.kind))].filter((k) => !(LIBRARY_KINDS as readonly string[]).includes(k))] as LibraryKind[];
  const find = (id?: string) => (id ? entries.find((e) => e.id === id) : undefined);
  const [kind, setKind] = useState<LibraryKind>(initial && kinds.includes(initial) ? initial : kinds.find((k) => entries.some((e) => e.kind === k)) ?? kinds[0]!);
  const [open, setOpen] = useState<string | undefined>(initial && (libraryItem(initial) || find(initial)) ? initial : undefined);
  const { openArtifact } = useFrame();
  const resolve = useContext(FrameResolveContext);
  const router = useRouter();
  const reg = open ? libraryItem(open) : undefined;
  const entry = find(open);
  const item = reg ?? (entry?.list ? { id: entry.id, kind: entry.kind, list: entry.list, params: entry.params, decorate: undefined, table: undefined } : undefined);
  // An item that is its own panel (a competitor, landing pages, a schedule) opens here, with the way back to the Library.
  const inner = !reg && entry?.open && !entry.open.startsWith("/") ? resolve(entry.open) : null;
  if (inner) {
    return (
      <div className="flex h-full min-h-0 flex-col gap-2" data-library-item>
        <button type="button" onClick={() => setOpen(undefined)} className="flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-body-medium text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Library ·")} {tx(entry!.kind)}</button>
        <div className="min-h-0 flex-1 overflow-y-auto @container">{inner.content}</div>
      </div>
    );
  }
  if (reg?.view) {
    return (
      <div className="flex h-full min-h-0 flex-col gap-2" data-library-item>
        <button type="button" onClick={() => setOpen(undefined)} className="flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-body-medium text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Library ·")} {tx(reg.kind)}</button>
        <div className="min-h-0 flex-1 overflow-y-auto @container">{reg.view()}</div>
      </div>
    );
  }
  if (item?.list || item?.table) {
    return (
      <div className="flex h-full min-h-0 flex-col gap-2" data-library-item>
        <button type="button" onClick={() => setOpen(undefined)} className="flex w-fit cursor-pointer items-center gap-1 rounded-lg px-2 py-1 text-body-medium text-text-secondary hover:bg-background-secondary-hover"><RiArrowLeftSLine className="size-4" aria-hidden />{t("Library ·")} {tx(item.kind)}</button>
        <div className="min-h-0 flex-1">{item.list ? (reg?.display === "cards" ? <div className="@container h-full overflow-y-auto"><ListCards key={item.id} list={item.list} params={item.params} /></div> : <ListTable key={item.id} list={item.list} params={item.params} decorate={item.decorate} />) : <ClayTable key={item.id} spec={item.table!()} />}</div>
      </div>
    );
  }
  // Six tabs; Pages, Creatives, Schedules & triggers and any kind an agent adds sit under More.
  const shown = kinds.slice(0, 6);
  const rest = kinds.slice(6);
  const list = entries.filter((e) => e.kind === kind);
  const tab = "flex h-9 shrink-0 cursor-pointer items-center gap-1 rounded-full px-3 text-body-medium whitespace-nowrap max-lg:h-11";
  return (
    <div className="flex flex-col gap-4" data-library>
      <div role="tablist" aria-label={t("Kinds")} onKeyDown={tabKeys} className="flex min-w-0 flex-wrap gap-1">
        {shown.map((k, i) => <button key={k} type="button" role="tab" aria-selected={k === kind} tabIndex={tabIndexFor(k === kind, i === 0, shown.includes(kind))} onClick={() => setKind(k)} className={cx(tab, k === kind ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(k)}<span className="text-text-tertiary tabular-nums">{(k === SCHED ? index?.summary.schedules ?? 0 : index?.summary.byKind[k] ?? 0) || ""}</span></button>)}
        {rest.length > 0 && (
          <Dropdown>
            <DropdownTrigger className={cx(tab, rest.includes(kind) ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{rest.includes(kind) ? tx(kind) : t("More")}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
            <DropdownPopover aria-label={t("More")} placement="bottom start" className="w-52">{rest.map((k) => <DropdownItem key={k} selected={k === kind} onSelect={() => setKind(k)}>{tx(k)}</DropdownItem>)}</DropdownPopover>
          </Dropdown>
        )}
      </div>
      {kind === SCHED ? <ScheduledRows kind={kind} onOpen={openArtifact} onPage={(href) => router.push(href)} /> : (kind === "Pages" && landingPanels()?.PagesTab ? (() => { const P = landingPanels()!.PagesTab; return <P />; })() : kind === "Competitors" ? <CompetitorCards list={list} onOpen={(i) => setOpen(i.id)} onAdd={() => openArtifact("company:competitors")} /> : <LibraryRows kind={kind} list={list} onOpen={(i) => (i.open?.startsWith("/") ? router.push(i.open) : i.open && !resolve(i.open) ? openArtifact(i.open) : setOpen(i.id))} />)}
    </div>
  );
}

/** An agent's schedules as a page: every schedule it owns, each row opens its editor (pattern 5). */
export function SchedulesView({ agent }: { agent?: string }) {
  const list = useView("frame.schedules", agent ? { agent } : undefined).data?.rows ?? [];
  const save = useAction("frame.updateSchedule"), run = useAction("frame.runSchedule"), pay = useAction("frame.scheduleBudget");
  return (
    <div className="flex flex-col gap-3" data-schedules>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3">
        {list.map((s) => <ScheduleEditor key={s.id} id={s.id} name={s.name} price={s.price} value={s.value} nextAt={s.nextAt} tz={s.tz} agent={s.agent} readOnly={s.readOnly} onChange={(value) => save.run({ id: s.id, value })} onRunNow={() => run.run({ id: s.id })} onSkip={(undo) => runAction("frame.skipSchedule", { id: s.id, undo })} payFrom={s.payFrom} onPayFrom={(budgetId) => { void pay.run({ id: s.id, budgetId }); }} />)}
        {list.length === 0 && <p className="py-8 text-center text-body-regular text-text-tertiary">{t("Nothing scheduled yet.")}</p>}
      </div>
    </div>
  );
}

/** A table endpoint drawn as cards (posts, issues): the first text column whole as the title, a pick column as the
 *  status chip and its tabs, the rest one quiet line. Same data and endpoint as the table, so both apps agree. */
export function ListCards({ list, params }: { list: ListId; params?: Params }) {
  const q = useList(list, { params });
  const [tab, setTab] = useState<string>(msg("All")); const [find, setFind] = useState("");
  return <Loaded q={q}>{(d) => {
    const page = d as unknown as TablePage; const cols = page.summary.columns;
    const title = cols.find((c) => c.kind === "text" || c.kind === "url") ?? cols[0]!;
    const chip = cols.find((c) => c.kind === "pick" && c.id !== title.id);
    const rest = cols.filter((c) => c.id !== title.id && c.id !== chip?.id);
    const rows = page.rows.filter((r) => !r.archived);
    const states = chip ? [...new Set(rows.map((r) => cellText(r.cells[chip.id])).filter(Boolean))] : [];
    const shown = rows.filter((r) => (tab === "All" || cellText(r.cells[chip!.id]) === tab) && (!find || JSON.stringify(r.cells).toLowerCase().includes(find.toLowerCase())));
    return (
      <div className="flex flex-col gap-3" data-library-cards>
        <div className="flex flex-wrap items-center gap-2">
          <input type="search" aria-label={t("Find {value1}", { value1: page.summary.noun[1] })} placeholder={t("Find {value1}", { value1: page.summary.noun[1] })} value={find} onChange={(e) => setFind(e.target.value)} className="h-9 min-w-0 flex-1 basis-48 rounded-full bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
          {states.length > 1 && <span role="group" aria-label={t("Filter")} className="flex gap-1 overflow-x-auto">{[msg("All"), ...states].map((item) => <button key={item} type="button" aria-pressed={item === tab} onClick={() => setTab(item)} className={cx("h-9 shrink-0 cursor-pointer rounded-full px-3 text-body-medium max-lg:h-11", item === tab ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(item)}{item !== "All" && <span className="ms-1 text-text-tertiary">{rows.filter((r) => cellText(r.cells[chip!.id]) === item).length}</span>}</button>)}</span>}
        </div>
        <div className="grid grid-cols-1 gap-3 @xl:grid-cols-2 @4xl:grid-cols-3">
          {shown.map((r) => (
            <article key={r.id} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-4">
              <div className="flex items-start gap-2">
                <h3 className="min-w-0 flex-1 text-body-medium text-text-primary [overflow-wrap:anywhere]">{cellText(r.cells[title.id]) || t("Untitled")}</h3>
                {chip && cellText(r.cells[chip.id]) && <span className="shrink-0 rounded-full bg-background-primary-default px-2 py-0.5 text-caption-1-medium text-text-secondary ring-1 ring-border-button-default">{cellText(r.cells[chip.id])}</span>}
              </div>
              <p className="text-body-2-regular text-text-tertiary">{rest.map((c) => [c, cellText(r.cells[c.id])] as const).filter(([, v]) => v && v !== "—").map(([c, v]) => (c.num ? `${c.label} ${/^\d{4,}$/.test(v) ? Number(v).toLocaleString("en-US") : v}` : v)).join(" · ")}</p>
            </article>
          ))}
        </div>
        {shown.length === 0 && <p className="py-8 text-center text-body-regular text-text-tertiary">{rows.length ? t("No {value1} match", { value1: page.summary.noun[1] }) : t("No {value1} yet", { value1: page.summary.noun[1] })}</p>}
      </div>
    );
  }}</Loaded>;
}

// Blank rows only where typing one in means something and it's kept (a list that saves what you add, like keywords).
const blankOff = (s: TableSpec): TableSpec => (s.addMany ? s : { ...s, blankRows: false });

/** A table endpoint drawn as the shared table: columns and the first page from the list's contract (TablePage). */
export function ListTable({ list, params, decorate, fit }: { list: ListId; params?: Params; decorate?: (s: TableSpec) => TableSpec; fit?: boolean }) {
  const q = useList(list, { params });
  return <Loaded q={q}>{(d) => <ClayTable spec={blankOff((decorate ?? ((x: TableSpec) => x))(tableSpecOf(d as unknown as TablePage, fit)))} />}</Loaded>;
}
/** The shared table's spec for a TablePage (the first column is the record's title). */
export function tableSpecOf(d: TablePage, fit?: boolean): TableSpec {
  const s = d.summary;
  return { name: s.name, noun: s.noun, total: s.total, columns: s.columns, rows: d.rows, views: [{ id: "all", label: t("All {noun}", { noun: tx(s.noun[1]) }) }], title: (r) => ({ title: String(r.cells[s.columns[0]?.id ?? ""] ?? "") }), fit };
}

type LibRow = { id: string; name: string; by: string; rows: number; updated: string; open?: string; /** A second line under the name (a trigger's When). */ sub?: string };
function LibraryRows({ kind, list, onOpen }: { kind: string; list: LibRow[]; onOpen: (i: LibRow) => void }) {
  return (
        <div className="overflow-hidden rounded-2xl bg-background-primary-default ring-1 ring-inset ring-border-table">
          <div className="grid grid-cols-[minmax(0,1fr)_120px_80px_100px] gap-3 border-b border-border-table px-4 py-2 text-body-2-medium text-text-tertiary max-sm:grid-cols-[minmax(0,1fr)_80px]"><span>{t("Name")}</span><span className="max-sm:hidden">{t("Made by")}</span><span className="text-end">{t("Rows")}</span><span className="max-sm:hidden">{t("Updated")}</span></div>
          {list.map((i) => (
            <button key={i.id} type="button" onClick={() => onOpen(i)} className="grid w-full cursor-pointer grid-cols-[minmax(0,1fr)_120px_80px_100px] items-center gap-3 border-b border-separator-border px-4 py-3 text-start text-body-regular last:border-b-0 hover:bg-background-secondary-default max-sm:grid-cols-[minmax(0,1fr)_80px]">
              <span className="flex min-w-0 flex-col"><span className="truncate text-text-primary">{i.name}</span>{i.sub && <span className="truncate text-body-2-regular text-text-tertiary" title={i.sub}>{i.sub}</span>}</span><span className="truncate text-text-secondary max-sm:hidden">{i.by}</span><span className="text-end text-text-secondary tabular-nums">{typeof i.rows === "number" ? i.rows.toLocaleString("en-US") : ""}</span><span className="text-text-tertiary max-sm:hidden">{i.updated}</span>
            </button>
          ))}
          {list.length === 0 && <p className="px-4 py-8 text-center text-body-regular text-pretty text-text-tertiary">{tx(EMPTY[kind] ?? msg("Nothing saved here yet. When an agent saves one, it shows up here."))}</p>}
        </div>
  );
}
/** Schedules & triggers: every schedule the workspace knows (pattern 5; each opens its editor on the right), then every
 *  trigger (an agent's its own page) and New trigger. Loaded only when the
 *  tab is open, so opening the Library is one request. */
function ScheduledRows({ kind, onOpen, onPage }: { kind: string; onOpen: (id: string) => void; onPage: (href: string) => void }) {
  const all = useView("frame.schedules").data?.rows ?? [];
  const trg = useView("chief.triggers").data?.rows ?? [];
  const rows: LibRow[] = [
    ...all.map((x) => ({ id: x.id, name: x.name, by: x.agent ?? "", rows: 0, updated: scheduleLine(x.value), open: `schedule:${x.id}` })),
    ...trg.map((trigger) => ({ id: trigger.id, name: trigger.name, by: trigger.kind === "playbook" ? t("Playbook") : (AGENT_NAMES as Record<string, string>)[trigger.agent ?? ""] ?? trigger.agent ?? "", rows: 0, sub: whenLine(trigger.when), updated: trigger.when.enabled ? t("On") : t("Off"), open: trigger.kind === "playbook" ? `/agent/playbooks/${trigger.playbook!.id}` : `/agent/triggers/${trigger.id}` })),
  ];
  return (
    <div className="flex flex-col gap-3">
      <LibraryRows kind={kind} list={rows} onOpen={(i) => (i.open!.startsWith("/") ? onPage(i.open!) : onOpen(i.open!))} />
      <button type="button" onClick={() => onPage("/agent/triggers/new")} className="w-fit cursor-pointer rounded-lg px-2 py-1 text-body-medium text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary">{t("+ New trigger")}</button>
    </div>
  );
}
const SCHED = msg("Schedules & triggers");
/** Each empty tab says what goes there and how to add one ("Anything an agent saves as ai prompts…"). */
const EMPTY: Record<string, string> = {
  Drafts: msg("Posts, emails, plans and issues your agents write show up here. Ask any agent to write something."),
  Lists: msg("Lists of people or companies. Ask Outbound to find people who fit and it saves the list here."),
  Accounts: msg("Your target accounts. Ask ABM to pick accounts, or add them in ABM › Accounts."),
  People: msg("The people at your target accounts. ABM finds them once you have accounts."),
  Keywords: msg("Keywords you track. Ask Search & AI answers to track keywords for you."),
  Competitors: msg("Companies you compete with. Every agent reads this one list."),
  "AI prompts": msg("Questions people ask AI tools about your market. Ask Search & AI answers to track AI prompts."),
  Pages: msg("Landing pages. Ask ABM or Ads for a landing page and it shows up here."),
  Creatives: msg("Ads and pictures. Ask Creatives to make an ad and it shows up here."),
};
function EmptyKind({ text, action, onAction }: { text: string; action?: string; onAction?: () => void }) {
  return (
    <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-4 py-8 text-center">
      <p className="max-w-[46ch] text-body-regular text-pretty text-text-tertiary">{tx(text)}</p>
      {action && onAction && <button type="button" onClick={onAction} className="cursor-pointer rounded-full px-3 py-1.5 text-body-medium text-text-primary ring-1 ring-separator-border hover:bg-background-secondary-hover">{action}</button>}
    </div>
  );
}

/** Library › Competitors as cards: logo, name, domain, what's known. */
function CompetitorCards({ list, onOpen, onAdd }: { list: LibraryIndexRow[]; onOpen: (i: LibraryIndexRow) => void; onAdd?: () => void }) {
  if (!list.length) return <EmptyKind text={EMPTY.Competitors!} action={t("Add competitors")} onAction={() => onAdd?.()} />;
  return (
    <div className="@container"><div className="grid grid-cols-1 gap-3 @lg:grid-cols-2 @3xl:grid-cols-3" data-competitor-cards>
      {list.map((i) => {
        const [name, domain] = i.name.includes(" · ") ? i.name.split(" · ") : [i.name, i.open?.startsWith("thing:") ? i.open.slice(6).split(":")[0] : ""];
        return (
          <button key={i.id} type="button" onClick={() => onOpen(i)} className="flex min-w-0 cursor-pointer items-center gap-3 rounded-2xl bg-background-secondary-default p-4 text-start hover:bg-background-secondary-hover">
            {domain && domain.includes(".") ? <Logo name={name!} domain={domain} size={36} className="shrink-0 rounded-lg" /> : <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-background-primary-default text-body-medium text-text-secondary">{(name ?? "?").slice(0, 1)}</span>}
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-body-medium text-text-primary">{name}</span>
              <span className="truncate text-body-2-regular text-text-tertiary">{[domain, i.list ? `${i.rows.toLocaleString("en-US")} rows` : i.rows > 1 ? `${i.rows.toLocaleString("en-US")} keywords` : "", i.updated ? (i.updated === "Watched" ? t("Watched") : i.updated === "Paused" ? t("Paused") : `read ${i.updated}`) : ""].filter(Boolean).join(" · ")}</span>
            </span>
          </button>
        );
      })}
    </div></div>
  );
}
