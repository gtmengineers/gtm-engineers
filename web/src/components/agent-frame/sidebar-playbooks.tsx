"use client";
// The sidebar's Playbooks: an approved plan with several steps becomes one, next to the written ones. Drag a row, or use
// its up and down buttons, to put what matters most first; the order is the company's and the Chief is told it.
import { RiArrowDownSLine, RiArrowUpSLine, RiBarChartBoxLine, RiBookOpenLine } from "@remixicon/react";
import Link from "next/link";
import { useState } from "react";
import { useView } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { cx } from "@/components/agent-ui/utils/cx";
import type { PlaybookRow } from "@/contracts/frame";
import { runAction } from "@/lib/data/hooks";
import { t, tx } from "@/lib/i18n";
import { whenShown } from "./plan-words";

const num = (n: number) => n.toLocaleString();

/** Past this many the rest are under All playbooks. */
const SHOW = 8;

function line(p: PlaybookRow): string {
  if (p.waits) return t("Waits for your yes");
  if (p.state === "paused") return t("Paused");
  if (p.brought) return t("{name}: {n}", { name: tx(p.brought.name), n: num(p.brought.n) });
  if (p.state === "running" && p.done < p.steps && !p.when) return t("{done} of {steps} steps done", { done: String(p.done), steps: String(p.steps) });
  if (p.when) return whenShown(p.when);
  return p.state === "on" ? t("On") : p.state === "done" ? t("Done") : p.state === "draft" ? t("Draft") : t("Off");
}

/** The list with `id` moved to `to`. */
export function moved(ids: string[], id: string, to: number): string[] {
  const rest = ids.filter((x) => x !== id);
  rest.splice(Math.max(0, Math.min(rest.length, to)), 0, id);
  return rest;
}

export function SidebarPlaybooks({ path }: { path: string }) {
  const rows = useView("chief.playbookList").data?.rows ?? [];
  // The order as just dropped, until the server's list has it.
  const [order, setOrder] = useState<string[] | null>(null);
  const [drag, setDrag] = useState("");
  const [over, setOver] = useState("");
  const [every, setEvery] = useState(false);
  const list = order ? [...rows].sort((a, b) => (order.indexOf(a.id) + 1 || 999) - (order.indexOf(b.id) + 1 || 999)) : rows;
  const put = (id: string, to: number) => {
    const ids = moved(list.map((p) => p.id), id, to);
    setOrder(ids);
    void runAction("chief.playbookOrder", { ids }).catch((e: Error) => { setOrder(null); toast(t("Didn't move"), { description: e.message, status: "error" }); });
  };
  const shown = every ? list : list.slice(0, SHOW);
  const row = "relative flex shrink-0 items-center gap-2.5 rounded-xl px-2 transition-colors";
  return (
    <section aria-label={t("Playbooks")} className="flex flex-col gap-0.5 pt-3">
      <h2 className="px-2 pb-1 text-body-2-medium text-text-tertiary">{t("Playbooks")}</h2>
      {shown.map((p, i) => {
        const on = path === p.href;
        return (
          <div key={p.id} draggable data-playbook={p.id}
            onDragStart={(e) => { setDrag(p.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", p.name); }}
            onDragEnd={() => { setDrag(""); setOver(""); }}
            onDragOver={(e) => { if (!drag) return; e.preventDefault(); setOver(p.id); }}
            onDrop={(e) => { if (!drag) return; e.preventDefault(); if (drag !== p.id) put(drag, i); setDrag(""); setOver(""); }}
            className={cx(row, "group/pb h-[46px]", on ? "bg-background-tertiary-default" : "hover:bg-background-tertiary-default", drag === p.id && "opacity-50", over === p.id && drag !== p.id && "ring-2 ring-border-focus-ring")}>
            <RiBookOpenLine className="size-5 shrink-0 text-foreground-icon-secondary" aria-hidden />
            <span className="flex min-w-0 flex-1 flex-col">
              <Link href={p.href} draggable={false} aria-current={on ? "page" : undefined} title={p.name} className="truncate text-[14px] leading-5 font-medium text-text-primary after:absolute after:inset-0 after:rounded-xl">{p.name}</Link>
              <span className="truncate text-body-2-regular text-text-tertiary">{line(p)}</span>
            </span>
            {list.length > 1 && (
              <span className="relative z-10 flex shrink-0 flex-col opacity-0 transition-opacity group-focus-within/pb:opacity-100 group-hover/pb:opacity-100 pointer-coarse:opacity-100">
                <button type="button" aria-label={t("Move {name} up", { name: p.name })} disabled={i === 0} onClick={() => put(p.id, i - 1)} className="flex h-5 w-6 cursor-pointer items-center justify-center rounded text-foreground-icon-secondary hover:bg-background-tertiary-hover disabled:cursor-default disabled:opacity-30"><RiArrowUpSLine className="size-4" aria-hidden /></button>
                <button type="button" aria-label={t("Move {name} down", { name: p.name })} disabled={i === list.length - 1} onClick={() => put(p.id, i + 1)} className="flex h-5 w-6 cursor-pointer items-center justify-center rounded text-foreground-icon-secondary hover:bg-background-tertiary-hover disabled:cursor-default disabled:opacity-30"><RiArrowDownSLine className="size-4" aria-hidden /></button>
              </span>
            )}
          </div>
        );
      })}
      {list.length === 0 && <p className="px-2 pb-1 text-body-2-regular text-text-tertiary">{t("A plan you approve shows here.")}</p>}
      {list.length > SHOW && <button type="button" aria-expanded={every} onClick={() => setEvery(!every)} className="w-fit cursor-pointer rounded px-2 py-1 text-body-2-regular text-text-secondary hover:text-text-primary">{every ? t("Show fewer") : t("Show all {count}", { count: String(list.length) })}</button>}
      <Link href="/agent/posts" aria-current={path === "/agent/posts" ? "page" : undefined} className={cx(row, "h-9 text-[14px] leading-5 font-medium text-text-secondary", path === "/agent/posts" ? "bg-background-tertiary-default text-text-primary" : "hover:bg-background-tertiary-default")}>
        <RiBarChartBoxLine className="size-5 shrink-0 text-foreground-icon-secondary" aria-hidden />{t("How your posts did")}
      </Link>
    </section>
  );
}
