// The five media agents' row statuses in the agents list (demo). The registry reads these (components/agent-frame/
// sources.ts); needs-you counts are not here: they come from each agent's Work (one source, search Q1).
import type { AgentDef } from "@/components/agent-ui/kit";
import type { MediaKey } from "./types";

export const MEDIA_ROWS: Record<MediaKey, Partial<AgentDef>> = {
  linkedin: { running: 1, stopped: "LinkedIn signed out", off: undefined },
  newsletter: { running: 0, last: undefined, off: undefined },
  creatives: { running: 1, off: undefined },
  pr: { running: 0, off: undefined },
  ads: { running: 0, off: undefined },
};

/** Fernway's people on these screens (the frame's signed-in owner is Sarah Kim). Photos: public/lp-photos (Unsplash). */
export const PEOPLE = {
  sarah: { name: "Sarah Kim", first: "Sarah", title: "Head of Marketing, Fernway", short: "Head of Marketing at Fernway", photo: "/lp-photos/p-sarah-chen-600.webp", email: "sarah@fernway.io" },
  marcus: { name: "Marcus Reed", first: "Marcus", title: "Sales rep, Fernway", short: "Sales rep at Fernway", photo: "/lp-photos/p-marcus-reed-600.webp", email: "marcus@fernway.io" },
  jordan: { name: "Jordan Lee", first: "Jordan", title: "Sales lead, Fernway", short: "Sales lead at Fernway", photo: "/lp-photos/p-chris-taylor-600.webp", email: "jordan@fernway.io" },
} as const;

export const BRAND = { navy: "#1e2a5a", coral: "#ff6b57", cream: "#f7f3ec", ink: "#141a33", mint: "#d9f2e6", site: "fernway.io", name: "Fernway" } as const;
