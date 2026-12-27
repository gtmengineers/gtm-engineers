// The agents' own glyphs, drawn on a 24-unit grid.
// Plain strings: Icon, AgentMark and the per-agent tab icon all draw from here.
export type AgentKey = "search" | "social" | "newsletter" | "outbound" | "creatives" | "pr" | "abm" | "ads" | "app";

// Solid glyphs: one idea each, at most two shapes, cut-outs instead of thin lines, so every mark reads at 20px.
// Fill, not stroke.
const solid = (d: string, extra = "") => `<g fill="currentColor" stroke="none" fill-rule="evenodd">${d}</g>${extra}`;

export const AGENT_GLYPHS: Record<AgentKey, string> = {
  // Search & AI: a magnifier.
  search: solid(`<path d="M10.5 2.5a8 8 0 1 0 0 16 8 8 0 0 0 0-16Zm0 3.6a4.4 4.4 0 1 1 0 8.8 4.4 4.4 0 0 1 0-8.8Z"/><path d="M15.3 17.85 17.85 15.3l4.3 4.3a1.8 1.8 0 0 1-2.55 2.55Z"/>`),
  // LinkedIn: a speech bubble with two lines (a post, a conversation).
  social: solid(`<path d="M6.4 3h11.2A3.4 3.4 0 0 1 21 6.4v7.2a3.4 3.4 0 0 1-3.4 3.4h-6.4l-4.7 3.8A1 1 0 0 1 4.9 20v-3.1A3.4 3.4 0 0 1 3 13.6V6.4A3.4 3.4 0 0 1 6.4 3Zm1.5 4.3a1.5 1.5 0 0 0 0 3h8.2a1.5 1.5 0 0 0 0-3Zm0 4.4a1.5 1.5 0 0 0 0 3h4.6a1.5 1.5 0 0 0 0-3Z"/>`),
  // Newsletter: an envelope.
  newsletter: solid(`<path d="M5.2 4.5h13.6a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3H5.2a3 3 0 0 1-3-3v-9a3 3 0 0 1 3-3Zm-.4 4.15L12 13.3l7.2-4.65-1.1-1.7L12 10.9 5.9 6.95Z"/>`),
  // Outbound: a paper plane.
  outbound: solid(`<path d="M21.2 2.3a.9.9 0 0 1 .5 1.15l-6.6 17.4a.9.9 0 0 1-1.65.06l-3.2-7.15-7.15-3.2a.9.9 0 0 1 .06-1.65ZM18.4 4.4l-8.3 8.3 1.3 1.3 8.3-8.3Z"/>`),
  // Creatives: a picture: frame, with a mountain and the sun cut out.
  creatives: solid(`<path d="M5.5 3h13A3.5 3.5 0 0 1 22 6.5v11a3.5 3.5 0 0 1-3.5 3.5h-13A3.5 3.5 0 0 1 2 17.5v-11A3.5 3.5 0 0 1 5.5 3Zm.2 14.8h12.6l-3.3-6.3-2.6 3.6-2.2-2.9Zm10.6-11.6a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z"/>`),
  // PR & Media: a microphone on its stand. Capsule and stand are 1.6 units apart
  // so the gap still shows at 20px.
  pr: solid(`<path d="M12 1.8a3.4 3.4 0 0 1 3.4 3.4v5.3a3.4 3.4 0 0 1-6.8 0V5.2A3.4 3.4 0 0 1 12 1.8Z"/><path d="M4.4 10.5a1.3 1.3 0 0 1 2.6 0 5 5 0 0 0 10 0 1.3 1.3 0 0 1 2.6 0 7.6 7.6 0 0 1-6.3 7.49V20h2.2a1.3 1.3 0 0 1 0 2.6H8.5a1.3 1.3 0 0 1 0-2.6h2.2v-2.01A7.6 7.6 0 0 1 4.4 10.5Z"/>`),
  // ABM: a bullseye, a ring and a center dot. Ring 3.6 units, gap 3.2, so both read at 20px.
  abm: solid(`<path d="M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20Zm0 3.6a6.4 6.4 0 1 0 0 12.8 6.4 6.4 0 0 0 0-12.8Z"/><path d="M12 8.8a3.2 3.2 0 1 1 0 6.4 3.2 3.2 0 0 1 0-6.4Z"/>`),
  // Ads: a megaphone.
  ads: solid(`<path d="M2.5 9.9A2.4 2.4 0 0 1 4.9 7.5H8l9.1-4.6A1.2 1.2 0 0 1 18.9 4v15.9a1.2 1.2 0 0 1-1.8 1.1L8 16.4H4.9a2.4 2.4 0 0 1-2.4-2.4Z"/><path d="M8.6 17.6h3.2l1 3.3a.9.9 0 0 1-.86 1.15H10.1a.9.9 0 0 1-.86-.63Z"/>`),
  // App growth: a line going up, ending in an arrow.
  app: `<path fill="none" stroke="currentColor" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round" d="M3 17.5 9.2 11.3l4 4 6.4-6.4"/><path fill="currentColor" stroke="none" d="M14.6 5.2h6.3a1 1 0 0 1 1 1v6.3a1 1 0 0 1-1.7.7l-6.3-6.3a1 1 0 0 1 .7-1.7Z"/>`,
};

/** The tint for each agent as plain hex, for places that can't read CSS variables (the browser-tab icon). Matches --ag-*. */
export const AGENT_TINT_HEX: Record<AgentKey, string> = {
  search: "#3d4ee6", social: "#0a66c2", newsletter: "#c2410c", outbound: "#0f8a5f", creatives: "#0891b2", pr: "#a16207", abm: "#4d7c0f", ads: "#be185d", app: "#7c3aed",
};

/** Mix a hex color with white by `amount` (0–1), for the tile's lighter top-left. */
export function lighten(hex: string, amount: number) {
  const n = parseInt(hex.slice(1), 16);
  const ch = (s: number) => Math.round(((n >> s) & 255) + (255 - ((n >> s) & 255)) * amount);
  return `#${[16, 8, 0].map((s) => ch(s).toString(16).padStart(2, "0")).join("")}`;
}

/** The whole mark as a standalone SVG string: gradient tile, top highlight, hairline edge, white glyph. For tab icons. */
export function agentMarkSvg(agent: AgentKey) {
  const hex = AGENT_TINT_HEX[agent];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${lighten(hex, 0.16)}"/><stop offset="1" stop-color="${hex}"/></linearGradient></defs><rect width="32" height="32" rx="9" fill="url(#g)"/><rect x=".5" y=".5" width="31" height="31" rx="8.5" fill="none" stroke="#000" stroke-opacity=".12"/><path d="M9 1.5h14" stroke="#fff" stroke-opacity=".35" stroke-linecap="round"/><g transform="translate(6.4 6.4) scale(.8)" color="#fff">${AGENT_GLYPHS[agent]}</g></svg>`;
}
