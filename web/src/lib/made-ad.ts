// Made-ad sizes: aspect ratio, channel and plain size name (shared by the old Creatives screens and the new ones).
export const MADE_RATIO: Record<string, number> = { "li-1x1": 1, "li-4x5": 0.8, "li-1.91": 1.91, "meta-1x1": 1, "meta-4x5": 0.8, "meta-9x16": 0.5625, "google-1.91": 1.91, "google-4x5": 0.8 };
export const madeChannel = (size: string) => (size.startsWith("meta") ? "Meta ads" : size.startsWith("google") ? "Google ads" : "LinkedIn");
export const madeSizeName = (size: string) => ({ "li-1x1": "Square", "meta-1x1": "Square", "li-4x5": "Feed, tall", "meta-4x5": "Feed, tall", "google-4x5": "Tall", "meta-9x16": "Story", "li-1.91": "Feed, wide", "google-1.91": "Wide" } as Record<string, string>)[size] ?? size;
