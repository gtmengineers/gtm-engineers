"use client";
// Rows in, in the table's side panel: the table's webhook URL and API, skipping rows already there on
// a column, scheduled sources (find companies, Google Maps, companies hiring for a role, a CRM list), and the ad audiences
// built by "Add to ad audience" columns.
import { ImportCsv } from "@/components/outbound-table";
import { RemoteSelect } from "@/components/own-accounts";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { post } from "@/components/outbound-agent";

// Source forms: every control has a label and the full width; country is picked by name.
import { COUNTRIES as COUNTRY } from "@/lib/countries";
import { cents } from "@/lib/money";
import { usePublicOrigin } from "@/lib/public-origin";
const Field = ({ label, children }: { label: string; children: ReactNode }) => <label className="ob-field"><span>{label}</span>{children}</label>;
type Source = { id: string; kind: "search" | "maps" | "jobs" | "crm" | "post" | "heyreach" | "luma" | "instagram" | "meta_ads" | "google" | "apify" | "page" | "visitors" | "tool"; params: any; every: "once" | "daily" | "weekly" | "monthly"; paused: boolean; next_at: string | null; last_at: string | null; last_note: string | null };
type Data = { key: string; dedupe_key: string | null; sources: Source[]; labels: Record<string, string>; audiences: { platform: string; audience: string; people: number }[] };
const EVERY: [Source["every"], string][] = [["once", "Once"], ["daily", "Every day"], ["weekly", "Every week"], ["monthly", "Every month"]];
const PLAT: Record<string, string> = { meta: "Meta", google: "Google", linkedin: "LinkedIn" };

function summary(s: Source) {
  const p = s.params ?? {};
  switch (s.kind) {
    case "search": return [p.filters?.keywords?.join(", "), p.filters?.countries?.join(", ")].filter(Boolean).join(" · ") || "Your ICP";
    case "maps": return p.q;
    case "jobs": return `Hiring: ${p.role}`;
    case "crm": return `${p.app === "salesforce" ? "Salesforce" : "HubSpot"}${p.list ? ` · ${p.list}` : ""}`;
    case "post": return String(p.post ?? "").replace(/^https?:\/\/(www\.)?/, "").slice(0, 60);
    case "heyreach": return `HeyReach list${p.list_name ? ` · ${p.list_name}` : ""}`;
    case "luma": return `Luma · ${String(p.event ?? "").replace(/^https?:\/\//, "").slice(0, 50)}`;
    case "instagram": return `Instagram: ${p.q}`;
    case "meta_ads": return `Meta ads: ${p.q || p.page}${p.country ? ` · ${p.country}` : ""}${p.per === "ad" ? " · per ad" : ""}`;
    case "google": return `Google: ${p.q}`;
    case "apify": return `Apify: ${p.actor}`;
    case "page": return String(p.url ?? "").replace(/^https?:\/\/(www\.)?/, "").slice(0, 60);
    case "visitors": return `Last ${p.days ?? 30} days${p.identify ? " · company look-up on" : ""}`;
    case "tool": return `${p.name ?? "A tool"}${Object.entries(p.input ?? {}).find(([k, x]) => k !== "country" && typeof x === "string" && x) ? `: ${String(Object.entries(p.input).find(([k, x]) => k !== "country" && typeof x === "string" && x)![1]).replace(/^https?:\/\/(www\.)?/, "").slice(0, 50)}` : ""}`;
  }
}

export function SourcesPanel({ tableId, cols, onClose, onChanged, closeLabel, preset, onBack }: { tableId: string; cols: { key: string; name: string }[]; onClose: () => void; onChanged: () => void; closeLabel: string; preset?: string; onBack?: () => void }) {
  const [d, setD] = useState<Data | null>(null);
  const pub = usePublicOrigin();
  const [err, setErr] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  // Opened from Find › Start from a source: that source's form is open, ready to fill in.
  useEffect(() => { if (preset) setAdd({ kind: preset as Source["kind"], every: "once", limit: 25, q: "", country: "us", role: "", app: "hubspot", list: "", keywords: "" }); }, [preset]);
  const [add, setAdd] = useState<{ kind: Source["kind"]; every: Source["every"]; limit: number; q: string; country: string; role: string; app: string; list: string; keywords: string; post?: string; hr_list?: string; hr_name?: string; event?: string; page?: string; status?: string; start?: string; end?: string; sort?: string; per?: string; place?: string; language?: string; actor?: string; input?: string; account?: string; area?: string } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  // Opened from a start card: only that source's question, under its own heading, until it's added.
  const [focus, setFocus] = useState(!!preset);
  const ASK: Record<string, [string, string]> = {
    maps: ["Find local businesses", "Which kind of business, and where?"], post: ["Get leads from a LinkedIn post", "Paste the post: we pull who liked and commented"],
    jobs: ["Find companies hiring", "Which role gives the need away?"], luma: ["Get leads from an event", "Paste the Luma event link"],
    heyreach: ["Import from HeyReach", "Pick the list to bring in"], google: ["Get leads from Google results", "What should we search for?"],
    meta_ads: ["Find companies running ads", "Words in their ads, or one advertiser's page"], instagram: ["Get leads from Instagram", "Words in their name or bio"],
    crm: ["Import from your CRM", "Pick the CRM and the list"], page: ["Get exhibitors and sponsors", "Paste the exhibitor, sponsor or member page"],
    visitors: ["Your website visitors", "Companies your website tag recognized"], apify: ["Run a scraper", "The actor and its inputs"], search: ["Find companies", "Keywords to search for"],
  };
  const ask = focus && add ? ASK[add.kind] : undefined;
  const load = useCallback(async () => { const r = await fetch(`/api/outbound/rowsio?table_id=${tableId}`, { cache: "no-store" }); const j = await r.json(); if (!r.ok) setErr(j.error); else setD(j); }, [tableId]);
  useEffect(() => { load(); }, [load]);
  const url = d ? `${pub}/api/outbound/hooks/table/${d.key}` : "";
  async function act(body: any, label: string) {
    setBusy(label); setErr(null);
    const { ok, j } = await post("/api/outbound/rowsio", { table_id: tableId, ...body });
    setBusy(null);
    if (!ok) { setErr(j.error); return null; }
    await load(); onChanged(); return j;
  }
  async function copy() { try { await navigator.clipboard.writeText(url); setCopied(true); setTimeout(() => setCopied(false), 1500); } catch { /* select it instead */ } }
  async function saveSource() {
    if (!add) return;
    const params = add.kind === "maps" ? { q: add.area?.trim() ? `${add.q.trim()} in ${add.area.trim()}` : add.q, country: add.country || "us", limit: add.limit } : add.kind === "jobs" ? { role: add.role, limit: add.limit } : add.kind === "crm" ? { app: add.app, list: add.list, limit: add.limit } : add.kind === "post" ? { post: add.post ?? "", limit: add.limit } : add.kind === "heyreach" ? { list: add.hr_list ?? "", list_name: add.hr_name ?? "", limit: add.limit } : add.kind === "luma" ? { event: add.event ?? "", limit: add.limit } : add.kind === "instagram" ? { q: add.q, place: add.place, language: add.language, limit: add.limit } : add.kind === "meta_ads" ? { q: add.q, page: add.page, country: add.country, status: add.status, start: add.start, end: add.end, sort: add.sort, per: add.per, limit: add.limit } : add.kind === "google" ? { q: add.q, country: add.country, limit: add.limit } : add.kind === "page" ? { url: (add as any).url ?? "", label: (add as any).label ?? "", pages: (add as any).pages ?? 3, limit: add.limit } : add.kind === "visitors" ? { days: (add as any).days ?? 30, identify: !!(add as any).identify, limit: add.limit } : add.kind === "apify" ? { actor: add.actor, input: add.input, account: add.account, limit: add.limit } : { filters: { keywords: add.keywords.split(",").map((x) => x.trim()).filter(Boolean), ...(add.country ? { countries: [add.country] } : {}) }, limit: add.limit };
    const j = await act({ action: "source", source: { kind: add.kind, params, every: add.every } }, "save");
    if (j) { setAdd(null); setFocus(false); await act({ action: "run_source", id: j.id }, `run:${j.id}`); }
  }
  return (
    <>
      <header><span className="row" style={{ gap: 6 }}>{onBack && <button className="btn ghost small" aria-label="All ways to add rows" onClick={onBack}>←</button>}{ask ? ask[0] : "Add rows"}</span><button className="btn ghost small" onClick={onClose}>{closeLabel}</button></header>
      <div className="pl-feed">
        {!d ? (err ? <div className="pl-act err">{err}</div> : <div className="pl-act"><span className="pl-spin" />Loading…</div>) : (
          <>
            {ask && <span className="small dim">{ask[1]}</span>}
            {!ask && <><div className="col" style={{ gap: 6 }}>
              <b className="small">Webhook and API</b>
              <div className="ob-keyrow"><code className="small" title={url}>{url}</code><button className="btn small" onClick={copy}>{copied ? "Copied" : "Copy"}</button></div>
              <span className="tiny dim">POST a JSON record, a list, or {"{\"rows\": [...]}"} to add rows (up to 1,000). GET the same URL to read rows. Anyone with this URL can add rows.</span>
              <button className="linkbtn small" style={{ alignSelf: "flex-start" }} disabled={!!busy} onClick={() => act({ action: "rotate" }, "rotate")}>Make a new URL (the old one stops working)</button>
            </div>
            <label className="spread small"><span className="dim">Skip duplicates, matching on</span>
              <select className="input ob-select" style={{ width: "auto", maxWidth: 180 }} value={d.dedupe_key ?? ""} onChange={(e) => act({ action: "dedupe_key", key: e.target.value || null }, "dedupe")}><option value="">Don&apos;t skip</option>{cols.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}</select>
            </label>
            <div className="col" style={{ gap: 6 }}><b className="small">From a file</b><ImportCsv into={tableId} onDone={(n) => { setNote(`${n} rows added`); onChanged(); }} />{note && <span className="tiny" style={{ color: "var(--ok)" }}>{note}</span>}</div></>}
            <div className="col" style={{ gap: 6 }}>
              {!ask && <b className="small">Sources</b>}
              {d.sources.length === 0 && !add && <span className="tiny dim">Fill this table from a search, Google Maps, companies hiring, a CRM list, people who engaged with a post, Instagram, Meta advertisers, a HeyReach list or a Luma event. Once, or every day, week or month.</span>}
              {!ask && d.sources.map((s) => (
                <div key={s.id} className="ob-src">
                  <div className="col" style={{ gap: 0, minWidth: 0 }}><b className="small">{d.labels[s.kind]}</b><span className="tiny dim ob-ellip">{summary(s)} · {EVERY.find((e) => e[0] === s.every)?.[1]}{s.paused ? " · paused" : ""}</span>{s.last_note && <span className="tiny dim ob-ellip">Last: {s.last_note}</span>}</div>
                  <span className="row" style={{ gap: 4, flexWrap: "nowrap" }}>
                    <button className="btn small" disabled={!!busy} onClick={() => act({ action: "run_source", id: s.id }, `run:${s.id}`)}>{busy === `run:${s.id}` ? "Running…" : "Run now"}</button>
                    {s.every !== "once" && <button className="btn ghost small" onClick={() => act({ action: "source", source: { id: s.id, kind: s.kind, params: s.params, every: s.every, paused: !s.paused } }, "pause")}>{s.paused ? "Resume" : "Pause"}</button>}
                    <button className="ob-mv" aria-label="Delete source" onClick={() => act({ action: "delete_source", id: s.id }, "del")}>✕</button>
                  </span>
                </div>))}
              {add ? (
                <div className="ob-srcform">
                  {!ask && <select className="input ob-select" aria-label="Source" value={add.kind} onChange={(e) => setAdd({ ...add, kind: e.target.value as Source["kind"] })}>{Object.entries(d.labels).map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>}
                  {add.kind === "maps" && <><Field label="Type of business"><input className="input" autoFocus placeholder="e.g. dentists, gyms, law firms" value={add.q} onChange={(e) => setAdd({ ...add, q: e.target.value })} /></Field>
                    <Field label="Area"><input className="input" placeholder="City or region, e.g. Austin, TX" value={add.area ?? ""} onChange={(e) => setAdd({ ...add, area: e.target.value })} /></Field></>}
                  {add.kind === "heyreach" && <RemoteSelect of="heyreach_lists" value={add.hr_list ?? ""} onChange={(v, l) => setAdd({ ...add, hr_list: v, hr_name: l })} />}
                  {add.kind === "page" && <><Field label="Page link"><input className="input" autoFocus placeholder="The exhibitor, sponsor or member page" value={(add as any).url ?? ""} onChange={(e) => setAdd({ ...add, url: e.target.value } as any)} /></Field>
                    <Field label="What it is (optional)"><input className="input" placeholder="e.g. SaaStr 2026 sponsors" value={(add as any).label ?? ""} onChange={(e) => setAdd({ ...add, label: e.target.value } as any)} /></Field>
                    <Field label="Pages to read"><select className="input ob-select" value={(add as any).pages ?? 3} onChange={(e) => setAdd({ ...add, pages: Number(e.target.value) } as any)}>{[1, 3, 5, 10].map((n) => <option key={n} value={n}>{n} {n === 1 ? "page" : "pages"}</option>)}</select></Field></>}
                  {add.kind === "visitors" && <><Field label="Visited in the last"><select className="input ob-select" value={(add as any).days ?? 30} onChange={(e) => setAdd({ ...add, days: Number(e.target.value) } as any)}>{[7, 30, 90].map((n) => <option key={n} value={n}>{n} days</option>)}</select></Field>
                    <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!(add as any).identify} onChange={(e) => setAdd({ ...add, identify: e.target.checked } as any)} />Look up the company behind unknown visitors <span className="dim">· about $0.01 per new visitor a month</span></label>
                    <span className="tiny dim">Needs your website tag (ABM › Setup). Named accounts show without look-up.</span></>}
                  {add.kind === "luma" && <Field label="Luma event"><input className="input" autoFocus placeholder="Event link or ID" value={add.event ?? ""} onChange={(e) => setAdd({ ...add, event: e.target.value })} /></Field>}
                  {(add.kind === "instagram" || add.kind === "meta_ads" || add.kind === "google") && <Field label={add.kind === "instagram" ? "Words in their name or bio" : add.kind === "google" ? "What to search on Google" : "Words in their ads"}><input className="input" autoFocus placeholder={add.kind === "instagram" ? "e.g. skincare, yoga studio" : add.kind === "google" ? "e.g. \"works with HubSpot\"" : "e.g. contract management"} value={add.q} onChange={(e) => setAdd({ ...add, q: e.target.value })} /></Field>}
                  {add.kind === "instagram" && <div className="ob-two"><Field label="Place (optional)"><input className="input" placeholder="e.g. London" value={add.place ?? ""} onChange={(e) => setAdd({ ...add, place: e.target.value })} /></Field><Field label="Language (optional)"><input className="input" placeholder="e.g. English" value={add.language ?? ""} onChange={(e) => setAdd({ ...add, language: e.target.value })} /></Field></div>}
                  {add.kind === "meta_ads" && <>
                    <Field label="Or one advertiser (optional)"><input className="input" placeholder="Facebook page link, name or domain" value={add.page ?? ""} onChange={(e) => setAdd({ ...add, page: e.target.value })} /></Field>
                    <div className="ob-two">
                      <Field label="Which ads"><select className="input ob-select" value={add.status ?? "ACTIVE"} onChange={(e) => setAdd({ ...add, status: e.target.value })}><option value="ACTIVE">Running now</option><option value="INACTIVE">Stopped</option><option value="ALL">All</option></select></Field>
                      <Field label="One row for each"><select className="input ob-select" value={add.per ?? "advertiser"} onChange={(e) => setAdd({ ...add, per: e.target.value })}><option value="advertiser">Advertiser</option><option value="ad">Ad</option></select></Field>
                    </div>
                    <Field label="Order"><select className="input ob-select" value={add.sort ?? ""} onChange={(e) => setAdd({ ...add, sort: e.target.value })}><option value="">Most seen first</option><option value="relevancy_monthly_grouped">Most relevant first</option></select></Field>
                    <div className="ob-two"><Field label="Seen from"><input className="input" type="date" value={add.start ?? ""} onChange={(e) => setAdd({ ...add, start: e.target.value })} /></Field><Field label="Seen until"><input className="input" type="date" value={add.end ?? ""} onChange={(e) => setAdd({ ...add, end: e.target.value })} /></Field></div>
                  </>}
                  {add.kind === "apify" && <>
                    <Field label="Scraper"><input className="input" autoFocus placeholder="Actor ID or link from the Apify store" value={add.actor ?? ""} onChange={(e) => setAdd({ ...add, actor: e.target.value })} /></Field>
                    <Field label="Its inputs"><textarea className="input" rows={3} placeholder={"One per line: field: value"} value={add.input ?? ""} onChange={(e) => setAdd({ ...add, input: e.target.value })} /></Field>
                    <RemoteSelect of="own_accounts_apify" value={add.account ?? ""} onChange={(v) => setAdd({ ...add, account: v })} />
                  </>}
                  {add.kind === "post" && <Field label="LinkedIn post link"><input className="input" autoFocus placeholder="https://www.linkedin.com/posts/…" value={add.post ?? ""} onChange={(e) => setAdd({ ...add, post: e.target.value })} /></Field>}
                  {add.kind === "jobs" && <Field label="Role they're hiring for"><input className="input" autoFocus placeholder="e.g. Head of RevOps" value={add.role} onChange={(e) => setAdd({ ...add, role: e.target.value })} /></Field>}
                  {add.kind === "search" && <Field label="Keywords"><input className="input" autoFocus placeholder="Comma-separated; leave empty to use your ICP" value={add.keywords} onChange={(e) => setAdd({ ...add, keywords: e.target.value })} /></Field>}
                  {add.kind === "crm" && <><Field label="CRM"><select className="input ob-select" value={add.app} onChange={(e) => setAdd({ ...add, app: e.target.value })}><option value="hubspot">HubSpot</option><option value="salesforce">Salesforce</option></select></Field><Field label="List"><input className="input" placeholder="List name or ID; leave empty for all contacts" value={add.list} onChange={(e) => setAdd({ ...add, list: e.target.value })} /></Field></>}
                  {(add.kind === "search" || add.kind === "meta_ads" || add.kind === "google") && <Field label="Country"><select className="input ob-select" value={add.country || "us"} onChange={(e) => setAdd({ ...add, country: e.target.value })}>{COUNTRY.map(([c, n]) => <option key={c} value={c}>{n}</option>)}</select></Field>}
                  <div className="ob-two">
                    <Field label="How often"><select className="input ob-select" value={add.every} onChange={(e) => setAdd({ ...add, every: e.target.value as Source["every"] })}>{EVERY.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select></Field>
                    <Field label="Rows each time"><select className="input ob-select" value={add.limit} onChange={(e) => setAdd({ ...add, limit: Number(e.target.value) })}>{[10, 25, 50, 100, 200].map((n) => <option key={n} value={n}>Up to {n}</option>)}</select></Field>
                  </div>
                  <span className="tiny dim">{(d as any).costs?.[add.kind] ? `About ${cents((d as any).costs[add.kind])} each time it runs · rows found are free to keep` : add.kind === "heyreach" || add.kind === "luma" || add.kind === "apify" ? "On your own account · free" : add.kind === "crm" ? "From your CRM · free" : ""}</span>
                  <div className="row" style={{ gap: 6 }}><button className="btn primary small" disabled={!!busy} onClick={saveSource}>Add and run now</button><button className="btn ghost small" onClick={() => { if (ask) { setFocus(false); if (onBack) onBack(); else setAdd(null); } else setAdd(null); }}>Cancel</button></div>
                </div>
              ) : <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => setAdd({ kind: "maps", every: "once", limit: 25, q: "", country: "us", role: "", app: "hubspot", list: "", keywords: "" })}>+ Add a source</button>}
            </div>
            {!ask && d.audiences.length > 0 && <div className="col" style={{ gap: 6 }}>
              <b className="small">Ad audiences</b>
              {d.audiences.map((a) => <div key={`${a.platform}:${a.audience}`} className="spread small"><span>{a.audience} <span className="dim">· {PLAT[a.platform] ?? a.platform} · {a.people} people</span></span><a className="linkbtn small" href={`/api/outbound/rowsio?platform=${a.platform}&audience=${encodeURIComponent(a.audience)}`}>Download CSV</a></div>)}
              <span className="tiny dim">Upload it to the ad platform for now.</span>
            </div>}
            {err && <div className="pl-act err">{err}</div>}
          </>
        )}
      </div>
    </>
  );
}
