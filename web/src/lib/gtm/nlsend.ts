"use client";
// Newsletter live: the issue goes out through the customer's own Mailchimp or Kit (app/api/newsletter →
// pipeline/newsletter/send.ts). Every state shown comes from what the tool answered: a test is "sent" only when the
// tool took it, an issue is "scheduled" only when the tool scheduled it, and results come from the tool's report.
// Other tools are copy and paste: the issue as email HTML to copy or download.
import { useEffect, useState } from "react";
import { isLive } from "../mode";
import { helpers } from "../store";
import { gtmNow, iso, set, stamp, today } from "./state";
import { toast } from "./shared";
import { planIssue } from "./schedule";
import { issueDay, sendTimeOf } from "./issue";
import type { Issue } from "./types";

export type NlAudience = { id: string; name: string; count: number | null; listId?: string };
export type NlAudiences = { tool: "mailchimp" | "kit" | null; name?: string; lists?: NlAudience[]; segments?: NlAudience[]; error?: string };

// ---- lists and segments, read from their tool -----------------------------------------------------------------------
let shared: { at: number; p: Promise<NlAudiences> } | null = null;
export function loadAudiences(force = false): Promise<NlAudiences> {
  if (!force && shared && Date.now() - shared.at < 60_000) return shared.p;
  const p = fetch("/api/newsletter?what=audiences", { cache: "no-store" })
    .then(async (r) => { const j = await r.json().catch(() => ({})); return r.ok ? (j as NlAudiences) : { tool: null, error: j.error || "Couldn't read your newsletter tool" }; })
    .catch(() => ({ tool: null, error: "Couldn't reach the server · try again" }) as NlAudiences);
  shared = { at: Date.now(), p }; return p;
}
/** Live: the connected tool's lists and segments (undefined while loading). Demo: null. */
export function useNlAudiences(): NlAudiences | null | undefined {
  const [a, setA] = useState<NlAudiences | null | undefined>(isLive() ? undefined : null);
  useEffect(() => { if (!isLive()) return; let on = true; void loadAudiences().then((x) => on && setA(x)); return () => { on = false; }; }, []);
  return a;
}

/** Live: the newsletter's tool from the server's answer. A newly connected Mailchimp or Kit moves setup on. */
export function takeTool(a: NlAudiences, listId?: string) {
  if (!a.tool) return;
  const list = a.lists?.find((l) => l.id === listId) ?? a.lists?.[0];
  set((g) => {
    const nl = g.newsletter;
    nl.tool = { name: a.name ?? (a.tool === "kit" ? "Kit" : "Mailchimp"), key: a.tool!, listId: list?.id, audience: list?.name ?? "Your list", count: list?.count ?? 0 };
    if (nl.setup === "connect" || nl.setup === "reading") nl.setup = "confirm";
  });
}
/** Live: another tool, copy and paste (no connection, nothing sent for them). */
export function pickCopyTool(name: string) {
  set((g) => { g.newsletter.tool = { name, key: "copy", audience: "Your list", count: 0 }; g.newsletter.draftOnly = true; if (g.newsletter.setup === "connect") g.newsletter.setup = "confirm"; });
}
export const sends = () => { const k = gtmNow().newsletter.tool?.key; return isLive() && (k === "mailchimp" || k === "kit"); };
export const copyOnly = () => isLive() && gtmNow().newsletter.tool?.key === "copy";

// ---- the issue as email HTML ----------------------------------------------------------------------------------------
const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const safeUrl = (u?: string) => { const x = String(u ?? "").trim(); if (!x) return ""; const full = /^https?:\/\//i.test(x) ? x : /^[\w.-]+\.[a-z]{2,}(\/|$)/i.test(x) ? `https://${x}` : ""; return esc(full); };
const inline = (t: string) => esc(t).replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>").replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, (_m, a, h) => `<a href="${h}" style="color:inherit">${a}</a>`);
const paras = (t: string) => t.split(/\n\s*\n/).map((p) => p.trim()).filter(Boolean).map((p) => {
  const lines = p.split("\n"); const list = lines.every((l) => /^\s*([-*•]|\d+[.)])\s+/.test(l));
  return list ? `<ul style="margin:0 0 16px;padding-left:20px">${lines.map((l) => `<li style="margin:0 0 6px">${inline(l.replace(/^\s*([-*•]|\d+[.)])\s+/, ""))}</li>`).join("")}</ul>`
    : `<p style="margin:0 0 16px">${lines.map(inline).join("<br>")}</p>`;
}).join("");
/** The issue as email HTML. Mailchimp gets its unsubscribe and address tags; Kit and pasted copies get their tool's own footer. */
export function issueHtml(i: Issue, o: { footer?: "mailchimp" | "none"; color?: string } = {}): string {
  const c = o.color || "#1F3A5F";
  const body = i.blocks.map((b) => {
    if (b.kind === "heading") return `<h2 style="margin:24px 0 12px;font-size:24px;line-height:1.25;color:${c}">${inline(b.text)}</h2>`;
    if (b.kind === "text") return `<div style="font-size:16px;line-height:1.6">${paras(b.text)}</div>`;
    if (b.kind === "button") { const h = safeUrl(b.href); return h ? `<p style="margin:20px 0;text-align:center"><a href="${h}" style="display:inline-block;padding:12px 22px;border-radius:6px;background:${c};color:#ffffff;text-decoration:none;font-weight:600">${esc(b.text)}</a></p>` : ""; }
    if (b.kind === "divider") return `<hr style="border:0;border-top:1px solid #e5e5e5;margin:24px 0">`;
    return "";   // pictures aren't hosted for email yet
  }).join("\n");
  const foot = o.footer === "mailchimp" ? `<p style="margin:32px 0 0;font-size:12px;color:#888;text-align:center">*|LIST:ADDRESSLINE|*<br><a href="*|UNSUB|*" style="color:#888">Unsubscribe</a> · <a href="*|UPDATE_PROFILE|*" style="color:#888">Update preferences</a></p>` : "";
  return `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${esc(i.subject)}</title></head>`
    + `<body style="margin:0;background:#ffffff"><span style="display:none;max-height:0;overflow:hidden">${esc(i.preview)}</span>`
    + `<div style="max-width:600px;margin:0 auto;padding:24px;font-family:Helvetica,Arial,sans-serif;color:#222">${body}${foot}</div></body></html>`;
}
/** When the issue goes out: its day at its own hour, else the newsletter's, in this browser's time zone. */
export const sendIso = (i: Issue) => sendTimeOf(i, gtmNow().newsletter);

// ---- talking to their tool -------------------------------------------------------------------------------------------
async function post(body: Record<string, unknown>): Promise<any> {
  const r = await fetch("/api/newsletter", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  if (!r) throw new Error("Couldn't reach the server · try again");
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || "Your newsletter tool didn't answer · try again");
  return j;
}
function payload(i: Issue) {
  const nl = gtmNow().newsletter; const t = nl.tool!; const color = gtmNow().creatives.brand?.colors?.[0];
  const company = String(helpers.state().context?.company ?? "");
  return { tool: t.key, issueId: i.id, campaignId: i.campaignId, listId: t.listId, segmentId: i.segmentId, subject: i.subject, preview: i.preview,
    title: `${company ? `${company} · ` : ""}Issue #${i.no}`, fromName: i.from.name || nl.fromName, replyTo: i.from.email || nl.fromEmail,
    html: issueHtml(i, { footer: t.key === "mailchimp" ? "mailchimp" : "none", color }) };
}
const mark = (id: string, f: (i: Issue) => void) => set((g) => { const i = g.newsletter.issues.find((x) => x.id === id); if (i) f(i); });

/** A test to a few addresses through their tool. Throws the tool's reason when it didn't go. */
export async function testLive(issueId: string, emails: string[]): Promise<string[]> {
  const i = gtmNow().newsletter.issues.find((x) => x.id === issueId); if (!i) return [];
  const r = await post({ action: "test", ...payload(i), once: crypto.randomUUID(), emails });
  mark(issueId, (x) => { x.campaignId = r.campaignId; x.tested = r.to; x.log.unshift({ at: stamp(), text: `Test sent through ${gtmNow().newsletter.tool?.name} to ${r.to.join(", ")}` }); });
  return r.to;
}
/** Approve: put it in their tool, scheduled (or as a draft when "Send it for me" is off). Only what the tool did is shown. */
export async function pushLive(issueId: string): Promise<void> {
  const g = gtmNow(); const i = g.newsletter.issues.find((x) => x.id === issueId); if (!i) return;
  const tool = g.newsletter.tool?.name ?? "your tool";
  const r = await post({ action: "push", ...payload(i), sendAt: g.newsletter.draftOnly ? null : sendIso(i) });
  set((g2) => {
    const x = g2.newsletter.issues.find((y) => y.id === issueId); if (!x) return;
    x.campaignId = r.campaignId; x.pushed = { state: r.state, at: new Date().toISOString(), sendAt: r.sendAt ?? null }; x.state = "scheduled";
    x.blocks.forEach((b) => { if (b.creativeId) { const c = g2.creatives.items.find((y) => y.id === b.creativeId); if (c) c.state = "approved"; } });
    const when = r.sendAt ? new Date(r.sendAt).toLocaleString("en-US", { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) : "";
    const also = r.note ? ` ${r.note}` : "";
    x.log.unshift({ at: stamp(), text: r.state === "scheduled" ? `Approved · scheduled in ${tool} for ${when}${also && `.${also}`}` : r.note ?? `Approved · saved as a draft in ${tool}` });
    toast(g2, r.state === "scheduled" ? `Scheduled in ${tool} for ${when}.${also}` : r.note ?? `Saved as a draft in ${tool}. Send it from there.`, "/newsletter");
  });
}
/** Off the schedule in their tool too. */
export async function unscheduleLive(issueId: string): Promise<void> {
  const g = gtmNow(); const i = g.newsletter.issues.find((x) => x.id === issueId); if (!i) return;
  if (i.campaignId && i.pushed?.state === "scheduled" && g.newsletter.tool?.key && g.newsletter.tool.key !== "copy") {
    await post({ action: "unschedule", tool: g.newsletter.tool.key, issueId: i.id, campaignId: i.campaignId });
    if (g.newsletter.tool.key === "kit") mark(issueId, (x) => { x.campaignId = undefined; });
  }
  mark(issueId, (x) => { x.state = "review"; x.pushed = undefined; x.log.unshift({ at: stamp(), text: "Unscheduled" }); });
}

/** Results from their tool for issues whose send time has passed: an issue counts as sent only when the tool says so. */
let syncing = false;
export async function syncReports(): Promise<void> {
  const g = gtmNow(); const key = g.newsletter.tool?.key; if (syncing || !isLive() || (key !== "mailchimp" && key !== "kit")) return;
  const now = Date.now(); const day = iso(today(g));
  const due = g.newsletter.issues.filter((i) => i.campaignId && ((i.state === "scheduled" && i.pushed?.state === "scheduled" && (i.pushed.sendAt ? Date.parse(i.pushed.sendAt) <= now : issueDay(i) <= day))
    || (i.state === "sent" && (!i.stats || i.sendAt >= iso(new Date(now - 14 * 864e5))))));
  if (!due.length) return;
  syncing = true;
  try {
    for (const i of due.slice(0, 6)) {
      const r = await fetch(`/api/newsletter?what=report&tool=${key}&campaign=${encodeURIComponent(i.campaignId!)}`, { cache: "no-store" }).then((x) => (x.ok ? x.json() : null)).catch(() => null);
      const rep = r?.report; if (!rep) continue;
      set((g2) => {
        const x = g2.newsletter.issues.find((y) => y.id === i.id); if (!x) return;
        const first = x.state !== "sent";
        x.state = "sent"; x.to = { ...x.to, count: rep.sent };
        x.stats = { delivered: rep.delivered, opens: rep.opens, clicks: rep.clicks, unsubs: rep.unsubs, links: rep.links ?? [], first24: [] };
        if (first) { x.log.unshift({ at: stamp(), text: `Sent by ${g2.newsletter.tool?.name} to ${rep.sent.toLocaleString("en-US")} people` }); if (!g2.newsletter.issues.some((y) => y.state !== "sent" && (y.nl ?? "main") === (x.nl ?? "main"))) planIssue(g2, x.nl ?? "main"); }
      });
    }
  } finally { syncing = false; }
}
/** Live pages that show issues keep their results in step with the tool. */
export function useNlSync() { useEffect(() => { if (isLive()) void syncReports(); }, []); }

// ---- copy and download -----------------------------------------------------------------------------------------------
export async function copyHtml(i: Issue): Promise<boolean> {
  const html = issueHtml(i, { color: gtmNow().creatives.brand?.colors?.[0] });
  try { await navigator.clipboard.writeText(html); return true; } catch { return false; }
}
export function downloadHtml(i: Issue) {
  const html = issueHtml(i, { color: gtmNow().creatives.brand?.colors?.[0] });
  const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([html], { type: "text/html" }));
  a.download = `issue-${i.no}.html`; document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}
