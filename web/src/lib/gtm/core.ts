// Workspace basics: reset, the first run, the toast, first visit vs return, and the demo's day jump.
import { helpers } from "../store";
import { isLive } from "../mode";
import { demoBrand, demoProducts } from "../demo-lazy";
import { newCreative } from "../gtm-kit";
import { uid } from "../uid";
import { emit, gtmNow, initial, now, replaceState, set, stamp } from "./state";
import { publishDue, sendDue } from "./schedule";
import { brandFromSearch } from "./brand";
import type { Gtm, Post, SizeId } from "./types";

export const coreActions = {
  reset() { replaceState(initial()); emit(); brandFromSearch(); },

  // First run: everything is built from the site's own words (offerings, product facts, headings) plus pictures, so
  // nothing here is written by our AI. The customer's Claude rewrites it in their voice once connected.
  makeFirstRun() {
    // Needs at least one product: a site we couldn't read starts empty, and the starters wait until you fill it in.
    const ctx = helpers.state().context; if (!ctx || gtmNow().firstRun.stage !== "idle" || !ctx.offerings.some((o) => o.trim())) return;
    if (isLive()) return;  // live: no starter post or images; their AI writes once connected
    set((g) => {
      g.firstRun.stage = "making"; g.firstRun.step = 0;
      g.creatives.brand ??= demoBrand(ctx.site); if (!g.creatives.products.length) g.creatives.products = demoProducts(); g.creatives.brandReading = false;
      const facts = ctx.productFacts.filter((f) => !/NOT/.test(f));
      const post: Post = { id: uid(), title: `${ctx.offerings[0]}: starter from your site`, angle: "story", from: "Your site", pillar: ctx.offerings[0]!, kind: "image", account: "profile",
        text: `${ctx.company}: ${ctx.offerings[0]!.toLowerCase()} for ${ctx.buyers.charAt(0).toLowerCase() + ctx.buyers.slice(1)}.\n\n${facts.slice(0, 4).map((f) => `→ ${f}`).join("\n")}\n\n${ctx.site}`,
        state: "review", flags: [], log: [{ at: stamp(), text: "Starter made from your site's own words" }] };
      const sizes: SizeId[] = ["li-1x1", "meta-4x5", "meta-9x16", "google-1.91"];
      const ids = sizes.map((z, n) => {
        const p = g.creatives.products[n % g.creatives.products.length]!;
        const c = newCreative({ title: `${p.name} · from your site`, headline: p.name, sub: p.line, cta: n % 2 ? "Book a demo" : "Learn more", productId: p.id, sizes: [z], picture: p.photo + n, pictures: [0, 1, 2, 3].map((k) => p.photo + n + k), layout: n === 2 ? "bottom" : "left", dark: n === 3 });
        if (n === 0) { c.forKind = "post"; c.forId = post.id; post.creativeId = c.id; }
        g.creatives.items.unshift(c); return c.id;
      });
      g.social.posts.push(post);
      g.firstRun.postId = post.id; g.firstRun.creativeIds = ids;
      g.firstRun.issue = { subject: `${ctx.company}: ${ctx.offerings[1] ?? ctx.offerings[0]}`, preview: facts[0] ?? "", blocks: [
        { id: uid(), kind: "heading", text: ctx.offerings[0]! }, { id: uid(), kind: "text", text: facts.slice(0, 2).join(". ") + "." }, { id: uid(), kind: "button", text: "See how it works", href: ctx.site },
        { id: uid(), kind: "divider", text: "" }, ...ctx.offerings.slice(1, 3).map((o) => ({ id: uid(), kind: "text" as const, text: `**${o}**` })) ] };
      for (let k = 1; k <= 4; k++) g.jobs.push({ kind: "firstRunStep", due: now() + k * 1100 });
    });
  },
  finishFirstRun() { set((g) => { g.firstRun.stage = "done"; }); },
  clearToast() { set((g) => { g.toast = undefined; }); },
  /** Remembers the session an overview was first opened in, so later sessions get the return landing. */
  replayIntro() { set((g) => { g.seen = {}; }); },
  markSeen(agent: "social" | "newsletter" | "creatives", session: string) { if (!gtmNow().seen?.[agent]) set((g) => { g.seen = { ...g.seen, [agent]: session }; }); },
  visit(agent: Gtm["lastAgent"]) { if (gtmNow().lastAgent !== agent) set((g) => { g.lastAgent = agent; }); },
  jumpDays(n: number) { set((g) => { g.dayOffset += n; publishDue(g); sendDue(g); }); },
};
