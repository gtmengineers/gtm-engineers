// Tool logos: files under public/logos (where each is from: CREDITS.md). Anything else, and one that isn't there (the
// open-source copy has only the ones from open icon sets), gets a lettered tile.
import { useState } from "react";
const FILES: Record<string, string> = {
  linkedin: "linkedin.svg", mailchimp: "mailchimp.svg", kit: "kit.png", beehiiv: "beehiiv.svg", brevo: "brevo.svg",
  hubspot: "hubspot.svg", substack: "substack.svg", "campaign monitor": "campaignmonitor.svg", mailerlite: "mailerlite.png",
  claude: "claude.svg", anthropic: "anthropic.svg", chatgpt: "chatgpt.svg", openai: "chatgpt.svg", gemini: "gemini.svg", "claude code": "claude.svg", codex: "chatgpt.svg", "antigravity cli": "gemini.svg", "gemini cli": "gemini.svg", opencode: "opencode.svg", openrouter: "openrouter.svg", perplexity: "perplexity.svg",
  "ai overview": "google.svg", google: "google.svg", "search console": "google_search_console.svg", "google search console": "google_search_console.svg",
  "google analytics": "google_analytics.svg", "google ads": "google_ads.svg", meta: "meta.svg", "meta ads": "meta.svg", facebook: "facebook.svg",
  instagram: "instagram.svg", twitter: "twitter.svg", x: "twitter.svg", github: "github.svg", webflow: "webflow.svg", wordpress: "wordpress.svg",
  framer: "framer.svg", shopify: "shopify.svg", slack: "slack.svg", notion: "notion.svg", salesforce: "salesforce.svg", pipedrive: "pipedrive.svg",
  instantly: "instantly.png", smartlead: "smartlead.png", clay: "clay.png", zapier: "zapier.svg", gmail: "gmail.svg", outlook: "outlook.svg",
  tiktok: "tiktok.svg", "tiktok ads": "tiktok.svg", canva: "canva.svg", stripe: "stripe.svg", intercom: "intercom.svg", "google drive": "google_drive.svg", "google docs": "google_drive.svg", zoho: "zoho.svg", "zoho crm": "zoho.svg",
  onedrive: "onedrive.svg", "microsoft onedrive": "onedrive.svg", sharepoint: "sharepoint.svg", "microsoft sharepoint": "sharepoint.svg",
  dropbox: "dropbox.svg", box: "box.svg", confluence: "confluence.svg",
  // Bing Webmaster Tools (Simple Icons "microsoftbing", CC0, in Bing's blue).
  bing: "bing.svg", "bing webmaster tools": "bing.svg",
  // Data providers named in table waterfalls: each one's own site icon, fetched once.
  "ai ark": "providers/aiark.png", "anymail finder": "providers/anymailfinder.png", "apollo": "providers/apollo.svg", "aviato": "providers/aviato.png", "blitz": "providers/blitz.png", "bounceban": "providers/bounceban.png", "companyenrich": "providers/companyenrich.png", "contactout": "providers/contactout.png", "crawl4ai": "providers/crawl4ai.png", "datagma": "providers/datagma.png", "dropcontact": "providers/dropcontact.png", "dropleads": "providers/dropleads.png", "enrow": "providers/enrow.png", "fiber ai": "providers/fiberai.png", "filtrat": "providers/filtrat.png", "findymail": "providers/findymail.png", "hunter": "providers/hunter.png", "icypeas": "providers/icypeas.png", "kitt": "providers/kitt.png", "leadmagic": "providers/leadmagic.png", "leadocean": "providers/leadocean.png", "limadata": "providers/limadata.png", "lusha": "providers/lusha.png", "millionverifier": "providers/millionverifier.png", "moltsets": "providers/moltsets.png", "orbisearch": "providers/orbisearch.png", "predictleads": "providers/predictleads.png", "prospeo": "providers/prospeo.png", "quickenrich": "providers/quickenrich.png", "scrubby": "providers/scrubby.png", "sixtyfour": "providers/sixtyfour.png", "the companies api": "providers/thecompaniesapi.png", "tomba": "providers/tomba.png", "trestle": "providers/trestle.png", "wiza": "providers/wiza.png", "zerobounce": "providers/zerobounce.png",
};

export const hasLogo = (name: string) => !!FILES[name.toLowerCase().replace(/\s*\(.*\)$/, "")];
/** The file under public/logos for a tool or brand name ("ChatGPT", "Search Console"), or undefined. */
export const logoFileOf = (name: string): string | undefined => FILES[name.toLowerCase().replace(/\s*\(.*\)$/, "")];

export function ToolLogo({ name, size = 20 }: { name: string; size?: number }) {
  const f = FILES[name.toLowerCase().replace(/\s*\(.*\)$/, "")];
  const r = size >= 28 ? 8 : 6;
  const [bad, setBad] = useState("");
  if (!f || bad === f) return <span className="tlogo letter" style={{ width: size, height: size, borderRadius: r, fontSize: Math.max(10, Math.round(size * .45)) }}>{name[0]?.toUpperCase()}</span>;
  // eslint-disable-next-line @next/next/no-img-element
  return <span className="tlogo" style={{ width: size, height: size, borderRadius: r }}><img src={`/logos/${f}`} alt={name} onError={() => setBad(f)} /></span>;
}

/** The GTM Engineers mark: our blue paper agent blob in a yellow hard hat; public/mark.png. */
export function Mark({ size = 24 }: { size?: number }) {
  // eslint-disable-next-line @next/next/no-img-element
  return <img className="mark" src="/mark.png" width={size} height={size} alt="GTM Engineers" style={{ flex: "none" }} />;
}

export function Wordmark({ size = 24 }: { size?: number }) {
  return <span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Mark size={size} /><b style={{ fontSize: Math.round(size * .62), letterSpacing: "-.02em", fontWeight: 600 }}>GTM Engineers</b></span>;
}

/** The Chrome logo, in color, on everything that adds the extension, so it's clear what it is at a glance. */
export function ChromeLogo({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="2 2 44 44" aria-hidden="true" style={{ flex: "none" }}>
      <path d="M24 14L43.6 14A22 22 0 0 0 5.55 12.02L15.34 29A10 10 0 0 1 24 14Z" fill="#EA4335" />
      <path d="M32.66 29L22.85 45.97A22 22 0 0 0 43.6 14L24 14A10 10 0 0 1 32.66 29Z" fill="#FBBC04" />
      <path d="M15.34 29L5.55 12.02A22 22 0 0 0 22.85 45.97L32.66 29A10 10 0 0 1 15.34 29Z" fill="#34A853" />
      <circle cx="24" cy="24" r="10" fill="#fff" />
      <circle cx="24" cy="24" r="8" fill="#1A73E8" />
    </svg>
  );
}
