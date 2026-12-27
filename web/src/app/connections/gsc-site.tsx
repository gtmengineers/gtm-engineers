"use client";
// The Search Console property in use, with Change. Domain properties first; "Automatic" follows the website.
import { useEffect, useState } from "react";
import { useStore } from "@/lib/store";

type Site = { siteUrl: string; permission: string; kind: "domain" | "url-prefix" };
const label = (s: string) => s.startsWith("sc-domain:") ? `${s.slice(10)} · whole domain` : s.replace(/\/$/, "");

export function GscSite() {
  const site = useStore().context?.site ?? "";
  const [d, setD] = useState<{ sites: Site[]; chosen: string | null; auto: string | null; error?: string } | null>(null);
  const [busy, setBusy] = useState(false); const [msg, setMsg] = useState("");
  const load = () => fetch(`/api/connections/search-console?domain=${encodeURIComponent(site)}`, { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => setD({ sites: [], chosen: null, auto: null, error: "Couldn't load your properties" }));
  useEffect(() => { void load(); }, [site]); // eslint-disable-line react-hooks/exhaustive-deps
  async function pick(v: string) {
    setBusy(true); setMsg("");
    const r = await fetch("/api/connections/search-console", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ site: v === "" ? null : v }) });
    const j = await r.json().catch(() => ({})); setBusy(false);
    if (!r.ok) { setMsg(j.error ?? "Couldn't save"); return; }
    setMsg("Saved · your numbers come from this property now"); void load();
  }
  if (!d) return <div className="liwho">Reading your Search Console properties…</div>;
  if (d.error) return <div className="liwho" style={{ color: "var(--er)" }}>{d.error}</div>;
  const using = d.chosen ?? d.auto;
  const sorted = [...d.sites].sort((a, b) => (a.kind === b.kind ? a.siteUrl.localeCompare(b.siteUrl) : a.kind === "domain" ? -1 : 1));
  return (
    <div className="liwho">
      <div className="liwho-txt">
        <span className="small">{using ? <>Using <b>{label(using)}</b>{!d.chosen && <span className="dim"> · matched to {site}</span>}</> : <span style={{ color: "var(--warn, #9a5b00)" }}>No property matches {site || "your website"} · pick one</span>}</span>
        {msg && <span className="tiny dim">{msg}</span>}
      </div>
      <label className="liwho-as"><span className="dim">Property</span>
        <select className="input ob-select" aria-label="Search Console property" disabled={busy || !d.sites.length} value={d.chosen ?? ""} onChange={(e) => pick(e.target.value)}>
          <option value="">{d.auto ? `Automatic (${label(d.auto)})` : "Pick a property"}</option>
          {sorted.map((s) => <option key={s.siteUrl} value={s.siteUrl}>{label(s.siteUrl)}</option>)}
        </select>
      </label>
    </div>
  );
}
