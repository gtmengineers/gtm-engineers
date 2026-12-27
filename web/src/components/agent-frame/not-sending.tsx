"use client";
import { useEffect, useState } from "react";
import { runAction } from "@/lib/data/hooks";
import { t } from "@/lib/i18n";
import { toast } from "@/components/agent-ui/base/toast/toast";

/** After a restore, when what may have gone out couldn't be held: nothing goes out, and one way on. */
export function NotSending() {
  const [paused, setPaused] = useState(false);
  const [busy, setBusy] = useState(false);
  // Said in the bar: a pop-up would cover the button.
  const [still, setStill] = useState(false);
  useEffect(() => {
    let on = true;
    void fetch("/api/desktop/asleep", { cache: "no-store" }).then((r) => (r.ok ? r.json() : {})).then((j: { paused?: unknown }) => { if (on) setPaused(j?.paused === true); }).catch(() => undefined);
    return () => { on = false; };
  }, []);
  if (!paused) return null;
  const again = async () => {
    setBusy(true); setStill(false);
    try {
      const r = await runAction("effects.holdAgain", {});
      setPaused(r.paused);
      if (r.paused) setStill(true);
      else toast(t("Checked. Your agents are working again."), { status: "success" });
    } catch { setStill(true); }
    setBusy(false);
  };
  return (
    <div role="alert" className="flex shrink-0 flex-wrap items-center justify-center gap-x-3 gap-y-1 border-b border-separator-border bg-background-secondary-default px-4 py-2 text-body-medium text-text-primary">
      <span>{t("Nothing is being sent yet: we couldn't check what already went out.")} <span className="text-text-secondary">{still ? t("Still couldn't check. Nothing was sent.") : t("Your agents wait until then.")}</span></span>
      <button type="button" disabled={busy} onClick={() => void again()} className="flex h-8 cursor-pointer items-center rounded-full bg-background-primary-default px-3 text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover disabled:cursor-default disabled:opacity-60 max-lg:h-11">{busy ? t("Checking…") : t("Try again")}</button>
    </div>
  );
}
