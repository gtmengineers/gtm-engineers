"use client";
// Page settings › Search & sharing: the page's address (with a Taken check), Show on Google, the search title and
// description, and the link preview (from the headline and brand, or an uploaded picture). Saved in one PATCH with the
// page's rev; nothing polls.
import { fitPicture } from "@/lib/fit-picture";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import type { LpPage } from "@/lib/lp";
import { slugify } from "@/lib/lp";
import { api } from "./shared";
import { useSite } from "@/components/abm-flow/li-setup";
import "./settings.css";

export type Domain = { host: string; path?: string; status: string } | null;
export type SettingsPatch = { slug?: string; seo: LpPage["seo"] };
const T_MAX = 60, D_MAX = 160;
const clip = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1).trimEnd()}…` : s);
const plain = (s: string) => s.replace(/\{\{([^}|]*)\|?([^}]*)\}\}/g, (_m, k: string, fb: string) => fb || k).replace(/[-]/g, "");

export function PageSettings({ page, url, domain, onSave, onClose }: { page: LpPage; url: string; domain: Domain; onSave: (p: SettingsPatch) => Promise<boolean>; onClose: () => void }) {
  const [slug, setSlug] = useState(page.slug);
  const [title, setTitle] = useState(page.seo.title);
  const [desc, setDesc] = useState(page.seo.description);
  const [google, setGoogle] = useState(page.seo.google !== false);
  const [image, setImage] = useState(page.seo.image ?? "");
  const [taken, setTaken] = useState<"" | "free" | "taken" | "checking">("");
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const file = useRef<HTMLInputElement>(null);
  const on = domain?.status === "active";
  // Not on a domain yet: show the address it will have on the customer's site, not the app's /lp/<id> link.
  const site = useSite().domain.replace(/^www\./, "");
  const where = on ? `${domain!.host}${domain!.path ?? ""}/` : "";
  const future = site ? `${site}/` : "yoursite.com/";
  const clean = slugify(slug);
  // Taken check, 400 ms after the last key (one request per pause, no timer otherwise).
  useEffect(() => {
    if (clean === page.slug) { setTaken(""); return; }
    setTaken("checking");
    const t = setTimeout(() => { api<{ taken: boolean }>(`/api/abm/lp/pages/${page.id}/slug?s=${encodeURIComponent(clean)}`).then((r) => setTaken(r.taken ? "taken" : "free")).catch(() => setTaken("")); }, 400);
    return () => clearTimeout(t);
  }, [clean, page.id, page.slug]);
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [onClose]);

  const shownUrl = on ? `https://${where}${clean}` : `https://${future}${clean}`;
  const host = new URL(shownUrl).host;
  const tShow = plain(title) || page.name, dShow = plain(desc);
  const auto = `/api/abm/lp/pages/${page.id}/share?v=${encodeURIComponent(`${page.updatedAt ?? ""}|${where}`)}`;
  const pic = image ? `/api/lp/share/${image.replace(/^lp-share\//, "")}` : auto;
  const dirty = clean !== page.slug || title !== page.seo.title || desc !== page.seo.description || google !== (page.seo.google !== false) || image !== (page.seo.image ?? "");

  const upload = async (f: File) => {
    setBusy("up"); setErr("");
    try {
      const fd = new FormData(); fd.append("file", await fitPicture(f));
      const r = await fetch(`/api/abm/lp/pages/${page.id}/share`, { method: "POST", body: fd }); const j = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(j?.error ?? "Couldn't upload that picture"); setImage(j.key);
    } catch (e) { setErr((e as Error).message); }
    setBusy("");
  };
  const save = async () => {
    if (taken === "taken") { setErr("That address is taken. Pick another."); return; }
    setBusy("save"); setErr("");
    const ok = await onSave({ ...(clean !== page.slug ? { slug: clean } : {}), seo: { title: title.trim(), description: desc.trim(), google, image } });
    setBusy(""); if (ok) onClose();
  };

  return (
    <div className="lps-wrap" role="dialog" aria-modal="true" aria-label="Search and sharing">
      <button type="button" className="lps-scrim" aria-label="Close" onClick={onClose} />
      <aside className="lps">
        <header><b>Search &amp; sharing</b><button type="button" className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></header>
        <div className="lps-body">
          <label className="lps-f"><span title={page.publishedAt ? "The old address keeps working: it forwards here" : undefined}>Address</span>
            <span className="lps-slug"><em title={on ? undefined : "Once the page is on your domain"}>{where || future}</em><input className="input" value={slug} onChange={(e) => setSlug(e.target.value.toLowerCase())} aria-label="Page address" spellCheck={false} />
              {taken === "taken" ? <i className="bad">Taken</i> : taken === "free" ? <i className="ok"><Icon name="check" size={12} />Free</i> : null}</span>
            {!on && <small><span className="dim">Until it’s on your domain, people use its link: {url.replace(/^https?:\/\//, "")} · </span><Link className="lnk" href={`/abm/pages/${page.id}?tab=publish`}>Set up your domain</Link></small>}
          </label>

          <div className="lps-row">
            <span className="lps-lbl" title={on ? "Lets Google list this page. Company pages and previews never show." : "Shows once the page is on your domain. Company pages and previews never show."}>Show on Google</span>
            <button type="button" role="switch" aria-checked={google} aria-label="Show on Google" className={`lps-sw${google ? " on" : ""}`} onClick={() => setGoogle(!google)}><i /></button>
          </div>

          <label className="lps-f"><span>Page title <u className={title.length > T_MAX ? "over" : ""}>{title.length}/{T_MAX}</u></span>
            <input className="input" value={title} maxLength={90} onChange={(e) => setTitle(e.target.value)} placeholder={page.name} /></label>
          <label className="lps-f"><span>Description <u className={desc.length > D_MAX ? "over" : ""}>{desc.length}/{D_MAX}</u></span>
            <textarea className="input" rows={3} value={desc} maxLength={200} onChange={(e) => setDesc(e.target.value)} placeholder="One or two sentences on what the page offers" /></label>

          <div className="lps-h">On Google</div>
          <div className={`lps-serp${google && on ? "" : " off"}`} title={google && on ? undefined : "Not shown on Google"}>
            <span className="u">{host}<span className="dim">{new URL(shownUrl).pathname.split("/").filter(Boolean).map((x) => ` › ${x}`).join("")}</span></span>
            <b>{clip(tShow, T_MAX)}</b>
            <p>{dShow ? clip(dShow, D_MAX) : <span className="dim">Add a description</span>}</p>
          </div>

          <div className="lps-h">Link preview <span className="dim">LinkedIn · Slack</span></div>
          <div className="lps-card">
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={pic} alt="Link preview picture" width={1200} height={630} />
            <div className="t"><span className="dim">{host}</span><b>{clip(tShow, 90)}</b></div>
          </div>
          <div className="lps-acts">
            <input ref={file} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) void upload(f); e.target.value = ""; }} />
            <button type="button" className="btn small" disabled={!!busy} onClick={() => file.current?.click()}><Icon name="image" size={13} />{busy === "up" ? "Uploading…" : "Upload picture"}</button>
            {image && <button type="button" className="btn ghost small" onClick={() => setImage("")} title="Made from your headline and brand">Use made picture</button>}
            <small className="dim">{image ? "Your picture" : "Made from your headline"} · 1200×630</small>
          </div>
          {err && <div className="lps-err">{err}</div>}
        </div>
        <footer><button type="button" className="btn ghost" onClick={onClose}>Cancel</button><button type="button" className="btn primary" disabled={!dirty || !!busy || taken === "taken" || !clean} onClick={() => void save()}>{busy === "save" ? "Saving…" : "Save settings"}</button></footer>
      </aside>
    </div>
  );
}
