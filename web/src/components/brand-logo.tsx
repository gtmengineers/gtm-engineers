"use client";
// Brand logos: one for light backgrounds and one for dark backgrounds, each read from the site
// or uploaded (PNG, JPG, WebP or SVG, up to 2 MB). Until a dark one is set, dark backgrounds use the light logo. An SVG is
// drawn into a PNG here in the browser before it's sent, so the server only ever stores and serves plain pictures.
import { useRef, useState } from "react";
import { isLive } from "@/lib/mode";
import type { Brand } from "@/lib/gtm";

const MAX = 2_000_000;
const ACCEPT = ".png,.jpg,.jpeg,.webp,.svg,image/png,image/jpeg,image/webp,image/svg+xml";

type LogoFields = Pick<Brand, "logoFile" | "logoUrl" | "logoDarkFile" | "logoDarkUrl">;
const one = (file?: string, url?: string): string | null =>
  file ? `/api/brand/logo?k=${encodeURIComponent(file)}` : url && /^https?:\/\//.test(url) ? url : null;
/** The brand's logo for a light background (the default), or for a dark one: the dark logo when set, else the light one. */
export const logoSrc = (b: Partial<LogoFields>, on: "light" | "dark" = "light"): string | null =>
  on === "dark" ? one(b.logoDarkFile, b.logoDarkUrl) ?? one(b.logoFile, b.logoUrl) : one(b.logoFile, b.logoUrl);
/** True when the brand has its own logo for dark backgrounds. */
export const hasDarkLogo = (b: Partial<LogoFields>) => !!one(b.logoDarkFile, b.logoDarkUrl);

async function svgToPng(f: File): Promise<Blob> {
  const text = await f.text();
  const url = URL.createObjectURL(new Blob([text], { type: "image/svg+xml" }));
  try {
    const img = await new Promise<HTMLImageElement>((ok, bad) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => bad(new Error("That SVG couldn't be read")); i.src = url; });
    let w = img.naturalWidth, h = img.naturalHeight;
    if (!w || !h) { const vb = /viewBox\s*=\s*["']\s*[-\d.]+[\s,]+[-\d.]+[\s,]+([\d.]+)[\s,]+([\d.]+)/i.exec(text); w = Number(vb?.[1]) || 512; h = Number(vb?.[2]) || 512; }
    const k = 1024 / Math.max(w, h);
    const c = document.createElement("canvas"); c.width = Math.round(w * k); c.height = Math.round(h * k);
    c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
    return await new Promise<Blob>((ok, bad) => c.toBlob((b) => (b ? ok(b) : bad(new Error("That SVG couldn't be read"))), "image/png"));
  } finally { URL.revokeObjectURL(url); }
}

export function BrandLogo({ b, onChange }: { b: Brand; onChange: (p: Partial<Brand>) => void }) {
  return (
    <div className="blpair">
      <LogoSlot b={b} on="light" onChange={onChange} />
      <LogoSlot b={b} on="dark" onChange={onChange} />
    </div>
  );
}

function LogoSlot({ b, on, onChange }: { b: Brand; on: "light" | "dark"; onChange: (p: Partial<Brand>) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const [over, setOver] = useState(false);
  const dark = on === "dark";
  const file = dark ? b.logoDarkFile : b.logoFile, url = dark ? b.logoDarkUrl : b.logoUrl;
  const own = one(file, url);
  const src = logoSrc(b, on);
  const borrowed = dark && !own && !!src;          // the dark tile showing the light logo
  const demoMark = !src && !isLive();
  const fileKey = dark ? "logoDarkFile" : "logoFile", urlKey = dark ? "logoDarkUrl" : "logoUrl";

  async function upload(f: File | undefined) {
    if (!f) return;
    setErr("");
    const ext = (f.name.split(".").pop() ?? "").toLowerCase();
    const svg = f.type === "image/svg+xml" || ext === "svg";
    if (!svg && !/^image\/(png|jpeg|webp)$/.test(f.type)) { setErr("Use a PNG, JPG, WebP or SVG"); return; }
    if (f.size > MAX) { setErr("That logo is over 2 MB"); return; }
    setBusy(true);
    try {
      const body = new FormData();
      body.append("file", svg ? await svgToPng(f) : f, svg ? "logo.png" : f.name);
      const r = await fetch("/api/brand/logo", { method: "POST", body });
      const j = await r.json().catch(() => ({}));
      if (!r.ok || !j.key) throw new Error(j.error || "Couldn't save the logo. Try again.");
      onChange({ [fileKey]: j.key });
    } catch (e) { setErr((e as Error).message); }
    finally { setBusy(false); if (input.current) input.current.value = ""; }
  }

  const art = src
    ? <img src={src} alt={`${b.logoText} logo on a ${on} background`} referrerPolicy="no-referrer" style={borrowed ? { opacity: .55 } : undefined} />
    : demoMark
      ? <span className="bllock"><svg width={28} height={25} viewBox="0 0 34 30" aria-hidden><path d="M0 28 C 4 6 20 0 32 0 C 30 16 18 28 0 28 Z" fill={b.colors[1] ?? "#F2B134"} /></svg><b style={{ color: dark ? "#fff" : b.colors[0] ?? "#17171a" }}>{b.logoText}</b></span>
      : <span className="small" style={{ opacity: .6 }}>No logo</span>;
  const pick = () => input.current?.click();

  return (
    <div className="blslot">
      <span className="bllabel">{dark ? "Logo on dark backgrounds" : "Logo on light backgrounds"}{file ? " · Uploaded" : url ? ` · From ${b.site}` : ""}</span>
      <div className={`bltile ${on} ${over ? "over" : ""}`} onDragOver={(e) => { e.preventDefault(); setOver(true); }} onDragLeave={() => setOver(false)} onDrop={(e) => { e.preventDefault(); setOver(false); upload(e.dataTransfer.files?.[0]); }} title={`Drop a logo for ${on} backgrounds here`}>{art}</div>
      <input ref={input} type="file" accept={ACCEPT} hidden onChange={(e) => upload(e.target.files?.[0])} />
      {borrowed
        ? <span className="tiny dim">Using your light logo · <button type="button" className="linkbtn" disabled={busy} onClick={pick} title="PNG, JPG, WebP or SVG · up to 2 MB">{busy ? "Uploading…" : "Upload a dark version"}</button></span>
        : <div className="row" style={{ gap: 6, flexWrap: "wrap", alignItems: "center" }}>
          <button type="button" className="btn small" disabled={busy} onClick={pick} title="PNG, JPG, WebP or SVG · up to 2 MB">{busy ? "Uploading…" : own ? "Replace logo" : "Upload logo"}</button>
          {file && <button type="button" className="btn ghost small" onClick={() => onChange({ [fileKey]: undefined })} title={url ? "Go back to the logo from your site" : undefined}>{url ? "Use site logo" : "Remove logo"}</button>}
          {!file && url && <button type="button" className="btn ghost small" onClick={() => onChange({ [urlKey]: undefined })}>Remove logo</button>}
        </div>}
      {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{err}</span>}
    </div>
  );
}
