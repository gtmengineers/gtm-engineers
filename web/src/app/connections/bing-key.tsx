"use client";
// Bing Webmaster Tools on Connections: paste your API key (checked with Bing, never shown again), then pick which
// Bing site we read. Demo: any key connects Fernway's made-up site.
import { useEffect, useState } from "react";
import { act, useStore } from "@/lib/store";

type Site = { url: string; verified: boolean };
const label = (u: string) => u.replace(/^https?:\/\//, "").replace(/\/$/, "");
const HOW = "In Bing Webmaster Tools: Settings (top right) › API access › Generate API key. One key covers all your sites.";

export function BingKey({ on, live, onDone }: { on: boolean; live: boolean; onDone: () => void }) {
  const site = useStore().context?.site ?? "";
  const [key, setKey] = useState(""); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null);
  const [d, setD] = useState<{ sites: Site[]; chosen: string | null; auto: string | null; error?: string } | null>(null);
  const load = () => fetch(`/api/connections/bing?domain=${encodeURIComponent(site)}`, { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => setD({ sites: [], chosen: null, auto: null, error: "Couldn't load your Bing sites" }));
  useEffect(() => { if (on && live) void load(); }, [on, live, site]); // eslint-disable-line react-hooks/exhaustive-deps

  async function connect() {
    setBusy(true); setMsg(null);
    if (!live) {
      await new Promise((r) => setTimeout(r, 900));
      act.setTool("bing-webmaster", { as: `Key …${key.trim().slice(-4)} · 1 site`, at: new Date().toISOString().slice(0, 10) }, {});
      setBusy(false); setKey(""); onDone(); return;
    }
    const r = await fetch("/api/connections/bing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ key }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setBusy(false);
    if (!r?.ok) { setMsg({ bad: true, text: j.error ?? "Couldn't connect · try again" }); return; }
    setKey(""); setMsg({ text: `Connected · ${j.sites} ${j.sites === 1 ? "site" : "sites"}` }); onDone();
  }
  async function pick(v: string) {
    setBusy(true); setMsg(null);
    const r = await fetch("/api/connections/bing", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ site: v === "" ? null : v }) });
    const j = await r.json().catch(() => ({})); setBusy(false);
    if (!r.ok) { setMsg({ bad: true, text: j.error ?? "Couldn't save" }); return; }
    setMsg({ text: "Saved · Bing numbers come from this site now" }); void load();
  }

  if (!on) return (
    <div className="liwho">
      <div className="liwho-txt"><span className="small" title={HOW}>Paste your Bing Webmaster Tools API key <span className="dim">· Settings › API access</span></span>
        {msg && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }} role={msg.bad ? "alert" : undefined}>{msg.text}</span>}</div>
      <form className="liwho-as" onSubmit={(e) => { e.preventDefault(); if (key.trim()) void connect(); }}>
        <input className="input" type="password" autoComplete="off" spellCheck={false} aria-label="Bing API key" placeholder="API key" value={key} onChange={(e) => setKey(e.target.value)} style={{ width: 220 }} />
        <button className="btn small primary" disabled={busy || !key.trim()}>{busy ? "Checking…" : "Connect Bing"}</button>
      </form>
    </div>
  );
  if (!live) return <div className="liwho"><div className="liwho-txt"><span className="small">Using <b>{site || "fernway.io"}</b><span className="dim"> · matched to your website</span></span></div></div>;
  if (!d) return <div className="liwho">Reading your Bing sites…</div>;
  if (d.error) return <div className="liwho" style={{ color: "var(--er)" }}>{d.error}</div>;
  const using = d.chosen ?? d.auto;
  return (
    <div className="liwho">
      <div className="liwho-txt">
        <span className="small">{using ? <>Using <b>{label(using)}</b>{!d.chosen && <span className="dim"> · matched to {site}</span>}</> : <span style={{ color: "var(--warn, #9a5b00)" }}>No Bing site matches {site || "your website"} · pick one</span>}</span>
        {msg && <span className="tiny dim">{msg.text}</span>}
      </div>
      <label className="liwho-as"><span className="dim">Site</span>
        <select className="input ob-select" aria-label="Bing site" disabled={busy || !d.sites.length} value={d.chosen ?? ""} onChange={(e) => pick(e.target.value)}>
          <option value="">{d.auto ? `Automatic (${label(d.auto)})` : "Pick a site"}</option>
          {d.sites.map((s) => <option key={s.url} value={s.url}>{label(s.url)}{s.verified ? "" : " · not verified"}</option>)}
        </select>
      </label>
    </div>
  );
}
