"use client";
// Pages: every landing page of the company as a picture (rendered from the list's one load, as cards scroll in), with
// its state, versions, company pages and views.
import Link from "next/link";
import { useMemo, useState } from "react";
import { Icon } from "@/components/icons";
import { ErrorLine } from "@/components/ui";
import type { LpPage } from "@/lib/lp";
import type { Brand } from "@/lib/lp-render";
import { baseInput, BASE_CHIP, type Chip } from "@/lib/lp-gallery";
import { LpCanvas } from "./paint";
import { Letter, Pill, useOnce } from "./common";
import { DesignStrip } from "./design-strip";

/** A row of GET /api/abm/lp/pages: the page doc, with company-page counts by status as `versions` and the audience
 *  versions as `audiences` (pipeline/abm-lp/pages.ts listPages). */
type Item = Omit<LpPage, "versions"> & { versions: Record<string, number>; audiences?: Chip[] };
type ListView = { pages: Item[]; brand: Brand; views: Record<string, number> };

const ago = (iso: string) => { const d = Math.floor((Date.now() - new Date(iso).getTime()) / 86_400_000); return d <= 0 ? "today" : d === 1 ? "yesterday" : d < 30 ? `${d} days ago` : new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }); };

export function PagesList() {
  const { v, err, reload } = useOnce<ListView>("/api/abm/lp/pages");
  const locked = /^Locked|access to this agent/.test(err);
  const [f, setF] = useState<"" | "live" | "draft">("");
  const pages = useMemo(() => (v?.pages ?? []).filter((p) => !f || (f === "live" ? p.status === "live" : p.status !== "live")), [v, f]);
  const n = (k: "" | "live" | "draft") => (v?.pages ?? []).filter((p) => !k || (k === "live" ? p.status === "live" : p.status !== "live")).length;
  return (
    <div className="lpx">
      <div className="ph2">
        <div><h1>Landing pages</h1><div className="sub">Landing pages for ads, ABM and campaigns · a version per audience, a page per company</div></div>
        <span className="acts"><Link className="btn ghost" href="/abm/pages" title="Pages on your own site, personalized by the website tag"><Icon name="globe" size={14} />Pages on your site</Link>
          <Link className="btn primary" href="/pages/new"><Icon name="plus" size={14} />New landing page</Link></span>
      </div>
      {/* The list refused because Landing pages isn't switched on: the designs still show; making a page says what to do.
          Any other failure gets the Retry line, and the designs too. */}
      {err && !v && !locked && <ErrorLine onRetry={reload}>{err}</ErrorLine>}
      {err && !v && <DesignStrip title="Start from a design" sub="Click one to make your page in it · edit every section" n={10} />}
      {v && v.pages.length > 0 && <DesignStrip sub="Click one to make a new page in it" />}
      {v && v.pages.length > 0 && <div className="tchips">
        {([["", "All", "grid"], ["live", "Live", "globe"], ["draft", "Draft", "pen"]] as const).map(([k, l, ic]) =>
          <button key={k} className={`tchip ${f === k ? "on" : ""}`} onClick={() => setF(k)}><Icon name={ic} size={13} />{l} <span className="n">{n(k)}</span></button>)}
      </div>}
      {!v && !err && <div className="pgrid">{[0, 1, 2].map((i) => <div key={i} className="pcard"><div className="shot"><div className="skel" /></div><div className="meta"><b>&nbsp;</b><span className="small">&nbsp;</span></div></div>)}</div>}
      {/* No pages yet: show ten designs, ready to use. */}
      {v && !v.pages.length && <DesignStrip title="Start from a design" sub="Click one to make your page in it · edit every section" n={10} />}
      {v && v.pages.length > 0 && (
        <div className="pgrid">
          <Link href="/pages/new" className="newcard"><span className="plus"><Icon name="plus" size={20} /></span>New page<span className="small dim" style={{ fontWeight: 400 }}>From 48 designs, an ad or a brief</span></Link>
          {pages.map((p) => <PageCard key={p.id} p={p} brand={v.brand} views={v.views[p.id] ?? 0} />)}
        </div>)}
    </div>
  );
}

/** One page: its base page as a picture, live or draft, its versions as letter tiles, company pages and views. */
function PageCard({ p, brand, views }: { p: Item; brand: Brand; views: number }) {
  const input = useMemo(() => (p.site || !p.sections?.length ? null : baseInput({ ...p, versions: [] } as LpPage, brand)), [p, brand]);
  const chips = [BASE_CHIP, ...(p.audiences ?? [])];
  const cps = Object.values(p.versions ?? {}).reduce((a, b) => a + b, 0);
  return (
    <Link href={`/pages/${p.id}`} className="pcard">
      <div className="shot">
        {p.site ? <div className="sitepic"><Icon name="globe" size={22} /><b className="small" style={{ color: "var(--ink)" }}>A page on your site</b><span>{p.site.url.replace(/^https?:\/\//, "")}</span></div>
          : input ? <LpCanvas className="cv" input={input} lazy label={`${p.name}: the page`} /> : <div className="skel" />}
        <span className="st"><Pill s={p.status === "live" ? "pagelive" : "draft"} float /></span>
      </div>
      <div className="meta">
        <b style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{p.name}</b>
        <div className="r"><span className="row" style={{ gap: 6 }} title={chips.map((c) => c.name).join(" · ")}><span className="vstack">{chips.slice(0, 5).map((c) => <Letter key={c.id} c={c} small />)}</span>{chips.length} {chips.length === 1 ? "version" : "versions"}</span>
          <span title="Views" className="row" style={{ gap: 4 }}><Icon name="eye" size={12} />{views ? views.toLocaleString("en-US") : "–"}</span></div>
        <div className="r"><span>{cps ? `${cps} company page${cps === 1 ? "" : "s"}` : "No company pages"}</span><span>Edited {ago(p.updatedAt)}</span></div>
      </div>
    </Link>
  );
}
