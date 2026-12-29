"use client";
// /agent/quick: the Mac menu bar panel (desktop quick.rs opens it under the menu bar icon or with ⌥Space; ~420×640, no
// sidebar). What Chief of staff and the agents suggest for today, then "Ask Chief of staff…". In a browser it is the
// same panel on its own page. No voice here.
import { useRouter } from "next/navigation";
import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import { RiAddLine, RiArrowUpLine } from "@remixicon/react";
import { AgentAvatar, runAction } from "@/components/agent-ui/kit";
import { BriefBlock, briefQuiet, StartSomething, checkedLine, goInApp, quickBridge, SuggestionsList, useMinute, useSuggestions } from "@/components/agent-frame/suggestions-panel";
import type { SuggestionOpen } from "@/contracts/frame";
import { AGENTS } from "@/components/agent-frame/registry";
import { useThemeParam } from "@/components/agent-frame/url";
import { t, tn, tx, msg } from "@/lib/i18n";

const RECHECK_MS = 10 * 60_000;
const name = (k: string) => AGENTS.find((a) => a.key === k)?.name ?? msg("Chief of staff");

export default function QuickPanel() {
  const { items, open, brief, checkedAt, quiet, loading, error, refetch } = useSuggestions();
  const router = useRouter();
  const desk = quickBridge();
  const headId = useId();
  const askId = useId();
  const [ask, setAsk] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const now = useMinute(refetch);
  useThemeParam();
  // The theme picked in the main window (same saved pick) follows here at once.
  useEffect(() => {
    const f = (e: StorageEvent) => {
      if (e.key !== "gtm-theme") return;
      const v = e.newValue;
      if (v === "dark" || v === "system") document.documentElement.setAttribute("data-theme", v); else document.documentElement.removeAttribute("data-theme");
    };
    window.addEventListener("storage", f);
    return () => window.removeEventListener("storage", f);
  }, []);

  // The window is see-through around the rounded panel (desktop); a browser shows it on the app's grey.
  useEffect(() => {
    if (!desk) return;
    const el = [document.documentElement, document.body];
    el.forEach((e) => { e.style.background = "transparent"; });
    return () => el.forEach((e) => { e.style.background = ""; });
  }, [desk]);

  // The app asks the page to look again every minute and each time the panel opens (quick.rs "gtm:poll"); an old
  // check also asks the agents to look at what's already in (nothing paid runs from that).
  const checked = useRef(checkedAt); checked.current = checkedAt;
  useEffect(() => {
    const f = () => {
      refetch();
      const at = checked.current ? Date.parse(checked.current) : 0;
      if (document.visibilityState === "visible" && Date.now() - at > RECHECK_MS) void runAction("chief.suggestionsRun", {}).catch(() => {});
    };
    window.addEventListener("gtm:poll", f);
    window.addEventListener("focus", f);
    // Opened: ready to type (the first button took the focus and its ring).
    input.current?.focus();
    return () => { window.removeEventListener("gtm:poll", f); window.removeEventListener("focus", f); };
  }, [refetch]);

  // A Mac notification was clicked (quick.rs "gtm:card"): that card, in view.
  const [focus, setFocus] = useState<string | undefined>();
  useEffect(() => {
    const f = (e: Event) => { const id = (e as CustomEvent<string>).detail; if (typeof id === "string" && id) { setFocus(id); refetch(); } };
    window.addEventListener("gtm:card", f);
    return () => window.removeEventListener("gtm:card", f);
  }, [refetch]);

  // The menu bar icon's count, and a Mac notification for each urgent one and for the morning brief (once each;
  // quick.rs keeps which).
  const urgentKey = items.filter((s) => s.urgent && s.status === "open").map((s) => s.id).join(",") + (brief ? `|${brief.id}` : "");
  useEffect(() => {
    if (!desk || loading) return;
    // Quiet hours (set on the server): the count still shows, no notifications.
    const urgent = quiet ? [] : items.filter((s) => s.urgent && s.status === "open").map((s) => ({ id: s.id, title: tx(s.title), body: `${tx(name(s.agent))} · ${tx(s.why)}` }));
    if (brief && !quiet) urgent.unshift({ id: brief.id, title: tx(brief.title), body: [...brief.happened.slice(0, 2).map((line) => tx(line)), brief.open ? tn(brief.open, "{count} card needs you.", "{count} cards need you.") : ""].filter(Boolean).join(" ") });
    void desk.report(open, urgent).catch(() => {});
  }, [desk, open, urgentKey, loading, quiet]); // eslint-disable-line react-hooks/exhaustive-deps

  // Escape closes the panel (a Spend? question takes its own Escape first).
  useEffect(() => {
    const f = (e: KeyboardEvent) => { if (e.key === "Escape" && !e.defaultPrevented) void desk?.hide().catch(() => {}); };
    document.addEventListener("keydown", f);
    return () => document.removeEventListener("keydown", f);
  }, [desk]);

  const go = (o: SuggestionOpen & { ask?: string; attach?: boolean }) => {
    if (desk) void desk.openMain(o).catch(() => goInApp(router.push, o));
    else goInApp(router.push, o);
  };
  const send = (e?: FormEvent) => {
    e?.preventDefault();
    const text = ask.trim(); if (!text) { input.current?.focus(); return; }
    setAsk("");
    go({ agent: "chief", ask: text });
  };

  const left = items.filter((s) => s.status === "open").length || open;
  const when = checkedLine(checkedAt, now);
  // What's left, then when it was checked: the check never cut off mid-word (a longer language wraps instead).
  const lead = left ? t("{count} for today from Chief of staff and your agents", { count: left }) : items.length ? t("All done for today") : "";

  return (
    <div className={desk ? "h-dvh p-0" : "flex min-h-dvh items-start justify-center bg-background-full p-6"}>
      <section role="dialog" aria-labelledby={headId}
        className={`flex ${desk ? "h-dvh" : "h-[calc(100dvh-3rem)]"} max-h-[640px] w-full max-w-[420px] flex-col overflow-hidden rounded-2xl border border-separator-border bg-background-full shadow-lg`}>
        <header className="flex items-center gap-3 border-b border-separator-border px-4 py-3">
          <AgentAvatar tint="sand" agent="chief" size="sm" badge={false} />
          <div className="flex min-w-0 flex-1 flex-col">
            <h1 id={headId} className="text-body-medium text-text-primary">{t("Your team")}</h1>
            {(lead || when) && <p className="text-body-2-regular text-text-tertiary">{lead}{lead && when ? " · " : ""}{when && <span className="whitespace-nowrap">{when}</span>}</p>}
          </div>
          <button type="button" onClick={() => go({ agent: "chief" })}
            className="shrink-0 cursor-pointer rounded-lg px-2 py-1 text-body-2-medium text-text-secondary outline-none hover:bg-background-secondary-hover hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring">{t("Open app")}</button>
        </header>

        <div className="min-h-0 flex-1 overflow-y-auto p-3">
          {loading ? <div className="h-28 animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading")} />
            : error && !items.length ? <p role="alert" className="p-2 text-body-2-regular text-text-secondary">{t("Couldn't load. It tries again in a minute.")}</p>
            : <div className="flex flex-col gap-2">
              <BriefBlock brief={brief} />
              {items.length ? <SuggestionsList items={items} open={(o) => go(o)} label={t("For today")} focus={focus} />
                : (!brief || briefQuiet(brief)) && <StartSomething onPick={(ask) => go({ agent: "chief", ask })} />}
            </div>}
        </div>

        <form onSubmit={send} className="flex flex-col gap-1.5 border-t border-separator-border p-3">
          <label htmlFor={askId} className="sr-only">{t("Ask Chief of staff")}</label>
          <div className="flex items-center gap-1.5 rounded-full border border-border-button-default bg-background-primary-default p-1 focus-within:ring-2 focus-within:ring-border-focus-ring">
            <button type="button" aria-label={t("Attach a file")} title={t("Attach a file")} onClick={() => go({ agent: "chief", attach: true })}
              className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary outline-none hover:bg-background-secondary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring">
              <RiAddLine className="size-5" aria-hidden />
            </button>
            <input ref={input} id={askId} value={ask} onChange={(e) => setAsk(e.target.value)} placeholder={t("Ask Chief of staff…")} autoComplete="off"
              className="min-w-0 flex-1 bg-transparent px-1 text-[14px] text-text-primary outline-none placeholder:text-text-tertiary" />
            <button type="submit" aria-label={t("Send to Chief of staff")} title={t("Send")} disabled={!ask.trim()}
              className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full bg-text-primary text-background-full outline-none disabled:cursor-default disabled:opacity-30 focus-visible:ring-2 focus-visible:ring-border-focus-ring focus-visible:ring-offset-1">
              <RiArrowUpLine className="size-4" aria-hidden />
            </button>
          </div>
          {desk && <p className="ps-2 text-[12px] text-text-tertiary">{t("⌥ Space opens this from anywhere")}</p>}
        </form>
      </section>
    </div>
  );
}
