//! Landing pages as HTML (stage 5.9): the pure `lib/lp*` code of the Node app. Pages, sections, brands and the
//! rest are `serde_json::Value` documents shaped exactly like the TypeScript objects, so the JSON in the database,
//! the API and the editor stays the same.
//!
//! Node file → module: `lib/abm-lp-tags.ts` → `tags`; `lib/lp-layouts.ts` → `layouts`; `lib/lp-looks.ts` → `looks`;
//! `lib/lp-themes.ts` → `themes`; `lib/lp-beacon.ts` → `beacon`; `lib/lp-seo.ts` → `seo`; `lib/lp-render/*` →
//! `render::*`; `lib/lp.ts` → `lp`; `lib/lp-versions.ts` → `versions`; `lib/lp-proof.ts` → `proof`;
//! `lib/lp-ebook.ts` → `ebook`; `lib/lp-ads.ts` → `ads`; `lib/lp-results.ts` → `results`; `lib/lp-results-more.ts`
//! → `results_more`; `lib/lp-designs.ts` + `lib/lp-samples.ts` → `designs`; `lib/abm-ad.ts` → `abm_ad`;
//! `lib/bot-ua.ts` → `bot_ua`; `pipeline/abm-lp/pdf*.ts` → `pdf::*`; the pictures (share card, 1:1 ad) → `draw`.
pub mod abm_ad;
pub mod ads;
pub mod beacon;
pub mod bot_ua;
pub mod designs;
pub mod draw;
pub mod ebook;
pub mod layouts;
pub mod looks;
pub mod lp;
pub mod pdf;
pub mod proof;
pub mod publish_check;
pub mod render;
pub mod results;
pub mod results_more;
pub mod seo;
pub mod tags;
pub mod themes;
pub mod versions;
