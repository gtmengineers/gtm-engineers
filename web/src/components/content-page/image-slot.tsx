"use client";
// An article image. Every
// image block shows the picture, or two plain ways to get one: Upload, or Make one (your AI decides what the section's
// image should teach and writes its alt text with the blog-image skill; it's drawn in your brand's look). Exports and the
// pull request carry the real file.
import { useState } from "react";
import { act, helpers } from "@/lib/store";
import { useGtm } from "@/lib/gtm";
import { isLive } from "@/lib/mode";
import { writeFormat } from "@/lib/write";
import { CreditTag } from "@/components/credits";
import { Icon } from "@/components/icons";
import type { Block, Page } from "@/lib/types";

const src = (key: string) => `/api/infographics/file?k=${encodeURIComponent(key)}`;
const slug = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 50) || "image";

/** The section an image block sits in: its heading and the words around it. */
function sectionOf(p: Page, id: string) {
  const bl = helpers.current(p).blocks; const i = bl.findIndex((b) => b.id === id);
  let h = i; while (h > 0 && bl[h]!.kind !== "h2") h--;
  let e = i + 1; while (e < bl.length && bl[e]!.kind !== "h2") e++;
  return { heading: bl[h]?.kind === "h2" ? bl[h]!.text : p.outline?.title ?? p.keyword, text: bl.slice(h + 1, e).filter((b) => b.kind !== "image").map((b) => b.text).join("\n\n").slice(0, 4000) };
}

export function ImageSlot({ p, b, editable }: { p: Page; b: Block; editable: boolean }) {
  const g = useGtm(); const [busy, setBusy] = useState<"" | "upload" | "make">(""); const [step, setStep] = useState(""); const [err, setErr] = useState("");
  if (b.img) return (
    <figure className="imgslot has">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={src(b.img.key)} alt={b.img.alt} />
      <figcaption className="tiny dim">{b.img.caption ? <>{b.img.caption} · </> : null}Alt text: {b.img.alt}</figcaption>
      {editable && <div className="row imgslot-act"><button className="btn ghost small" onClick={() => act.setBlockImage(p.id, b.id, null)}>Remove</button></div>}
    </figure>
  );
  const upload = (f: File | undefined) => {
    if (!f) return; setErr(""); setBusy("upload");
    const r = new FileReader();
    r.onload = async () => {
      const res = await fetch("/api/content/image", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ data: r.result }) }).catch(() => null);
      const j = await res?.json().catch(() => null);
      if (!res?.ok || !j?.key) setErr(j?.error ?? "Couldn't upload it");
      else act.setBlockImage(p.id, b.id, { key: j.key, alt: b.text.replace(/^.*?:\s*/, "").slice(0, 160) || p.keyword, file: slug(f.name), by: "upload" });
      setBusy("");
    };
    r.readAsDataURL(f);
  };
  const make = async () => {
    setErr(""); setBusy("make");
    try {
      const sec = sectionOf(p, b.id);
      setStep("Your AI is deciding what it shows");
      const w = await writeFormat("blog-image", { kind: "page", title: `${p.outline?.title ?? p.keyword} › ${sec.heading}`, text: `${sec.text}\n\nWhat the writer wanted here: ${b.text}` });
      const o = w.out ?? {};
      setStep("Drawing it in your brand's look");
      const brand = g.creatives.brand;
      const r = await fetch("/api/infographics/make", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
        igId: `blog-${b.id}`, action: "make", kind: "single", look: { id: g.social.igLooks?.[0] ? undefined : "minimal", ...(g.social.igLooks?.[0] ? { name: g.social.igLooks[0].name, layout: g.social.igLooks[0].layout, finish: g.social.igLooks[0].finish, exampleKey: g.social.igLooks[0].exampleKey } : {}) },
        source: { kind: "text", text: `${o.shows ?? sec.heading}${Array.isArray(o.texts) && o.texts.length ? `\nWords on it: ${o.texts.join("; ")}` : ""}` },
        who: { name: g.social.accounts.page.name || brand?.logoText || "the brand", site: brand?.site?.replace(/^https?:\/\//, "").replace(/\/$/, "") },
        brand: { name: g.social.accounts.page.name || brand?.logoText || "the brand", colors: brand?.colors ?? [], fonts: brand?.fonts ?? { head: "", body: "" }, dos: brand?.dos ?? [], donts: brand?.donts ?? [] },
      }) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(j.error || "Couldn't start the picture");
      for (let i = 0; i < 120; i++) {
        await new Promise((res) => setTimeout(res, 2500));
        const s = await fetch(`/api/infographics/make?job=${encodeURIComponent(j.job)}`, { cache: "no-store" }).then((x) => x.json()).catch(() => null);
        if (s?.step) setStep(s.step);
        if (s?.state === "ready" && s.keys?.[0]) { act.setBlockImage(p.id, b.id, { key: s.keys[0], alt: String(o.alt ?? sec.heading), file: slug(String(o.file ?? sec.heading)), caption: o.caption ? String(o.caption) : undefined, by: "made" }); setBusy(""); return; }
        if (s?.state === "failed") throw new Error(s.error || "The picture couldn't be made");
      }
      throw new Error("It took too long. Try again.");
    } catch (e) { setErr((e as Error)?.message || "Couldn't make it"); setBusy(""); }
  };
  return (
    <div className="imgslot">
      <div className="small"><Icon name="image" size={14} /> <span className="dim">Image:</span> {b.text}</div>
      {busy === "make" ? <div className="row small"><span className="spin" />{step}</div>
        : editable && <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
          <label className="btn small"><input type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => upload(e.target.files?.[0])} />{busy === "upload" ? "Uploading…" : "Upload"}</label>
          {isLive() && <button className="btn small" title="Your AI decides what it should teach (a diagram, steps, a chart of this article's numbers) and writes the alt text; it's drawn in your brand's look" onClick={make}>Make one<CreditTag action="social.infographic_image" /></button>}
        </div>}
      {err && <div className="tiny" role="alert" style={{ color: "var(--bad)" }}>{err}</div>}
    </div>
  );
}
