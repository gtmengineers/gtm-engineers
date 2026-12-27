"use client";
// Alerts in the top bar: one button with the count; open it for each alert in plain words and the one button that
// fixes it. Outbound: Results' one thing to fix (its limits are in Outbound › Settings › Advanced). ABM: sends that
// failed (mail, gifts, emails, Slack), LinkedIn campaigns with an error, and ad spend off pace.
import { everyVisible } from "@/lib/poll";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { useAbmFlow } from "@/lib/abm-flow-store";
import { spendPace } from "@/components/abm-flow/ads";
import { Icon } from "@/components/icons";

export type Alert = { id: string; agent: "outbound" | "abm" | "competitors"; level: "bad" | "warn"; title: string; why: string; href: string; button: string };

/** ABM's alerts, from its own document. */
export function abmAlerts(s: ReturnType<typeof useAbmFlow>): Alert[] {
  if (!s.setup.done || s.sample) return [];
  const out: Alert[] = [];
  const mail = (s.mail ?? []).filter((m) => m.status === "failed" || (m as any).delivery === "returned");
  if (mail.length) out.push({ id: "abm:mail", agent: "abm", level: "bad", title: `ABM · ${mail.length} ${mail.length === 1 ? "piece" : "pieces"} of mail didn't arrive`, why: mail[0]!.note ?? `${mail[0]!.kind === "gift" ? "Gift" : "Postcard"} to ${mail[0]!.to.name}`, href: `/abm/plays/${mail[0]!.playId}?tab=runs`, button: "See it" });
  const emails = (s.asks ?? []).filter((k) => k.kind === "email" && k.sendError);
  if (emails.length) out.push({ id: "abm:email", agent: "abm", level: "bad", title: `ABM · ${emails.length} ${emails.length === 1 ? "email" : "emails"} didn't send`, why: emails[0]!.sendError!, href: `/abm/plays/${emails[0]!.playId}?tab=runs`, button: "See it" });
  const waitingEmails = (s.asks ?? []).filter((k) => k.kind === "email" && k.status === "approved" && !k.sentAt && !k.sendError && k.note);
  if (waitingEmails.length) out.push({ id: "abm:email-setup", agent: "abm", level: "warn", title: `ABM · ${waitingEmails.length} approved ${waitingEmails.length === 1 ? "email waits" : "emails wait"}`, why: waitingEmails[0]!.note!.replace(/^Waiting: /, ""), href: "/abm/connections", button: "Fix it" });
  const tells = (s.tells ?? []).filter((t) => t.error && !t.sent);
  if (tells.length) out.push({ id: "abm:slack", agent: "abm", level: "warn", title: "ABM · Slack messages to reps didn't go", why: tells[0]!.error!, href: "/abm/connections#slack", button: "Check Slack" });
  const li = s.campaigns.filter((c) => c.linkedin?.error);
  if (li.length) out.push({ id: "abm:linkedin", agent: "abm", level: "bad", title: `ABM · LinkedIn: ${li[0]!.name}`, why: li[0]!.linkedin!.error!, href: `/abm/ads/${li[0]!.id}`, button: "Open campaign" });
  if (s.campaigns.some((c) => c.status === "live")) {
    const sp = spendPace(s);
    if (sp.state !== "ok") out.push({ id: "abm:pace", agent: "abm", level: "warn", title: `ABM · ad spend ${sp.state} pace`, why: `$${sp.spend.toLocaleString("en-US")} spent, $${sp.expected.toLocaleString("en-US")} expected by now`, href: "/abm/ads", button: "Open campaigns" });
  }
  return out;
}

export function AlertsButton() {
  const s = useAbmFlow();
  const [server, setServer] = useState<Alert[]>([]);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const load = () => fetch("/api/alerts", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { alerts: [] })).then((j) => setServer(j.alerts ?? [])).catch(() => {});
    load(); return everyVisible(load, 120_000);
  }, []);
  useEffect(() => { if (!open) return; const f = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [open]);
  const all = [...server, ...abmAlerts(s)];
  if (!all.length) return null;
  const bad = all.some((a) => a.level === "bad");
  return (
    <span ref={ref} style={{ position: "relative" }}>
      <button className={`alerts-btn ${bad ? "bad" : "warn"}`} onClick={() => setOpen(!open)} aria-expanded={open} title="What needs fixing" aria-label={`${all.length} ${all.length === 1 ? "alert" : "alerts"}`}>
        <Icon name="info" size={14} /><span><b>{all.length}</b><span className="tblabel"> {all.length === 1 ? "alert" : "alerts"}</span></span></button>
      {open && <div className="alerts-pop" role="dialog" aria-label="Alerts">
        {all.map((a) => (
          <div key={a.id} className="alerts-row">
            <i className={a.level} aria-hidden />
            <span className="col" style={{ gap: 2, minWidth: 0, flex: 1 }}><b className="small">{a.title}</b><span className="tiny dim">{a.why}</span></span>
            <Link className="btn small" href={a.href} onClick={() => setOpen(false)}>{a.button}</Link>
          </div>))}
        <div className="tiny dim" style={{ padding: "6px 12px 4px" }}>Outbound's limits are in Outbound › Settings › Advanced</div>
      </div>}
    </span>
  );
}
