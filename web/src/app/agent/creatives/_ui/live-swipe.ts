import { t } from "@/lib/i18n";
// A real company's swipe-file save from the ad library (live only; the demo keeps its own copy in the store).
import { liUrl } from "@/lib/ad-library";
import type { LibAd } from "./adlib";

export /** A real company's save to its swipe file (the same route as the Chrome extension: /api/swipe/save, auto-tagged). */
async function saveSwipe(ad: Pick<LibAd, "id" | "company" | "headline">): Promise<boolean> {
  const f = new FormData(); f.set("meta", JSON.stringify({ url: liUrl(ad.id), title: t("{value1} · LinkedIn ad", { value1: ad.company }), selection: ad.headline, type: "ad" }));
  const r = await fetch("/api/swipe/save", { method: "POST", body: f }).catch(() => null);
  return !!r?.ok;
}
