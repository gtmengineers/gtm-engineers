// Brand and products: from Search's site read, from the server's site read, edited by hand.
import { helpers } from "../store";
import { isLive } from "../mode";
import { demoBrand, demoProducts } from "../demo-lazy";
import { uid } from "../uid";
import { gtmNow, now, set, setBrandPending } from "./state";
import { toast } from "./shared";
import type { Brand } from "./types";

/** The brand and products come from what Search's setup already read off the site. */
export function brandFromSearch() {
  // Live: the brand comes from the server's site read (siteBrand), so there is nothing to do here.
  if (isLive()) return;
  if (gtmNow().creatives.brand || gtmNow().creatives.brandReading) return;
  const ctx = helpers.state().context;
  if (!ctx) return;
  set((g) => { g.creatives.brandReading = true; g.jobs.push({ kind: "brandRead", due: now() + 2500, data: { site: ctx.site } }); });
}

export const brandActions = {
  /** The site read is under way: hold the stand-in brand back so a real site never gets Fernway's. */
  siteBrandPending() { setBrandPending(true); set((g) => { if (!g.creatives.brand) g.creatives.brandReading = true; }); },
  /** The brand from the site read: logo, colors, fonts and tone. The demo read keeps the Fernway stand-in. */
  brandFromSite(b: { site: string; name?: string; logoUrl?: string; logoDarkUrl?: string; colors?: string[]; fonts?: { head: string; body: string }; fontsFrom?: { head?: string; body?: string }; tone?: string; demo?: boolean }) {
    setBrandPending(false);
    set((g) => {
      if (g.creatives.brand?.confirmed) return;
      const logoFile = g.creatives.brand?.logoFile, logoDarkFile = g.creatives.brand?.logoDarkFile;   // uploaded logos survive a re-read
      // Live never takes the Fernway stand-in: a demo or failed read leaves an empty brand on their own address.
      if (b.demo && isLive()) b = { site: b.site };
      if (b.demo) { const d = demoBrand(b.site); g.creatives.brand = { ...d, logoFile, logoDarkFile, siteFonts: { ...d.fonts } }; g.creatives.brandReading = false; return; }
      // Live: only colors we actually read; no stand-in palette.
      const colors = isLive() ? (b.colors ?? []).slice(0, 4) : [...(b.colors ?? []), "#1F2937", "#3D4EE6", "#F7F7F8", "#10B981"].slice(0, 4);
      g.creatives.brand = { site: b.site, logoText: b.name || b.site.split(".")[0]!, logoUrl: b.logoUrl, logoDarkUrl: b.logoDarkUrl, colors, fonts: b.fonts ?? { head: "Inter", body: "Inter" }, tone: b.tone ?? "", values: [], style: "", dos: [], donts: [], images: isLive() ? [] : [1, 2, 3, 4], confirmed: false, logoFile, logoDarkFile, siteFonts: b.fonts ? { ...b.fonts } : undefined, siteFontsFrom: b.fonts && b.fontsFrom ? { ...b.fontsFrom } : undefined };
      g.creatives.brandReading = false;
    });
  },
  /** Fonts and light/dark logos read from the home page, for a brand set up before we read them, or on
   * "Re-read now". Fonts still on the Inter default take the site's; picked fonts and set logos stay. */
  brandStyleFromSite(s: { fonts?: { head: string; body: string; from?: { head?: string; body?: string } }; logos?: { light?: string; dark?: string } } | null) {
    set((g) => {
      const b = g.creatives.brand; if (!b) return;
      b.styleReadAt = new Date().toISOString();
      if (!s) return;
      if (s.fonts) {
        const was = b.siteFonts;
        b.siteFonts = { head: s.fonts.head, body: s.fonts.body }; b.siteFontsFrom = s.fonts.from ? { ...s.fonts.from } : undefined;
        const untouched = (k: "head" | "body") => b.fonts[k] === "Inter" || (was && b.fonts[k] === was[k]);
        b.fonts = { head: untouched("head") ? s.fonts.head : b.fonts.head, body: untouched("body") ? s.fonts.body : b.fonts.body };
      }
      const ok = (u?: string) => (u && /^https?:\/\//.test(u) ? u : undefined);
      if (!b.logoUrl && ok(s.logos?.light)) b.logoUrl = ok(s.logos?.light);
      if (!b.logoDarkUrl && ok(s.logos?.dark) && s.logos?.dark !== b.logoUrl) b.logoDarkUrl = ok(s.logos?.dark);
    });
  },

  // Creatives
  editBrand(b: Partial<Brand>) { set((g) => { Object.assign(g.creatives.brand!, b); }); },
  confirmBrand() { set((g) => { g.creatives.brand!.confirmed = true; toast(g, "Brand saved. Every image from now on uses it.", "/creatives"); }); },
  addProduct(name: string, url: string) { set((g) => { g.creatives.products.push({ id: uid(), name, line: "Read from the page", url, photo: 1 + (g.creatives.products.length % 6) }); g.creatives.productsEdited = true; }); },
  removeProduct(id: string) { set((g) => { g.creatives.products = g.creatives.products.filter((p) => p.id !== id); g.creatives.productsEdited = true; }); },
  /** Products from the website read: each with its own page and that page's preview picture. Demo products
   * only when the site lists none; products you've edited are left alone. */
  productsFromSite(offers: { name: string; line: string; url?: string; image?: string }[], site: string) {
    set((g) => {
      if (g.creatives.productsEdited) return;
      const list = offers.filter((o) => o.name.trim()).slice(0, 8);
      // Live: none found stays empty ("Add your products"), never the demo products.
      if (!list.length) { if (!isLive() && !g.creatives.products.length) g.creatives.products = demoProducts(); return; }
      g.creatives.products = list.map((o, i) => ({ id: uid(), name: o.name, line: o.line || "Read from your site", url: o.url ?? `https://${site}`, photo: 1 + (i % 6), image: o.image }));
    });
  },
};
