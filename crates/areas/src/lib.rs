//! One module per area (stages 3–5). `platform`: the jobs that keep everything else moving.
pub mod abm;
pub mod abm_flow;
pub mod abm_linkedin;
pub mod abm_lp;
pub mod access;
pub mod ads;
pub mod ask;
pub mod b;
pub mod competitors;
pub mod connections;
pub mod durable;
pub mod gads;
pub mod infographics;
pub mod market;
/// The Mac or Windows app: the server runs on the person's own computer, only for them. Limits that keep strangers from
/// running up a public server don't apply there.
pub fn own_computer() -> bool {
    std::env::var("GTM_DESKTOP").as_deref() == Ok("1")
}

pub mod meta;
pub mod outbound;
pub mod own_gen;
pub mod pic_ref;
pub mod platform;
pub mod plays;
pub mod pr;
pub mod recovery;
pub mod restored;
pub mod results;
pub mod schedules;
pub mod search;
pub mod sent;
pub mod site;
pub mod social;
pub mod swipe;
pub mod toolkit;
pub mod video;
pub mod wh;
pub mod write;
