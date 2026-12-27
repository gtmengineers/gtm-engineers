// LinkedIn (the Social agent): setup, the week's plan, each post, posting, Viral topics, Engage, and the people who post.
import { isLive } from "../mode";
import type { Watched } from "../gtm-kit";
import { uid } from "../uid";
import { helpers } from "../store";
import { liveEditPost } from "./livewrite";
import { gtmNow, iso, now, set, stamp, today } from "./state";
import { autopilot, claudeOn, find, ideaPool, keepDone, postFlags, sameFlags, toast, toConnections } from "./shared";
import { keepPicture, nextFreeSlot, planWeek, publish, queueWrite, slotLabel, whoOf, profileOf } from "./schedule";
import { authorFor, goesOutAs, keepAuthor, type Author, type LiNow } from "./li-author";
import type { Creative, Gtm, Person, Post } from "./types";
import { blankIn } from "../article";

/** Approve one post: a company page post becomes "Ready to post" (he posts it himself); others are
 *  scheduled. Never with a blank left in it. Returns false when it couldn't be approved. */
function approveOne(g: Gtm, p: Post): boolean {
  if (blankIn(p.text)) return false;
  if (p.creativeId) { const c = g.creatives.items.find((x) => x.id === p.creativeId); if (c) c.state = "approved"; }
  // An approved infographic becomes one of the brand's style references for the next illustrated version.
  if (p.infographicId) { const ig = g.social.infographics.find((x) => x.id === p.infographicId); if (ig) ig.approved = true; }
  p.failed = undefined; keepPicture(g, p);
  // A page post, or a poll (LinkedIn doesn't let apps post polls): kept ready for him to post himself.
  if (p.account === "page" || p.kind === "poll") { p.state = "ready"; p.log.unshift({ at: stamp(), text: `Approved · ready for you to post ${p.account === "page" ? "on the company page" : "on LinkedIn"}` }); return true; }
  p.state = "scheduled"; keepAuthor(p); p.slot ??= nextFreeSlot(g, p.account);
  if (p.slot < new Date().toISOString()) p.slot = nextFreeSlot(g, p.account);
  p.log.unshift({ at: stamp(), text: `Approved · scheduled for ${slotLabel(p.slot)}` });
  return true;
}

/** A first voice from what the workspace already knows (the site read and the brand), for the person to edit. */
function voiceFromBrand(g: Gtm): Gtm["social"]["voice"] {
  const ctx = helpers.state().context; const offers = (ctx?.offerings ?? []).filter((o) => o.trim());
  return {
    about: ctx?.company ? `${ctx.company}${ctx.pitch ? `: ${ctx.pitch}` : offers.length ? `: ${offers.slice(0, 3).join(", ").toLowerCase()}` : ""}` : "",
    audience: ctx?.buyers ?? "", tone: g.creatives.brand?.tone ?? "", pillars: offers.slice(0, 5),
  };
}

/** Unschedule on the server, then here. Refused (it's posting right now, or the app can't be reached): it stays
 *  scheduled on screen too, with the reason. */
export async function liveUnschedule(postId: string) {
  // The server's copy already has the history line; this screen takes the state (its next save merges the line in).
  const back = (line: boolean) => set((g) => { const p = g.social.posts.find((x) => x.id === postId); if (p && (p.state === "scheduled" || p.state === "ready")) { const was = p.state; p.state = "review"; if (line) p.log.unshift({ at: stamp(), text: was === "ready" ? "Back to drafts" : "Taken off the schedule" }); } });
  try {
    const r = await fetch("/api/social/unschedule", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id: postId }) });
    const j = await r.json().catch(() => ({} as { error?: string; code?: string }));
    if (r.ok || j.code === "not-scheduled") { back(!r.ok); return; }
    set((g) => { toast(g, j.error || "Couldn't unschedule it · it's still scheduled. Try again."); });
  } catch {
    set((g) => { toast(g, "Couldn't reach the app · it's still scheduled. Try again."); });
  }
}

export const socialActions = {
  // Setup: connecting LinkedIn
  connectLinkedIn(which: "profile" | "page") {
    if (isLive()) { toConnections("linkedin"); return; }
    set((g) => {
      g.social.accounts[which].connected = true;
      if (g.social.setup === "connect" && which === "profile") { g.social.setup = "reading"; g.jobs.push({ kind: "socialRead", due: now() + 2600 }); }
    });
  },
  disconnectLinkedIn(which: "profile" | "page") { set((g) => { g.social.accounts[which].connected = false; }); },
  editVoice(v: Partial<Gtm["social"]["voice"]>) { set((g) => { Object.assign(g.social.voice, v); }); },
  setSlots(slots: Gtm["social"]["slots"]) { set((g) => { g.social.slots = slots; }); },
  confirmVoice() { set((g) => { g.social.setup = "done"; planWeek(g); toast(g, "Here's next week: one post per slot. Swap, drop or add, then approve the week.", "/social"); }); },

  // The week's plan
  swapIdea(postId: string) {
    set((g) => {
      const p = find(g.social.posts, postId); const used = new Set(g.social.posts.filter((x) => !["posted", "skipped"].includes(x.state)).map((x) => x.angle));
      const pool = ideaPool(); if (!pool.length) return;
      const next = pool.find((i) => !used.has(i.angle)) ?? pool[(pool.findIndex((i) => i.angle === p.angle) + 1) % pool.length]!;
      Object.assign(p, { angle: next.angle, title: next.title, from: next.from, kind: next.kind, pillar: next.pillar });
    });
  },
  dropIdea(postId: string) { set((g) => { find(g.social.posts, postId).state = "skipped"; }); },
  addIdea(title: string, kind: Post["kind"], account: Post["account"]) {
    set((g) => { const slot = nextFreeSlot(g, account); g.social.posts.push({ id: uid(), title, angle: "story", from: "You", pillar: "Your idea", kind, account, text: "", state: g.social.weekApproved && autopilot() ? "writing" : "planned", slot, flags: [], log: [{ at: stamp(), text: "Added by you" }], t: now() }); if (g.social.weekApproved && autopilot()) queueWrite(g, g.social.posts.at(-1)!); });
  },
  /** LinkedIn posts from an uploaded content plan: each one planned on its date (the plan's day, at the
   *  first posting time that day, else 9 AM) or the next free slot, with the plan's outline and notes for the writer. */
  fromPlan(items: { title: string; date?: string | null; notes?: string | null; source?: string | null }[]): number {
    let n = 0;
    set((g) => {
      for (const it of items) {
        const title = it.title.trim(); if (!title) continue;
        if (g.social.posts.some((p) => p.title === title && p.state !== "skipped")) continue;
        let slot = nextFreeSlot(g, "profile");
        if (it.date && /^\d{4}-\d{2}-\d{2}$/.test(it.date)) {
          const d = new Date(`${it.date}T00:00:00`); const own = g.social.slots.find((x) => x.day === d.getDay());
          const [h, m] = (own?.time ?? "09:00").split(":").map(Number); d.setHours(h!, m!, 0, 0); slot = d.toISOString();
        }
        const kind: Post["kind"] = /carousel|slides?\b/i.test(title) ? "carousel" : /\bpoll\b/i.test(title) ? "poll" : /infographic|image|picture/i.test(title) ? "image" : "text";
        g.social.posts.push({ id: uid(), title, angle: "plan", from: "Your plan", pillar: "Your plan", kind, account: "profile", text: "", state: "planned", slot, flags: [],
          ...(it.notes ? { source: { kind: "text" as const, title, text: it.notes } } : {}),
          log: [{ at: stamp(), text: `From your uploaded plan${it.source ? ` (${it.source})` : ""}` }] });
        n++;
      }
    });
    return n;
  },
  fromViral(viralId: string) {
    set((g) => {
      const v = find(g.social.viral, viralId); const slot = nextFreeSlot(g, "profile");
      const p: Post = { id: uid(), title: `Remix: ${v.text.split("\n")[0]!.slice(0, 60)}`, angle: v.tags.includes("Finance") ? "poll" : v.kind === "carousel" ? "checklist" : "renewals", from: `Viral: ${v.author}`, pillar: v.tags[0]!, kind: v.kind, account: "profile", text: "", state: "writing", slot, flags: [], log: [{ at: stamp(), text: `Remixed from ${v.author}'s post` }] };
      g.social.posts.push(p); queueWrite(g, p); toast(g, "Your Claude is writing the remix. It lands in Drafts for review.", "/social/drafts");
    });
  },
  setKind(postId: string, kind: Post["kind"]) { set((g) => { find(g.social.posts, postId).kind = kind; }); },
  /** Who this post goes out as. On a scheduled post the choice is the yes for that post. */
  setAccount(postId: string, account: Post["account"], author?: Author) {
    set((g) => {
      const p = find(g.social.posts, postId); p.account = account; p.postAs = author;
      if (p.state !== "scheduled") return;
      // The company page is always posted by hand.
      if (account === "page") { p.state = "ready"; p.log.unshift({ at: stamp(), text: "Moved to the company page · ready for you to post" }); return; }
      keepAuthor(p); p.log.unshift({ at: stamp(), text: `You chose who it goes out as: ${goesOutAs(g, p)}` });
    });
  },
  /** Post as is changing: the scheduled posts keep who they were approved for (the server saved the same). */
  keepAuthors(was: LiNow | null) {
    const open = (p: Post) => p.state === "scheduled" && !p.postAs && !!authorFor(p.account, was);
    if (gtmNow().social.posts.some(open)) set((g) => { g.social.posts.filter(open).forEach((p) => { p.postAs = authorFor(p.account, was); }); });
  },
  /** Manual control: write one planned post now, without approving the whole week. */
  writePost(postId: string) { set((g) => { const p = find(g.social.posts, postId); if (p.state !== "planned") return; p.state = "writing"; p.log.unshift({ at: stamp(), text: "You started it" }); queueWrite(g, p); }); },
  approveWeek() {
    set((g) => {
      g.social.weekApproved = true;
      g.social.posts.filter((p) => p.state === "planned").forEach((p) => { p.state = "writing"; p.log.unshift({ at: stamp(), text: "In this week's plan (you approved it)" }); queueWrite(g, p); });
      toast(g, claudeOn() ? "Approved. Your Claude is writing the posts; each one comes to you before it's scheduled." : "Approved. The posts wait for your Claude: connect it and they get written.", "/social/drafts");
    });
  },

  // Each post
  editPost(postId: string, text: string) {
    set((g) => {
      const p = find(g.social.posts, postId); p.text = text; p.flags = keepDone(p.flags, postFlags(p));
      // A post you started yourself takes its title from its first line, each save.
      if (p.log.at(-1)?.text === "Started by you") p.title = text.split("\n").find((l) => l.trim())?.trim().slice(0, 70) || "New post";
    });
  },
  /** You start typing while your AI writes it: it's yours now, and the AI's draft won't replace it. */
  takeOver(postId: string) { set((g) => { const p = find(g.social.posts, postId); if (p.state !== "writing" && p.state !== "waiting_claude") return; p.state = "review"; p.writeFailed = undefined; p.log.unshift({ at: stamp(), text: "You're writing it yourself" }); }); },
  /** Back to the text before the last AI edit. */
  undoAiEdit(postId: string) { set((g) => { const p = find(g.social.posts, postId); if (p.prev === undefined) return; p.text = p.prev; p.prev = undefined; p.flags = keepDone(p.flags, postFlags(p)); p.log.unshift({ at: stamp(), text: "Undid the AI edit" }); }); },
  setFirstComment(postId: string, text: string) { set((g) => { find(g.social.posts, postId).firstComment = text; }); },
  aiEdit(postId: string, what: string) {
    // Live: the current text and the ask go to the customer's own AI; the text stays on screen meanwhile.
    if (isLive()) { void liveEditPost(postId, what); return; }
    set((g) => { const p = find(g.social.posts, postId); p.state = "writing"; p.log.unshift({ at: stamp(), text: `Asked Claude: ${what}` }); g.jobs.push({ kind: "rewritePost", due: now() + 1800, id: postId, data: { what } }); });
  },
  /** A post a chat or the server wrote arrives without its checks: run them once it's open and the company's details are
   *  read. Only a draft waiting for review; what the person marked OK stays OK. */
  checkPost(postId: string) {
    const p0 = gtmNow().social.posts.find((x) => x.id === postId); if (!p0 || p0.state !== "review" || !p0.text.trim() || sameFlags(p0.flags, postFlags(p0))) return;
    set((g) => { const p = g.social.posts.find((x) => x.id === postId); if (p) p.flags = keepDone(p.flags, postFlags(p)); });
  },
  fixFlag(postId: string, flagId: string, how: "ok" | "claude") {
    set((g) => {
      const p = find(g.social.posts, postId); const f = p.flags.find((x) => x.id === flagId); if (!f) return;
      if (how === "claude" && isLive()) { const ask = `Fix this check: ${f.text}. ${f.fix}.`; queueMicrotask(() => void liveEditPost(postId, ask)); return; }
      if (how === "claude") { p.text = p.text.replace(/\b80% were\b/, "Most were").replace(/\b\d{2,3}%/g, "most").replace(/31 contracts/, "dozens of contracts"); }
      f.done = true; p.log.unshift({ at: stamp(), text: how === "claude" ? `Claude fixed: ${f.text}` : `You marked OK: ${f.text}` });
    });
  },
  approvePost(postId: string) {
    set((g) => {
      const p = find(g.social.posts, postId);
      if (!approveOne(g, p)) { toast(g, `Fill the blank first: ${blankIn(p.text)}`); return; }
      toast(g, p.state === "ready" ? `Approved. Copy it and post it ${p.account === "page" ? "on your company page" : "on LinkedIn"}.` : `Scheduled for ${slotLabel(p.slot)} ${p.postAs?.name ? `as ${p.postAs.name}` : `on ${profileOf(g, p.account)}`}.`, p.state === "ready" ? `/social/write?id=${p.id}` : "/social/schedule");
    });
  },
  /** Approve several reviewed drafts at once (only ones with text, no open red check and no blank); undo via unschedule. */
  approvePosts(ids: string[]) { set((g) => { ids.forEach((id) => approveOne(g, find(g.social.posts, id))); }); },
  unschedule(postId: string) {
    // Live: the server takes it off the schedule first, so the worker can't post it while this screen's save waits.
    if (isLive()) { void liveUnschedule(postId); return; }
    set((g) => { const p = find(g.social.posts, postId); const was = p.state; p.state = "review"; p.log.unshift({ at: stamp(), text: was === "ready" ? "Back to drafts" : "Taken off the schedule" }); });
  },
  /** A company page post he posted himself: Posted, with its link if he pasted one. */
  markPosted(postId: string, url?: string) {
    set((g) => {
      const p = find(g.social.posts, postId); if (p.state !== "ready") return;
      p.state = "posted"; p.postedAt = iso(today(g)); p.postedAs = whoOf(g, p.account).name;
      const u = url?.trim(); if (u && /^https:\/\/(www\.)?linkedin\.com\//.test(u)) p.postUrl = u;
      p.log.unshift({ at: stamp(), text: `You posted it ${p.account === "page" ? "on the company page" : "on LinkedIn"}` });
    });
  },
  moveSlot(postId: string, slot: string) { set((g) => { const p = find(g.social.posts, postId); p.slot = slot; p.log.unshift({ at: stamp(), text: `Moved to ${slotLabel(slot)}` }); }); },
  // Live: the worker posts it within a minute (pipeline/social/publish.ts); demo: straight away.
  postNow(postId: string) { set((g) => { const p = find(g.social.posts, postId); if (blankIn(p.text)) { toast(g, `Fill the blank first: ${blankIn(p.text)}`); return; } p.slot = new Date(today(g)).toISOString(); if (isLive()) { p.state = "scheduled"; p.failed = undefined; keepAuthor(p); keepPicture(g, p); p.log.unshift({ at: stamp(), text: "Posting now" }); } else publish(g, p); }); },
  /** "Couldn't post · Post again": back on the schedule for right now. */
  postAgain(postId: string) { socialActions.postNow(postId); },
  /** The server's copy of one post after the worker posted it (or couldn't): take its result. */
  takePostResult(sp: Pick<Post, "id" | "state" | "postedAt" | "postUrl" | "postUrn" | "postedAs" | "failed" | "log">) {
    const cur = gtmNow().social.posts.find((x) => x.id === sp.id);
    if (!cur || (cur.state === sp.state && cur.postUrl === sp.postUrl && cur.failed?.at === sp.failed?.at)) return;
    set((g) => { const p = find(g.social.posts, sp.id); p.state = sp.state; p.postedAt = sp.postedAt; p.postUrl = sp.postUrl; p.postUrn = sp.postUrn; p.postedAs = sp.postedAs; p.failed = sp.failed; p.log = sp.log; });
  },
  writeNew(kind: Post["kind"], account: Post["account"], text = "") {
    const id = uid(); const title = text.split("\n").find((l) => l.trim())?.slice(0, 70) || "New post";
    set((g) => { const p: Post = { id, title, angle: "story", from: "You", pillar: "Your idea", kind, account, text, state: "review", flags: [], log: [{ at: stamp(), text: "Started by you" }] }; p.flags = postFlags(p); g.social.posts.push(p); });
    return id;
  },
  /** Repurpose: a LinkedIn draft made from an approved Search page lands in LinkedIn's review (nothing is posted). */
  /** Delete a post (a customer, 4 Dec: "needs a delete button"). Its infographic stays, unlinked; a post already on
   *  LinkedIn stays there (this only removes it here). The screen asks first. */
  removePost(id: string) {
    let gone: Post | undefined;
    set((g) => { gone = g.social.posts.find((p) => p.id === id); if (!gone) return; g.social.posts = g.social.posts.filter((p) => p.id !== id);
      for (const x of g.social.infographics ?? []) if (x.postId === id) x.postId = undefined; });
    return gone;
  },
  fromPage(title: string, text: string, kind: "text" | "carousel", page: string) {
    const id = uid();
    set((g) => { const p: Post = { id, title, angle: "story", from: `From your page: ${page}`, pillar: page, kind, account: "profile", text, state: "review", flags: [], log: [{ at: stamp(), text: `Repurposed from “${page}”` }] }; p.flags = postFlags(p); g.social.posts.push(p); });
    return id;
  },
  /** Write a post from an idea, a page on the site or a viral post: the customer's Claude writes it; it lands in review. */
  startFrom(i: { title: string; from: string; angle: string; pillar: string }, kind: Post["kind"], account: Post["account"]) {
    const id = uid();
    set((g) => { const p: Post = { id, ...i, kind, account, text: "", state: "writing", flags: [], log: [{ at: stamp(), text: `Started from ${i.from}` }] }; g.social.posts.push(p); queueWrite(g, p); });
    return id;
  },
  /** A post trending on LinkedIn or X becomes this company's own LinkedIn post: the source's words go to the
   *  customer's AI with the X-to-LinkedIn skill (credit the author, own angle) or the LinkedIn post skill. */
  fromTrend(t: { network: "linkedin" | "x"; author: string; text: string; url?: string | null; topic: string; postedAt?: string | null }) {
    const id = uid(); const ageHours = t.postedAt ? Math.max(0, Math.round((Date.now() - Date.parse(t.postedAt)) / 36e5)) : undefined;
    set((g) => {
      const slot = nextFreeSlot(g, "profile");
      const p: Post = { id, title: `${t.network === "x" ? "From X" : "Remix"}: ${t.text.split("\n")[0]!.slice(0, 60)}`, angle: "own angle", from: `${t.network === "x" ? "X" : "LinkedIn"}: ${t.author}`, pillar: t.topic, kind: "text", account: "profile", text: "", state: "writing", slot, flags: [], log: [{ at: stamp(), text: `From ${t.author}'s post on ${t.network === "x" ? "X" : "LinkedIn"}` }],
        source: { kind: t.network === "x" ? "x" : "post", text: t.text, url: t.url ?? undefined, author: t.author, ageHours } };
      g.social.posts.push(p); queueWrite(g, p); toast(g, "Your AI is writing your version. It lands in Drafts for review.", "/social/drafts");
    });
    return id;
  },
  /** Posts already written by your AI (from a webinar; a podcast or what you shipped): each lands in Drafts for
   *  review, taking the next free slots so they spread out instead of going out at once. */
  addDrafts(list: { title: string; text: string; from: string; pillar: string; firstComment?: string }[]) {
    set((g) => {
      for (const d of list) {
        const p: Post = { id: uid(), title: d.title.slice(0, 80), angle: "own angle", from: d.from, pillar: d.pillar, kind: "text", account: "profile", text: d.text, firstComment: d.firstComment || undefined, state: "review", slot: nextFreeSlot(g, "profile"), flags: [], log: [{ at: stamp(), text: `Written by your AI from ${d.from}` }] };
        p.flags = postFlags(p); g.social.posts.push(p);
      }
      toast(g, `${list.length} post${list.length === 1 ? "" : "s"} in Drafts for review`, "/social/posts");
    });
  },
  /** One of your own posts that did well, written fresh to post again (evergreen posts every 3 to 6 months). */
  repost(old: Post) {
    const id = uid(); const at = old.postedAt ?? old.slot; const months = at ? Math.max(1, Math.round((Date.now() - Date.parse(at)) / (30 * 864e5))) : 3;
    set((g) => {
      const p: Post = { id, title: `Again: ${old.title}`.slice(0, 80), angle: old.angle, from: `Your post from ${months} month${months === 1 ? "" : "s"} ago`, pillar: old.pillar, kind: "text", account: old.account, text: "", state: "writing", slot: nextFreeSlot(g, old.account), flags: [], log: [{ at: stamp(), text: `Posting again: "${old.title}"` }],
        source: { kind: "post", title: `Your own post from ${months} months ago that did well. Write it fresh to post again: the same idea, a new hook, a new example; never repeat its sentences.`, text: old.text } };
      g.social.posts.push(p); queueWrite(g, p); toast(g, "Your AI is writing it fresh. It lands in Drafts for review.", "/social/posts");
    });
    return id;
  },
  /** A talking point from the trending feed → a LinkedIn post your AI writes. */
  fromPoint(t: { topic: string; idea: string; saying?: string; opening?: string; format?: string; beats?: string[]; where?: string; posts?: { network: string; author: string; text: string }[] }) {
    const id = uid();
    set((g) => {
      const slot = nextFreeSlot(g, "profile");
      const text = [`Post idea: ${t.idea}`, t.opening && `Open with exactly this (it's what shows before '…see more'):\n${t.opening}`, t.format && `Body format: ${t.format}${t.beats?.length ? `\n${t.beats.map((b) => `- ${b}`).join("\n")}` : ""}`, t.saying && `What people are saying: ${t.saying}`,
        t.posts?.length ? `Posts it comes from (credit the author if you use their point; never copy):\n${t.posts.map((p) => `- ${p.author} on ${p.network === "x" ? "X" : "LinkedIn"}: ${p.text}`).join("\n")}` : ""].filter(Boolean).join("\n\n");
      const p: Post = { id, title: (t.opening?.split("\n")[0] || t.idea).slice(0, 80), angle: t.format ?? "own angle", from: `Talking point · ${t.where === "x-only" ? "X only so far" : "trending"}`, pillar: t.topic, kind: "text", account: "profile", text: "", state: "writing", slot, flags: [], log: [{ at: stamp(), text: `From a talking point on ${t.topic}` }],
        source: { kind: "idea", title: t.idea, text } };
      g.social.posts.push(p); queueWrite(g, p); toast(g, "Your AI is writing it. It lands in Drafts for review.", "/social/drafts");
    });
    return id;
  },
  attachCreative(postId: string, c: Creative) { set((g) => { g.creatives.items.unshift(c); find(g.social.posts, postId).creativeId = c.id; }); },
  commented() { set((g) => { g.social.commentsDone++; }); },

  // Viral posts: topics
  setTopics(topics: string[]) { set((g) => { g.social.topics = topics; }); },
  // Engage › Replies: saved, so a reply never comes back after a reload
  reply(commentId: string, state: "replied" | "skipped", text?: string) { set((g) => { g.social.replies[commentId] = { state, text }; }); },
  undoReply(commentId: string) { set((g) => { const r = g.social.replies[commentId]; if (r) delete r.state; }); },
  editReply(commentId: string, text: string) { set((g) => { g.social.replies[commentId] = { ...g.social.replies[commentId], text }; }); },
  // Engage › Profiles to watch
  watchProfile(w: Watched) { set((g) => { if (!g.social.watch.profiles.some((x) => x.url === w.url) && g.social.watch.profiles.length < 20) g.social.watch.profiles.push(w); g.social.watch.checkedAt ??= stamp(); }); },
  unwatch(id: string) { set((g) => { g.social.watch.profiles = g.social.watch.profiles.filter((x) => x.id !== id); }); },
  watchEvery(every: "daily" | "2days") { set((g) => { g.social.watch.every = every; }); },
  markWatched(postId: string, how: "commented" | "skipped") { set((g) => { g.social.watch.seen[postId] = how; }); },
  undoWatched(postId: string) { set((g) => { delete g.social.watch.seen[postId]; }); },
  editDraft(postId: string, text: string) { set((g) => { g.social.watch.drafts[postId] = text; }); },
  save(viralId: string) { set((g) => { g.social.saved = g.social.saved.includes(viralId) ? g.social.saved.filter((x) => x !== viralId) : [...g.social.saved, viralId]; }); },

  // LinkedIn › People: teammates who post too
  addPerson(name: string, role: string) {
    const id = uid();
    set((g) => { g.social.people.push({ id, name, role: role || "Teammate", connected: false, days: [], time: "09:00", voice: "" }); toast(g, `Added ${name.split(" ")[0]}. Copy their connect link and send it; nothing posts until they connect.`); });
    return id;
  },
  connectPerson(id: string) { if (isLive()) { toConnections("linkedin"); return; } set((g) => { const p = find(g.social.people, id); p.connected = true; p.invited = false; p.since ??= iso(today(g)); if (!p.days.length) p.days = [1 + (g.social.people.indexOf(p) % 5)]; }); },
  invitePerson(id: string) { set((g) => { find(g.social.people, id).invited = true; }); },
  /** Live: who has their own LinkedIn connected, from the server (and the company page they admin). Writes only what
   *  changed. Once the founder's profile is connected, setup moves on to the voice, filled in from the brand. */
  syncLinkedInPeople(list: { person: string; name: string; on: boolean }[], page?: { name: string; on: boolean }) {
    const g0 = gtmNow(); const founderOn = list.some((x) => x.person === "profile" && x.on);
    const diff = list.some((x) => x.person === "profile" ? g0.social.accounts.profile.connected !== x.on || (x.on && !!x.name && g0.social.accounts.profile.name !== x.name)
      : (() => { const p = g0.social.people.find((y) => y.id === x.person); return !!p && p.connected !== x.on; })())
      || (!!page && (g0.social.accounts.page.connected !== page.on || (page.on && !!page.name && g0.social.accounts.page.name !== page.name)))
      || (founderOn && g0.social.setup === "connect");
    if (!diff) return;
    set((g) => {
      for (const x of list) {
        if (x.person === "profile") { g.social.accounts.profile.connected = x.on; if (x.on && x.name) g.social.accounts.profile.name = x.name; continue; }
        const p = g.social.people.find((y) => y.id === x.person); if (!p || p.connected === x.on) continue;
        p.connected = x.on; if (x.on) { p.invited = false; p.since ??= iso(today(g)); if (!p.days.length) p.days = [1 + (g.social.people.indexOf(p) % 5)]; }
      }
      if (page) { g.social.accounts.page.connected = page.on; if (page.on && page.name) g.social.accounts.page.name = page.name; }
      if (g.social.setup === "connect" && g.social.accounts.profile.connected) {
        g.social.setup = "voice";
        const v = g.social.voice; const b = voiceFromBrand(g);
        g.social.voice = { about: v.about || b.about, audience: v.audience || b.audience, tone: v.tone || b.tone, pillars: v.pillars.length ? v.pillars : b.pillars };
      }
    });
  },
  removePerson(id: string) { if (id === "profile") return; set((g) => { g.social.people = g.social.people.filter((p) => p.id !== id); }); },
  editPerson(id: string, v: Partial<Pick<Person, "role" | "days" | "time" | "voice">>) {
    set((g) => {
      // Live starts with nobody in the list: the founder's entry is made on their first edit.
      if (id === "profile" && !g.social.people.some((p) => p.id === "profile")) g.social.people.unshift({ id: "profile", name: g.social.accounts.profile.name, role: "", connected: g.social.accounts.profile.connected, days: [], time: "08:30", voice: "" });
      Object.assign(find(g.social.people, id), v);
    });
  },
};
