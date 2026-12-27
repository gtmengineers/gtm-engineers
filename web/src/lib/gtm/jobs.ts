// The engine tick (400 ms, local only) and the background jobs it runs: in demo, the stand-in for the customer's Claude.
import { act as searchAct, helpers } from "../store";
import { isLive } from "../mode";
import { demoCaption, demoPoints } from "../infographic";
import { demoBrand, demoCopy, demoPostText, demoProducts, demoVoice, GTM_NAMES, nlBlocks, pastIssues, pastPosts, SUBJECTS } from "../demo-lazy";
import { newCreative } from "../gtm-kit";
import { brandPending, gtmLoaded, gtmNow, now, set, stamp } from "./state";
import { claudeOn, issueFlags, keepDone, postFlags, toast } from "./shared";
import { queueWrite } from "./schedule";
import { liveWriteIssue, liveWritePost, postWriting } from "./livewrite";
import { brandFromSearch } from "./brand";
import type { Gtm, Job, SizeId } from "./types";

// ---- the engine tick (background jobs) ---------------------------------------------------------------------------
export function tick() {
  if (!gtmLoaded()) return;
  if (!gtmNow().creatives.brand && !gtmNow().creatives.brandReading) brandFromSearch();
  // Live: a "reading the brand" flag saved by a read that isn't running in this tab (page reloaded mid-read) is
  // cleared once, so Brand doesn't show loading placeholders forever.
  if (isLive() && gtmNow().creatives.brandReading && !gtmNow().creatives.brand && !brandPending()) set((g) => { g.creatives.brandReading = false; });
  // Live: an AI edit saved by a tab that was closed or reloaded mid-edit is cleared, so the post isn't stuck.
  if (isLive() && gtmNow().social.posts.some((p) => p.editing && !postWriting(p.id))) set((g) => { g.social.posts.forEach((p) => { if (p.editing && !postWriting(p.id)) { p.editing = undefined; p.log.unshift({ at: stamp(), text: "The AI edit stopped before it finished · try again" }); } }); });
  // Live: the in-browser writer only makes demo text, so waiting posts and issues stay with the person's Claude.
  const waitingPosts = !isLive() && gtmNow().social.posts.some((p) => p.state === "waiting_claude") && claudeOn();
  const waitingIssues = !isLive() && gtmNow().newsletter.issues.some((i) => i.state === "waiting_claude") && claudeOn();
  const waitingIgs = !isLive() && (gtmNow().social.infographics ?? []).some((x) => x.state === "waiting_claude") && claudeOn();
  const due = gtmNow().jobs.filter((j) => j.due <= now());
  if (!due.length && !waitingPosts && !waitingIssues && !waitingIgs) return;
  set((g) => {
    g.jobs = g.jobs.filter((j) => j.due > now());
    if (waitingPosts) g.social.posts.filter((p) => p.state === "waiting_claude").forEach((p) => { p.state = "writing"; queueWrite(g, p); });
    if (waitingIssues) g.newsletter.issues.filter((i) => i.state === "waiting_claude").forEach((i) => { i.state = "writing"; g.jobs.push({ kind: "writeIssue", due: now() + 2400, id: i.id }); });
    if (waitingIgs) g.social.infographics.filter((x) => x.state === "waiting_claude").forEach((x) => { x.state = "writing"; g.jobs.push({ kind: "writeInfographic", due: now() + 1800, id: x.id }); });
    for (const j of due) run(g, j);
  });
}

function run(g: Gtm, j: Job) {
  switch (j.kind) {
    case "brandRead": {
      if (isLive()) { g.creatives.brandReading = false; return; }
      g.creatives.brand = demoBrand(j.data!.site!); g.creatives.products = demoProducts(); g.creatives.brandReading = false; return;
    }
    case "socialRead": {
      if (isLive()) return;
      const ctx = helpers.state().context;
      g.social.voice = demoVoice(ctx?.company, ctx?.buyers);
      g.social.posts.push(...pastPosts()); g.social.setup = "voice"; return;
    }
    case "writePost": {
      const p = g.social.posts.find((x) => x.id === j.id); if (!p || p.state !== "writing") return;
      if (isLive() || !claudeOn()) { p.state = "waiting_claude"; p.log.unshift({ at: stamp(), text: "Waiting for your Claude" }); if (isLive()) void liveWritePost(p.id); return; }
      const ig = p.infographicId ? g.social.infographics.find((x) => x.id === p.infographicId) : undefined;
      p.text = ig ? demoCaption(ig) : demoPostText(p.angle, p.kind); p.state = "review"; p.flags = postFlags(p);
      p.facts = searchAct.brainUsed("social", g.creatives.brand?.tone);
      if (p.kind === "text" && p.angle === "renewals") p.firstComment = `The renewal checklist we use: ${GTM_NAMES.renewalCheck}`;
      if ((p.kind === "image" || p.kind === "carousel") && !p.creativeId && !p.infographicId) {
        const copy = demoCopy(undefined, p.angle);
        const c = newCreative({ title: p.title, ...copy, forKind: "post", forId: p.id, sizes: [p.kind === "carousel" ? "carousel" : "li-1x1"], picture: 1 + (g.creatives.items.length % 6), pictures: [1, 2, 3, 4].map((n) => n + (g.creatives.items.length % 6)) });
        if (p.kind === "carousel") { c.slides = ["Check when it renews, and the notice period", "Check if the price can go up at renewal", "Check who owns the data when you leave", "Check what happens if they miss the SLA", "Check who on your side owns it"]; c.headline = "5 things to check before you sign"; c.sub = "Save this for your next vendor contract"; c.cta = "Swipe →"; }
        g.creatives.items.unshift(c); p.creativeId = c.id;
      }
      p.log.unshift({ at: stamp(), text: `Claude wrote the post${p.infographicId ? " for the infographic" : p.creativeId ? " and the image" : ""}${p.flags.length ? ` · ${p.flags.length} check${p.flags.length > 1 ? "s" : ""} to look at` : ""}` });
      if (!g.social.posts.some((x) => x.state === "writing")) toast(g, "Your posts are ready for review.", "/social/drafts");
      return;
    }
    case "rewritePost": {
      const p = g.social.posts.find((x) => x.id === j.id); if (!p) return;
      if (isLive()) { p.state = "waiting_claude"; p.log.unshift({ at: stamp(), text: "Waiting for your AI to make this change" }); return; }
      const what = j.data!.what!.toLowerCase();
      if (what.includes("short")) p.text = p.text.split("\n\n").slice(0, 3).join("\n\n");
      else if (what.includes("hook")) p.text = `Nobody decides to renew a contract. It just happens.\n\n${p.text.split("\n\n").slice(1).join("\n\n")}`;
      else if (what.includes("story")) p.text = `Last month an ops lead told us: "I found out from the invoice."\n\n${p.text}`;
      else if (what.includes("proof")) p.text = `${p.text}\n\n(From our renewals report, Oct 2026.)`;
      p.state = "review"; p.flags = keepDone(p.flags, postFlags(p)); p.log.unshift({ at: stamp(), text: `Claude: ${j.data!.what}` }); return;
    }
    case "nlRead": { if (isLive()) return; g.newsletter.issues = pastIssues(); g.newsletter.setup = "confirm"; return; }
    case "writeIssue": {
      const i = g.newsletter.issues.find((x) => x.id === j.id); if (!i || i.state !== "writing") return;
      // Live: the customer's AI writes it on the server; it sets "writing" again while it works.
      if (isLive()) { i.state = "waiting_claude"; i.log.unshift({ at: stamp(), text: "Waiting for your AI" }); queueMicrotask(() => void liveWriteIssue(i.id)); return; }
      if (!claudeOn()) { i.state = "waiting_claude"; i.log.unshift({ at: stamp(), text: "Waiting for your Claude" }); return; }
      const header = newCreative({ title: `Issue #${i.no} header`, headline: "The 3-minute renewal check", sub: `${GTM_NAMES.newsletter} · issue #${i.no}`, cta: "", sizes: ["nl-header"], forKind: "issue", forId: i.id, picture: 2, pictures: [2, 3, 4, 5] });
      g.creatives.items.unshift(header);
      i.blocks = nlBlocks(i.plan.lead, i.plan.items, i.plan.cta, header.id); i.subjectOptions = SUBJECTS; i.subject = SUBJECTS[0]!.subject; i.preview = SUBJECTS[0]!.preview;
      i.facts = searchAct.brainUsed("newsletter", g.creatives.brand?.tone);
      i.state = "review"; i.flags = issueFlags(i); i.log.unshift({ at: stamp(), text: "Claude wrote the issue and 3 subject lines" });
      toast(g, `Issue #${i.no} is ready for review.`, `/newsletter/i/${i.id}`); return;
    }
    case "makeCampaign": {
      const c = g.creatives.campaigns.find((x) => x.id === j.id); if (!c) return;
      // Live sets carry their Make an ad jobs (useLiveSets); one saved without them can't finish: say so plainly.
      if (isLive()) { c.making = false; toast(g, `"${c.title}" wasn't made · start it again.`, "/creatives/sets?new=1"); return; }
      const product = g.creatives.products.find((p) => p.id === c.productId);
      const sizes: SizeId[] = [...(c.where.includes("Meta ads") ? ["meta-4x5", "meta-1x1", "meta-9x16"] as SizeId[] : []), ...(c.where.includes("LinkedIn") ? ["li-1.91", "li-1x1"] as SizeId[] : []), ...(c.where.includes("Google ads") ? ["google-1.91", "google-4x5"] as SizeId[] : []), ...(c.where.includes("Newsletter") ? ["nl-header"] as SizeId[] : [])];
      const base = demoCopy(product);
      const pool = [base, { ...base, headline: base.headline.replace(/^No more /, "Never miss ").replace(/^Every contract, one place$/, "Find any contract in seconds") }, { ...base, headline: `${product?.name ?? GTM_NAMES.company}, done right`, cta: "Get a demo" }, { ...base, headline: base.headline, sub: product?.line ?? base.sub }];
      // n variants (2–6, default 4), each made in every size its channels need; an angle, when given, leads the variant
      const variants = Array.from({ length: c.variants ?? 4 }, (_, n) => { const v = pool[n % pool.length]!; const a = c.angles?.[n]?.trim(); return a ? { ...v, sub: a } : v; });
      const facts = searchAct.brainUsed("creatives", g.creatives.brand?.tone);
      variants.forEach((v, n) => { const x = newCreative({ title: `${c.title} · ${String.fromCharCode(65 + n)}`, ...v, productId: c.productId, campaignId: c.id, sizes: sizes.length ? sizes : ["meta-4x5"], picture: (product?.photo ?? 1) + n, pictures: [0, 1, 2, 3].map((k) => (product?.photo ?? 1) + n + k), layout: (["left", "bottom", "center", "left"] as const)[n % 4]!, dark: n % 4 === 3 }); x.facts = facts; g.creatives.items.unshift(x); c.creativeIds.push(x.id); });
      c.making = false; toast(g, `${c.creativeIds.length} variants ready for "${c.title}", ${sizes.length || 1} size${sizes.length === 1 ? "" : "s"} each.`, `/creatives/sets?c=${c.id}`); return;
    }
    case "writeInfographic": {
      const x = g.social.infographics.find((i) => i.id === j.id); if (!x || x.state !== "writing") return;
      if (isLive() || !claudeOn()) { x.state = "waiting_claude"; x.log.unshift({ at: stamp(), text: "Waiting for your Claude (you can type the points yourself)" }); return; }
      const d = demoPoints(x.format, x.idea); x.title = d.title; x.points = d.points; x.cols = d.cols; x.state = "ready";
      x.log.unshift({ at: stamp(), text: `Claude wrote ${d.points.length} points` }); return;
    }
    case "firstRunStep": { g.firstRun.step++; if (g.firstRun.step >= 4) g.firstRun.stage = "shown"; return; }
    case "shoot": { const s = g.creatives.shoots.find((x) => x.id === j.id); if (s) s.making = false; return; }
  }
}
