"use client";
// Connections → Publish ads → Meta. Paste the key from the customer's own Meta Business account,
// pick the ad account, Page and Pixel, see every change we made or were asked to make, and approve turning ads on.
// the media buyer's rules (pause losers, raise winners, with reasons and Undo), CRM stages sent to Meta, What won.
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";
import { Empty, Section, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";

type W = { id: string; kind: string; payload: any; status: string; result: any; error: string | null; requested_by: string; via: string; decided_by: string | null; created_at: string };
type Opt = { id: string; name: string | null; currency?: string | null };
type V = {
  connected: boolean; status?: string; last4?: string; metaUser?: string | null; expiresAt?: string | null;
  adAccount?: Opt | null; page?: Opt | null; pixel?: Opt | null; dailyCapUsd?: number | null; lastError?: string | null;
  options?: { accounts?: Opt[]; pages?: Opt[]; pixels?: Opt[]; error?: string }; writes: W[]; admin: boolean; canDecide: boolean;
  rules?: Rules; capi?: { enabled: boolean; map: Record<string, string>; pixel: Opt | null } | null;
  conversions?: { event_name: string; status: string; sent_at: string }[]; won?: Week[];
};
type Rules = { enabled: boolean; target_cpl_usd: number | null; pause_after_x: number; pause_cpl_x: number; min_spend_usd: number; raise_min_leads: number; raise_pct: number; auto_pause: boolean };
type Row = { ad_id: string; headline: string | null; spend: number; leads: number; cpl: number | null };
type Week = { week: string; ads: number; spend: number; leads: number; cpl: number | null; best: Row | null; worst: Row | null };

const DEMO: V = {
  connected: true, status: "ok", last4: "Zx9Q", metaUser: "GTM Engineers bot", expiresAt: null,
  adAccount: { id: "act_1029384756", name: "Fernway · US", currency: "USD" }, page: { id: "112233445566", name: "Fernway" }, pixel: { id: "998877", name: "Fernway site" },
  dailyCapUsd: 300, lastError: null, admin: true, canDecide: true,
  rules: { enabled: true, target_cpl_usd: 80, pause_after_x: 2, pause_cpl_x: 2, min_spend_usd: 20, raise_min_leads: 5, raise_pct: 20, auto_pause: false },
  capi: { enabled: true, map: { marketingqualifiedlead: "Lead", salesqualifiedlead: "Schedule", customer: "Purchase" }, pixel: { id: "998877", name: "Fernway site" } },
  conversions: [{ event_name: "Lead", status: "sent", sent_at: new Date(Date.now() - 50 * 60_000).toISOString() }, { event_name: "Lead", status: "sent", sent_at: new Date(Date.now() - 3 * 3600_000).toISOString() }, { event_name: "Schedule", status: "sent", sent_at: new Date(Date.now() - 20 * 3600_000).toISOString() }],
  won: [
    { week: "2026-11-16", ads: 4, spend: 612.4, leads: 9, cpl: 68.04, best: { ad_id: "120211223344", headline: "Close the books in 3 days, not 8", spend: 210.1, leads: 5, cpl: 42.02 }, worst: { ad_id: "120211223351", headline: "Audit-ready every month", spend: 168, leads: 0, cpl: null } },
    { week: "2026-11-09", ads: 3, spend: 488, leads: 5, cpl: 97.6, best: { ad_id: "120211220001", headline: "Your controller will thank you", spend: 190, leads: 3, cpl: 63.33 }, worst: { ad_id: "120211220002", headline: "Spreadsheets are a risk", spend: 160, leads: 1, cpl: 160 } },
  ],
  writes: [
    { id: "w4", kind: "set_budget", payload: { adSetId: "2385001", name: "US · Controllers", dailyBudgetUsd: 120, prevUsd: 100, reason: "6 leads at $41 each over 7 days, under the $80 target: $100 → $120 a day" }, status: "needs_approval", result: null, error: null, requested_by: "Media buyer", via: "agent", decided_by: null, created_at: new Date(Date.now() - 30 * 60_000).toISOString() },
    { id: "w3", kind: "set_status", payload: { adId: "120211223351", status: "PAUSED", reason: "Spent $168 with no leads in 7 days (target $80 a lead)" }, status: "done", result: { ad_id: "120211223351", status: "PAUSED" }, error: null, requested_by: "Media buyer", via: "agent", decided_by: null, created_at: new Date(Date.now() - 2 * 3600_000).toISOString() },
    { id: "w2", kind: "set_status", payload: { adId: "120211223344", status: "ACTIVE" }, status: "needs_approval", result: null, error: null, requested_by: "maya@fernway.io (Claude Code)", via: "mcp", decided_by: null, created_at: new Date(Date.now() - 4 * 60_000).toISOString() },
    { id: "w1", kind: "upload_paused_ad", payload: { headline: "Close the books in 3 days, not 8", name: "Close in 3 days" }, status: "done", result: { ad_id: "120211223344", status: "PAUSED" }, error: null, requested_by: "maya@fernway.io (Claude Code)", via: "mcp", decided_by: null, created_at: new Date(Date.now() - 9 * 60_000).toISOString() },
  ],
};
const isLive = () => (process.env.NEXT_PUBLIC_APP_MODE ?? "demo") === "live";
const ago = (iso: string) => { const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`; };
const usd = (x: number) => `$${x >= 100 ? Math.round(x) : x.toFixed(2).replace(/\.00$/, "")}`;
const what = (w: W) => w.kind === "upload_paused_ad" ? `Upload “${w.payload?.name ?? w.payload?.headline ?? "ad"}” paused`
  : w.kind === "set_status" ? `${w.payload?.status === "ACTIVE" ? "Turn on" : "Pause"} ad ${w.payload?.adId}`
  : w.kind === "set_budget" ? `Set ${w.payload?.name ? `“${w.payload.name}”` : `ad set ${w.payload?.adSetId}`} to ${usd(Number(w.payload?.dailyBudgetUsd))} a day` : w.kind;
const approveLabel = (w: W) => w.kind === "upload_paused_ad" ? "Upload paused" : w.kind === "set_budget" ? "Raise budget" : w.kind === "set_status" && w.payload?.status === "PAUSED" ? "Pause ad" : "Turn on";
const STAGES: Record<string, string> = { marketingqualifiedlead: "MQL", salesqualifiedlead: "SQL", opportunity: "Opportunity", customer: "Customer" };
const STATE: Record<string, { tone: "good" | "warn" | "bad" | "mute"; label: string }> = {
  needs_approval: { tone: "warn", label: "Waiting on you" }, queued: { tone: "mute", label: "Queued" }, running: { tone: "mute", label: "Running" },
  done: { tone: "good", label: "Done" }, failed: { tone: "bad", label: "Failed" }, declined: { tone: "mute", label: "Declined" }, unknown: { tone: "warn", label: "Check first" },
};

/** `connection`: the key, ad account, Page, Pixel and cap (Connections). `work`: the media buyer, CRM results, every
 *  change with Undo and What won (Creatives › Approved › Running on Meta). */
export function MetaPublish({ part = "connection" }: { part?: "connection" | "work" } = {}) {
  const live = isLive();
  const [v, setV] = useState<V | null>(null);
  const [token, setToken] = useState(""); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null);
  const [rules, setRules] = useState<Rules | null>(null);
  const [acct, setAcct] = useState(""); const [page, setPage] = useState(""); const [pixel, setPixel] = useState(""); const [cap, setCap] = useState("");
  const load = useCallback(async (account?: string) => {
    if (!live) { setV(DEMO); setRules(DEMO.rules!); return; }
    const u = account !== undefined ? `/api/meta?options=1&account=${encodeURIComponent(account)}` : "/api/meta?options=1";
    const j = await fetch(u, { cache: "no-store" }).then((r) => r.json()).catch(() => null);
    if (j && !j.error) { setV(j); if (j.rules) setRules(j.rules); } else setMsg({ bad: true, text: j?.error ?? "Couldn't load Meta" });
  }, [live]);
  useEffect(() => { void load(); }, [load]);
  const post = async (body: object) => {
    setBusy(true); setMsg(null);
    if (!live) { await new Promise((r) => setTimeout(r, 500)); setBusy(false); return { ok: true, j: {} as any }; }
    const r = await fetch("/api/meta", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy(false);
    if (!r?.ok) setMsg({ bad: true, text: j.error ?? "Couldn't save · try again" });
    return { ok: !!r?.ok, j };
  };

  if (!v) return null;
  const choosing = v.connected && v.status === "choose";
  if (part === "work" && !(v.connected && v.status === "ok")) return <Empty icon="megaphone" title="Connect Meta to see your ads here" text="Paste your own Meta key once; ads you upload from Approved show here with the media buyer" action={<Link className="btn small" href="/connections#meta-publish">Connect Meta</Link>} />;
  // A plain function (not a component) so inputs inside keep focus between renders.
  const wrap = (children: React.ReactNode) => part === "work" ? <div className="lst conn-list">{children}</div>
    : <Section title={<span id="meta-publish">Publish ads<span className="conn-gline">Upload ads to your ad accounts, paused · you turn them on</span></span>}><div className="lst conn-list">{children}</div></Section>;
  return wrap(<>
      {part === "connection" && <>
        <div className={`conn-row ${v.connected && v.status === "ok" ? "on" : v.status === "failing" ? "attention" : "off"}`}>
          <span className="conn-open" aria-hidden><ToolLogo name="Meta Ads" size={32} /></span>
          <span className="conn-main" style={{ cursor: "default" }}>
            <span className="conn-name">Meta Ads <span className="dim" style={{ fontWeight: 400 }}>· publishing</span></span>
            <span className="conn-meta">
              {!v.connected ? <span>Your own Meta key · ads go up paused</span>
                : v.status === "failing" ? <span className="conn-warn">{v.lastError}</span>
                : choosing ? <span>Key …{v.last4} checked · pick the ad account and Page</span>
                : <span title={v.metaUser ? `Key …${v.last4} · ${v.metaUser}` : undefined}>{v.adAccount?.name ?? v.adAccount?.id} · Page {v.page?.name}{v.pixel ? ` · Pixel ${v.pixel.name}` : ""}{v.dailyCapUsd ? ` · cap $${v.dailyCapUsd}/day` : ""} · {v.expiresAt ? `key expires ${v.expiresAt.slice(0, 10)}` : "key never expires"}</span>}
            </span>
          </span>
          <div className="conn-act">
            {v.connected && v.status === "ok" ? <><Status tone="good">Connected</Status>{v.admin && <button className="btn ghost small" disabled={busy} onClick={async () => { if ((await post({ action: "disconnect" })).ok) void load(); }}>Disconnect</button>}</>
              : <Link className="btn ghost small" href="/guides/meta-ads-key" target="_blank">How to get the key ↗</Link>}
          </div>
        </div>

        {(!v.connected || v.status === "failing") && v.admin && (
          <div className="liwho">
            <div className="liwho-txt"><span className="small" title="Business Settings → Users → System users → Generate new token. Tick ads_management, ads_read, business_management; set it to never expire.">Paste the key from your Meta Business account <span className="dim">· starts with EAA</span></span>
              {msg && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }} role={msg.bad ? "alert" : undefined}>{msg.text}</span>}</div>
            <form className="liwho-as" onSubmit={async (e) => { e.preventDefault(); if (!token.trim()) return; const r = await post({ action: "connect", token }); if (r.ok) { setToken(""); void load(); } }}>
              <input className="input" type="password" autoComplete="off" spellCheck={false} aria-label="Meta access key" placeholder="EAA…" value={token} onChange={(e) => setToken(e.target.value)} style={{ width: 240 }} />
              <button className="btn small primary" disabled={busy || !token.trim()}>{busy ? "Checking with Meta…" : "Check and save key"}</button>
            </form>
          </div>
        )}

        {choosing && v.admin && (
          <div className="liwho" style={{ flexWrap: "wrap", gap: 10 }}>
            {v.options?.error && <span className="tiny" style={{ color: "var(--er)" }}>{v.options.error}</span>}
            <label className="small">Ad account{" "}
              <select className="input" value={acct} onChange={(e) => { setAcct(e.target.value); setPage(""); setPixel(""); void load(e.target.value); }}>
                <option value="">Pick…</option>{(v.options?.accounts ?? []).map((a) => <option key={a.id} value={a.id}>{a.name ?? a.id}{a.currency ? ` · ${a.currency}` : ""}</option>)}
              </select></label>
            {acct && <label className="small">Page{" "}
              <select className="input" value={page} onChange={(e) => setPage(e.target.value)}>
                <option value="">Pick…</option>{(v.options?.pages ?? []).map((p) => <option key={p.id} value={p.id}>{p.name ?? p.id}</option>)}
              </select></label>}
            {acct && <label className="small">Pixel{" "}
              <select className="input" value={pixel} onChange={(e) => setPixel(e.target.value)}>
                <option value="">None</option>{(v.options?.pixels ?? []).map((p) => <option key={p.id} value={p.id}>{p.name ?? p.id}</option>)}
              </select></label>}
            {acct && <label className="small" title="Our agents never set a daily budget above this">Daily cap ${" "}
              <input className="input" inputMode="numeric" style={{ width: 90 }} value={cap} onChange={(e) => setCap(e.target.value.replace(/[^\d]/g, ""))} placeholder="300" /></label>}
            <button className="btn small primary" disabled={busy || !acct || !page} onClick={async () => { if ((await post({ action: "choose", adAccountId: acct, pageId: page, pixelId: pixel || null, dailyCapUsd: cap })).ok) void load(); }}>Use this account</button>
            {msg && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }}>{msg.text}</span>}
          </div>
        )}


        {v.connected && v.status === "ok" && <div className="liwho"><span className="small dim">The media buyer, every change with Undo and What won are in <Link className="lnk" href="/creatives/library?tab=running">Creatives › Approved › Running on Meta</Link></span></div>}
      </>}

      {part === "work" && <>
        {v.connected && v.status === "ok" && rules && (
          <div className="liwho" style={{ flexWrap: "wrap", gap: 10, borderTop: "1px solid var(--line, rgba(127,127,127,.15))" }}>
            <span className="small" style={{ minWidth: 110 }} title="Every hour after the ad numbers come in, it checks the ads you uploaded here. Pauses an ad that spent 2× your target with no lead, or whose cost per lead is 2× target. Suggests 20% more budget for an ad set under target with 5+ leads, never above your daily cap. Budget raises always wait for you; every change can be undone."><b>Media buyer</b></span>
            <label className="small row" style={{ gap: 6 }}><input type="checkbox" checked={rules.enabled} disabled={!v.admin} onChange={(e) => setRules({ ...rules, enabled: e.target.checked })} />On</label>
            <label className="small" title="What a lead is worth to you">Target cost per lead ${" "}
              <input className="input" inputMode="decimal" style={{ width: 70, height: 30 }} disabled={!v.admin} value={rules.target_cpl_usd ?? ""} placeholder="80" onChange={(e) => { const x = e.target.value.replace(/[^\d.]/g, ""); setRules({ ...rules, target_cpl_usd: x ? Number(x) : null }); }} /></label>
            <label className="small row" style={{ gap: 6 }} title="Off: pauses wait for you too"><input type="checkbox" checked={rules.auto_pause} disabled={!v.admin} onChange={(e) => setRules({ ...rules, auto_pause: e.target.checked })} />Pause losers without asking</label>
            {v.admin && <button className="btn small" disabled={busy} onClick={async () => { const r = await post({ action: "rules", rules }); if (r.ok) { setMsg({ text: "Rules saved" }); void load(); } }}>Save rules</button>}
            {v.admin && rules.enabled && <button className="btn ghost small" disabled={busy} onClick={async () => { const r = await post({ action: "buyer_run" }); if (r.ok) { const n = r.j.suggested?.length ?? 0; setMsg({ text: n ? `${n} suggestion${n > 1 ? "s" : ""} below` : "Nothing to change right now" }); void load(); } }}>Check ads now</button>}
            {msg && !choosing && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }} role={msg.bad ? "alert" : undefined}>{msg.text}</span>}
          </div>
        )}

        {v.connected && v.status === "ok" && v.capi && (
          <div className="liwho" style={{ flexWrap: "wrap", gap: 10 }}>
            <span className="small" style={{ minWidth: 110 }} title="When a HubSpot contact becomes one of these stages, Meta gets the event for your Pixel with the email hashed, so it can find more people like your real buyers. Each contact and stage is sent once."><b>CRM results to Meta</b></span>
            <label className="small row" style={{ gap: 6 }}><input type="checkbox" checked={v.capi.enabled} disabled={!v.admin || busy || !v.capi.pixel} onChange={async (e) => { if ((await post({ action: "capi", enabled: e.target.checked })).ok) { if (!live) setV({ ...v, capi: { ...v.capi!, enabled: e.target.checked } }); else void load(); } }} />Send</label>
            <span className="tiny dim">{v.capi.pixel ? Object.entries(v.capi.map).map(([k, e]) => `${STAGES[k] ?? k} → ${e}`).join(" · ") : "Pick a Pixel first"}</span>
            {(v.conversions?.length ?? 0) > 0 && <span className="tiny dim" title={v.conversions!.map((c) => `${c.event_name} · ${c.status} · ${ago(c.sent_at)}`).join("\n")}>· last sent {ago(v.conversions![0]!.sent_at)}{v.conversions!.some((c) => c.status === "failed") ? " · some failed" : ""}</span>}
          </div>
        )}

        {v.connected && v.writes.length > 0 && v.writes.map((w) => {
          const st = STATE[w.status] ?? { tone: "mute" as const, label: w.status };
          return (
            <div key={w.id} style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 12, padding: "10px 16px 10px 60px", borderTop: "1px solid var(--line, rgba(127,127,127,.15))" }}>
              <span style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
                <span className="small">{what(w)}{w.result?.ad_id && w.kind === "upload_paused_ad" ? <span className="dim"> · ad {w.result.ad_id}</span> : null}</span>
                {w.payload?.reason && w.payload.reason !== "Undo" && <span className="tiny" title="Why the media buyer suggested it">{w.payload.reason}</span>}
                <span className="tiny dim">{w.requested_by} · {ago(w.created_at)}{w.error ? <span style={{ color: w.status === "failed" ? "var(--er)" : undefined }}> · {w.error}</span> : null}</span>
              </span>
              <span className="row" style={{ gap: 8, flexShrink: 0 }}>
                {w.status === "needs_approval" && v.canDecide ? <>
                  <button className="btn small primary" disabled={busy} onClick={async () => { if ((await post({ action: "decide", id: w.id, approve: true })).ok) void load(); }}>{approveLabel(w)}</button>
                  <button className="btn ghost small" disabled={busy} onClick={async () => { if ((await post({ action: "decide", id: w.id, approve: false })).ok) void load(); }}>Decline</button>
                </> : <>
                  <Status tone={st.tone}>{st.label}</Status>
                  {w.status === "done" && v.canDecide && (w.kind === "set_budget" ? w.result?.prev_usd != null : w.kind === "set_status") && w.payload?.reason !== "Undo" &&
                    <button className="btn ghost small" disabled={busy} title={w.kind === "set_budget" ? `Back to ${usd(Number(w.result.prev_usd))} a day` : w.payload?.status === "PAUSED" ? "Turn the ad back on" : "Pause it again"} onClick={async () => { if ((await post({ action: "undo", id: w.id })).ok) void load(); }}>Undo</button>}
                </>}
              </span>
            </div>
          );
        })}

        {v.connected && (v.won?.length ?? 0) > 0 && (
          <div style={{ padding: "10px 16px 12px 60px", borderTop: "1px solid var(--line, rgba(127,127,127,.15))" }}>
            <span className="small"><b>What won</b> <span className="tiny dim">· ads uploaded here, by week</span></span>
            {v.won!.map((w) => (
              <div key={w.week} className="tiny" style={{ display: "flex", flexWrap: "wrap", gap: "2px 14px", marginTop: 6 }}>
                <span className="dim" style={{ minWidth: 92 }}>Week of {new Date(w.week + "T00:00:00Z").toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" })}</span>
                <span>{w.ads} ads · {usd(w.spend)} · {w.leads} leads{w.cpl != null ? ` · ${usd(w.cpl)} a lead` : ""}</span>
                {w.best && <span style={{ color: "var(--ok, inherit)" }} title={`Ad ${w.best.ad_id}`}>Best: “{w.best.headline ?? w.best.ad_id}” {w.best.cpl != null ? `${usd(w.best.cpl)} a lead` : ""}</span>}
                {w.worst && <span className="dim" title={`Ad ${w.worst.ad_id}`}>Worst: “{w.worst.headline ?? w.worst.ad_id}” {w.worst.cpl != null ? `${usd(w.worst.cpl)} a lead` : "no leads"}</span>}
              </div>))}
          </div>
        )}
      </>}
  </>);
}
