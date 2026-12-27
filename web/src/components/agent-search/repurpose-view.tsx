"use client";
import { t, msg, tx } from "@/lib/i18n";

// Repurpose a page, in the kit (replaces the old content-page/repurpose inside the frame). Pick formats, check each
// draft, send it where it's published. Live, each format is written by the customer's own AI with its skill
// (lib/write); the demo keeps the stand-ins. Sending hands the piece to the agent that publishes it, inside the new
// frame (LinkedIn, Newsletter, Creatives); nothing goes out from here.
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Status } from "@/components/agent-ui/kit";
import { helpers, REPURPOSE_KINDS, REPURPOSE_LABEL } from "@/lib/store";
import { act } from "./workspace";
import { gtm, useGtm } from "@/lib/gtm";
import { isLive } from "@/lib/mode";
import { brandLookId } from "@/lib/ig-looks";
import { blocksToMarkdown } from "@/lib/markdown";
import { writeFormat, type FormatId } from "@/lib/write";
import type { Page, Repurpose, RepurposeKind } from "@/lib/types";
import { Quiet } from "./ui";

const WHERE: Record<RepurposeKind, string> = { "li-post": "LinkedIn", "li-carousel": "LinkedIn", video: msg("Creatives"), newsletter: msg("Newsletter"), ads: msg("Creatives"), "x-thread": "", "ig-carousel": "" };
const AGENT_HREF: Partial<Record<RepurposeKind, string>> = { "li-post": "/agent/linkedin", "li-carousel": "/agent/linkedin", video: "/agent/creatives", newsletter: "/agent/newsletter", ads: "/agent/creatives" };
const NEXT: Record<RepurposeKind, string> = {
  "li-post": msg("Goes to LinkedIn drafts for your review"), "li-carousel": msg("Slides are drawn in your brand's look; the LinkedIn agent posts it after your yes"),
  video: msg("A presenter video is made in Creatives, with captions"), newsletter: msg("Added as a section of your next issue"),
  ads: msg("An ad set is made in Creatives"), "x-thread": msg("Copy it to X"), "ig-carousel": msg("Copy it"),
};
const FORMAT: Partial<Record<RepurposeKind, FormatId>> = { "li-post": "linkedin-post", "li-carousel": "carousel", video: "short-video", newsletter: "newsletter-section", "x-thread": "x-thread" };
const lines = (t: string) => t.split("\n").map((x) => x.trim()).filter(Boolean);

/* eslint-disable @typescript-eslint/no-explicit-any */
function textOf(kind: RepurposeKind, d: any): string {
  if (!d) return "";
  if (kind === "li-post") return String(d.text ?? "");
  if (kind === "li-carousel") return (d.slides ?? []).map((s: any, i: number) => t("Slide {value1}: {value2}", { value1: i + 1, value2: (s.texts ?? []).join(" | ") })).join("\n");
  if (kind === "video") return (d.beats ?? []).map((b: any) => String(b.say ?? "")).join("\n");
  if (kind === "newsletter") return [d.title, d.body].filter(Boolean).join("\n\n");
  if (kind === "x-thread") return (d.posts ?? []).join("\n\n");
  return "";
}

export function RepurposePieces({ p }: { p: Page }) {
  const g = useGtm(); const [, tick] = useState(0);
  const list = p.repurpose ?? [];
  const pending = list.some((r) => r.readyAt > Date.now());
  useEffect(() => { if (!pending) return; const t = setInterval(() => tick((n) => n + 1), 700); return () => clearInterval(t); }, [pending]); // ui-timer: redraws the countdown while pieces finish (no data is read) // local-only
  const title = p.outline?.title ?? p.planTitle ?? p.keyword;
  const on = (k: RepurposeKind) => list.some((r) => r.kind === k);
  const kinds = [...REPURPOSE_KINDS, ...list.map((r) => r.kind).filter((k) => !REPURPOSE_KINDS.includes(k))];
  const site = helpers.state().context?.site;
  const url = `https://${site ?? "your-site.com"}${p.action === "improve" && p.url ? p.url : `/guides/${p.keyword.replace(/\s+/g, "-")}`}`;
  const started = useRef(new Set<string>());
  useEffect(() => {
    if (!isLive()) return;
    for (const r of list) {
      const f = FORMAT[r.kind]; const key = `${p.id}:${r.kind}`;
      if (!r.writing || !f || started.current.has(key)) continue;
      started.current.add(key);
      const md = blocksToMarkdown(helpers.current(p).blocks, { links: [] });
      void writeFormat(f, { kind: "page", title, text: md, url }, { extra: r.data?.useAngle ? t("Use this angle: {value1}", { value1: r.data.useAngle }) : undefined })
        .then((w) => act.setRepurpose(p.id, r.kind, { writing: false, data: w.out, text: textOf(r.kind, w.out), unmet: w.failed.length ? w.failed : undefined, facts: w.facts, error: undefined }))
        .catch((e) => act.setRepurpose(p.id, r.kind, { writing: false, error: (e as Error)?.message || t("Couldn't write it") }))
        .finally(() => started.current.delete(key));
    }
  }, [list, p, title, url]);

  const send = (r: Repurpose) => {
    if (r.kind === "li-post") {
      const id = gtm.fromPage(title, r.text, "text", title);
      act.markRepurpose(p.id, r.kind, "sent", id, "/agent/linkedin", msg("LinkedIn drafts"));
    } else if (r.kind === "li-carousel") {
      const slides = r.data?.slides ?? lines(r.text).map((x) => ({ texts: x.replace(/^Slide \d+:\s*/, "").split(" | ") }));
      const text = [t("Carousel for: {title}", { title }), `Angle: ${r.data?.angles?.[r.data?.picked ?? 0]?.angle ?? ""}`, ...slides.map((s: any, i: number) => t("Slide {value1}: {value2}", { value1: i + 1, value2: (s.texts ?? []).join(" — ") })), t("Post text: {value1}", { value1: r.data?.post ?? "" }), t("Full article: {url}", { url })].join("\n");
      const lookId = g.social.igLooks?.[0] ? brandLookId(g.social.igLooks[0].id) : "minimal";
      const plan = { title, slides: slides.map((s: any, i: number) => ({ role: i === 0 ? "cover" : i === slides.length - 1 ? "closing" : "point", texts: (s.texts ?? []).map(String).filter(Boolean), arrangement: i === 0 ? msg("Big headline, subline below") : i === slides.length - 1 ? msg("The takeaway large, the next step under it") : msg("Headline on top, body below") })) };
      const postId = (p.repurpose ?? []).find((x) => x.kind === "li-post")?.postId;
      const post = postId ? g.social.posts.find((x) => x.id === postId && x.state !== "posted" && !x.infographicId && (x.kind === "carousel" || x.kind === "image")) : undefined;
      gtm.newIg({ source: { kind: "text", text, ...(post ? { postId: post.id } : {}) }, lookId, kind: "carousel", plan: plan as any });
      act.markRepurpose(p.id, r.kind, "sent", undefined, "/agent/linkedin", "LinkedIn");
    } else if (r.kind === "newsletter") {
      const d = r.data;
      gtm.addNlIdea(d ? `${d.title}: ${String(d.body ?? "").slice(0, 2000)}${d.subjects?.length ? t("\n\nSubject lines: {value1}", { value1: d.subjects.join(" / ") }) : ""}` : `${lines(r.text)[0]}: ${lines(r.text)[1] ?? ""}`.slice(0, 280));
      act.markRepurpose(p.id, r.kind, "sent", undefined, "/agent/newsletter", msg("the next newsletter issue"));
    } else if (r.kind === "video" || r.kind === "ads") {
      act.markRepurpose(p.id, r.kind, "sent", undefined, "/agent/creatives", r.kind === "video" ? msg("Creatives › a presenter video") : msg("Creatives › a new ad set"));
    } else { void navigator.clipboard?.writeText(r.text).catch(() => {}); act.markRepurpose(p.id, r.kind, "copied"); }
  };
  const verb: Record<RepurposeKind, string> = { "li-post": msg("Send to LinkedIn drafts"), "li-carousel": msg("Make the slides"), video: msg("Send to Creatives"), newsletter: msg("Add to the next issue"), ads: msg("Send to Creatives"), "x-thread": msg("Copy"), "ig-carousel": msg("Copy") };
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-2">
        <span className="px-1 text-body-2-medium text-text-secondary">{t("Turn this page into")}</span>
        <div role="group" aria-label={t("Formats")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">{kinds.map((k) => (
          <label key={k} className="flex min-h-12 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
            <Checkbox isSelected={on(k)} onChange={() => (on(k) ? act.removeRepurpose(p.id, k) : act.addRepurpose(p.id, k))} aria-label={REPURPOSE_LABEL[k]} />
            <span className="min-w-0 flex-1 text-body-regular text-text-primary">{REPURPOSE_LABEL[k]}</span><span className="text-body-2-regular text-text-tertiary">{WHERE[k] || t("Copy")}</span>
          </label>
        ))}</div>
        <span className="px-1 text-body-2-regular text-text-tertiary">{t("Nothing goes out from here: each piece waits for your yes where it's published.")}</span>
      </div>
      {!list.length ? <p className="px-1 text-body-regular text-text-secondary">{t("Pick a format above.")}</p> : <div className="flex flex-col gap-3">{list.map((r) => <Piece key={r.kind} p={p} r={r} onSend={() => send(r)} verb={verb[r.kind]} />)}</div>}
    </div>
  );
}

function Piece({ p, r, onSend, verb }: { p: Page; r: Repurpose; onSend: () => void; verb: string }) {
  const [edit, setEdit] = useState(false);
  const writing = r.writing || r.readyAt > Date.now(); const sent = r.state === "sent";
  const remake = () => (isLive() && FORMAT[r.kind] ? act.setRepurpose(p.id, r.kind, { writing: true, error: undefined, unmet: undefined }) : act.remakeRepurpose(p.id, r.kind));
  return (
    <section className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
      <div className="flex items-center gap-2"><span className="flex-1 text-body-medium text-text-primary">{REPURPOSE_LABEL[r.kind]}</span>{writing ? <Status size="sm">{isLive() ? t("Your AI is writing") : t("Making")}</Status> : sent ? <Status size="sm" tone="good">{t("In {value1}", { value1: WHERE[r.kind] })}</Status> : r.state === "copied" ? <Status size="sm" tone="good">{t("Copied")}</Status> : null}</div>
      {writing ? <div className="h-24 motion-safe:animate-pulse rounded-xl bg-background-primary-default motion-reduce:animate-none" />
        : r.error ? <p role="alert" className="text-body-2-regular text-text-secondary">{tx(r.error)}</p>
        : edit ? <textarea aria-label={t("{value1} text", { value1: REPURPOSE_LABEL[r.kind] })} rows={10} value={r.text} onChange={(e) => act.editRepurpose(p.id, r.kind, e.target.value)} className="w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />
        : <div className="max-h-64 overflow-y-auto rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular whitespace-pre-line text-text-primary">{r.text}</div>}
      {!writing && r.unmet?.length ? <p className="text-body-2-regular text-text-tertiary">{t("Rules your AI didn't meet: {value1}", { value1: r.unmet.join("; ") })}</p> : null}
      {!writing && <p className="text-body-2-regular text-text-tertiary">{NEXT[r.kind]}</p>}
      {!writing && (
        <div className="flex flex-wrap items-center gap-2">
          {sent && AGENT_HREF[r.kind] ? <a href={AGENT_HREF[r.kind]} className="inline-flex h-9 items-center rounded-lg px-3 text-body-2-medium text-text-primary ring-1 ring-inset ring-border-button-default hover:bg-background-primary-hover">{t("Open {value1}", { value1: WHERE[r.kind] })}</a>
            : !r.error && <Button size="small" disabled={!r.text.trim()} onClick={onSend}>{r.state === "copied" ? t("Copy again") : verb}</Button>}
          {!sent && !r.error && <Quiet onClick={() => setEdit(!edit)}>{edit ? t("Done") : t("Edit")}</Quiet>}
          {!sent && <Quiet onClick={remake}>{r.error ? t("Try again") : t("Remake")}</Quiet>}
        </div>
      )}
    </section>
  );
}
