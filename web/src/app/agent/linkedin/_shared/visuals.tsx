"use client";
import { msg, t, tx } from "@/lib/i18n";
// The pictures the media agents show (demo): LinkedIn's own post preview, carousel slides like top creators' decks
// (a layout per slide; no person's name or bait on any picture; the last slide never says Swipe),
// ads in every size, and a small product shot. All drawn in code in Fernway's brand (navy, coral, cream, Inter), so every
// word is real text. Sizes scale with the box (container units), so one design fits a thumbnail and a full view.
import { RiChat1Line, RiEarthLine, RiMore2Fill, RiRepeatLine, RiSendPlaneLine, RiThumbUpLine } from "@remixicon/react";
import type { CSSProperties, ReactNode } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { BRAND, PEOPLE } from "./rows";
import { useView } from "@/components/agent-ui/kit";

/** The demo carousel and ads every media agent shows (view "frame.samples", loaded on every page). */
export function useSamples(): { deck: SlideSpec[]; ads: AdSpec[] } {
  const s = useView("frame.samples").data?.summary;
  return { deck: (s?.deck ?? []) as SlideSpec[], ads: (s?.ads ?? []) as AdSpec[] };
}

const INTER = "var(--font-inter), Inter, ui-sans-serif, system-ui, sans-serif";

// ---------------------------------------------------------------------------------------------------- styles
export type LookId = "navy" | "paper" | "coral";
export const LOOKS: Record<LookId, { name: string; bg: string; ink: string; dim: string; accent: string; card: string; line: string; onAccent: string }> = {
  navy: { name: "Fernway navy", bg: BRAND.navy, ink: "#ffffff", dim: "#b8c0e0", accent: BRAND.coral, card: "#28367a", line: "#34428a", onAccent: "#ffffff" },
  paper: { name: "Clean paper", bg: BRAND.cream, ink: BRAND.ink, dim: "#5d6275", accent: BRAND.coral, card: "#ffffff", line: "#e6dfd2", onAccent: "#ffffff" },
  coral: { name: "Coral pop", bg: BRAND.coral, ink: "#1a1330", dim: "#4a2a2a", accent: BRAND.navy, card: "#ffe4de", line: "#ff8f7f", onAccent: "#ffffff" },
};

// ---------------------------------------------------------------------------------------------------- slides
export type SlideSpec =
  | { kind: "cover"; title: string; sub?: string; kicker?: string }
  | { kind: "number"; big: string; text: string; source?: string }
  | { kind: "check"; title: string; items: string[] }
  | { kind: "table"; title: string; head: [string, string]; rows: [string, string][] }
  | { kind: "steps"; title: string; steps: string[] }
  | { kind: "icons"; title: string; items: { icon: string; label: string }[] }
  | { kind: "quote"; quote: string; by: string }
  | { kind: "point"; n: number; title: string; text: string }
  | { kind: "close"; title: string; sub?: string };

/** One carousel slide (4:5). `n`/`of` draw the small counter; the last slide has no swipe arrow. */
export function Slide({ s, n, of, look = "navy", className, style }: { s: SlideSpec; n: number; of: number; look?: LookId; className?: string; style?: CSSProperties }) {
  const L = LOOKS[look];
  const cq = (v: number) => `${v}cqw`;
  const head = (t: string, size = 8.4) => <p style={{ fontSize: cq(size), lineHeight: 1.08, fontWeight: 760, letterSpacing: "-0.02em", color: L.ink }}>{t}</p>;
  return (
    <div className={cx("relative aspect-[4/5] w-full overflow-hidden", className)} style={{ containerType: "inline-size", background: L.bg, fontFamily: INTER, borderRadius: 6, boxShadow: "0 0 0 1px rgba(16,16,22,.08)", ...style }}>
      <div className="absolute inset-0 flex flex-col" style={{ padding: cq(7.5), gap: cq(4) }}>
        <div className="flex items-center justify-between" style={{ fontSize: cq(3), color: L.dim, fontWeight: 600 }}>
          <span className="flex items-center" style={{ gap: cq(1.6) }}><span style={{ width: cq(3.2), height: cq(3.2), borderRadius: 999, background: L.accent, display: "inline-block" }} />fernway.io</span>
          <span className="tabular-nums">{n}/{of}</span>
        </div>
        {s.kind === "cover" && (
          <div className="flex flex-1 flex-col justify-center" style={{ gap: cq(4) }}>
            {s.kicker && <span style={{ alignSelf: "flex-start", background: L.accent, color: L.onAccent, fontSize: cq(3.2), fontWeight: 700, padding: `${cq(1)} ${cq(2.6)}`, borderRadius: cq(1.4) }}>{s.kicker}</span>}
            {head(s.title, 10.6)}
            {s.sub && <p style={{ fontSize: cq(4.2), lineHeight: 1.35, color: L.dim, fontWeight: 500 }}>{s.sub}</p>}
          </div>
        )}
        {s.kind === "number" && (
          <div className="flex flex-1 flex-col justify-center" style={{ gap: cq(3) }}>
            <p style={{ fontSize: cq(30), lineHeight: 0.95, fontWeight: 800, letterSpacing: "-0.05em", color: L.accent }}>{s.big}</p>
            <p style={{ fontSize: cq(6.2), lineHeight: 1.2, fontWeight: 650, color: L.ink }}>{s.text}</p>
            {s.source && <p style={{ fontSize: cq(3), color: L.dim }}>{s.source}</p>}
          </div>
        )}
        {s.kind === "check" && (
          <div className="flex flex-1 flex-col" style={{ gap: cq(4.5), paddingTop: cq(3) }}>
            {head(s.title, 7.4)}
            <ul className="flex flex-col" style={{ gap: cq(3) }}>
              {s.items.map((it) => (
                <li key={it} className="flex items-start" style={{ gap: cq(3), background: L.card, borderRadius: cq(2.4), padding: `${cq(3)} ${cq(3.4)}` }}>
                  <span className="flex shrink-0 items-center justify-center" style={{ width: cq(5.6), height: cq(5.6), borderRadius: cq(1.4), background: L.accent, color: L.onAccent, fontSize: cq(3.6), fontWeight: 800 }}>✓</span>
                  <span style={{ fontSize: cq(4.4), lineHeight: 1.25, fontWeight: 600, color: look === "navy" ? "#fff" : L.ink }}>{it}</span>
                </li>
              ))}
            </ul>
          </div>
        )}
        {s.kind === "table" && (
          <div className="flex flex-1 flex-col" style={{ gap: cq(4.5), paddingTop: cq(3) }}>
            {head(s.title, 7.4)}
            <div style={{ borderRadius: cq(2.4), overflow: "hidden", background: L.card }}>
              <div className="grid grid-cols-2" style={{ background: L.accent, color: L.onAccent, fontSize: cq(3.4), fontWeight: 700, padding: `${cq(2.4)} ${cq(3.4)}` }}><span>{s.head[0]}</span><span>{s.head[1]}</span></div>
              {s.rows.map(([a, b], i) => (
                <div key={a} className="grid grid-cols-2" style={{ gap: cq(2), padding: `${cq(2.6)} ${cq(3.4)}`, borderTop: i ? `1px solid ${L.line}` : undefined, fontSize: cq(3.8), lineHeight: 1.3, color: look === "navy" ? "#fff" : L.ink }}><span style={{ fontWeight: 700 }}>{a}</span><span style={{ opacity: 0.85 }}>{b}</span></div>
              ))}
            </div>
          </div>
        )}
        {s.kind === "steps" && (
          <div className="flex flex-1 flex-col" style={{ gap: cq(4.5), paddingTop: cq(3) }}>
            {head(s.title, 7.4)}
            <ol className="relative flex flex-col" style={{ gap: cq(3.6) }}>
              {s.steps.map((it, i) => (
                <li key={it} className="flex items-center" style={{ gap: cq(3.4) }}>
                  <span className="flex shrink-0 items-center justify-center tabular-nums" style={{ width: cq(9), height: cq(9), borderRadius: 999, border: `${cq(0.6)} solid ${L.accent}`, color: L.accent, fontSize: cq(4.4), fontWeight: 800 }}>{i + 1}</span>
                  <span style={{ fontSize: cq(4.8), lineHeight: 1.25, fontWeight: 620, color: L.ink }}>{it}</span>
                </li>
              ))}
            </ol>
          </div>
        )}
        {s.kind === "icons" && (
          <div className="flex flex-1 flex-col" style={{ gap: cq(4.5), paddingTop: cq(3) }}>
            {head(s.title, 7.4)}
            <div className="grid grid-cols-2" style={{ gap: cq(3) }}>
              {s.items.map((it) => (
                <div key={it.label} className="flex flex-col" style={{ gap: cq(2.4), background: L.card, borderRadius: cq(2.4), padding: cq(3.6) }}>
                  <span style={{ fontSize: cq(9), lineHeight: 1 }} aria-hidden>{it.icon}</span>
                  <span style={{ fontSize: cq(4.2), lineHeight: 1.25, fontWeight: 650, color: look === "navy" ? "#fff" : L.ink }}>{it.label}</span>
                </div>
              ))}
            </div>
          </div>
        )}
        {s.kind === "quote" && (
          <div className="flex flex-1 flex-col justify-center" style={{ gap: cq(4) }}>
            <span style={{ fontSize: cq(22), lineHeight: 0.6, color: L.accent, fontWeight: 800 }} aria-hidden>“</span>
            <p style={{ fontSize: cq(7), lineHeight: 1.18, fontWeight: 680, color: L.ink, letterSpacing: "-0.01em" }}>{s.quote}</p>
            <p style={{ fontSize: cq(3.8), color: L.dim, fontWeight: 600 }}>{s.by}</p>
          </div>
        )}
        {s.kind === "point" && (
          <div className="flex flex-1 flex-col justify-center" style={{ gap: cq(4) }}>
            <span className="tabular-nums" style={{ fontSize: cq(16), lineHeight: 1, fontWeight: 800, color: L.accent }}>{String(s.n).padStart(2, "0")}</span>
            {head(s.title, 8.6)}
            <p style={{ fontSize: cq(4.6), lineHeight: 1.4, color: L.dim, fontWeight: 500 }}>{s.text}</p>
          </div>
        )}
        {s.kind === "close" && (
          <div className="flex flex-1 flex-col items-start justify-center" style={{ gap: cq(4) }}>
            {head(s.title, 9.4)}
            {s.sub && <p style={{ fontSize: cq(4.4), lineHeight: 1.4, color: L.dim, fontWeight: 500 }}>{s.sub}</p>}
            <span style={{ marginTop: cq(2), background: L.accent, color: L.onAccent, fontSize: cq(3.8), fontWeight: 700, padding: `${cq(2)} ${cq(4)}`, borderRadius: 999 }}>fernway.io/renewals</span>
          </div>
        )}
        {n < of && s.kind !== "close" && <span className="absolute" style={{ right: cq(7.5), bottom: cq(6), width: cq(9), height: cq(9), borderRadius: 999, background: L.accent, color: L.onAccent, fontSize: cq(5), display: "flex", alignItems: "center", justifyContent: "center", fontWeight: 700 }} aria-hidden>→</span>}
      </div>
    </div>
  );
}


/** A strip of slide thumbnails. */
export function SlideStrip({ deck: given, look = "navy", size = 120, max }: { deck?: SlideSpec[]; look?: LookId; size?: number; max?: number }) {
  const sample = useSamples().deck;
  const deck = given ?? sample;
  const shown = max ? deck.slice(0, max) : deck;
  return (
    <div className="flex gap-2 overflow-x-auto pb-1 [scrollbar-width:thin]">
      {shown.map((s, i) => <div key={i} className="shrink-0" style={{ width: size }}><Slide s={s} n={i + 1} of={deck.length} look={look} /></div>)}
      {max && deck.length > max && <div className="flex shrink-0 items-center justify-center rounded-md bg-background-tertiary-default text-body-2-medium text-text-secondary" style={{ width: size, aspectRatio: "4/5" }}>+{deck.length - max}</div>}
    </div>
  );
}

// ---------------------------------------------------------------------------------------------------- product shot
/** A small Fernway app window: the renewals list with one clause flagged. */
export function ProductShot({ tone = "light", className }: { tone?: "light" | "dark"; className?: string }) {
  const dark = tone === "dark";
  const bg = dark ? "#18214a" : "#ffffff", ink = dark ? "#fff" : BRAND.ink, dim = dark ? "#9aa5d6" : "#6b7086", line = dark ? "#2a3570" : "#eceaf2";
  const rows: [string, string, string][] = [["Northwind MSA", "Renews in 14 days", "coral"], ["Acme Cloud order", "Renews in 41 days", "amber"], ["Brightline NDA", "Signed", "mint"], ["Harbor DPA", "Renews in 88 days", "grey"]];
  const chip = (c: string) => (c === "coral" ? { background: "#ffe1dc", color: "#c43d2b" } : c === "amber" ? { background: "#fff1d6", color: "#9a5b00" } : c === "mint" ? { background: "#dcf3e7", color: "#1d7a4c" } : { background: dark ? "#25306a" : "#f1f0f5", color: dim });
  return (
    <div className={cx("overflow-hidden", className)} style={{ containerType: "inline-size", background: bg, borderRadius: "2.4cqw", boxShadow: "0 2cqw 6cqw rgba(10,14,40,.28)", fontFamily: INTER }}>
      <div className="flex items-center" style={{ gap: "1.4cqw", padding: "2.4cqw 3cqw", borderBottom: `1px solid ${line}` }}>
        {["#ff6b57", "#ffc24a", "#3ccf8e"].map((c) => <span key={c} style={{ width: "1.8cqw", height: "1.8cqw", borderRadius: 99, background: c }} />)}
        <span style={{ marginLeft: "2cqw", fontSize: "3cqw", fontWeight: 700, color: ink }}>Renewals</span>
        <span style={{ marginLeft: "auto", fontSize: "2.6cqw", color: dim }}>Next 90 days</span>
      </div>
      <div style={{ padding: "1.6cqw 3cqw 3cqw" }}>
        {rows.map(([n, s, c]) => (
          <div key={n} className="flex items-center" style={{ gap: "2cqw", padding: "2.2cqw 0", borderBottom: `1px solid ${line}` }}>
            <span style={{ width: "5cqw", height: "5cqw", borderRadius: "1.2cqw", background: dark ? "#25306a" : "#f1f0f5", display: "flex", alignItems: "center", justifyContent: "center", fontSize: "2.6cqw", color: dim, fontWeight: 700 }}>{n[0]}</span>
            <span style={{ fontSize: "3.1cqw", fontWeight: 650, color: ink }}>{n}</span>
            <span style={{ marginLeft: "auto", fontSize: "2.5cqw", fontWeight: 650, padding: "0.8cqw 1.8cqw", borderRadius: 99, ...chip(c) }}>{s}</span>
          </div>
        ))}
        <div style={{ marginTop: "2.6cqw", background: dark ? "#25306a" : "#fff7f5", border: `1px solid ${dark ? "#3a478d" : "#ffd3cc"}`, borderRadius: "1.8cqw", padding: "2.4cqw" }}>
          <p style={{ fontSize: "2.5cqw", fontWeight: 700, color: BRAND.coral }}>Auto-renewal · clause 14.2</p>
          <p style={{ fontSize: "2.8cqw", color: ink, marginTop: "0.8cqw", lineHeight: 1.35 }}>Renews for 12 months unless notice is given <b>60 days</b> before the end date.</p>
        </div>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------------- ads
export type AdRatio = "1:1" | "4:5" | "1.91:1" | "9:16";
export type AdSpec = { layout: "product" | "stat" | "quote" | "check" | "bold"; headline: string; sub?: string; cta?: string; look?: LookId; big?: string };
const RATIO: Record<AdRatio, string> = { "1:1": "1/1", "4:5": "4/5", "1.91:1": "1.91/1", "9:16": "9/16" };

/** One ad picture in a size. Words are real text; the layout adapts to wide and tall boxes. */
export function Ad({ ad, ratio = "4:5", className }: { ad: AdSpec; ratio?: AdRatio; className?: string }) {
  const L = LOOKS[ad.look ?? "navy"];
  const wide = ratio === "1.91:1", tall = ratio === "9:16";
  const cq = (v: number) => `${wide ? v * 0.62 : v}cqw`;
  return (
    <div className={cx("relative w-full overflow-hidden", className)} style={{ aspectRatio: RATIO[ratio], containerType: "inline-size", background: L.bg, fontFamily: INTER, borderRadius: 6, boxShadow: "0 0 0 1px rgba(16,16,22,.08)" }}>
      <div className={cx("absolute inset-0 flex", wide ? "flex-row items-center" : "flex-col")} style={{ padding: cq(7), gap: cq(5) }}>
        <div className={cx("flex flex-col", wide ? "w-[52%]" : "", tall ? "pt-[12cqw]" : "")} style={{ gap: cq(3.4) }}>
          <span className="flex items-center" style={{ gap: cq(1.6), fontSize: cq(3.4), fontWeight: 700, color: L.ink }}><span style={{ width: cq(4), height: cq(4), borderRadius: cq(1), background: L.accent, display: "inline-block" }} />Fernway</span>
          {ad.layout === "stat" && ad.big && <p style={{ fontSize: cq(24), lineHeight: 0.95, fontWeight: 800, letterSpacing: "-0.05em", color: L.accent }}>{ad.big}</p>}
          {ad.layout === "quote" && <span style={{ fontSize: cq(16), lineHeight: 0.5, color: L.accent, fontWeight: 800 }} aria-hidden>“</span>}
          <p style={{ fontSize: cq(ad.layout === "bold" ? 11 : 8.2), lineHeight: 1.06, fontWeight: 780, letterSpacing: "-0.025em", color: L.ink }}>{ad.headline}</p>
          {ad.sub && <p style={{ fontSize: cq(4), lineHeight: 1.35, color: L.dim, fontWeight: 500 }}>{ad.sub}</p>}
          {ad.layout === "check" && (
            <ul className="flex flex-col" style={{ gap: cq(1.8), marginTop: cq(1) }}>
              {["Every renewal date in one list", "Clause flags before the notice window", "Owners reminded by email"].map((t) => <li key={t} className="flex items-center" style={{ gap: cq(2), fontSize: cq(3.8), fontWeight: 600, color: L.ink }}><span style={{ color: L.accent, fontWeight: 800 }}>✓</span>{t}</li>)}
            </ul>
          )}
          {ad.cta && <span style={{ alignSelf: "flex-start", marginTop: cq(1.6), background: L.accent, color: L.onAccent, fontSize: cq(3.6), fontWeight: 700, padding: `${cq(1.8)} ${cq(3.6)}`, borderRadius: 999 }}>{ad.cta}</span>}
        </div>
        {(ad.layout === "product" || ad.layout === "check" || wide || tall) && ad.layout !== "bold" && (
          <div className={cx("relative", wide ? "flex-1" : "mt-auto")} style={{ marginInline: wide ? 0 : cq(2) }}>
            <ProductShot tone={ad.look === "navy" ? "light" : "light"} />
          </div>
        )}
      </div>
    </div>
  );
}


// ---------------------------------------------------------------------------------------------------- LinkedIn post
export type PostPerson = { name: string; short: string; photo: string };
const PAGE_LOGO = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="6" fill="#1e2a5a"/><rect x="14" y="13" width="4" height="22" fill="#fff"/><rect x="14" y="13" width="18" height="4" fill="#fff"/><rect x="14" y="22" width="13" height="4" fill="#ff6b57"/></svg>')}`;
export const POSTERS: Record<"sarah" | "marcus" | "page", PostPerson> = { sarah: PEOPLE.sarah, marcus: PEOPLE.marcus, page: { name: "Fernway", short: "Contract software · 1,840 followers", photo: PAGE_LOGO } };

/**
 * LinkedIn's own post preview (light, or LinkedIn's dark look): who, headline, time · 🌐, text cut at 210 characters with
 * "…see more", then a picture / carousel / poll, the reaction line and the four actions. `device` picks the width.
 */
export function LinkedInPost({ who = POSTERS.sarah, text, media, when = "Now", full = false, dark = false, stats, device = "desktop" }: {
  who?: PostPerson; text: string; media?: ReactNode; when?: string; full?: boolean; dark?: boolean; stats?: { reactions: number; comments: number; reposts: number }; device?: "desktop" | "phone";
}) {
  const cut = !full && text.length > 210;
  const shown = cut ? text.slice(0, 210).replace(/\s+\S*$/, "") : text;
  const c = dark ? { bg: "#1b1f23", ink: "rgba(255,255,255,.9)", dim: "rgba(255,255,255,.6)", line: "rgba(255,255,255,.12)", link: "#71b7fb" } : { bg: "#ffffff", ink: "rgba(0,0,0,.9)", dim: "rgba(0,0,0,.6)", line: "rgba(0,0,0,.08)", link: "#0a66c2" };
  return (
    <article className={cx("mx-auto w-full overflow-hidden rounded-lg", device === "phone" ? "max-w-[360px]" : "max-w-[555px]")} style={{ background: c.bg, boxShadow: `0 0 0 1px ${c.line}`, fontFamily: "-apple-system, system-ui, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif", color: c.ink }}>
      <header className="flex items-start gap-2 px-4 pt-3">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        {who.photo ? <img src={who.photo} alt="" className={cx("size-12 shrink-0 object-cover", who.photo.startsWith("data:") ? "rounded" : "rounded-full")} /> : <span aria-hidden className="flex size-12 shrink-0 items-center justify-center rounded-full bg-[#dbe7f3] text-[18px] font-semibold text-[#0a66c2]">{(who.name || "?").slice(0, 1).toUpperCase()}</span>}
        <div className="flex min-w-0 flex-1 flex-col leading-tight">
          <span className="text-[14px] font-semibold">{who.name} {!who.photo.startsWith("data:") && who.name !== "You" && <span className="font-normal" style={{ color: c.dim }}>· You</span>}</span>
          <span className="truncate text-[12px]" style={{ color: c.dim }}>{who.short}</span>
          <span className="flex items-center gap-1 text-[12px]" style={{ color: c.dim }}>{when} · <RiEarthLine className="size-3" aria-label="Anyone" /></span>
        </div>
        <RiMore2Fill className="size-5 rotate-90" style={{ color: c.dim }} aria-hidden />
      </header>
      <div className="px-4 pt-2 pb-2 text-[14px] leading-[20px] whitespace-pre-line">
        {shown}{cut && <span style={{ color: c.dim }}>…<span className="font-medium hover:underline" style={{ color: c.dim }}>see more</span></span>}
      </div>
      {media && <div className="w-full">{media}</div>}
      {stats && (
        <div className="flex items-center justify-between px-4 py-2 text-[12px]" style={{ color: c.dim }}>
          <span className="flex items-center gap-1"><span className="flex size-4 items-center justify-center rounded-full bg-[#378fe9] text-[9px] text-white">👍</span>{stats.reactions}</span>
          <span>{t("{comments} comments · {reposts} reposts", { comments: stats.comments, reposts: stats.reposts })}</span>
        </div>
      )}
      <footer className="mx-3 flex items-center justify-between border-t py-1" style={{ borderColor: c.line, color: c.dim }}>
        {([[RiThumbUpLine, msg("Like")], [RiChat1Line, msg("Comment")], [RiRepeatLine, msg("Repost")], [RiSendPlaneLine, msg("Send")]] as const).map(([I, l]) => (
          <span key={l} className="flex flex-1 items-center justify-center gap-1.5 rounded py-2.5 text-[13px] font-semibold"><I className="size-5" aria-hidden />{device === "phone" ? "" : tx(l)}</span>
        ))}
      </footer>
    </article>
  );
}

/** LinkedIn's carousel frame inside a post: one slide large with the "1 / 10" counter. */
export function PostCarousel({ deck: given, look = "navy", title = "5 clauses to check before a contract renews" }: { deck?: SlideSpec[]; look?: LookId; title?: string }) {
  const sample = useSamples().deck;
  const deck = given ?? sample;
  return (
    <div className="bg-[#f3f2ef]">
      <div className="flex items-center justify-between px-3 py-1.5 text-[12px] text-black/60"><span className="truncate">{title}</span><span className="tabular-nums">1 / {deck.length}</span></div>
      <div className="flex gap-2 overflow-hidden px-3 pb-3"><div className="w-[78%] shrink-0"><Slide s={deck[0]!} n={1} of={deck.length} look={look} /></div><div className="w-[78%] shrink-0 opacity-90"><Slide s={deck[1]!} n={2} of={deck.length} look={look} /></div></div>
    </div>
  );
}

/** A poll as LinkedIn draws it. */
export function PostPoll({ q, options }: { q: string; options: string[] }) {
  return (
    <div className="mx-4 mb-3 rounded-lg border border-black/10 p-3">
      <p className="pb-1 text-[14px] font-semibold text-black/90">{q}</p>
      <p className="pb-2 text-[12px] text-black/60">{t("You can see how people vote.")}</p>
      <div className="flex flex-col gap-2">{options.map((o) => <span key={o} className="rounded-full border border-[#0a66c2] py-1.5 text-center text-[14px] font-semibold text-[#0a66c2]">{o}</span>)}</div>
    </div>
  );
}
