"use client";
// Compare: two versions side by side, rendered in the browser from the page model (loaded once), with synced scroll,
// differing blocks outlined in the version's color (gray on the left), and Prev / Next change.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { BASE, versionView, type EditModel } from "@/lib/lp-edit";
import { BASE_COLOR } from "@/lib/lp-versions";
import { DESK, PHONE, Fonts, Scaled, VTile, api, brandFor, colorOf, letterOf, nameOf, renderView, sectionName, toModel, type PageModel } from "./shared";
import { Desk, Phone } from "./editor";
import { reach } from "@/lib/lp-edit";
import { toAudienceAccount } from "@/lib/lp-versions";
import "./editor.css";

/** Sections whose words, picture or visibility differ between two versions, in page order. */
export function differs(m: EditModel, a: string, b: string): string[] {
  const A = versionView(m, a), B = versionView(m, b);
  const key = (v: typeof A, sid: string) => { const s = v.sections.find((x) => x.id === sid); return JSON.stringify([s?.f ?? null, v.hidden.includes(sid)]); };
  return m.sections.map((s) => s.id).filter((sid) => key(A, sid) !== key(B, sid));
}

export function LpCompare({ id }: { id: string }) {
  const sp = useSearchParams(); const router = useRouter();
  const [data, setData] = useState<PageModel | null>(null); const [err, setErr] = useState("");
  const [dev, setDev] = useState<"desk" | "phone">("desk");
  const [i, setI] = useState(-1);
  const L = useRef<HTMLDivElement>(null), R = useRef<HTMLDivElement>(null); const lock = useRef(false);
  useEffect(() => { api<PageModel>(`/api/abm/lp/pages/${id}`).then(setData).catch((e) => setErr((e as Error).message)); }, [id]);
  const model = useMemo(() => (data ? toModel(data.page) : null), [data]);
  const ids = model ? [BASE, ...model.versions.map((v) => v.id)] : [BASE];
  const b = sp.get("v") && ids.includes(sp.get("v")!) ? sp.get("v")! : model?.versions[0]?.id ?? BASE;
  const a = sp.get("a") && ids.includes(sp.get("a")!) && sp.get("a") !== b ? sp.get("a")! : b === BASE ? model?.versions[0]?.id ?? BASE : BASE;
  const brand = data ? brandFor(data) : null;
  const diff = useMemo(() => (model ? differs(model, a, b) : []), [model, a, b]);
  const left = useMemo(() => (model && brand ? renderView(model, a, brand, data!.page.parts, { scope: "lpcA", changed: [], lib: data!.proof || data!.ebooks ? { proof: data!.proof, ebooks: data!.ebooks } : undefined }) : null), [model, a, brand, data]);
  const right = useMemo(() => (model && brand ? renderView(model, b, brand, data!.page.parts, { scope: "lpcB", showChanges: true, changed: diff, lib: data!.proof || data!.ebooks ? { proof: data!.proof, ebooks: data!.ebooks } : undefined }) : null), [model, b, brand, data, diff]);
  const sync = useCallback((from: HTMLDivElement | null, to: HTMLDivElement | null) => {
    if (!from || !to || lock.current) return;
    lock.current = true;
    const k = from.scrollTop / Math.max(1, from.scrollHeight - from.clientHeight);
    to.scrollTop = k * (to.scrollHeight - to.clientHeight);
    requestAnimationFrame(() => { lock.current = false; });
  }, []);
  const go = (n: number) => {
    if (!diff.length) return;
    const j = (n + diff.length) % diff.length; setI(j);
    for (const box of [L.current, R.current]) {
      const el = box?.querySelector<HTMLElement>(`[data-sid="${CSS.escape(diff[j]!)}"]`); if (!box || !el) continue;
      lock.current = true; box.scrollTop += el.getBoundingClientRect().top - box.getBoundingClientRect().top - 24;
    }
    requestAnimationFrame(() => { lock.current = false; });
  };
  useEffect(() => { setI(-1); }, [a, b]);
  if (err) return <div className="lpe-loading">{err}</div>;
  if (!model || !left || !right || !brand) return <div className="lpe-loading">Opening…</div>;
  const set = (k: "a" | "v", x: string) => { const q = new URLSearchParams(sp.toString()); q.set(k, x); router.replace(`/pages/${id}/compare?${q.toString()}`); };
  const vc = colorOf(model, b);
  const n = b === BASE ? null : reach(model.versions.find((v) => v.id === b)!.audience, data!.accounts.map(toAudienceAccount));
  const outlineLeft = diff.map((s) => `.lpcA [data-sid="${s}"]{outline:2px dashed ${BASE_COLOR};outline-offset:-2px}`).join("") + (i >= 0 ? `.lpcB [data-sid="${diff[i]}"]{outline:3px solid ${vc};outline-offset:-3px}.lpcA [data-sid="${diff[i]}"]{outline:3px solid ${BASE_COLOR};outline-offset:-3px}` : "");
  const pick = (k: "a" | "v", cur: string, other: string) => (
    <select className="input" value={cur} onChange={(e) => set(k, e.target.value)} aria-label={k === "a" ? "Left" : "Right"}>{ids.filter((x) => x !== other).map((x) => <option key={x} value={x}>{nameOf(model, x)}</option>)}</select>
  );
  return (
    <div className="lpe">
      <Fonts href={left.fontHref} />
      <style>{left.css}{right.css}{outlineLeft}</style>
      <header className="lpe-bar">
        <span className="crumb"><Link href={`/pages/${id}${b !== BASE ? `?v=${b}` : ""}`} className="back"><Icon name="back" size={14} />{model.name}</Link></span>
        <span className="row" style={{ margin: "0 auto", gap: 6 }}>{pick("a", a, b)}<span className="dim">vs</span>{pick("v", b, a)}</span>
        <span className="tools">
          <span className="seg lpe-dev"><button type="button" className={dev === "desk" ? "on" : ""} onClick={() => setDev("desk")} aria-label="Desktop"><Desk /></button><button type="button" className={dev === "phone" ? "on" : ""} onClick={() => setDev("phone")} aria-label="Phone"><Phone /></button></span>
          <button type="button" className="btn small" disabled={!diff.length} onClick={() => go(i - 1)}><Icon name="back" size={13} />Prev change</button>
          <button type="button" className="btn small" disabled={!diff.length} onClick={() => go(i + 1)}>{diff.length ? `${Math.max(1, i + 1)} of ${diff.length}` : "No changes"}<Icon name="arrow" size={13} /></button>
          <Link className="btn small primary" href={`/pages/${id}${b !== BASE ? `?v=${b}` : ""}`}>Done</Link>
        </span>
      </header>
      <div />
      <div className="lpc-body">
        <div className="lpc-head"><div><h2>{nameOf(model, a)} vs {nameOf(model, b)}</h2>
          <div className="sub">{diff.length} {diff.length === 1 ? "block differs" : "blocks differ"}{diff.length ? `: ${diff.map((s) => sectionName(model.sections.find((x) => x.id === s)!.kind)).join(", ")}` : ""} · everything else is the same</div></div></div>
        <div className="lpc">
          <div className="col"><div className="hd"><VTile color={colorOf(model, a)} letter={letterOf(model, a)} size={20} />{nameOf(model, a)}{a === BASE ? " · everyone else" : ""}</div>
            <div className="scroll" ref={L} onScroll={() => sync(L.current, R.current)}><Scaled width={dev === "desk" ? DESK : PHONE} className="lpcA"><div dangerouslySetInnerHTML={{ __html: left.html }} /></Scaled></div></div>
          <div className="col v" style={{ ["--vc" as string]: vc }}><div className="hd"><VTile color={vc} letter={letterOf(model, b)} size={20} />{nameOf(model, b)}{n != null ? ` · ${n} ${n === 1 ? "company" : "companies"}` : ""}</div>
            <div className="scroll" ref={R} onScroll={() => sync(R.current, L.current)}><Scaled width={dev === "desk" ? DESK : PHONE} className="lpcB"><div dangerouslySetInnerHTML={{ __html: right.html }} /></Scaled></div></div>
        </div>
      </div>
    </div>
  );
}
