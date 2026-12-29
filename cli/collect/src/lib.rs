//! `qloudpulse-collect`: reads cloud accounts with the customer's own credentials, records the raw API responses,
//! redacts them by a local config and packs them into a bundle. See `docs/offline-collection.md`.
//!
//! The only qloudpulse code is [`access_report`], [`deliver::qloudpulse`], [`schedule_report`], [`setup`],
//! [`source_accounts`] and [`source_setup`], behind the `upload` feature.

pub mod access;
#[cfg(feature = "upload")]
pub mod access_report;
pub mod analyze;
pub mod aws;
pub mod aws_setup;
pub mod bill_names;
pub mod body;
pub mod bundle;
pub mod callplan;
pub mod check;
pub mod collect;
pub mod config;
pub mod config_file;
pub mod daily;
pub mod deliver;
pub mod derive;
pub mod encrypt;
pub mod identifiers;
pub mod log;
pub mod newer;
pub mod packed;
pub mod paths;
pub mod policy;
pub mod private;
pub mod pseudonym;
pub mod record;
pub mod redact;
pub mod role_paste;
pub mod role_status;
pub mod run;
pub mod scan;
#[cfg(feature = "upload")]
pub mod schedule_report;
#[cfg(feature = "upload")]
pub mod setup;
pub mod snapshot;
#[cfg(feature = "upload")]
pub mod source_accounts;
#[cfg(feature = "upload")]
pub mod source_setup;
pub mod startup;
pub mod stop;
pub mod template;
pub mod ui;
pub mod view_token;
pub mod window;
