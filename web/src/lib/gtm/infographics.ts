// LinkedIn › Infographics: the AI-made pictures and the earlier format-first ones.
import type { Plan } from "../ig-looks";
import { fmt, fromPost, type FormatId, type Infographic } from "../infographic";
import { brandLookId, lookOf, type BrandLook, type IgMaking, type IgVersion, type LookKind, type Source } from "../ig-looks";
import { uid } from "../uid";
import { gtmNow, now, set, stamp } from "./state";
import { find, toast } from "./shared";
import { askAgain, nextFreeSlot, queueWrite } from "./schedule";
import { liveUnschedule } from "./social";
import { isLive } from "../mode";
import type { Gtm, Post } from "./types";

/** Change an infographic; approved posts that carry it (or are about to) go back to drafts for a new yes. Live: the
 *  server takes each off the schedule; if it can't, the post still goes out with the picture that was approved. */
function change(on: (p: Post) => boolean, fn: (g: Gtm) => void) {
  let again: string[] = [];
  set((g) => { again = askAgain(g, on); if (!isLive()) for (const p of g.social.posts) if (again.includes(p.id)) p.state = "review"; fn(g); });
  if (isLive()) again.forEach((id) => void liveUnschedule(id));
}

export const infographicActions = {
  // LinkedIn › Infographics, all AI-made: what it's about + a look → their AI writes the words, the picture is made
  // and checked; Edit (a change in plain words) or Create new; every version kept.
  newIg(o: { source: Source; lookId: string; kind: LookKind; account?: Post["account"]; /** Slides already written (Repurpose): drawn as they are. */ plan?: Plan }) {
    const id = uid();
    change((p) => p.id === o.source.postId, (g) => {
      g.social.infographics ??= []; const post = o.source.postId ? g.social.posts.find((p) => p.id === o.source.postId) : undefined;
      // Until their AI writes the title: the post's title, the idea itself, or plain "New infographic" for pasted content.
      const title = post?.title ?? (o.source.kind === "idea" ? o.source.text.slice(0, 80) : "New infographic");
      g.social.infographics.unshift({ id, v2: true, title, idea: o.source.kind === "idea" ? o.source.text : "", format: "steps", points: [], theme: "light", state: "ready", kind: o.kind, lookId: o.lookId, source: o.source, versions: [],
        postId: post?.id, plan: o.plan, account: post?.account ?? o.account ?? "profile", from: post ? "Your post" : o.source.kind === "idea" ? "An idea" : "Your content", making: { action: "make", state: "starting", step: "Starting" }, log: [{ at: stamp(), text: "Started" }], t: now() });
      // The slides replace any picture from Creatives (drawn in the browser; it can't be sent to LinkedIn).
      if (post) { post.infographicId = id; post.creativeId = undefined; post.kind = o.kind === "carousel" ? "carousel" : "image"; post.log.unshift({ at: stamp(), text: "Infographic being made" }); }
    });
    return id;
  },
  setMaking(id: string, v: Partial<IgMaking> | null) { set((g) => { const x = g.social.infographics.find((i) => i.id === id); if (x) x.making = v ? { action: "make", state: "starting", ...x.making, ...v } : undefined; }); },
  /** A finished picture (or carousel) becomes the current version; earlier ones stay. */
  addVersion(id: string, v: IgVersion) {
    change((p) => p.infographicId === id, (g) => { const x = find(g.social.infographics, id); x.versions = [...(x.versions ?? []), v]; x.cur = x.versions.length - 1; x.plan = v.plan; x.lookId = v.lookId; x.kind = v.kind; x.title = v.plan.title || x.title; x.making = undefined; x.log.unshift({ at: stamp(), text: v.note }); });
  },
  /** Make a new infographic job go on the same record: a fresh attempt, another look, or the other kind. */
  restartIg(id: string, o: { lookId?: string; kind?: LookKind }) { set((g) => { const x = find(g.social.infographics, id); if (o.lookId) x.lookId = o.lookId; if (o.kind) x.kind = o.kind; x.plan = undefined; x.making = { action: "make", state: "starting", step: "Starting" }; }); },
  editNewLook(id: string, v: { name: string; layout: string; finish: string }) { set((g) => { const x = find(g.social.infographics, id); x.newLook = { ...x.newLook, ...v, layout: v.layout || x.newLook?.layout || "", finish: v.finish || x.newLook?.finish || "" }; }); },
  pickVersion(id: string, n: number) { const was = gtmNow().social.infographics.find((i) => i.id === id); if (!was || n === (was.cur ?? (was.versions?.length ?? 0) - 1)) return; change((p) => p.infographicId === id, (g) => { const x = find(g.social.infographics, id); if (x.versions?.[n]) { x.cur = n; x.plan = x.versions[n]!.plan; x.lookId = x.versions[n]!.lookId; x.kind = x.versions[n]!.kind; } }); },
  // Saved styles. The first one is the main style: picked
  // already on every new infographic or carousel, used for blog pictures and Repurpose; any other is one click away.
  /** Save a style. The first one saved is the main style; later ones go after it unless `main`. */
  saveBrandLook(l: Omit<BrandLook, "id" | "t">, o: { main?: boolean; /** the infographic it was saved from: now in this style */ igId?: string } = {}) {
    const id = uid();
    set((g) => { const ls = (g.social.igLooks ??= []); const first = ls.length === 0; if (first || o.main) ls.unshift({ ...l, id, t: now() }); else ls.push({ ...l, id, t: now() });
      const x = o.igId ? g.social.infographics.find((i) => i.id === o.igId) : undefined; if (x) { x.lookId = brandLookId(id); x.newLook = undefined; const v = x.versions?.[x.cur ?? x.versions.length - 1]; if (v) v.lookId = x.lookId; }
      toast(g, first || o.main ? `Saved "${l.name}" as your main style. New infographics and carousels start in it.` : `Saved "${l.name}" as a style. Pick it when you make one.`); });
    return id;
  },
  /** Make a saved style the main one (it moves first). */
  makeMainLook(id: string) { set((g) => { const ls = g.social.igLooks ?? []; const l = ls.find((x) => x.id === id); if (!l) return; g.social.igLooks = [l, ...ls.filter((x) => x.id !== id)]; toast(g, `"${l.name}" is your main style now`); }); },
  removeBrandLook(id: string) { set((g) => { g.social.igLooks = (g.social.igLooks ?? []).filter((l) => l.id !== id); }); },

  // Format-first infographics: pick a format, their Claude writes the points, edit, then the post is written after.
  newInfographic(idea: string, format: FormatId, from?: string) {
    const id = uid();
    set((g) => {
      const f = fmt(format); g.social.infographics ??= [];
      g.social.infographics.unshift({ id, title: idea.trim() || f.sample.title, idea: idea.trim(), format, points: [], cols: f.cols ? [...f.cols] : undefined, theme: "light", state: "writing", from, log: [{ at: stamp(), text: `Started as ${f.name}${from ? ` from ${from}` : ""}` }], t: now() });
      g.jobs.push({ kind: "writeInfographic", due: now() + 1600, id });
    });
    return id;
  },
  setArt(id: string, v: Partial<NonNullable<Infographic["art"]>>) { set((g) => { const x = g.social.infographics.find((i) => i.id === id); if (x) x.art = { look: "clean", ...x.art, ...v }; }); },
  editInfographic(id: string, v: Partial<Pick<Infographic, "title" | "points" | "cols" | "theme" | "account" | "style" | "kind" | "colors">>) { set((g) => { Object.assign(find(g.social.infographics, id), v); if (v.kind) { const ig = find(g.social.infographics, id); const p = g.social.posts.find((q) => q.id === ig.postId); if (p) p.kind = v.kind === "carousel" ? "carousel" : "image"; } const x = find(g.social.infographics, id); if (x.state !== "ready" && v.points?.some((p) => p.text.trim())) x.state = "ready"; }); },
  /** Switch format and keep the words: points carry over; the new format's columns come in if it has them. */
  setInfographicFormat(id: string, format: FormatId) {
    set((g) => { const x = find(g.social.infographics, id); const f = fmt(format); x.format = format; x.cols = f.cols ? (x.cols?.length === f.cols.length ? x.cols : [...f.cols]) : undefined; if (format === "heatmap") x.points = x.points.map((p) => ({ ...p, vals: p.vals ?? (x.cols ?? []).map(() => 1) })); x.log.unshift({ at: stamp(), text: `Format: ${f.name}` }); });
  },
  /** Ask their Claude again for the points (replaces the current ones; the old ones are kept in history as a count only). */
  rewriteInfographic(id: string) { set((g) => { const x = find(g.social.infographics, id); x.state = "writing"; x.log.unshift({ at: stamp(), text: "Asked Claude for new points" }); g.jobs.push({ kind: "writeInfographic", due: now() + 1600, id }); }); },
  removeInfographic(id: string) { set((g) => { g.social.infographics = g.social.infographics.filter((x) => x.id !== id); }); },
  restoreInfographic(x: Infographic) { set((g) => { if (!g.social.infographics.some((i) => i.id === x.id)) g.social.infographics.unshift(x); }); },
  /** Made from the post itself: its list, steps or numbers become the picture, attached to the post. */
  infographicFromPost(postId: string) {
    const id = uid();
    set((g) => {
      const p = find(g.social.posts, postId); const d = fromPost(p.text, p.angle); if (!d) return;
      g.social.infographics ??= [];
      g.social.infographics.unshift({ id, title: d.title, idea: p.title, format: d.format, points: d.points, cols: d.cols, theme: "light", state: "ready", postId, account: p.account, from: "Your post", log: [{ at: stamp(), text: `Made from your post (${d.why})` }], t: now() });
      p.infographicId = id; p.kind = "image"; p.log.unshift({ at: stamp(), text: "Infographic made from the post" });
    });
    return id;
  },
  skipInfographic(postId: string, off = true) { set((g) => { find(g.social.posts, postId).igOff = off; }); },
  /** The post changed: draw the infographic again from its words (keeps the look and who it's posted as). */
  rebuildFromPost(id: string) {
    set((g) => {
      const x = find(g.social.infographics, id); const p = g.social.posts.find((q) => q.id === x.postId); const d = p && fromPost(p.text, p.angle); if (!d) return;
      Object.assign(x, { title: d.title, format: d.format, points: d.points, cols: d.cols }); x.log.unshift({ at: stamp(), text: "Rebuilt from the post" });
    });
  },
  detachInfographic(postId: string) { set((g) => { const p = find(g.social.posts, postId); p.infographicId = undefined; p.igOff = true; p.log.unshift({ at: stamp(), text: "Infographic taken off the post" }); }); },
  /** The picture is done: their Claude writes the post to go with it; it lands in Drafts for review. */
  infographicToPost(id: string, account: Post["account"]) {
    const pid = uid();
    set((g) => {
      const x = find(g.social.infographics, id); const slot = nextFreeSlot(g, account);
      const p: Post = { id: pid, title: x.title, angle: "story", from: "Infographic", pillar: x.v2 ? lookOf(x.lookId)?.name ?? "Infographic" : fmt(x.format).name, kind: x.kind === "carousel" ? "carousel" : "image", account, text: "", infographicId: x.id, state: "writing", slot, flags: [], log: [{ at: stamp(), text: "From your infographic" }] };
      g.social.posts.push(p); queueWrite(g, p); x.postId = pid; x.account = account; x.log.unshift({ at: stamp(), text: "Post being written" });
      toast(g, "Your Claude is writing the post for this infographic. It lands in Drafts.", `/social/write?id=${pid}`);
    });
    return pid;
  },
};
