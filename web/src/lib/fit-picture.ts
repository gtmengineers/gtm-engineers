"use client";
import { t } from "@/lib/i18n";
// A picture of any size, as an upload takes it: phone photos and screenshots are often 5 to 20 MB, and an iPhone's own
// photos are HEIC. Made smaller here, on this computer, so nobody has to do it by hand.

/** Every picture a picker offers: the usual ones, and an iPhone's. */
export const PICTURE_TYPES = "image/*,.heic,.heif";
const HEIC = /\.(heic|heif)$/i;
const SENDS = /^image\/(png|jpeg|webp|gif)$/;
export const isPicture = (f: { type: string; name: string }) => /^image\/(?!svg)/.test(f.type) || HEIC.test(f.name) || /\.(png|jpe?g|webp|gif)$/i.test(f.name);

/** The file itself when it fits (or isn't a picture), else a JPG under `max` bytes, at most `side` pixels a side. */
export async function fitPicture(f: File, max = 3_500_000, side = 2_400): Promise<File> {
  if (!isPicture(f)) return f;
  if (f.size <= max && (SENDS.test(f.type) || (!f.type && !HEIC.test(f.name)))) return f;
  const url = URL.createObjectURL(f);
  try {
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => { throw new Error(t("I couldn't open {name}. Save it as a JPG or PNG and add it again.", { name: f.name })); });
    for (let s = side, q = 0.9; ; s = Math.round(s * 0.75), q = 0.82) {
      const k = Math.min(1, s / Math.max(img.naturalWidth, img.naturalHeight));
      const c = document.createElement("canvas");
      c.width = Math.max(1, Math.round(img.naturalWidth * k)); c.height = Math.max(1, Math.round(img.naturalHeight * k));
      const g = c.getContext("2d")!;
      g.fillStyle = "#fff"; g.fillRect(0, 0, c.width, c.height); // a see-through PNG gets white, not black
      g.drawImage(img, 0, 0, c.width, c.height);
      const b = await new Promise<Blob | null>((ok) => c.toBlob(ok, "image/jpeg", q));
      if (!b) throw new Error(t("I couldn't open {name}. Save it as a JPG or PNG and add it again.", { name: f.name }));
      if (b.size <= max || s < 600) return new File([b], `${f.name.replace(/\.[^.]+$/, "")}.jpg`, { type: "image/jpeg" });
    }
  } finally { URL.revokeObjectURL(url); }
}
