"use client";
// The infographic / carousel maker's job logic (from app/social/infographics): one copy for the old screen
// and the new-look LinkedIn panels. Starting a job, following it to a version, the styles, where it is on LinkedIn.
import { useEffect } from "react";
import { everyVisible } from "@/lib/poll";
import { gtm, slotLabel, whoOf, type Gtm, type Post } from "@/lib/gtm";
import type { Infographic } from "@/lib/infographic";
import { genKeysNow, loadGenKeys, type Pay } from "@/lib/ad-pay";
import { LOOKS, brandLookId, lookOf, type BrandLook, type IgMaking, type LookKind } from "@/lib/ig-looks";

export const fileUrl = (k: string) => `/api/infographics/file?k=${encodeURIComponent(k)}`;
export const shown = (x: Infographic) => x.versions?.[x.cur ?? (x.versions.length - 1)];
export type AnyLook = { key: string; name: string; suits: string; kind: LookKind; src: string; brand?: BrandLook };
export function looksFor(g: Gtm, kind?: LookKind): AnyLook[] {
  // Every style works as one picture or as a carousel: a saved style too (it was once kept to the kind it came from, so a
  // style saved from a carousel never showed up for a picture).
  const mine = (g.social.igLooks ?? []).map((l) => ({ key: brandLookId(l.id), name: l.name, suits: "", kind: kind ?? l.kind, src: fileUrl(l.exampleKey), brand: l }));
  const ours = LOOKS.map((l) => ({ key: l.id, name: l.name, suits: l.suits, kind: kind ?? "single", src: `/infographics/looks/${l.id}.webp` }));
  return [...mine, ...ours];
}
export const lookName = (g: Gtm, key?: string) => key?.startsWith("brand:") ? (g.social.igLooks ?? []).find((l) => brandLookId(l.id) === key)?.name ?? "Your look" : lookOf(key)?.name ?? "Look";

// ---- starting a job and following it ---------------------------------------------------------------------------
// Who pays: the pick on the make screen, else the Settings default (credits or the customer's own key). On credits the
// server holds an estimate and settles at real cost × the company's markup when the pictures are made.
let payPick: Pay | null = null;
export const setPayPick = (p: Pay | null) => { payPick = p; };
export const getPayPick = () => payPick;
const payNow = (): Pay => { const s = genKeysNow(); const own = Object.keys(s?.keys ?? {}); return payPick && (payPick === "credits" || own.includes(payPick)) ? payPick : s?.pay ?? "credits"; };
export type StartIn = { action: IgMaking["action"]; instruction?: string; lookPicture?: string; newLook?: { name: string; layout: string; finish: string } };
/** Jobs being started from this tab (the POST hasn't answered yet), so a making with no job id isn't taken as lost. */
const starting = new Set<string>();
export async function startJob(g: Gtm, x: Infographic, o: StartIn) {
  starting.add(x.id);
  const brand = g.creatives.brand; const v = shown(x);
  const bl = x.lookId?.startsWith("brand:") ? (g.social.igLooks ?? []).find((l) => brandLookId(l.id) === x.lookId) : undefined;
  const look = o.newLook ? { name: o.newLook.name, layout: o.newLook.layout, finish: o.newLook.finish } : bl ? { name: bl.name, layout: bl.layout, finish: bl.finish, exampleKey: bl.exampleKey } : { id: x.lookId };
  gtm.setMaking(x.id, { action: o.action, state: "writing", step: o.action === "edit" ? "Your AI is working out the change" : "Your AI is writing the words", error: undefined, instruction: o.instruction, slides: undefined });
  try {
    await loadGenKeys();
    const r = await fetch("/api/infographics/make", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      igId: x.id, action: o.action, kind: x.kind ?? "single", look, lookPicture: o.lookPicture, pay: payNow(),
      source: x.source && { kind: x.source.kind, text: x.source.kind === "post" ? g.social.posts.find((p) => p.id === x.source!.postId)?.text || x.source.text : x.source.text },
      plan: o.action === "edit" ? v?.plan : !v && x.plan ? x.plan : undefined, instruction: o.instruction, current: o.action === "edit" ? v?.keys : undefined,
      who: { name: whoOf(g, x.account ?? "profile").name, site: brand?.site?.replace(/^https?:\/\//, "").replace(/\/$/, "") },
      brand: { name: g.social.accounts.page.name || brand?.logoText || "the brand", colors: brand?.colors ?? [], fonts: brand?.fonts ?? { head: "", body: "" }, dos: brand?.dos ?? [], donts: brand?.donts ?? [] },
    }) });
    const j = await r.json(); if (!r.ok) throw new Error(j.error ?? "Couldn't start");
    gtm.setMaking(x.id, { job: j.job, state: j.state, step: j.step });
  } catch (e) { gtm.setMaking(x.id, { state: "failed", error: e instanceof Error ? e.message : "Couldn't start" }); }
  finally { starting.delete(x.id); }
}
/** While a job runs, ask the server where it is every few seconds; a finished one becomes the current version. */
export function useFollow(x: Infographic | undefined) {
  const job = x?.making?.job; const busy = x?.making && ["writing", "making"].includes(x.making.state);
  useEffect(() => {
    // "Making" with no job behind it (started before a restart, or the start never answered) is said plainly,
    // with Make it again, instead of spinning for days (a customer: three since 30 Nov – 1 Dec).
    if (x && busy && !job && !starting.has(x.id)) { gtm.setMaking(x.id, { state: "failed", error: "It stopped before it finished. Make it again." }); return; }
    if (!x || !job || !busy) return;
    let stop = false;
    const tick = async () => {
      const r = await fetch(`/api/infographics/make?job=${job}`).catch(() => null); if (stop) return;
      if (!r) return;   // offline for a moment: ask again next time
      if (r.status === 404) { gtm.setMaking(x.id, { state: "failed", error: "It stopped before it finished. Make it again." }); return; }
      const j = await r.json();
      if (j.state === "ready") {
        const m = x.making!; const note = m.action === "edit" ? `Edited: ${m.instruction ?? ""}` : m.action === "look" ? "Sample of a new look" : "Made";
        if (m.action === "look" && j.look) gtm.editNewLook(x.id, { name: j.look.name, layout: j.look.layout, finish: j.look.finish });
        gtm.addVersion(x.id, { keys: j.keys, pdfKey: j.pdfKey, at: new Date().toISOString(), note, lookId: x.lookId ?? "", kind: x.kind ?? "single", plan: j.plan, checks: j.slides });
      } else gtm.setMaking(x.id, { state: j.state, step: j.step, error: j.error, slides: j.slides, seconds: j.seconds });
    };
    const stopPoll = everyVisible(tick, 3000); void tick(); return () => { stop = true; stopPoll(); };
  }, [job, busy]); // eslint-disable-line react-hooks/exhaustive-deps
}


// "there's no way for the user to actually go ahead and post it on their LinkedIn ... Link is missing".
// A finished infographic or carousel says where it is on LinkedIn, and the one button takes it there: a post is written
// for it and opened (Post now is on that page), or its post is opened, or it's seen on LinkedIn once posted.
export function onLinkedIn(p?: Post): string {
  if (!p) return "Not on LinkedIn yet";
  if (p.state === "posted") return "Posted on LinkedIn";
  if (p.failed && p.state === "review") return "Couldn't post";
  if (p.state === "scheduled") return `Posts ${slotLabel(p.slot)}`;
  if (p.state === "ready") return "Ready for you to post";
  return p.state === "writing" || p.state === "waiting_claude" ? "Post being written" : "Post drafted, not posted";
}
