//! The one landing-page renderer (Node `lib/lp-render.ts` + `lib/lp-render/*`): hosted pages, previews and thumbnails.
//! Pure string templates. `render_lp` → `{html, css, fontHref}` (a fragment), `render_document` → a full HTML
//! document, `page_document` → a resolved page as a document.
pub mod css;
pub mod form;
pub mod helpers;
pub mod layout_css;
pub mod layouts;
pub mod marks;
pub mod page;
pub mod pictures;
pub mod sections;
pub mod text;
pub mod types;

pub use crate::looks::absolute_photos;
pub use css::{font_href_of, lp_css};
pub use helpers::{
    accent_of, brand_accent, contrast, esc, on_color, readable_on_dark, readable_on_white, tint,
};
pub use page::{page_document, recognize_script, render_document, render_lp};
