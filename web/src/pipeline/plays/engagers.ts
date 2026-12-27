// Types only, from pipeline/plays/engagers (the server code stays on the Rust server). Made by scripts/extract-types.mjs.

export interface EngagerSource { type: "engagers"; platform: "linkedin" | "x"; accounts: string[]; kinds?: ("comment" | "reaction" | "reply")[]; min_hours?: number; max_hours?: number; posts_per_account?: number }
