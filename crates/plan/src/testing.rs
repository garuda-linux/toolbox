//! Captures and helpers other crates' tests read, by the module path that
//! parses them.

pub mod account;
pub mod accounts;
pub mod boot;
pub mod grub;
pub mod host;
pub mod locales;
pub mod merge;
pub mod mirrorlist;
pub mod network;
pub mod repair;
pub mod sdboot;
pub mod settings;
pub mod user_config;

use std::ffi::OsString;

/// An environment that holds `pairs` and nothing else.
pub fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + Send + Sync + use<> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();

    move |key| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| OsString::from(value))
    }
}
