"use client";
// One logo piece for every agent.
// Tools by name from public/logos (Instantly, Smartlead, HubSpot, Apollo, LinkedIn…); companies by domain through the
// site-icon service (made-up demo companies never ask it); anything else gets initials on a stable colour. Never a
// broken image. Search's own BrandMark/SiteLogo predate this and use the same files.
import { useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { initialsOf, inkOf, isDemoDomain, isPlaceholderIcon, logoSrc } from "@/lib/logo";

const FILES: Record<string, string> = {
  linkedin: "linkedin.svg", "linkedin ads": "linkedin.svg", claude: "claude.svg", anthropic: "anthropic.svg", chatgpt: "chatgpt.svg", openai: "chatgpt.svg", gemini: "gemini.svg", "claude code": "claude.svg", codex: "chatgpt.svg", "antigravity cli": "gemini.svg", "gemini cli": "gemini.svg", opencode: "opencode.svg", openrouter: "openrouter.svg",
  perplexity: "perplexity.svg", google: "google.svg", "ai overview": "google.svg", "search console": "google_search_console.svg", "google search console": "google_search_console.svg",
  "google analytics": "google_analytics.svg", "google ads": "google_ads.svg", "google drive": "google_drive.svg", "google docs": "google_drive.svg", gmail: "gmail.svg",
  github: "github.svg", webflow: "webflow.svg", wordpress: "wordpress.svg", framer: "framer.svg", shopify: "shopify.svg", slack: "slack.svg", notion: "notion.svg",
  hubspot: "hubspot.svg", salesforce: "salesforce.svg", pipedrive: "pipedrive.svg", zoho: "zoho.svg", "zoho crm": "zoho.svg", instantly: "instantly.png", smartlead: "smartlead.png",
  clay: "clay.png", meta: "meta.svg", "meta ads": "meta.svg", facebook: "facebook.svg", instagram: "instagram.svg", twitter: "twitter.svg", x: "twitter.svg", tiktok: "tiktok.svg",
  beehiiv: "beehiiv.svg", mailchimp: "mailchimp.svg", substack: "substack.svg", kit: "kit.png", mailerlite: "mailerlite.png", brevo: "brevo.svg", canva: "canva.svg",
  stripe: "stripe.svg", zapier: "zapier.svg", outlook: "outlook.svg", "microsoft teams": "microsoft_teams.svg", intercom: "intercom.svg", bing: "bing.svg", "microsoft clarity": "microsoft_clarity.svg", airtable: "airtable.svg",
  apollo: "providers/apollo.svg", hunter: "providers/hunter.png", lusha: "providers/lusha.png", zerobounce: "providers/zerobounce.png", millionverifier: "providers/millionverifier.png",
  findymail: "providers/findymail.png", prospeo: "providers/prospeo.png", leadmagic: "providers/leadmagic.png", dropcontact: "providers/dropcontact.png", wiza: "providers/wiza.png",
  contactout: "providers/contactout.png", predictleads: "providers/predictleads.png", blitz: "providers/blitz.png", icypeas: "providers/icypeas.png", enrow: "providers/enrow.png",
  bounceban: "providers/bounceban.png", tomba: "providers/tomba.png", anymailfinder: "providers/anymailfinder.png", datagma: "providers/datagma.png",
};
/** The file under public/logos for a tool or brand, if we have one. */
export const logoFile = (name: string) => FILES[name.toLowerCase().replace(/\s*\(.*\)$/, "").trim()];

const box = "inline-flex shrink-0 items-center justify-center overflow-hidden bg-white ring-1 ring-inset ring-black/8 dark:ring-white/10";
const radius = (n: number) => (n >= 28 ? "rounded-lg" : n >= 20 ? "rounded-md" : "rounded-[5px]");
const domainOf = (x: string) => x.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0] ?? "";

/** A tool (by name) or a company (by domain, else by name). */
export function Logo({ name, domain, size = 20, className }: { name: string; domain?: string; size?: number; className?: string }) {
  const file = logoFile(name);
  const d = domain ? domainOf(domain) : "";
  const url = file ? `/logos/${file}` : d ? logoSrc({ domain: d }, isDemoDomain) : "";
  const [bad, setBad] = useState(false);
  if (!url || bad) {
    return (
      <span aria-hidden className={cx("inline-flex shrink-0 items-center justify-center font-semibold text-white", radius(size), className)}
        style={{ width: size, height: size, background: inkOf(name), fontSize: Math.max(8, Math.round(size * 0.42)), lineHeight: 1 }}>
        {initialsOf(name).slice(0, size < 18 ? 1 : 2)}
      </span>
    );
  }
  return (
    <span aria-hidden className={cx(box, radius(size), className)} style={{ width: size, height: size }}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={url} alt="" width={size} height={size} className={file ? "size-[78%] object-contain" : "size-full object-contain"}
        onError={() => setBad(true)} onLoad={(e) => { if (!file && isPlaceholderIcon(url, e.currentTarget.naturalWidth)) setBad(true); }} />
    </span>
  );
}

/** A name with its logo in front ("[logo] Brightwell Health"). */
export function Named({ name, domain, size = 18, className }: { name: string; domain?: string; size?: number; className?: string }) {
  return <span className={cx("inline-flex min-w-0 items-center gap-1.5", className)}><Logo name={name} domain={domain} size={size} /><span className="truncate">{name}</span></span>;
}
