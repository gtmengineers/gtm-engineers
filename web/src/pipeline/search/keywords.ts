// Types only, from pipeline/search/keywords (the server code stays on the Rust server). Made by scripts/extract-types.mjs.

// ---- lookup: the keyword tool -----------------------------------------------------------------------------------------
export type LookupKeyword = { keyword: string; volume: number; kd: number; cpc: number; intent: "Commercial" | "Informational" | "Navigational"; features: string[]; aiOverview: boolean };

export type LookupCluster = LookupKeyword & { id: string; tp: number; contentType: string; related: LookupKeyword[] };
