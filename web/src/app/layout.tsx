import { getLang, localeTag } from "@/lib/i18n";
import { RouterScroll } from "@/routing";

import { Geist_Mono, Inter } from "next/font/google";
import "./globals.css";
import "./gtm.css";
import "./pages-search.css";
import "./pages-agents.css";
import "./pages-newsletter-outbound.css";
import "./pages-setup.css";
import "./pages-tools.css";
import "./pages-editor.css";
import "./pages-watch.css";
import "./pages-connections.css";
import "./pages-brain.css";
import "./pages-home.css";
import "./pages-swipe.css";
import "./pages-settings.css";
import "./pages-pr.css";
import "./pages-abm.css";
import "./pages-ask.css";
import "./pages-brand.css";
import "./pages-ads.css";
import "./outbound-canvas.css";
import "./tables.css";
import "./theme-dark.css";
import { Providers } from "./providers";

// Inter, variable with optical sizes: the text cut at 13–14px in tables, the display cut in headings.
const sans = Inter({ subsets: ["latin"], variable: "--font-sans", axes: ["opsz"] });
const mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono", weight: ["400", "500"] });
// The customer's brand font in previews of their posts, ads and newsletter.
const brand = Inter({ subsets: ["latin"], variable: "--font-brand", weight: ["400", "600", "700", "800"] });

export const metadata = { title: "GTM Engineers", description: "AI agents that do your go-to-market work: search, social, newsletter, outbound." };


export default function RootLayout({ children }: { children: React.ReactNode }) {
  // The page's language follows the app's (lib/i18n): screen readers and hyphenation read it.
  document.documentElement.lang = getLang() === "xx" || getLang() === "en" ? "en" : localeTag();
  document.documentElement.className = `${sans.variable} ${mono.variable} ${brand.variable}`;
  return <Providers><RouterScroll />{children}</Providers>;
}
