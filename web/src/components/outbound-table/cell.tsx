"use client";
import { ToolLogo } from "@/components/tool-logo";
import { useEffect, useState } from "react";
import { sectionCount } from "@/lib/report";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import type { Cell, Column } from "./types";
import { condition, NOT_FOUND, ago } from "./shared";

export function CellView({ c, col, on, onOpen, domain, at, focus, onRerun, parentHref }: { c?: Cell; col: Column; on: boolean; /** Omit where the cell is already open (the detail panel). */ onOpen?: (e: React.MouseEvent<HTMLButtonElement>) => void; domain?: string; at?: string; focus?: boolean; onRerun?: () => void; parentHref?: string }) {
  const cls = ["pl-cell", on ? "on" : "", focus ? "tb-focus" : ""];
  if (!c) return <button type="button" data-cell={at} className={cls.join(" ")} onClick={onOpen} aria-label={`${col.name}: empty`} />;
  let v: React.ReactNode = c.display;
  let s: React.ReactNode = null;
  // A link the user can open to check the source themselves.
  const open = (url: string, label: string) => <a href={url} target="_blank" rel="noreferrer" onClick={(e) => e.stopPropagation()}>{label}</a>;
  switch (c.status) {
    case "empty": v = ""; break;
    case "queued": cls.push("muted"); v = <span className="v"><Icon name="clock" size={12} />Queued…</span>; break;
    case "running": cls.push("muted"); v = <span className="v"><span className="pl-spin" />Processing…</span>; break;
    case "skipped": cls.push("muted", "quiet"); v = c.display === "No person yet" ? "No person yet" : "—"; break;
    case "no_result": cls.push("muted"); v = <span className="v"><Icon name="x" size={12} />{NOT_FOUND[col.config?.wtype ?? col.config?.item ?? ""] ?? "Not found"}</span>; if (typeof c.display === "string" && /^No one found:/.test(c.display)) s = c.display.replace(/^No one found: /, ""); break;
    case "error": cls.push("err"); v = "Error"; s = c.error; break;
    case "on_hold": cls.push("hold"); v = "On hold"; s = col.kind === "ai" ? "Waiting for your Claude or ChatGPT" : /wallet|funds/i.test(String(c.error ?? c.display ?? "")) ? "Wallet empty: add funds and it carries on" : "We'll pick it up shortly"; break;
    case "stale": cls.push("muted"); s = "Column changed, run it again"; break;
    default:
      if (col.kind === "judge" && c.data && col.config?.tiers) { const p = Number(c.data.probability ?? 0); const t = p >= 0.75 ? ["Tier 1", "keep"] : p >= 0.55 ? ["Tier 2", "keep"] : p >= 0.35 ? ["Tier 3", "unsure"] : ["Not a fit", "drop"]; v = <span className="v" title={c.data.reason}><span className={`pl-pill ${t[1]}`}>{t[0]}</span></span>; s = c.data.reason ?? null; }
      else if (col.kind === "judge" && c.data) { v = <span className="v" title={c.data.reason}><span className={`pl-pill ${c.data.verdict}`}>{c.data.label ?? `${c.data.probability.toFixed(2)} · ${c.data.verdict}`}</span></span>; }
      else if (col.kind === "waterfall" && c.data?.verified) { const by = (c.data.chain as any[] | undefined)?.find((x) => x.result === "found")?.provider; v = <span className="v pl-co">{by ? <ToolLogo name={by} size={14} /> : null}{c.data.email ?? c.display}</span>; s = /catch/i.test(String(c.data.verified)) ? `Catch-all: may bounce${c.data.pattern ? " · from pattern" : ""}` : `Verified${c.data.pattern ? " · from pattern" : ""}`; if (/catch/i.test(String(c.data.verified))) cls.push("warn"); }
      else if (col.kind === "waterfall" && Array.isArray(c.data?.chain)) { const by = (c.data.chain as any[]).find((x) => x.result === "found")?.provider; if (by) v = <span className="v pl-co"><ToolLogo name={by} size={14} />{c.display}</span>; }
      else if (col.kind === "enrichment" && c.data?.name && c.data?.title) { v = c.data.name; s = c.data.title; }
      else if (col.kind === "enrichment" && c.data?.title && c.data?.posted) { v = c.data.title; const d = `Posted ${new Date(c.data.posted).toLocaleDateString("en-US", { day: "numeric", month: "short" })}`; const url = typeof c.data.source === "string" && /^https?:\/\//.test(c.data.source) ? c.data.source : null; s = url ? <>{d} · {open(url, "View post ↗")}</> : d; }
      else if (col.kind === "ai" && c.data?.edited) s = "Edited by you";
      else if (col.kind === "branch" && c.data) { v = <span className="pl-pill unsure" style={{ background: "var(--oat200)", color: "var(--ink)" }}>{c.data.label}</span>; s = c.data.why; }
      else if (col.kind === "research" && c.data?.business) { s = `${sectionCount(c.data)} sections · ${c.data.citations?.length ?? 0} sources`; }
      else if (col.kind === "research" && c.data?.citations?.length) s = c.data.citations[0].url.replace(/^https?:\/\//, "");
      // Record columns read the way their own pages show them: stage, priority, fit, hot.
      else if (col.kind === "input" && col.key === "stage" && v) v = <span className="v"><span className={`pl-dot st-${String(v).toLowerCase().replace(/[^a-z]+/g, "-")}`} />{v}</span>;
      else if (col.kind === "input" && col.key === "priority" && v) v = <span className="v"><span className="tag acc">{v}</span></span>;
      else if (col.kind === "input" && col.key === "fit" && v) { const t = /keep/i.test(String(v)) ? "keep" : /drop/i.test(String(v)) ? "drop" : "unsure"; v = <span className="v"><span className={`pl-pill ${t}`}>{String(v).replace(/^./, (x) => x.toUpperCase())}</span></span>; }
      else if (col.kind === "input" && col.key === "hot" && v) v = <span className="v"><span className="tag" style={{ background: "var(--wn-bg)", color: "var(--wn)" }}>Hot</span></span>;
      else if (col.kind === "input" && /^(customer|never_contact)$/.test(col.key) && v) v = <span className="v"><span className={`tag ${col.key === "customer" ? "good" : "bad"}`}>{col.key === "customer" ? "Customer" : "Never contact"}</span></span>;
      // Linked find: "2 people ↗" opens the people table; "Company (source row)" opens the company table.
      else if (col.config?.people_search && c.data?.table_id && c.data?.count) v = <span className="v"><Link href={`/outbound/t/${c.data.table_id}`} onClick={(e) => e.stopPropagation()}>{c.display}</Link></span>;
      else if (col.name === "Company (source row)" && parentHref && v) v = <span className="v"><Link href={parentHref} onClick={(e) => e.stopPropagation()}>{String(v)} ↗</Link></span>;
      // Typed columns: a picture, a file link, chips for a multi-select, numbers to the right.
      else if (col.kind === "input" && col.config?.type === "image" && v) v = <span className="v pl-img"><img src={String(c.data ?? c.display)} alt="" loading="lazy" referrerPolicy="no-referrer" /></span>;
      else if (col.kind === "input" && col.config?.type === "file" && c.data?.key) v = <span className="v"><Icon name="file" size={13} /><a href={`/api/outbound/cellfile?k=${encodeURIComponent(c.data.key)}`} target="_blank" rel="noreferrer" onClick={(e) => e.stopPropagation()}>{c.data.name ?? "File"}</a></span>;
      else if (col.kind === "input" && col.config?.type === "multiselect" && Array.isArray(c.data)) v = <span className="v pl-chips">{(c.data as string[]).map((x) => <span key={x} className="tag">{x}</span>)}</span>;
      else if (col.kind === "input" && col.config?.type === "number" && v !== "") { cls.push("num"); }
      // A web address opens (a job post, a profile, a page), showing its site.
      else if (col.kind === "input" && typeof v === "string" && /^https?:\/\/\S+$/.test(v)) { const site = v.replace(/^https?:\/\/(www\.)?/, "").split("/")[0]; v = <span className="v">{open(v, `${site} ↗`)}</span>; }
      // Company names get their logo; people get their initials.
      else if (/^(company|company_name|account)$/i.test(col.key) && typeof v === "string" && v) { const nm = /^[a-z][a-z0-9-]*$/.test(v) ? v.replace(/^./, (x) => x.toUpperCase()) : v; v = <span className="v pl-co">{domain ? <Favicon domain={domain} name={nm} size={16} /> : <span className="pl-av">{nm[0]}</span>}<span className="pl-cot">{nm}</span></span>; }
      else if (/^(full_name|name|contact)$/i.test(col.key) && col.kind === "input" && typeof v === "string" && v) v = <span className="v pl-co"><span className="pl-av">{v.split(/\s+/).map((x) => x[0]).slice(0, 2).join("").toUpperCase()}</span><span className="pl-cot">{v}</span></span>;
      // A company name that only came from its domain ("outreach") reads as a name.
      else if (/^(company|company_name|name|account)$/i.test(col.key) && typeof v === "string" && /^[a-z][a-z0-9-]*$/.test(v)) v = v.replace(/^./, (x) => x.toUpperCase());
  }
  return (
    <button type="button" data-cell={at} className={cls.join(" ")} onClick={onOpen} title={[c.status === "skipped" ? `Skipped: runs only if ${condition(col.run_condition) || "its condition holds"}` : c.data?._was !== undefined ? `Changed from: ${c.data._was}` : typeof v === "string" ? v : "", c.at ? `Last updated ${ago(c.at)} · ${new Date(c.at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}` : ""].filter(Boolean).join("\n") || undefined}>
      {onRerun && col.kind !== "input" && !["queued", "running"].includes(c.status) && <span role="button" tabIndex={-1} className="tb-cellrun" aria-label={`Re-run ${col.name} for this row`} title="Re-run this cell" onClick={(e) => { e.stopPropagation(); onRerun(); }}><Icon name="play" size={10} /></span>}
      {c.data?._was !== undefined && c.status === "done" && <span className="pl-changed" aria-label="Changed" />}
      {typeof v === "string" ? <span className="v">{v}</span> : v}
      {s && <span className="s">{s}</span>}
    </button>
  );
}

/** A cell's detail in words: what it found, why, and where it came from (links only; never the supplier's name). */
export const HIDE = new Set(["tried", "max_cost_usd", "provider", "source", "cost", "credits", "raw"]);
export function CellFacts({ data }: { data: any }) {
  const cites: { url: string; title?: string }[] = Array.isArray(data.citations) ? data.citations : [];
  const why = data.reason ?? data.why ?? null;
  const facts = Object.entries(data).filter(([k, v]) => !HIDE.has(k) && !["citations", "reason", "why"].includes(k) && v != null && v !== "" && typeof v !== "object");
  const nice = (k: string) => k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());
  return (
    <div className="pl-facts">
      {why && <div className="small"><span className="dim">Why · </span>{String(why)}</div>}
      {facts.length > 0 && <dl>{facts.map(([k, v]) => <div key={k}><dt>{nice(k)}</dt><dd>{typeof v === "boolean" ? (v ? "Yes" : "No") : String(v)}</dd></div>)}</dl>}
      {cites.length > 0 && <div className="small"><span className="dim">Sources</span>{cites.slice(0, 4).map((c) => <a key={c.url} href={c.url} target="_blank" rel="noreferrer" className="pl-cite">{c.title || c.url.replace(/^https?:\/\//, "").slice(0, 60)}</a>)}</div>}
      {!why && !cites.length && <div className="tiny dim">From company and people data, checked when it ran</div>}
    </div>
  );
}

/** A cell's earlier values, newest first. */
export function CellHistory({ tableId, row, col }: { tableId: string; row: string; col: string }) {
  const [h, setH] = useState<{ display: string; replaced_at: string }[]>([]);
  useEffect(() => { fetch(`/api/outbound/tableops?table_id=${tableId}&row=${row}&col=${col}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setH(j.history ?? [])).catch(() => {}); }, [tableId, row, col]);
  if (!h.length) return null;
  return <div className="col" style={{ gap: 2 }}><b className="small">Earlier values</b>{h.map((x, i) => <span key={i} className="small"><span className="dim">{new Date(x.replaced_at).toLocaleDateString("en-US", { day: "numeric", month: "short" })} · </span>{x.display}</span>)}</div>;
}
