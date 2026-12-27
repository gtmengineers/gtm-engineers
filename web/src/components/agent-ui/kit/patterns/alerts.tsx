"use client";
import { t, tx } from "@/lib/i18n";

// Pattern 8 · "Tell me when…": one way to set an alert, in the agent profile. Event (what this agent can tell you
// about) · timing · where (the app and/or email). A rule that fires lands in the Notification Center (notify()).
import { RiAddLine } from "@remixicon/react";
import { useState } from "react";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { cx } from "@/components/agent-ui/utils/cx";
import { DEFAULT_TIMINGS, notify, type AlertEvents, type AlertRule } from "./registry";

export function AlertsGroup({ agent, events, rules: rules0, readOnly }: { agent: string; events: AlertEvents; rules: AlertRule[]; readOnly?: boolean }) {
  const [rules, setRules] = useState(rules0);
  const [adding, setAdding] = useState(false);
  const [draft, setDraft] = useState<Omit<AlertRule, "id" | "on">>({ event: events.events[0] ?? "", timing: (events.timings ?? DEFAULT_TIMINGS)[0]!, where: ["app", "email"] });
  const where = (w: AlertRule["where"]) => (w.length === 2 ? t("app + email") : w[0] === "email" ? t("email") : t("app"));
  const field = "h-9 min-w-0 rounded-lg bg-background-primary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
  return (
    <section className="flex flex-col gap-1.5" data-alerts>
      <div className="flex min-h-6 items-center justify-between px-1">
        <h3 className="text-[13px] leading-[18px] font-medium text-text-tertiary">{t("Tell me when…")}</h3>
        {!readOnly && !adding && <button type="button" onClick={() => setAdding(true)} className="flex h-7 cursor-pointer items-center gap-1 rounded-lg px-2 text-[13px] leading-[18px] font-medium text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary max-lg:h-11"><RiAddLine className="size-4" aria-hidden />{t("Add an alert")}</button>}
      </div>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3">
        {rules.map((r) => (
          <div key={r.id} data-alert-rule={r.id} className="flex min-h-11 scroll-m-4 items-center gap-2.5 border-b border-separator-border py-2 text-[14px] leading-5 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className={cx("truncate", r.on ? "text-text-primary" : "text-text-tertiary")}>{tx(r.event)}</span><span className="truncate text-[13px] leading-[18px] text-text-tertiary">{tx(r.timing)} · {where(r.where)}</span></span>
            {!readOnly && <Switch aria-label={t("{value1} alert on", { value1: r.event })} isSelected={r.on} onChange={(on) => setRules((rs) => rs.map((x) => (x.id === r.id ? { ...x, on } : x)))} />}
          </div>
        ))}
        {rules.length === 0 && !adding && <p className="flex min-h-11 items-center text-[14px] text-text-tertiary">{t("No alerts yet.")}</p>}
        {adding && (
          <div className="flex flex-col gap-2 py-3">
            <select aria-label={t("When")} value={draft.event} onChange={(e) => setDraft({ ...draft, event: e.target.value })} className={field}>{events.events.map((e) => <option key={e} value={e}>{tx(e)}</option>)}</select>
            <div className="flex flex-wrap items-center gap-2">
              <select aria-label={t("How soon")} value={draft.timing} onChange={(e) => setDraft({ ...draft, timing: e.target.value })} className={field}>{(events.timings ?? DEFAULT_TIMINGS).map((item) => <option key={item} value={item}>{tx(item)}</option>)}</select>
              {(["app", "email"] as const).map((w) => (
                <label key={w} className="flex h-9 cursor-pointer items-center gap-1.5 rounded-lg px-2 text-[14px] text-text-secondary max-lg:h-11">
                  <input type="checkbox" checked={draft.where.includes(w)} onChange={(e) => setDraft({ ...draft, where: e.target.checked ? [...draft.where, w] : draft.where.filter((x) => x !== w) })} />{w === "app" ? t("In the app") : t("Email")}
                </label>
              ))}
            </div>
            <div className="flex gap-2">
              <button type="button" disabled={!draft.where.length} onClick={() => {
                const r: AlertRule = { ...draft, id: `a${Date.now()}`, on: true };
                setRules([...rules, r]); setAdding(false);
                notify({ id: r.id, title: t("Alert set: {value1}", { value1: r.event }), description: t("{agent} tells you {value2} · {value3}", { agent: agent, value2: tx(r.timing).toLowerCase(), value3: where(r.where) }), timestamp: t("Now"), group: agent, category: "system", unread: true });
              }} className="h-9 cursor-pointer rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-4 text-body-medium text-white disabled:opacity-50 max-lg:h-11">{t("Set the alert")}</button>
              <button type="button" onClick={() => setAdding(false)} className="h-9 cursor-pointer rounded-full px-3 text-body-medium text-text-secondary hover:bg-background-secondary-hover max-lg:h-11">{t("Cancel")}</button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
