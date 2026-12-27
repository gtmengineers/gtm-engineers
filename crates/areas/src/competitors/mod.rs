//! Competitors (Node `pipeline/competitors/`, plus the competitor research runs from `pipeline/search/` and
//! `pipeline/social/`): what each competitor is tracked for, its website changes, ads, people's posts, site structure,
//! and the Research screen's views of the shared ad warehouse.
pub mod ads;
pub mod diff;
pub mod follow;
pub mod landing;
pub mod linkedin;
pub mod market;
pub mod net;
pub mod people;
pub mod research;
pub mod sched;
pub mod search_research;
pub mod structure;
pub mod view;
pub mod watch;

pub use net::{Comp, host_of};
