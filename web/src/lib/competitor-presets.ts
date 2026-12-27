// Competitor tracking presets (owner picked D + E with the grid behind Customize). One choice, one
// price: Light, Standard, Full. Each sets what's read for every competitor and how often each kind runs. Shared by the
// screen (to price and name the current setup) and the server (to apply it).
export type TrackKind = "search" | "changes" | "linkedin" | "li_ads" | "g_ads" | "meta_ads" | "tt_ads" | "people";
export type Every = "night" | "2xweek" | "week" | "2weeks" | "month" | "3months";
export type PresetKey = "light" | "standard" | "full";

/** The schedule that runs each kind. The LinkedIn page is read with Google search data (one monthly research run). */
export const SCHEDULE_OF: Record<TrackKind, string> = {
  search: "search.competitor_refresh", linkedin: "search.competitor_refresh", changes: "competitors.watch_daily",
  li_ads: "competitors.ads_linkedin", g_ads: "competitors.ads_google", meta_ads: "competitors.ads_meta", tt_ads: "competitors.ads_tiktok", people: "competitors.people_posts",
};
/** How often each schedule may run, in the order a picker shows them. */
export const EVERY_OF: Record<string, Every[]> = {
  "search.competitor_refresh": ["2weeks", "month", "3months"],
  "competitors.watch_daily": ["night", "2xweek", "week", "2weeks"],
  "competitors.ads_linkedin": ["week", "2weeks", "month"], "competitors.ads_google": ["week", "2weeks", "month"], "competitors.ads_meta": ["week", "2weeks", "month"], "competitors.ads_tiktok": ["week", "2weeks", "month"],
  "competitors.people_posts": ["week", "2weeks", "month"],
};
export const EVERY_LABEL: Record<Every, string> = { night: "Daily", "2xweek": "Twice a week", week: "Weekly", "2weeks": "Every 2 weeks", month: "Monthly", "3months": "Every 3 months" };
export const RUNS: Record<Every, number> = { night: 30, "2xweek": 8.7, week: 4.33, "2weeks": 2.17, month: 1, "3months": 1 / 3 };
export const KIND_LABEL: Record<TrackKind, string> = { changes: "Website", search: "Google search", linkedin: "LinkedIn page", li_ads: "LinkedIn ads", g_ads: "Google ads", meta_ads: "Meta ads", tt_ads: "TikTok ads", people: "People's posts" };
export const KINDS: TrackKind[] = ["changes", "search", "linkedin", "li_ads", "g_ads", "meta_ads", "tt_ads", "people"];
export const ADS: TrackKind[] = ["li_ads", "g_ads", "meta_ads", "tt_ads"];
export const PLATFORM_OF: Partial<Record<TrackKind, "linkedin" | "google" | "meta" | "tiktok">> = { li_ads: "linkedin", g_ads: "google", meta_ads: "meta", tt_ads: "tiktok" };

/** Each preset: how often each schedule runs (null = off) and whether a competitor passing you triggers a re-read. */
export const PRESETS: Record<PresetKey, { label: string; line: string; every: Record<string, Every | null>; ads: boolean; triggered: boolean }> = {
  light: { label: "Light", line: "Website weekly · Google search and LinkedIn page monthly", ads: false, triggered: false,
    every: { "competitors.watch_daily": "week", "search.competitor_refresh": "month", "competitors.ads_linkedin": null, "competitors.ads_google": null, "competitors.ads_meta": null, "competitors.ads_tiktok": null, "competitors.people_posts": null } },
  standard: { label: "Standard", line: "Light, plus their ads and the people you pick, weekly", ads: true, triggered: false,
    every: { "competitors.watch_daily": "week", "search.competitor_refresh": "month", "competitors.ads_linkedin": "week", "competitors.ads_google": "week", "competitors.ads_meta": "week", "competitors.ads_tiktok": "week", "competitors.people_posts": "week" } },
  full: { label: "Full", line: "Website daily · Google search every 2 weeks · ads weekly · re-read when they pass you", ads: true, triggered: true,
    every: { "competitors.watch_daily": "night", "search.competitor_refresh": "2weeks", "competitors.ads_linkedin": "week", "competitors.ads_google": "week", "competitors.ads_meta": "week", "competitors.ads_tiktok": "week", "competitors.people_posts": "week" } },
};
export const PRESET_KEYS: PresetKey[] = ["light", "standard", "full"];
