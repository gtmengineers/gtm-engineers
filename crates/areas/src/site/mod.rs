//! Reading a company's website (Node `lib/site-read.ts`, `pipeline/site/`): the public-site URL guard, cleaning
//! untrusted page text, the main market, products matched to their pages, weekly page diffs; the read's state in
//! Postgres (`store`) and the read itself (`reader`).
pub mod read;
pub mod reader;
pub mod safe_fetch;
pub mod store;
pub mod style;
