"use client";
// Where an ABM ad sends its clicks: a page and version, or any other link, with a small preview and warnings.
// The campaign's landing link is the single source of truth: the parent writes it (onPick). The page list loads once
// per screen; a page's model loads once when it's picked (both shared by every picker on the screen).
import Link from "next/link";
import { useEffect, useState } from "react";
import { LpThumb } from "@/components/lp-insights";
import type { Brand } from "@/lib/lp-render";
import { landingWarnings, readLanding, versionForIndustry, type LandChoice, type LandTarget } from "@/lib/lp-ads";

type Model = Parameters<typeof LpThumb>[0]["page"];
let choicesAt = 0; let choicesP: Promise<LandChoice[]> | null = null;
const models = new Map<string, Promise<{ page: Model; brand: Brand; company?: "approved" | "draft" | null } | null>>();
const getJson = (u: string) => fetch(u, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
/** The pages, once per screen (fresh again after a minute, e.g. after publishing one). */
export function landingChoices(): Promise<LandChoice[]> {
  if (!choicesP || Date.now() - choicesAt > 60_000) { choicesAt = Date.now(); choicesP = getJson("/api/abm/lp/landing").then((j) => (j?.pages ?? []) as LandChoice[]); }
  return choicesP;
}
const modelOf = (id: string, account?: string | null) => { const k = `${id}|${account ?? ""}`; if (!models.has(k)) models.set(k, getJson(`/api/abm/lp/landing?page=${encodeURIComponent(id)}${account ? `&account=${encodeURIComponent(account)}` : ""}`)); return models.get(k)!; };

export const LIVE_AD = "Running on LinkedIn · its link can't change. Make a new campaign to use another page";

export function LandsOn({ value, accountId, industry, live, busy, onPick }: {
  value: string; accountId?: string | null; industry?: string | null; live?: boolean; busy?: boolean; onPick: (t: LandTarget) => unknown;
}) {
  const [pages, setPages] = useState<LandChoice[] | null>(null);
  const [wantOther, setOther] = useState(false); const [typed, setTyped] = useState("");
  const [model, setModel] = useState<{ page: Model; brand: Brand; company?: "approved" | "draft" | null } | null>(null);
  useEffect(() => { let on = true; void landingChoices().then((p) => { if (on) setPages(p); }); return () => { on = false; }; }, []);
  const l = readLanding(value, pages ?? []);
  const pageId = l.kind === "page" || l.kind === "company" ? l.pageId : "";
  const p = pages?.find((x) => x.id === pageId);
  useEffect(() => { let on = true; setModel(null); if (pageId) void modelOf(pageId, accountId).then((m) => { if (on) setModel(m); }); return () => { on = false; }; }, [pageId, accountId]);
  // "Any other page" shows when the person picked it, or once the pages are in and the link isn't one of them.
  const other = wantOther || (!!pages && l.kind === "url");
  useEffect(() => { if (pages && l.kind === "url") setTyped(l.url); }, [pages, l.kind === "url" ? l.url : ""]);   // eslint-disable-line react-hooks/exhaustive-deps
  const versionId = l.kind === "company" ? "company" : l.kind === "page" ? l.versionId : "base";
  const warn = pages ? landingWarnings(l, pages) : [];
  const off = !!live || !!busy;
  const pickPage = (id: string) => {
    if (id === "other") { setOther(true); setTyped(l.kind === "url" ? l.url : ""); return; }
    setOther(false);
    if (!id) return void onPick(null);
    const to = pages!.find((x) => x.id === id)!;
    void onPick({ pageId: id, versionId: accountId ? "company" : versionForIndustry(to, industry) });
  };
  const thumbV = versionId === "company" || (l.kind === "page" && l.gone) ? "base" : versionId;
  return (
    <div className="landson col" style={{ gap: 8, minWidth: 0 }}>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <select className="input" style={{ width: "auto", maxWidth: 280 }} aria-label="Landing page" disabled={off || !pages} value={other ? "other" : pageId}
          onChange={(e) => pickPage(e.target.value)}>
          {!pageId && !other && <option value="">{pages ? (pages.length ? "Pick a page" : "No pages yet") : "Loading pages…"}</option>}
          {(pages ?? []).map((x) => <option key={x.id} value={x.id}>{x.name}{x.status === "live" ? "" : " (not published)"}</option>)}
          <option value="other">Any other page (link)</option>
        </select>
        {p && !other && <select className="input" style={{ width: "auto", maxWidth: 240 }} aria-label="Version" disabled={off} value={versionId}
          onChange={(e) => void onPick({ pageId: p.id, versionId: e.target.value })}>
          {accountId && <option value="company">Their company page</option>}
          <option value="base">Base</option>
          {p.versions.map((v) => <option key={v.id} value={v.id}>{v.name}{v.status === "ready" ? "" : " (draft)"}</option>)}
          {l.kind === "page" && l.gone && <option value={l.versionId}>Deleted version</option>}
        </select>}
        {p && <Link className="small lnk" href={`/pages/${p.id}/ads`} title="Every ad that lands on this page">Ads → pages</Link>}
        {pages && !pages.length && <Link className="small lnk" href="/pages/new">Make a page</Link>}
      </div>
      {other && <input className="input" type="url" aria-label="Landing page link" placeholder="https://yoursite.com/page" disabled={off} value={typed}
        onChange={(e) => setTyped(e.target.value)} onBlur={() => { if (typed.trim() !== value) void onPick({ url: typed.trim() }); }}
        onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} />}
      {(p || warn.length > 0 || live) && <div className="row" style={{ gap: 10, alignItems: "flex-start", flexWrap: "nowrap", minWidth: 0 }}>
        {p && !other && <span className="lpi" style={{ flex: "none" }}>{model ? <LpThumb page={model.page} brand={model.brand} versionId={model.page.versions.some((v) => v.id === thumbV) ? thumbV : "base"} w={120} h={78} />
          : <span className="lpi-thumb" style={{ display: "block", width: 120, height: 78, background: "var(--n100)" }} />}</span>}
        <span className="col" style={{ gap: 4, minWidth: 0 }}>
          {value && <span className="tiny dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }} title={value}>{value.replace(/^https?:\/\//, "")}</span>}
          {versionId === "company" && p && (!model || model.company === "approved" ? <span className="tiny dim">Their company&apos;s own words on {p.name}</span>
            : <span className="row" style={{ gap: 6, flexWrap: "wrap", alignItems: "center" }}><span className="tag warn" title="Until their page is approved, this company sees Base">{model.company === "draft" ? "Their page isn't approved yet · they see Base" : "No company page yet · they see Base"}</span>
              <Link className="small lnk" href={`/pages/${p.id}/companies`}>{model.company === "draft" ? "Approve their page" : "Make their page"}</Link></span>)}
          {warn.length > 0 && <span className="row" style={{ gap: 6, flexWrap: "wrap" }}>{warn.map((w) => <span key={w} className="tag warn">{w}</span>)}</span>}
          {live && <span className="tiny warnt">{LIVE_AD}</span>}
        </span>
      </div>}
    </div>
  );
}

/** A campaign row's "Lands on": the page and version, or the amber warning (one shared page list for the whole table). */
export function LandsOnCell({ url }: { url: string }) {
  const [pages, setPages] = useState<LandChoice[] | null>(null);
  useEffect(() => { let on = true; void landingChoices().then((p) => { if (on) setPages(p); }); return () => { on = false; }; }, []);
  if (!pages) return <span className="sub">…</span>;
  const l = readLanding(url, pages); const warn = landingWarnings(l, pages);
  const p = l.kind === "page" || l.kind === "company" ? pages.find((x) => x.id === l.pageId) : undefined;
  const what = l.kind === "url" ? l.url.replace(/^https?:\/\//, "").slice(0, 40) : l.kind === "company" ? `Their company page · ${p?.name ?? ""}`
    : l.kind === "page" ? `${l.versionId === "base" ? "Base" : p?.versions.find((v) => v.id === l.versionId)?.name ?? "Deleted version"} · ${p?.name ?? ""}` : "";
  return <span className="col" style={{ gap: 2, minWidth: 0 }}>{what && <span className="small" title={url} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", maxWidth: 240 }}>{what}</span>}
    {warn.length > 0 && <span className="row" style={{ gap: 4, flexWrap: "wrap" }}>{warn.map((w) => <span key={w} className="tag warn">{w}</span>)}</span>}</span>;
}
