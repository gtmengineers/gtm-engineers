"use client";
// Live: a LinkedIn post is written by the customer's own AI on the server, following the format's skill.
// Before this, live posts stayed "Waiting for Claude" with nothing picking them up.
import { writeFormat } from "../write";
import { gtmNow, set, stamp } from "./state";
import { issueFlags, keepDone, postFlags } from "./shared";
import { helpers } from "../store";
import { uid } from "../uid";
import type { Issue } from "./types";

const running = new Set<string>();
/** An AI write or edit for this post is under way in this tab. */
export const postWriting = (id: string) => running.has(id);
export async function liveWritePost(postId: string) {
  if (running.has(postId)) return; running.add(postId);
  try {
    const p = gtmNow().social.posts.find((x) => x.id === postId); if (!p) return;
    if (p.writeFailed) set((g) => { const x = g.social.posts.find((y) => y.id === postId); if (x) x.writeFailed = undefined; });
    const fromX = p.source?.kind === "x";
    const source = p.source ?? { kind: "idea" as const, title: p.title, text: [p.title, p.angle && `Angle: ${p.angle}`, p.pillar && `Topic: ${p.pillar}`, p.from && `From: ${p.from}`].filter(Boolean).join("\n") };
    const r = await writeFormat(fromX ? "x-to-linkedin" : "linkedin-post", source, { account: p.account === "page" ? "page" : "profile" });
    set((g) => {
      const x = g.social.posts.find((y) => y.id === postId); if (!x || x.state === "posted") return;
      // The person started writing it themselves while the AI worked: keep theirs.
      if (x.state !== "waiting_claude" && x.state !== "writing") { x.log.unshift({ at: stamp(), text: "Kept your own text; your AI's draft wasn't used" }); return; }
      x.text = String(r.out?.text ?? ""); if (r.out?.firstComment) x.firstComment = String(r.out.firstComment);
      x.state = "review"; x.flags = postFlags(x); x.facts = r.facts; x.unmet = r.failed.length ? r.failed : undefined;
      x.log.unshift({ at: stamp(), text: `Your AI wrote it${r.failed.length ? ` · ${r.failed.length} rule${r.failed.length > 1 ? "s" : ""} not met` : ""}` });
    });
  } catch (e) {
    set((g) => { const x = g.social.posts.find((y) => y.id === postId); if (!x) return; const why = (e as Error)?.message || "Couldn't write it"; x.log.unshift({ at: stamp(), text: why }); if (x.state === "waiting_claude" || x.state === "writing") x.writeFailed = why; });
  } finally { running.delete(postId); }
}

/** Live: one change to a written post ("Make it shorter", a check to fix) by the customer's own AI. The text stays on
 *  screen and editable while it works; the old text is kept for Undo. If the person edits it meanwhile, theirs wins. */
export async function liveEditPost(postId: string, what: string) {
  if (running.has(postId)) return;
  const p0 = gtmNow().social.posts.find((x) => x.id === postId); if (!p0 || !p0.text.trim()) return;
  running.add(postId); const before = p0.text;
  set((g) => { const x = g.social.posts.find((y) => y.id === postId); if (x) { x.editing = what; x.editingAt = Date.now(); x.log.unshift({ at: stamp(), text: `Asked your AI: ${what}` }); } });
  try {
    const r = await writeFormat("linkedin-post", { kind: "post", title: "This company's own draft post. Change it only as asked below and keep the rest: its facts, names, numbers, links and voice.", text: before },
      { account: p0.account === "page" ? "page" : "profile", extra: what, edit: true });
    set((g) => {
      const x = g.social.posts.find((y) => y.id === postId); if (!x) return; x.editing = undefined; x.editingAt = undefined;
      if (x.text !== before || x.state === "posted") { x.log.unshift({ at: stamp(), text: "Kept your own edit; your AI's version wasn't used" }); return; }
      const t = String(r.out?.text ?? "").trim(); if (!t) { x.log.unshift({ at: stamp(), text: "Your AI didn't return the post · try again" }); return; }
      x.prev = before; x.text = t; x.flags = keepDone(x.flags, postFlags(x)); x.unmet = r.failed.length ? r.failed : undefined;
      x.log.unshift({ at: stamp(), text: `Your AI: ${what}` });
    });
  } catch (e) {
    set((g) => { const x = g.social.posts.find((y) => y.id === postId); if (x) { x.editing = undefined; x.editingAt = undefined; x.log.unshift({ at: stamp(), text: (e as Error)?.message || "Couldn't make the change" }); } });
  } finally { running.delete(postId); }
}

// Live: a newsletter issue is written the same way, from the plan the person approved (skill newsletter-issue).
// Before this, live issues stayed "Waiting for Claude" after the plan was approved.
const issuesRunning = new Set<string>();
export const issueWriting = (id: string) => issuesRunning.has(id);
/** The text the customer's AI writes the issue from: the newsletter, the company's site and the approved plan. */
export function issueSource(i: Issue, g = gtmNow()): string {
  const list = i.nl ? g.newsletter.lists?.find((x) => x.id === i.nl) : undefined;
  const site = String(helpers.state().context?.site ?? "").replace(/^https?:\/\//, "").replace(/\/.*$/, "");
  const clean = (t: string) => t.replace(/^(Lead|Item)\s*:\s*/i, "").trim();
  return [
    `newsletter: ${list?.name ?? g.newsletter.tool?.audience ?? "the company newsletter"}`, site ? `site: ${site}` : undefined,
    `who reads it: ${list?.audience ?? i.to.segment}`, `sections: ${list?.sections ?? g.newsletter.sections}`, "",
    ...(i.plan.about ? ["## What the person asked for (follow it)", i.plan.about, ""] : []),
    "## Lead piece", clean(i.plan.lead), "",
    ...i.plan.items.flatMap((t, n) => [`## Item ${n + 1}`, clean(t), ""]),
    "## Call to action", i.plan.cta.trim() || "(None given: use a next step the items themselves name, or leave it out. Don't make up an offer.)",
  ].filter((x) => x !== undefined).join("\n");
}
/** Live: one fix to a written issue (a check to clear) by the customer's own AI: the current issue goes back with the ask,
 *  and its blocks come back changed. The subject the person picked stays. */
export async function liveFixIssue(issueId: string, ask: string) {
  if (issuesRunning.has(issueId)) return;
  const i0 = gtmNow().newsletter.issues.find((x) => x.id === issueId); if (!i0) return;
  issuesRunning.add(issueId); const before = JSON.stringify(i0.blocks);
  set((g) => { const x = g.newsletter.issues.find((y) => y.id === issueId); if (x) { x.fixing = ask; x.log.unshift({ at: stamp(), text: `Asked your AI: ${ask}` }); } });
  try {
    const draft = i0.blocks.map((b) => (b.kind === "heading" ? `### ${b.text}` : b.kind === "button" ? `[button: ${b.text}](${b.href ?? ""})` : b.kind === "divider" ? "---" : b.kind === "text" ? b.text : "")).filter(Boolean).join("\n\n");
    const r = await writeFormat("newsletter-issue", { kind: "text", title: `Issue #${i0.no}`, text: `${issueSource(i0)}\n\n## The current draft (change only what's asked; keep the rest word for word)\n\n${draft}` }, { extra: ask, edit: true });
    const kinds = new Set(["heading", "text", "button", "divider"]);
    const blocks: Issue["blocks"] = (Array.isArray(r.out?.blocks) ? r.out.blocks : []).filter((b: any) => kinds.has(String(b?.kind)))
      .map((b: any) => ({ id: uid(), kind: b.kind, text: String(b.text ?? ""), ...(b.kind === "button" ? { href: String(b.href ?? "") } : {}) }));
    set((g) => {
      const x = g.newsletter.issues.find((y) => y.id === issueId); if (!x) return; x.fixing = undefined;
      if (JSON.stringify(x.blocks) !== before || x.state !== "review") { x.log.unshift({ at: stamp(), text: "Kept your own edit; your AI's version wasn't used" }); return; }
      if (!blocks.length) { x.log.unshift({ at: stamp(), text: "Your AI didn't return the issue · try again" }); return; }
      x.blocks = blocks; x.flags = keepDone(x.flags, issueFlags(x)); x.log.unshift({ at: stamp(), text: `Your AI: ${ask}` });
    });
  } catch (e) {
    set((g) => { const x = g.newsletter.issues.find((y) => y.id === issueId); if (x) { x.fixing = undefined; x.log.unshift({ at: stamp(), text: (e as Error)?.message || "Couldn't make the change" }); } });
  } finally { issuesRunning.delete(issueId); }
}

export async function liveWriteIssue(issueId: string) {
  if (issuesRunning.has(issueId)) return; issuesRunning.add(issueId);
  try {
    const i0 = gtmNow().newsletter.issues.find((x) => x.id === issueId); if (!i0) return;
    set((g) => { const x = g.newsletter.issues.find((y) => y.id === issueId); if (x) { x.state = "writing"; x.log.unshift({ at: stamp(), text: "Your AI is writing the issue and 3 subject lines" }); } });
    const r = await writeFormat("newsletter-issue", { kind: "text", title: `Issue #${i0.no}`, text: issueSource(i0) });
    const subs = (Array.isArray(r.out?.subjects) ? r.out.subjects : []).map((x: any) => ({ subject: String(x?.subject ?? "").trim(), preview: String(x?.preview ?? "").trim() })).filter((x: { subject: string }) => x.subject).slice(0, 3);
    const kinds = new Set(["heading", "text", "button", "divider"]);
    const blocks: Issue["blocks"] = (Array.isArray(r.out?.blocks) ? r.out.blocks : []).filter((b: any) => kinds.has(String(b?.kind)))
      .map((b: any) => ({ id: uid(), kind: b.kind, text: String(b.text ?? ""), ...(b.kind === "button" ? { href: String(b.href ?? "") } : {}) }));
    if (!blocks.length) throw new Error("Your AI didn't return the issue · try again");
    set((g) => {
      const x = g.newsletter.issues.find((y) => y.id === issueId); if (!x || x.state === "scheduled" || x.state === "sent") return;
      // Planned again, or saved from elsewhere, while it was being written: that stays.
      if (x.state !== "writing") { x.log.unshift({ at: stamp(), text: "The issue changed while your AI was writing; its version wasn't used" }); return; }
      x.blocks = blocks; x.subjectOptions = subs; x.subject = subs[0]?.subject ?? x.subject; x.preview = subs[0]?.preview ?? x.preview;
      x.facts = r.facts; x.state = "review"; x.flags = issueFlags(x);
      x.log.unshift({ at: stamp(), text: `Your AI wrote the issue and ${subs.length} subject line${subs.length === 1 ? "" : "s"}${r.failed.length ? ` · ${r.failed.length} rule${r.failed.length > 1 ? "s" : ""} not met: ${r.failed.slice(0, 2).join("; ")}` : ""}` });
    });
  } catch (e) {
    set((g) => { const x = g.newsletter.issues.find((y) => y.id === issueId); if (x && x.state === "writing") { x.state = "waiting_claude"; x.log.unshift({ at: stamp(), text: (e as Error)?.message || "Couldn't write it" }); } });
  } finally { issuesRunning.delete(issueId); }
}
