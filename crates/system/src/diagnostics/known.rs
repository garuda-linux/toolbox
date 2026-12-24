//! The names and serials an upload replaces.
//!
//! Read once at start, as the user: the kernel keeps most DMI serials for
//! root, and an unreadable one stays unknown.

#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use toolbox_config::Paths;
use toolbox_state::diagnostics::{Known, KnownUser};

use crate::host::{HostSource, SystemHost};

const SERIALS: [&str; 4] = [
    "product_serial",
    "board_serial",
    "chassis_serial",
    "chassis_asset_tag",
];

/// What vendors write where a serial belongs. Replacing it would hide
/// words in the rest of the report.
const FILLERS: [&str; 8] = [
    "to be filled by o.e.m.",
    "default string",
    "not specified",
    "not applicable",
    "system serial number",
    "chassis serial number",
    "base board serial number",
    "none",
];

/// Shortest serial worth replacing, so a `0` or `123` stays in the text.
const SHORTEST: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownRoots {
    pub dmi: PathBuf,
    pub hostname: PathBuf,
}

impl KnownRoots {
    #[must_use = "the paths are only computed, nothing is read"]
    pub(crate) fn system() -> Self {
        Self {
            dmi: PathBuf::from("/sys/class/dmi/id"),
            hostname: PathBuf::from("/proc/sys/kernel/hostname"),
        }
    }
}

fn known(roots: &KnownRoots, user: KnownUser, home: Option<&Path>) -> Known {
    let serials = SERIALS
        .iter()
        .filter_map(|name| first_line(&roots.dmi.join(name)))
        .filter(|serial| is_serial(serial))
        .collect();

    Known {
        user,
        host: first_line(&roots.hostname),
        home: home
            .filter(|home| home.is_absolute() && home != &Path::new("/"))
            .and_then(Path::to_str)
            .map(str::to_owned),
        serials,
    }
}

/// [`known`] below `roots` for the user the app runs as.
pub(crate) fn of_process(roots: &KnownRoots) -> Known {
    let user = user_of(&SystemHost::from_process());
    let paths = Paths::from_process();

    known(roots, user, paths.own_home())
}

fn user_of(host: &impl HostSource) -> KnownUser {
    match host.user() {
        Ok(user) => KnownUser::Named(user.as_str().to_owned()),
        Err(error) => {
            tracing::warn!("a shared report keeps the user's name: {error}");
            KnownUser::Unread
        }
    }
}

fn first_line(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path)
        .inspect_err(|error| tracing::debug!("{}: {error}", path.display()))
        .ok()?;

    let line = text.lines().next()?.trim();

    (!line.is_empty()).then(|| line.to_owned())
}

fn is_serial(value: &str) -> bool {
    value.len() >= SHORTEST && !FILLERS.contains(&value.to_ascii_lowercase().as_str())
}
