//! The scripted self-test inside the real window.
//!
//! `scripts/selftest.sh` starts the app on a headless Wayland
//! compositor with the dry-run helper, and a suite clicks through the
//! pages, saving screenshots on the way. Only built with the `selftest`
//! feature.

mod about;
mod appmenu;
mod boot;
mod bootrepair;
mod components;
mod configs;
mod diagnostics;
mod discover;
mod gaming;
mod guide;
mod home;
mod kernels;
mod locales;
mod maintenance;
pub mod menu;
mod network;
mod packages;
mod runner;
mod services;
mod settings;
mod setup;
mod step;
#[cfg(test)]
mod tests;
mod tweaks;
mod users;

use core::time::Duration;
use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Context, Id};
pub use runner::{RESULT_FILE, Runner};
pub use step::Step;

/// The folder for the screenshots and the verdict. Unset, there is no
/// self-test.
const DIR_VARIABLE: &str = "GARUDA_TOOLBOX_SELFTEST_DIR";
/// The suite to run, `all` when unset.
const SUITE_VARIABLE: &str = "GARUDA_TOOLBOX_SELFTEST_SUITE";
/// How long one step may wait. A cold first read of the system is slow.
const PATIENCE: Duration = Duration::from_secs(60);

const SUITES: [(&str, Suite); 22] = [
    // First, as its Review and Apply… refuses only while nothing is queued.
    ("appmenu", appmenu::steps),
    ("home", home::steps),
    ("setup", setup::steps),
    ("components", components::steps),
    ("gaming", gaming::steps),
    ("discover", discover::steps),
    ("packages", packages::steps),
    ("packages-aur", packages::aur_steps),
    ("services", services::steps),
    ("tweaks", tweaks::steps),
    ("kernels", kernels::steps),
    ("locales", locales::steps),
    ("network", network::steps),
    ("users", users::steps),
    ("configs", configs::steps),
    ("bootrepair", bootrepair::steps),
    ("boot", boot::steps),
    ("maintenance", maintenance::steps),
    ("diagnostics", diagnostics::steps),
    ("settings", settings::steps),
    ("guide", guide::steps),
    ("about", about::steps),
];

/// Suites that need what only the Arch runner has, such as pacman's
/// databases. `all` leaves them out, CI runs each by name.
const ARCH_SUITES: [(&str, Suite); 2] = [
    ("packages-arch", packages::arch_steps),
    ("packages-aur-orders", packages::aur_orders_steps),
];

/// Suites that need systemd on a system bus, which the Arch runner lacks.
/// `all` leaves them out, `scripts/garuda-selftest.sh` runs each by name.
const SYSTEMD_SUITES: [(&str, Suite); 1] = [("services-systemd", services::systemd_steps)];

/// Suites that start while the queue is held, as `queue apply` in a
/// terminal holds it. `all` leaves them out, as the held queue refuses every
/// Apply until the suite lets go.
const HELD_SUITES: [(&str, Suite); 1] = [("queue-held", home::held_steps)];

type Suite = fn() -> Vec<Step>;

#[derive(Clone, Debug, thiserror::Error)]
pub enum SelftestError {
    #[error("there is no self-test suite {0}")]
    NoSuite(String),
    #[error("cannot hold the queue")]
    Queue(#[source] Arc<std::io::Error>),
    #[error("cannot start the thread that clicks the menu")]
    MenuThread(#[source] Arc<std::io::Error>),
    #[error("cannot start the runtime that clicks the menu")]
    MenuRuntime(#[source] Arc<std::io::Error>),
    #[error("the menu cannot be clicked over the session bus")]
    MenuBus(#[source] Arc<zbus::Error>),
    #[error("the menu did not take the click")]
    MenuClick(#[source] Arc<toolbox_appmenu::Error>),
    #[error("the shot is too large to save")]
    ShotSize(#[source] core::num::TryFromIntError),
    #[error("cannot save {}", path.display())]
    Save {
        path: PathBuf,
        #[source]
        source: Arc<image::ImageError>,
    },
}

impl SelftestError {
    /// The error and every cause below it, for the verdict line.
    pub fn verdict(&self) -> String {
        let mut text = self.to_string();
        let mut cause = core::error::Error::source(self);
        while let Some(error) = cause {
            text.push_str(": ");
            text.push_str(&error.to_string());
            cause = error.source();
        }

        text
    }
}

pub fn requested(lookup: impl Fn(&str) -> Option<OsString>) -> Option<(PathBuf, String)> {
    let dir = lookup(DIR_VARIABLE).filter(|dir| !dir.is_empty())?;
    let suite = lookup(SUITE_VARIABLE)
        .and_then(|suite| suite.into_string().ok())
        .filter(|suite| !suite.is_empty())
        .unwrap_or_else(|| "all".to_owned());

    Some((PathBuf::from(dir), suite))
}

pub fn steps(suite: &str) -> Option<Vec<Step>> {
    if suite == "all" {
        return Some(SUITES.iter().flat_map(|(_, steps)| steps()).collect());
    }

    SUITES
        .iter()
        .chain(ARCH_SUITES.iter())
        .chain(SYSTEMD_SUITES.iter())
        .chain(HELD_SUITES.iter())
        .find(|(name, _)| *name == suite)
        .map(|(_, steps)| steps())
}

/// Installs the suite the environment names into the folder it names,
/// nothing without a folder. Before the window reads the queue, which a
/// suite may hold.
///
/// # Errors
///
/// The name of a suite that does not exist, or a queue it cannot hold.
pub fn install_from_env(ctx: &Context, queue: Option<&Path>) -> Result<(), SelftestError> {
    requested(|key| std::env::var_os(key))
        .map_or(Ok(()), |(dir, suite)| install(ctx, dir, &suite, queue))
}

/// A suite of [`HELD_SUITES`] holds the queue at `queue` from here on.
fn install(
    ctx: &Context,
    dir: PathBuf,
    suite: &str,
    queue: Option<&Path>,
) -> Result<(), SelftestError> {
    let steps = steps(suite).ok_or_else(|| SelftestError::NoSuite(suite.to_owned()))?;
    if let Some(file) = queue.filter(|_| HELD_SUITES.iter().any(|(name, _)| *name == suite)) {
        let lock =
            crate::queue::lock(file).map_err(|error| SelftestError::Queue(Arc::new(error)))?;

        ctx.data_mut(|data| data.insert_temp(queue_lock(), Arc::new(lock)));
    }

    ctx.enable_accesskit();
    ctx.add_plugin(Runner::new(steps, dir, PATIENCE));
    Ok(())
}

fn save(path: &Path, image: &egui::ColorImage) -> Result<(), SelftestError> {
    let [width, height] = image.resolution();
    let width = u32::try_from(width).map_err(SelftestError::ShotSize)?;
    let height = u32::try_from(height).map_err(SelftestError::ShotSize)?;

    image::save_buffer(path, image.as_raw(), width, height, image::ColorType::Rgba8).map_err(
        |error| SelftestError::Save {
            path: path.to_owned(),
            source: Arc::new(error),
        },
    )
}

fn queue_lock() -> Id {
    Id::unique("toolbox_gui::selftest::queue_lock")
}

fn release_queue(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<Arc<File>>(queue_lock()));
}
