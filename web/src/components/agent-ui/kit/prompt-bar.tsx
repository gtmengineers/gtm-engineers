"use client";
import { ComposerLoader } from "@/components/agent-ui/application/composer-loader/composer-loader";
// The one prompt bar for every agent page.
// BoardUI's own composer (application/agent-chat/agent-composer.tsx, stacked) used as-is, placed like the reference:
// it spans the chat pane minus BoardUI's small inset, sits on the pane's bottom edge.
// Only our controls are swapped in: + (attach) · Asks first · mic · send. "+" opens BoardUI-style attachments: a small
// menu (a file, a spreadsheet, a picture, plus any agent's own items) and the chosen file as a removable chip in the
// composer. Measurements against the reference: phase-a/screens-frame.md › Prompt bar.
import { RiAddLine, RiArrowDownSLine, RiCloseLine, RiFileExcel2Line, RiFileTextLine, RiImageLine, RiSearchLine, RiShieldCheckLine, RiSparkling2Line, RiWifiOffLine } from "@remixicon/react";
import { useEffect, useRef, useState, type ComponentType, type ReactNode } from "react";

import { AgentComposer } from "@/components/agent-ui/application/agent-chat/agent-composer";
import { Dropdown, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { autoPick, TIER_NAME, useAis, type Tier } from "@/components/agent-frame/ai-models";
import { Logo } from "@/components/agent-ui/kit/logo";
import { useFrame } from "./frame";
import { useAgentView, useOpenView, useViewPlaceholder } from "./patterns/pins";
import { usePathname } from "next/navigation";
import { cx } from "@/components/agent-ui/utils/cx";
import { fmtNumber, msg, t, tx } from "@/lib/i18n";
import { isPicture, PICTURE_TYPES } from "@/lib/fit-picture";
import { LiveStatus } from "./a11y";
import { Thumb } from "./sent-files";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
export type AttachKind = "file" | "sheet" | "picture" | string;
export type AttachItem = {
  id: AttachKind; label: string; hint?: string; icon?: Icon;
  /** File types for the picker ("text/csv,.xlsx"). Without it, `onSelect` runs instead of a picker. */
  accept?: string;
  /** Only where the file can't be made smaller here (a video). Pictures have none: they are (lib/fit-picture.ts). */
  maxBytes?: number;
  /** An agent's own item that isn't a file pick (e.g. Search "Upload a plan" opening its flow). */
  onSelect?: () => void;
};
export type Attached = { id: string; name: string; size: number; kind: AttachKind; file?: File };

export const DEFAULT_ATTACH: AttachItem[] = [ // data-ok: the + menu items
  { id: "file", label: msg("Upload a file"), hint: msg("PDF, Word, text"), icon: RiFileTextLine, accept: ".pdf,.doc,.docx,.txt,.md,application/pdf,text/plain" },
  { id: "sheet", label: msg("Upload a spreadsheet"), hint: msg("CSV, Excel"), icon: RiFileExcel2Line, accept: ".csv,.xls,.xlsx,text/csv" },
  { id: "picture", label: msg("Add a picture"), hint: msg("Any size · or drop it on the chat"), icon: RiImageLine, accept: PICTURE_TYPES },
];

const sizeText = (n: number) => (n >= 1024 * 1024 ? `${fmtNumber(n / 1024 / 1024, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} MB` : `${fmtNumber(Math.max(1, Math.round(n / 1024)))} KB`);


export function PromptBar({ value, onChange, onSend, offline, placeholder = t("Hi, what do you need today?"), attachItems = [], onAttach, initialMenu = false, initialAttached = [], working = false, suggest = false, noAttach = false, noPicture = false }: {
  /** No "+": this chat can't read files yet, so it doesn't take them (never promise to read what the AI won't see). */
  noAttach?: boolean;
  /** No "Add a picture": the chat reads files and spreadsheets, not pictures (agent-frame/attach.ts noPictures). */
  noPicture?: boolean;
  value: string; onChange: (v: string) => void;
  /** Kept for callers: no suggestion chips above the box any more; asking the
   *  agent reaches every play (its `plays` tool gives the one-click link). */
  suggest?: boolean;
  /** A reply is on its way: BoardUI's Composer Loader light runs round the bar. */
  working?: boolean;
  /** Send: the typed words and anything attached (cleared after sending). */
  onSend: (attached: Attached[]) => void;
  /** Older callers: "+" used to open the flows; it now opens the attachment menu, so this is unused. */
  onAdd?: () => void;
  /** Kept for callers; flows live in the library beside search. */
  flows?: ReactNode; onFlows?: () => void;
  offline?: boolean; placeholder?: string;
  /** An agent's own items, after the three defaults (e.g. ABM: a spreadsheet of target accounts). */
  attachItems?: AttachItem[];
  /** A file was attached (picked through a default or an agent's item). */
  onAttach?: (a: Attached, item: AttachItem) => void;
  /** Demo/gallery: start with the menu open, or with chips. */
  initialMenu?: boolean; initialAttached?: Attached[];
}) {
  const [menu, setMenu] = useState(initialMenu);
  const [attached, setAttached] = useState<Attached[]>(initialAttached);
  const [error, setError] = useState("");
  const picker = useRef<HTMLInputElement>(null);
  const picking = useRef<AttachItem | null>(null);
  const added = useRef(0);
  const box = useRef<HTMLDivElement>(null);
  const items = [...DEFAULT_ATTACH.filter((i) => !noPicture || i.id !== "picture"), ...attachItems];
  useEffect(() => {
    if (!menu) return;
    const out = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setMenu(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setMenu(false); };
    document.addEventListener("mousedown", out); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", out); document.removeEventListener("keydown", esc); };
  }, [menu]);
  const choose = (it: AttachItem) => {
    setMenu(false); setError("");
    if (!it.accept) { it.onSelect?.(); return; }
    picking.current = it;
    if (picker.current) { picker.current.accept = it.accept; picker.current.value = ""; picker.current.click(); }
  };
  const add = (f: File, it: AttachItem) => {
    if (it.maxBytes && f.size > it.maxBytes) { setError(t("{name} is {size}. It can be up to {max}.", { name: f.name, size: sizeText(f.size), max: sizeText(it.maxBytes) })); return; }
    const a: Attached = { id: `${Date.now()}-${(added.current += 1)}`, name: f.name, size: f.size, kind: it.id, file: f };
    setAttached((p) => [...p, a]); onAttach?.(a, it);
  };
  const picked = (files?: FileList | null) => { const it = picking.current; if (it) for (const f of files ?? []) add(f, it); };
  // Files dropped anywhere on the chat, or pasted into it (a screenshot): attached as what they are.
  const take = (files: File[]) => {
    setMenu(false); setError("");
    for (const f of files) {
      const pic = isPicture(f);
      if (pic && noPicture) { setError(t("This chat can't see pictures yet. Attach a PDF, Word, text or spreadsheet file.")); continue; }
      const id = pic ? "picture" : /\.(csv|tsv|xlsx?)$/i.test(f.name) ? "sheet" : "file";
      add(f, DEFAULT_ATTACH.find((i) => i.id === id)!);
    }
    box.current?.querySelector<HTMLElement>("#agent-composer-input")?.focus({ preventScroll: true });
  };
  const takeRef = useRef(take); takeRef.current = take;
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (noAttach) return;
    // Another screen's own drop place (a picture's style, a board) handles its own; nothing drops behind a dialog.
    const mine = (e: DragEvent) => !!e.dataTransfer?.types.includes("Files") && !!box.current?.offsetParent && !document.querySelector("[role=dialog][aria-modal=true]");
    let off = 0;
    const move = (e: DragEvent) => { if (!mine(e) || e.defaultPrevented) return; e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = "copy"; setOver(true); clearTimeout(off); off = window.setTimeout(() => setOver(false), 400); /* ui-timer: dragover repeats while it's over the window */ };
    const drop = (e: DragEvent) => { setOver(false); if (e.defaultPrevented || !mine(e)) return; e.preventDefault(); const files = [...(e.dataTransfer?.files ?? [])]; if (files.length) takeRef.current(files); };
    const paste = (e: ClipboardEvent) => {
      const files = [...(e.clipboardData?.files ?? [])];
      if (!files.length || e.defaultPrevented || !box.current?.contains(e.target as Node) || e.clipboardData?.getData("text/plain")) return;
      e.preventDefault(); takeRef.current(files);
    };
    window.addEventListener("dragover", move); window.addEventListener("drop", drop); window.addEventListener("paste", paste);
    return () => { clearTimeout(off); window.removeEventListener("dragover", move); window.removeEventListener("drop", drop); window.removeEventListener("paste", paste); };
  }, [noAttach]);
  // A view open from the header menu (?view=): the composer asks about it, and sending goes back to the chat.
  // The Chief of staff lives at /agent itself (its views read "chief"; without this its tabs got the chat's placeholder).
  const path = usePathname() ?? "";
  const agentKey = /^\/agent\/([^/]+)/.exec(path)?.[1] ?? (/^\/agent\/?$/.test(path) ? "chief" : "");
  const viewHint = useViewPlaceholder(agentKey);
  const [view, setView] = useAgentView();
  const send = () => { if (view) setView(undefined); onSend(attached); setAttached([]); setError(""); };
  // A chat opens ready to type, on a computer only: on a phone the keyboard would cover the chat. Never takes
  // the cursor from another field, a menu or a dialog that has it.
  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia("(pointer: fine) and (min-width: 1024px)").matches) return;
    const t = window.setTimeout(() => { // ui-timer: after the chat's first paint
      const a = document.activeElement as HTMLElement | null;
      if (a && a !== document.body && (a.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) || a.closest("[role=dialog], [role=menu], [role=listbox]"))) return;
      box.current?.querySelector<HTMLInputElement>("#agent-composer-input")?.focus({ preventScroll: true });
    }, 0);
    return () => window.clearTimeout(t);
  }, [agentKey]);
  // A view that is a list to act on (Work) has no chat box under it.
  const openView = useOpenView(agentKey);
  if (openView && "noAsk" in openView && openView.noAsk) return null;
  return (
    // One reading column with the messages: centred, about 800 px on a big window.
    <div ref={box} data-composer="" className="relative mx-auto w-full max-w-[800px] shrink-0 px-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] lg:px-1 lg:pb-1">
      {/* Always mounted (LiveStatus), so going offline is read out. */}
      <LiveStatus className="flex items-center gap-2 px-3 pb-2 text-body-2-regular text-text-tertiary">{offline && <><RiWifiOffLine className="size-4" aria-hidden />{t("You're offline. We'll send it when you're back.")}</>}</LiveStatus>
      <input ref={picker} type="file" multiple className="hidden" aria-hidden tabIndex={-1} onChange={(e) => picked(e.target.files)} />
      {over && <div data-drop="" className="pointer-events-none absolute inset-x-1 inset-y-0 z-40 flex items-center justify-center rounded-[20px] bg-background-primary-default/95 text-[14px] font-medium text-text-primary ring-2 ring-accent-500 ring-inset">{t("Drop to attach")}</div>}
      {menu && (
        <div role="menu" aria-label={t("Attach")} className="absolute bottom-[calc(100%-4px)] left-2 z-30 flex w-[280px] flex-col gap-0.5 rounded-2xl bg-background-primary-default p-1.5 shadow-dropdown ring-1 ring-black/5 lg:left-1">
          {items.map((it) => { const I = it.icon ?? RiFileTextLine; return (
            <button key={it.id} type="button" role="menuitem" onClick={() => choose(it)}
              className="flex min-h-11 w-full cursor-pointer items-center gap-3 rounded-xl px-2.5 py-2 text-start outline-none hover:bg-background-secondary-hover focus-visible:bg-background-secondary-hover">
              <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-background-secondary-default ring-1 ring-inset ring-[var(--color-composer-panel-tile-border)]"><I className="size-[18px] text-foreground-icon-secondary" aria-hidden /></span>
              <span className="flex min-w-0 flex-col"><span className="text-[14px] font-medium text-text-primary">{tx(it.label)}</span>{it.hint && <span className="text-[13px] text-text-tertiary">{tx(it.hint)}</span>}</span>
            </button>
          ); })}
        </div>
      )}
      <ComposerLoader active={!!working} radius={20} surface={false}>
      <fieldset disabled={offline} className={cx("min-w-0", offline && "opacity-60")} data-hint={offline ? t("You're offline. We'll send it when you're back.") : undefined}>
        <AgentComposer
          stacked onAdd={noAttach ? undefined : () => setMenu((m) => !m)} addLabel={t("Attach")} value={value} onValueChange={onChange} onSubmit={send} onStop={() => {}} busy={false} messageCount={0}
          placeholder={viewHint ?? placeholder}
          attachments={(attached.length > 0 || error) ? (
            <div className="flex flex-col gap-1.5 px-0.5">
              {attached.length > 0 && <div className="flex flex-wrap gap-2">{attached.map((a) => { const I = items.find((x) => x.id === a.kind)?.icon ?? RiFileTextLine; return (
                <span key={a.id} className="flex max-w-[260px] items-center gap-2 rounded-xl bg-background-secondary-default py-1.5 ps-1.5 pe-1 ring-1 ring-inset ring-[var(--color-composer-panel-tile-border)]">
                  <Thumb file={a.file} />
                  <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-background-primary-default [img+&]:hidden"><I className="size-[18px] text-foreground-icon-secondary" aria-hidden /></span>
                  <span className="flex min-w-0 flex-col"><span className="truncate text-[13px] font-medium text-text-primary">{a.name}</span><span className="text-[12px] text-text-tertiary tabular-nums">{sizeText(a.size)}</span></span>
                  <button type="button" aria-label={t("Remove {name}", { name: a.name })} data-hint={t("Remove")} onClick={() => setAttached((p) => p.filter((x) => x.id !== a.id))} className="flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full text-foreground-icon-tertiary hover:bg-background-secondary-hover hover:text-foreground-icon-primary"><RiCloseLine className="size-4" aria-hidden /></button>
                </span>
              ); })}</div>}
              {error && <p role="alert" className="text-[13px] text-text-secondary">{tx(error)}</p>}
            </div>
          ) : undefined}
          leading={
            // BoardUI's permission button ("Bypass all"): 30 tall, 5/10/5/8 padding, 4px gap, 14/20 medium.
            // A statement, not a switch (nothing to change), so it is a label with its hover, not a button.
            <span role="note" tabIndex={0} aria-label={t("Asks first: anything that costs money or goes out waits for your yes")} data-hint={t("Anything that costs money or goes out waits for your yes")}
              className="flex h-[30px] shrink-0 items-center gap-1 rounded-full py-[5px] ps-2 pe-2.5 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-border-focus-ring">
              <RiShieldCheckLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
              <span className="text-[14px] leading-5 font-medium whitespace-nowrap text-text-secondary">{t("Asks first")}</span>
            </span>
          }
          actions={
            <>
              <ModelPicker />
              {/* Talk comes back when speech is wired (the mic did nothing). */}
            </>
          }
        />
      </fieldset>
      </ComposerLoader>
    </div>
  );
}

/** The model menu, as BoardUI's: the AIs here down the left as
 *  logos, their models on the right with a radio each and Quick Search. Auto is the default: it routes each job to the
 *  right model (its row says what each kind of job gets); pick any model to use it instead. */
function ModelPicker() {
  const { ais, choice, setChoice, label, loading } = useAis();
  const { openSettings } = useFrame();
  const ready = ais.filter((a) => a.installed && a.signedIn && a.models.length);
  const picked = choice === "auto" ? "auto" : choice.split(":")[0]!;
  const [rail, setRail] = useState<string>(picked);
  const [q, setQ] = useState("");
  const tool = ready.find((a) => a.id === rail);
  const rows = (tool?.models ?? []).filter((m) => !q.trim() || m.name.toLowerCase().includes(q.trim().toLowerCase()));
  const radio = (on: boolean) => (
    <span aria-hidden className={cx("flex size-4 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", on ? "bg-accent-500 ring-accent-500" : "ring-border-input-default")}>
      {on && <span className="size-1.5 rounded-full bg-white" />}
    </span>
  );
  // Each AI down the left says its name beside its logo (audit minor 8: unnamed "CA" tiles).
  const railBtn = (id: string, title: string, icon: ReactNode) => (
    <button key={id} type="button" aria-pressed={rail === id} onClick={() => { setRail(id); setQ(""); }}
      className={cx("flex h-9 w-full min-w-0 cursor-pointer items-center gap-2 rounded-lg px-2 text-start text-[13px] leading-[18px] font-medium outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-border-focus-ring", rail === id ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-tertiary-default")}>
      <span className="flex size-5 shrink-0 items-center justify-center">{icon}</span><span className="min-w-0 truncate" data-hint-cut="">{title}</span>
    </button>
  );
  return (
    <Dropdown onOpenChange={(o) => { if (o) { setRail(picked); setQ(""); } }}>
      <DropdownTrigger aria-label={t("Model: {name}", { name: label })} data-hint={choice === "auto" ? t("Auto picks the right model for each job") : undefined} className="flex h-8 shrink-0 cursor-pointer items-center justify-center gap-0.5 rounded-xl bg-background-primary-default py-1.5 ps-2 pe-1 outline-none hover:bg-background-tertiary-default focus-visible:ring-2 focus-visible:ring-border-focus-ring max-sm:hidden">
        <span className="max-w-[16ch] truncate px-0.5 text-[14px] leading-5 font-medium whitespace-nowrap text-text-secondary">{label}</span>
        <RiArrowDownSLine className="size-[18px] shrink-0 text-foreground-icon-secondary" aria-hidden />
      </DropdownTrigger>
      <DropdownPopover aria-label={t("Model")} placement="top end" className="w-[min(480px,calc(100vw-16px))] p-0">
        <div className="flex max-h-[min(60vh,420px)] min-h-[260px]">
          <div className="flex w-[136px] shrink-0 flex-col gap-1 border-e border-separator-border p-1.5">
            {railBtn("auto", t("Auto"), <RiSparkling2Line className="size-5 text-foreground-icon-secondary" />)}
            {ready.map((a) => railBtn(a.id, a.name, <Logo name={a.name} size={20} />))}
            <div className="flex-1" />
            {railBtn("more", t("Your AIs"), <RiAddLine className="size-5 text-foreground-icon-secondary" />)}
          </div>
          <div className="flex min-w-0 flex-1 flex-col p-1.5">
            <div className="flex items-center justify-between gap-2 px-2 pt-1 pb-2">
              <span className="text-[14px] leading-5 text-text-secondary">{rail === "auto" ? t("Auto") : rail === "more" ? t("Your AIs") : tool?.name ?? t("Models")}</span>
              {tool && tool.models.length > 5 && (
                <label className="flex min-w-0 items-center gap-1 text-text-tertiary">
                  <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Quick Search")} aria-label={t("Search models")} className="w-28 bg-transparent text-end text-[14px] leading-5 text-text-primary outline-none placeholder:text-text-tertiary" />
                  <RiSearchLine className="size-4 shrink-0" aria-hidden />
                </label>
              )}
            </div>
            <div className="flex min-h-0 flex-col gap-0.5 overflow-y-auto">
              {rail === "auto" && (
                <>
                  <DropdownItem selected={choice === "auto"} onSelect={() => setChoice("auto")}>
                    <span className="flex w-full min-w-0 items-center gap-2"><RiSparkling2Line className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden /><span className="flex-1 truncate text-start">{t("Auto")}</span>{radio(choice === "auto")}</span>
                  </DropdownItem>
                  <div className="flex flex-col gap-1.5 px-2 pt-2 text-[13px] leading-5">
                    {(["deep", "everyday", "quick"] as Tier[]).map((tier) => (
                      <span key={tier} className="flex items-center justify-between gap-3"><span className="text-text-secondary">{tx(TIER_NAME[tier])}</span><span className="truncate text-text-tertiary">{loading ? t("Looking for your AIs…") : autoPick(ais, tier)}</span></span>
                    ))}
                  </div>
                </>
              )}
              {tool && rows.map((m) => {
                const id = `${tool.id}:${m.id}`;
                return (
                  <DropdownItem key={m.id} selected={choice === id} onSelect={() => setChoice(id)}>
                    <span className="flex w-full min-w-0 items-center gap-2">
                      <Logo name={tool.name} size={16} />
                      <span className="flex min-w-0 flex-1 flex-col text-start">
                        <span className="truncate">{m.name}</span>
                        {id === "claude:fable" && <span className="text-[12px] leading-4 text-text-tertiary">{t("The strongest. Some plans bill it as extra usage.")}</span>}
                      </span>
                      <span className="shrink-0 rounded-full bg-background-tertiary-default px-2 text-[12px] leading-5 text-text-secondary">{tx(TIER_NAME[m.tier])}</span>
                      {radio(choice === id)}
                    </span>
                  </DropdownItem>
                );
              })}
              {tool && !rows.length && <span className="px-2 py-1.5 text-[14px] text-text-tertiary">{t("No model by that name")}</span>}
              {rail === "more" && (
                <>
                  {ais.filter((a) => !(a.installed && a.signedIn)).map((a) => (
                    <span key={a.id} className="flex items-center gap-2 px-2 py-1.5 text-[14px]"><Logo name={a.name} size={16} /><span className="flex-1 truncate text-text-primary">{a.name}</span><span className="text-text-tertiary">{a.installed ? t("Sign in") : a.kind === "key" ? t("Add a key") : t("Not installed")}</span></span>
                  ))}
                  <DropdownItem onSelect={() => openSettings("ai")}>{t("Set up your AIs")}</DropdownItem>
                </>
              )}
            </div>
          </div>
        </div>
      </DropdownPopover>
    </Dropdown>
  );
}
