// Creatives: the image generator, sets (campaigns), editing a creative, approving, Make an ad, photo shoots.
import { isLive } from "../mode";
import { demoCopy } from "../demo-lazy";
import { newCreative } from "../gtm-kit";
import { uid } from "../uid";
import { now, set, stamp } from "./state";
import { find, toast, toConnections } from "./shared";
import type { Campaign, Creative, ImageGen, MadeAd, SizeId } from "./types";

export const creativeActions = {
  connectImageGen(tool: ImageGen["tool"], via: ImageGen["via"]) { if (isLive()) { toConnections("image-gen"); return; } set((g) => { g.creatives.imageGen = { tool, via, at: stamp() }; toast(g, `${tool} connected. Images are made on your account.`, "/creatives/sets"); }); },
  disconnectImageGen() { set((g) => { g.creatives.imageGen = null; }); },
  makeCampaign(title: string, brief: string, productId: string | undefined, where: string[], opt?: { variants?: number; angles?: string[]; jobs?: Campaign["jobs"] }) {
    const id = uid();
    // Live: the pictures are already being made on the server (Make an ad jobs); useLiveSets collects them.
    set((g) => { g.creatives.campaigns.unshift({ id, title, brief, productId, where, creativeIds: [], making: true, variants: opt?.variants, angles: opt?.angles, jobs: opt?.jobs }); if (!opt?.jobs) g.jobs.push({ kind: "makeCampaign", due: now() + 2800, id }); });
    return id;
  },
  /** Live sets: finished Make an ad jobs become drafts in the set; the set stops "making" when none are left. */
  setJobsDone(campaignId: string, done: { job: string; key?: string; error?: string }[]) {
    set((g) => {
      const c = g.creatives.campaigns.find((x) => x.id === campaignId); if (!c?.jobs) return;
      for (const d of done) {
        const j = c.jobs.find((x) => x.job === d.job); if (!j) continue;
        c.jobs = c.jobs.filter((x) => x.job !== d.job);
        if (d.key) g.creatives.made = [{ id: `${d.job}-0`, kind: "image", headline: c.title, brief: c.brief, size: j.size, key: d.key, state: "draft", at: stamp(), campaignId: c.id, variant: j.variant } satisfies MadeAd, ...(g.creatives.made ?? [])];
        else { c.failed = (c.failed ?? 0) + 1; c.error = d.error || c.error; }
      }
      if (!c.jobs.length) {
        c.making = false;
        const n = (g.creatives.made ?? []).filter((m) => m.campaignId === c.id).length;
        toast(g, n ? `${n} creatives ready for "${c.title}"${c.failed ? ` · ${c.failed} failed` : ""}.` : `"${c.title}" couldn't be made${c.error ? `: ${c.error}` : ""}.`, `/creatives/sets?c=${c.id}`);
      }
    });
  },
  editCreative(id: string, c: Partial<Creative>) {
    set((g) => { const x = find(g.creatives.items, id); if (c.headline && c.headline !== x.headline) x.versions.push({ at: stamp(), headline: c.headline }); Object.assign(x, c); });
  },
  newPictures(id: string) { set((g) => { const x = find(g.creatives.items, id); const base = Math.max(...x.pictures) + 1; x.pictures = [base, base + 1, base + 2, base + 3]; x.picture = base; }); },
  fixLayout(id: string) { set((g) => { const x = find(g.creatives.items, id); x.layout = x.layout === "left" ? "bottom" : x.layout === "bottom" ? "center" : "left"; }); },
  plainEdit(id: string, ask: string) {
    set((g) => {
      const x = find(g.creatives.items, id); x.edits = [...(x.edits ?? []), ask];
      if (/dark/i.test(ask)) x.dark = true; else if (/light/i.test(ask)) x.dark = false;
      if (/short/i.test(ask)) x.headline = x.headline.split(" ").slice(0, 4).join(" ");
      if (/center|centre/i.test(ask)) x.layout = "center";
      if (/bottom/i.test(ask)) x.layout = "bottom";
      if (/picture|image|background/i.test(ask)) x.picture = x.pictures[(x.pictures.indexOf(x.picture) + 1) % x.pictures.length]!;
    });
  },
  toggleSize(id: string, size: SizeId) { set((g) => { const x = find(g.creatives.items, id); x.sizes = x.sizes.includes(size) ? x.sizes.filter((s) => s !== size) : [...x.sizes, size]; }); },
  allSizes(id: string, sizes: SizeId[]) { set((g) => { find(g.creatives.items, id).sizes = sizes; }); },
  /** Approve a set's drafts at once; undo puts them back to draft. */
  approveCreatives(ids: string[]) { set((g) => { ids.forEach((id) => { find(g.creatives.items, id).state = "approved"; }); }); },
  unapproveCreatives(ids: string[]) { set((g) => { ids.forEach((id) => { find(g.creatives.items, id).state = "draft"; }); }); },
  /** Make an ad: versions arrive as drafts; approving one puts it in Approved creatives. */
  addMade(list: MadeAd[]) { set((g) => { g.creatives.made = [...list, ...(g.creatives.made ?? [])]; }); },
  setMadeState(ids: string[], st: MadeAd["state"]) { set((g) => { (g.creatives.made ?? []).forEach((m) => { if (ids.includes(m.id)) m.state = st; }); }); },
  removeMade(ids: string[]) { set((g) => { g.creatives.made = (g.creatives.made ?? []).filter((m) => !ids.includes(m.id)); }); },
  restoreMade(list: MadeAd[]) { set((g) => { g.creatives.made = [...list, ...(g.creatives.made ?? []).filter((m) => !list.some((x) => x.id === m.id))]; }); },
  approveCreative(id: string) { set((g) => { find(g.creatives.items, id).state = "approved"; toast(g, "Approved. It's in Approved creatives.", "/creatives/library"); }); },
  startShoot(productId: string, scenes: string[]) {
    const id = uid();
    set((g) => { g.creatives.shoots.unshift({ id, productId, scenes: scenes.map((scene, i) => ({ scene, picture: 20 + i + g.creatives.shoots.length * 6 })), making: true }); g.jobs.push({ kind: "shoot", due: now() + 2400, id }); });
  },
  keepScene(shootId: string, i: number) { set((g) => { const s = find(g.creatives.shoots, shootId); s.scenes[i]!.kept = !s.scenes[i]!.kept; }); },
  sceneToCreative(shootId: string, i: number) {
    const id = uid();
    set((g) => { const s = find(g.creatives.shoots, shootId); const product = g.creatives.products.find((p) => p.id === s.productId);
      // Live: the product's own words only, never the demo headlines.
      const copy = isLive() ? { headline: product?.name ?? "", sub: product?.line ?? "", cta: "Learn more" } : demoCopy(product);
      g.creatives.items.unshift({ ...newCreative({ title: `${product?.name ?? "Product"}: ${s.scenes[i]!.scene}`, ...copy, productId: s.productId }), id, picture: s.scenes[i]!.picture, pictures: [s.scenes[i]!.picture, s.scenes[i]!.picture + 1, s.scenes[i]!.picture + 2, s.scenes[i]!.picture + 3] }); });
    return id;
  },
};
