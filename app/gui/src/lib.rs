//! A library beside `main.rs`, so the tests build the same [`App`] the binary runs.

mod ahead;
mod app;
pub mod appmenu;
mod artwork;
pub mod boot;
pub mod bootrepair;
mod catalog_texts;
pub mod catalogs;
pub mod command;
pub mod configs;
pub mod console;
mod dates;
#[cfg(debug_assertions)]
pub mod debug_overlay;
pub mod desktop;
mod file_watch;
#[cfg(test)]
mod folding;
pub mod home;
pub mod i18n;
pub mod instance;
pub mod kernels;
mod lane;
pub mod launch;
pub mod links;
mod locales;
pub mod maintenance;
pub mod missing;
pub mod network;
#[cfg(any(test, feature = "selftest", feature = "testing"))]
pub mod news;
pub mod packages;
pub mod page_service;
pub mod page_ui;
pub mod pages;
pub mod panics;
pub mod pictures;
pub mod power;
mod probe_texts;
pub mod profiling;
pub mod read;
pub mod reader;
mod refused;
pub mod restart;
pub mod schemes;
#[cfg(any(test, feature = "selftest"))]
pub mod selftest;
pub mod settings;
pub mod share;
mod shell;
pub mod snapshot;
mod spawn;
pub mod system_files;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod toggle_pages;
pub mod units;
pub mod users;
pub mod waking;
pub mod window_state;
pub mod zoom;

pub use app::{
    App, DesktopPorts, FIXED_VERSION, PagePorts, PreferencesSetup, SessionPorts, Setup, StartState,
    SystemPorts,
};
pub use home::HomeReaders;
use toolbox_services::{apply, diagnostics, log_folder, page, programs, queue};
