// Types only, from pipeline/wh/facts (the server code stays on the Rust server). Made by scripts/extract-types.mjs.

export type FactSection = { key: "crm" | "search" | "linkedin_ads" | "analytics" | "meta_ads" | "bing" | "google_ads"; label: string; connected: boolean; lines: string[] };
