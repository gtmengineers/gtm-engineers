"use client";
// Logos in the Search frame: brand marks from public/logos (Search Console, Claude, ChatGPT, GitHub, Webflow…) and site
// icons for domains (competitors, top-10 pages, cited sources) through lib/logo.ts. Made-up demo domains never ask the
// icon service; anything without a real icon gets initials on a stable colour. Never a broken image.
import { useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { logoFileOf } from "./support";
import { initialsOf, inkOf, isDemoDomain, isPlaceholderIcon, logoSrc } from "@/lib/logo";

const box = "inline-flex shrink-0 items-center justify-center overflow-hidden bg-white ring-1 ring-inset ring-black/8 dark:ring-white/10";
const radius = (n: number) => (n >= 24 ? "rounded-md" : "rounded-[5px]");

function Initials({ name, size, className }: { name: string; size: number; className?: string }) {
  return (
    <span aria-hidden className={cx("inline-flex shrink-0 items-center justify-center font-semibold text-white", radius(size), className)}
      style={{ width: size, height: size, background: inkOf(name), fontSize: Math.max(8, Math.round(size * 0.42)), lineHeight: 1 }}>
      {initialsOf(name).slice(0, size < 18 ? 1 : 2)}
    </span>
  );
}

/** A brand or tool by name ("ChatGPT", "Search Console", "GitHub"). Initials when there's no file. */
export function BrandMark({ name, size = 18, className }: { name: string; size?: number; className?: string }) {
  const f = logoFileOf(name);
  const [bad, setBad] = useState("");
  if (!f || bad === f) return <Initials name={name} size={size} className={className} />;
  // eslint-disable-next-line @next/next/no-img-element
  return <span className={cx(box, radius(size), className)} style={{ width: size, height: size }}><img src={`/logos/${f}`} alt="" width={size} height={size} className="size-[78%] object-contain" onError={() => setBad(f)} /></span>;
}

const domainOf = (x: string) => x.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0] ?? "";

/** A site's icon from its domain or a full link. Initials when it has none (or it's a made-up demo company). */
export function SiteLogo({ domain, size = 18, className, src }: { domain: string; size?: number; className?: string; src?: string }) {
  const d = domainOf(domain);
  const url = logoSrc({ src, domain: d }, isDemoDomain);
  const [bad, setBad] = useState(false);
  if (!url || bad) return <Initials name={d.split(".")[0] ?? d} size={size} className={className} />;
  return (
    <span className={cx(box, radius(size), className)} style={{ width: size, height: size }}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={url} alt="" width={size} height={size} loading={size >= 28 ? "eager" : "lazy"} className="size-full object-contain"
        onError={() => setBad(true)} onLoad={(e) => { if (isPlaceholderIcon(url, e.currentTarget.naturalWidth)) setBad(true); }} />
    </span>
  );
}

/** The AI engines by their names in results ("ChatGPT", "Gemini", "AI Overview", "Perplexity"). */
export const EngineMark = ({ engine, size = 16 }: { engine: string; size?: number }) => <BrandMark name={/overview|google/i.test(engine) ? "AI Overview" : engine} size={size} />;

/** Which AI writes, by name ("Claude", "ChatGPT"), or "" before one is connected or for an API key. */
export function aiNameOf(writer: string | null | undefined): string { return writer === "chatgpt" ? "ChatGPT" : writer === "claude" ? "Claude" : ""; }

/** The publishing target's mark (GitHub, WordPress, Webflow); none for a download. */
export const publishMarkOf = (kind?: string) => (kind === "github" ? "GitHub" : kind === "wordpress" ? "WordPress" : kind === "webflow" ? "Webflow" : "");

/** The GTM Engineers mark: a rounded square in the accent with a double chevron ("go to market"). */
export function Mark({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-label="GTM Engineers" className="shrink-0 text-accent-500">
      <rect width="24" height="24" rx="6.5" fill="currentColor" />
      <path d="M7 7.5 11.5 12 7 16.5M12.5 7.5 17 12l-4.5 4.5" fill="none" stroke="white" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
