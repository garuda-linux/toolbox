//! Downloads what a plan installs before it removes anything. pacman
//! resolves against a view of its database that lacks what will go, as
//! `checkupdates` resolves against one of its own.

use std::io;
use std::path::Path;

use toolbox_fs::absent_as_none;
use toolbox_plan::procedure::STAYING_PACKAGES;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{PACMAN_LOCAL, PackageName, installed_package};

use crate::secure;

/// The repositories' databases, relative to `/`.
const PACMAN_SYNC: &str = "var/lib/pacman/sync";

/// Runs `download` while the view without `leaving` stands.
///
/// # Errors
///
/// When the view cannot be built. Nothing was downloaded then.
pub(super) fn without(
    root: &Path,
    leaving: &[PackageName],
    download: impl FnOnce() -> Outcome,
) -> io::Result<Outcome> {
    let outcome = link_staying(root, leaving).map(|()| download());

    if let Err(error) = remove_view(root) {
        tracing::warn!("/{STAYING_PACKAGES} stays: {error}");
    }

    outcome
}

/// Links the database entry of every installed package but `leaving`.
fn link_staying(root: &Path, leaving: &[PackageName]) -> io::Result<()> {
    remove_view(root)?;

    let view = secure::create_dirs(root, Path::new(STAYING_PACKAGES))?;
    rustix::fs::symlinkat(root.join(PACMAN_SYNC), &view, "sync")?;

    let staying = secure::create_dirs(root, &Path::new(STAYING_PACKAGES).join("local"))?;
    let installed = root.join(PACMAN_LOCAL);

    for entry in secure::entries(&secure::open_dir(root, Path::new(PACMAN_LOCAL))?)? {
        let name = entry.to_str().map_err(io::Error::other)?;

        if !leaving
            .iter()
            .any(|package| installed_package(name) == Some(package.as_str()))
        {
            rustix::fs::symlinkat(installed.join(name), &staying, name)?;
        }
    }

    Ok(())
}

/// Also what a killed helper left. The links go, never what they name.
fn remove_view(root: &Path) -> io::Result<()> {
    absent_as_none(std::fs::remove_dir_all(root.join(STAYING_PACKAGES))).map(drop)
}
