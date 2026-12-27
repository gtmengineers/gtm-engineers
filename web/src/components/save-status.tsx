"use client";
// A change the server didn't save never looks saved: one line at the bottom of every screen until a
// save goes through, with what happened and what to do. Server or network trouble retries by itself; a refusal (no
// access) offers to put the saved copy back.
import { useSyncExternalStore } from "react";
import { RiErrorWarningLine } from "@remixicon/react";
import { discardUnsaved, onSaveProblems, retrySaves, saveProblems } from "@/lib/state-sync";
import { t, tx } from "@/lib/i18n";

const none: ReturnType<typeof saveProblems> = [];

export function SaveStatus() {
  const list = useSyncExternalStore(onSaveProblems, saveProblems, () => none);
  const p = list[0];
  if (!p) return null;
  return (
    <div role="alert" className="fixed bottom-4 left-1/2 z-[1000] flex max-w-[92vw] -translate-x-1/2 items-center gap-3 rounded-xl bg-background-full px-4 py-2.5 text-body-2-regular text-text-primary shadow-lg ring-1 ring-border-primary">
      <RiErrorWarningLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
      <span className="min-w-0">{p.refused ? t("Not saved: {reason}", { reason: tx(p.text) }) : t("Not saved yet: {reason}. Trying again…", { reason: tx(p.text) })}</span>
      <button type="button" className="shrink-0 cursor-pointer font-medium underline" onClick={retrySaves}>{t("Save again")}</button>
      {p.refused && <button type="button" className="shrink-0 cursor-pointer text-text-secondary underline" onClick={() => discardUnsaved(p.key)}>{t("Undo my changes")}</button>}
    </div>
  );
}
