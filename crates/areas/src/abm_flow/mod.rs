//! ABM flows (Node `pipeline/abm-flow/` and the pure play logic in `lib/abm-run.ts`, `abm-engine.ts`, `abm-graph.ts`).
//! - `store`: one document per company, optimistic versions; `empty_flow`.
//! - `run`, `engine`, `graph`, `js`: the play interpreter the browser also runs (golden vectors from Node).
//! - `linkedin`: flow campaigns on the customer's LinkedIn ad account (draft, start, pause, companies, results).
//! - `mail`: postcards and gifts on the customer's own Lob / PostGrid / Thanks.io / Goody / Snappy, and their webhooks.
//! - `email`: the customer's Instantly / Smartlead campaigns. `mailbox`: account owners' mailboxes (not on this server).
//! - `sync`: the `abm_flow_sync` worker run.
// JS comparisons on numbers that may be NaN (`!(n >= min)` is true for NaN), kept on purpose.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
pub mod blocks;
pub mod crm;
pub mod email;
pub mod engine;
pub mod fits;
pub mod graph;
pub mod icps;
pub mod js;
pub mod linkedin;
pub mod lookalikes;
pub mod mail;
pub mod mailbox;
pub mod older;
pub mod outside;
pub mod research;
pub mod run;
pub mod signals;
pub mod store;
pub mod sync;
