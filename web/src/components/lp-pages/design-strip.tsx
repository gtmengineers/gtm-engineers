"use client";
// Designs where a page starts: a row drawn by the page renderer (the top of each page); click one and the page is made
// in that design and opens in the editor. "See all 48" opens the full gallery.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { ErrorLine } from "@/components/ui";
import type { LpPage } from "@/lib/lp";
import { DESIGNS, designTheme, designTypeLabel, type Design } from "@/lib/lp-designs";
import { swatchOf, themeOf } from "@/lib/lp-themes";
import { api, createError } from "./common";

/** One design per type, in the gallery's order, so the strip shows the range. */
const PICKS = ["demo-dark", "report-linen", "event-violet", "demo-blush", "story-evergreen", "pricing-cobalt", "webinar-video", "switch-coral", "demo-form", "trial-highlight"];
const TW = 1040, TH = 650;

export function DesignStrip({ title = "Start from a design", sub, n = 5, then }: { title?: string; sub?: string; n?: number; then?: "companies" }) {
  const router = useRouter();
  const grid = useRef<HTMLDivElement>(null); const [k, setK] = useState(0.21);
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const designs = PICKS.slice(0, n).map((key) => DESIGNS.find((d) => d.key === key)!).filter(Boolean);
  useEffect(() => {
    const el = grid.current; if (!el) return;
    const fit = () => { const c = el.querySelector<HTMLElement>(".dthumb"); if (c) setK(c.clientWidth / TW); };
    fit(); const ro = new ResizeObserver(fit); ro.observe(el); return () => ro.disconnect();
  }, []);
  const use = async (d: Design) => {
    setBusy(d.key); setErr("");
    try {
      const p = (await api<{ page: LpPage }>("/api/abm/lp/pages", { from: "design", design: d.key, name: `${designTypeLabel(d.type)} · ${d.name}` })).page;
      router.push(then === "companies" ? `/pages/${p.id}/companies` : `/pages/${p.id}`);
    } catch (e) { setErr(createError(e)); setBusy(""); }
  };
  return (
    <div className="dgx dstrip">
      <div className="dhd" style={{ justifyContent: "space-between" }}>
        <span className="row" style={{ gap: 10, alignItems: "baseline" }}><b>{title}</b>{sub && <span className="small dim">{sub}</span>}</span>
        <Link className="btn small ghost" href={then === "companies" ? "/pages/new?from=abm" : "/pages/new"}>See all {DESIGNS.length} designs<Icon name="arrow" size={13} /></Link>
      </div>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="dg5" ref={grid} style={{ ["--k" as string]: k }}>
        {designs.map((d) => { const t = themeOf(designTheme(d)); return (
          <div key={d.key} className="dcard">
            <button type="button" className="dthumb" disabled={!!busy} onClick={() => void use(d)} aria-label={`Use ${d.name}: ${designTypeLabel(d.type)}, ${d.hint}`} title={`Use ${d.name}`}>
              <iframe src={`/api/abm/lp/designs/${d.key}/preview?top=1`} title={`${d.name} design`} loading="lazy" tabIndex={-1} aria-hidden style={{ width: TW, height: TH }} />
              {busy === d.key && <span className="dbusy"><span className="spin" />Making your page…</span>}
            </button>
            <span className="dn"><b>{d.name}</b><span className="dots">{(t ? swatchOf(t) : []).map((c, i) => <i key={i} style={{ background: c }} />)}</span></span>
            <span className="m">{designTypeLabel(d.type)} · {d.hint}</span>
          </div>); })}
      </div>
    </div>
  );
}
