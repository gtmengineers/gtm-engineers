//! Typed configuration and OSS-compatible pure helpers.
pub mod config;
pub mod countries;
pub mod dates;
pub mod i18n;
pub mod job_title;
pub mod money;
pub mod uid;
pub use config::{Config, ConfigError, Secret};

mod js;
