"use client";
import { t, tx } from "@/lib/i18n";

// Shared accessibility pieces (UI audit, 23 Dec). One place each, so every screen gets the same behaviour:
// - <LiveStatus>: a polite live region that is always mounted and only swaps its text (a region mounted together
//   with its text is often never read out).
// - <Dialog>: a modal over React Aria's ModalOverlay/Modal/Dialog (the same base as base/modal/modal.tsx), with no look
//   of its own: focus moves in, stays in, returns to the trigger on close; Escape and a press outside close it.
// - tabKeys / tabIndexFor: Left/Right/Home/End on a role="tablist", roving tabindex (selected tab 0, others -1).
// - useUndo: run a destructive action after a ~6 s toast with Undo.
// - <ConfirmButton>: "Remove key" → "Remove? Yes / Cancel" in place.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Dialog as AriaDialog, Modal as AriaModal, ModalOverlay as AriaModalOverlay } from "react-aria-components";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { cx } from "@/components/agent-ui/utils/cx";

/* ------------------------------------------------------------------ LiveStatus */

/** A polite status line that is always in the page; pass the words when there is something to say.
 *  `<LiveStatus className="text-body-2-regular text-text-tertiary">{say}</LiveStatus>` instead of
 *  `{say && <span role="status">{say}</span>}`. Empty, it takes no space. */
export function LiveStatus({ children, className, assertive = false }: { children?: ReactNode; className?: string; /** Errors: read out at once. */ assertive?: boolean }) {
  const empty = children === undefined || children === null || children === false || children === "";
  return (
    <span role={assertive ? "alert" : "status"} aria-live={assertive ? "assertive" : "polite"} aria-atomic="true" className={empty ? "sr-only" : className}>
      {empty ? null : children}
    </span>
  );
}

/* ------------------------------------------------------------------ Dialog */

/** A modal with the caller's own look. Mount it while open; unmounting closes it and returns focus to the trigger.
 *  `overlayClassName` is the full-screen layer (position, z-index, backdrop colour, centring); `className` the panel.
 *
 *    {open && <Dialog label="Share the dashboard" onClose={() => setOpen(false)}
 *       overlayClassName="fixed inset-0 z-[90] flex items-center justify-center bg-black/40 p-4"
 *       className="w-full max-w-[520px] rounded-3xl bg-background-full p-6">…</Dialog>}
 *
 *  Focus starts on the panel (or on an `autoFocus` child). `dismissable={false}` keeps a press outside from closing it
 *  (Escape still closes). `role="alertdialog"` for a destructive confirm. */
export function Dialog({ label, onClose, children, className, overlayClassName, role = "dialog", dismissable = true }: {
  label: string; onClose: () => void; children: ReactNode; className?: string; overlayClassName?: string; role?: "dialog" | "alertdialog"; dismissable?: boolean;
}) {
  return (
    <AriaModalOverlay isOpen onOpenChange={(o) => { if (!o) onClose(); }} isDismissable={dismissable} isKeyboardDismissDisabled={false}
      className={overlayClassName ?? "fixed inset-0 z-[100] flex items-center justify-center bg-black/50 p-4"}>
      {/* display: contents keeps the caller's layout: the overlay centres the panel exactly as before. */}
      <AriaModal className="contents">
        <AriaDialog role={role} aria-label={label} className={cx("outline-none", className)}>
          {children}
        </AriaDialog>
      </AriaModal>
    </AriaModalOverlay>
  );
}

/* ------------------------------------------------------------------ tabs */

/** Arrow keys for a tab strip: put on the role="tablist" element. Left/Right move (and select, by clicking the tab),
 *  Home/End jump to the ends; RTL flips Left/Right. Disabled tabs are skipped. */
export function tabKeys(e: KeyboardEvent<HTMLElement>) {
  if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
  const tabs = [...e.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]')].filter((t) => !t.hasAttribute("disabled") && t.getAttribute("aria-disabled") !== "true");
  if (!tabs.length) return;
  const at = tabs.findIndex((t) => t === document.activeElement || t.contains(document.activeElement));
  const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
  const step = e.key === "ArrowRight" ? (rtl ? -1 : 1) : e.key === "ArrowLeft" ? (rtl ? 1 : -1) : 0;
  const next = e.key === "Home" ? 0 : e.key === "End" ? tabs.length - 1 : (Math.max(at, 0) + step + tabs.length) % tabs.length;
  e.preventDefault();
  const t = tabs[next]!;
  t.focus();
  if (t.getAttribute("aria-selected") !== "true") t.click();
}
/** Roving tabindex: the selected tab is in the Tab order, the rest are reached with arrows. When none of the shown tabs
 *  is selected (the pick sits under More), the first one takes the stop. */
export const tabIndexFor = (selected: boolean, first: boolean, anySelected: boolean) => (selected || (!anySelected && first) ? 0 : -1);

/* ------------------------------------------------------------------ useUndo */

const pending = new Set<() => void>();
if (typeof window !== "undefined") window.addEventListener("pagehide", () => { for (const run of [...pending]) run(); });

/** Destructive actions with Undo instead of a confirm. The screen hides the thing at once; the action itself runs when
 *  the toast goes (about 6 s; the toast pauses while hovered or focused), or when the page closes. Undo cancels it.
 *
 *    const undoable = useUndo();
 *    undoable({ message: "Budget deleted", run: () => api.deleteBudget(id), onUndo: () => setHidden(false) });
 *
 *  Returns a function that cancels it (same as pressing Undo). Not tied to the component: leaving the screen still
 *  runs the action. */
export function useUndo() {
  return useCallback(({ message, run, onUndo, seconds = 6 }: { message: ReactNode; run: () => void | Promise<unknown>; onUndo?: () => void; seconds?: number }) => {
    let settled = false;
    const go = () => {
      if (settled) return; settled = true; pending.delete(go); clearTimeout(safety);
      void Promise.resolve().then(run).catch((e: Error) => toast(t("Couldn't finish that"), { description: e?.message ? tx(e.message) : undefined, status: "error" }));
    };
    const undo = () => {
      if (settled) return; settled = true; pending.delete(go); clearTimeout(safety);
      toast.dismiss(id); onUndo?.();
    };
    pending.add(go);
    // If no toaster is showing (it never dismisses), still run it.
    const safety = setTimeout(go, 60_000); // ui-timer: undo fallback when no toast is on screen
    const id = toast(message, { duration: seconds * 1000, actions: [{ label: t("Undo"), variant: "secondary", onClick: undo }], onDismiss: go });
    return undo;
  }, []);
}

/* ------------------------------------------------------------------ ConfirmButton */

/** A destructive button that asks in place: "Remove key" → "Remove? [Yes] [Cancel]". Focus goes to Cancel; Escape or
 *  Cancel puts the button back (and focus on it). Same look as the inline "Yes, delete" confirms. For an action that
 *  can be undone, prefer useUndo.
 *
 *    <ConfirmButton label="Remove key" question="Remove the key?" onConfirm={() => ai.removeKey()} /> */
export function ConfirmButton({ label, question, yes = t("Yes"), onConfirm, variant = "ghost", size = "small", disabled, title, className }: {
  label: string; /** Default: the label's first word + "?" ("Remove?"). */ question?: string; yes?: string; onConfirm: () => void;
  variant?: "primary" | "secondary" | "ghost" | "danger"; size?: "medium" | "small" | "xs"; disabled?: boolean; title?: string; className?: string;
}) {
  const [asking, setAsking] = useState(false);
  const back = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const was = useRef(false);
  useEffect(() => {
    if (asking) cancel.current?.focus();
    else if (was.current) back.current?.focus();
    was.current = asking;
  }, [asking]);
  const q = question ?? `${label.split(/\s+/)[0]}?`;
  if (!asking) return <Button ref={back} size={size} variant={variant} disabled={disabled} title={title} className={className} onClick={() => setAsking(true)}>{typeof label === "string" ? tx(label) : label}</Button>;
  return (
    <span role="group" aria-label={q} className={cx("inline-flex items-center gap-1.5", className)} onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); setAsking(false); } }}>
      <span className="text-body-2-medium whitespace-nowrap text-text-secondary">{tx(q)}</span>
      <Button size={size} variant="danger" onClick={() => { was.current = false; setAsking(false); onConfirm(); }}>{tx(yes)}</Button>
      <Button ref={cancel} size={size} variant="ghost" onClick={() => setAsking(false)}>{t("Cancel")}</Button>
    </span>
  );
}
