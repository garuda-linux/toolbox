//! The enabled instances of template units. `systemctl list-unit-files` and
//! systemd1's `ListUnitFiles` name files only, and an instance such as
//! `getty@tty1.service` is a link to the file of its template.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use toolbox_config::Paths;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::packages::template_of;
use toolbox_state::services::SYSTEM_UNIT_FOLDER;

use crate::names;

/// The endings of the folders `systemctl enable` puts its links in.
const LINK_FOLDERS: [&str; 3] = ["wants", "requires", "upholds"];

/// Where `systemctl enable` links the units of `scope`. A link in `/run` is
/// gone after a restart, so it does not count.
pub fn link_roots(scope: UnitScope) -> Vec<PathBuf> {
    match scope {
        UnitScope::System => vec![PathBuf::from(SYSTEM_UNIT_FOLDER)],
        UnitScope::User => vec![
            Paths::from_process().config_home().join("systemd/user"),
            PathBuf::from("/etc/systemd/user"),
        ],
    }
}

/// The units whose own file lies in `folder`. A link there is the mask or the
/// file of another folder.
pub fn own_files(folder: &Path) -> BTreeSet<UnitName> {
    entries(folder)
        .into_iter()
        .filter(|path| path.is_file() && !path.is_symlink())
        .filter_map(|path| names::one(path.file_name()?.to_str()?))
        .collect()
}

/// The instances another unit starts through a link below `roots`.
pub fn linked_instances(roots: &[PathBuf]) -> BTreeSet<UnitName> {
    links(roots)
        .filter_map(|link| names::one(link.file_name()?.to_str()?))
        .filter(|unit| template_of(unit).is_some_and(|template| template != *unit))
        .collect()
}

/// The links below `roots` whose name `wanted` takes and that lead nowhere,
/// as the unit file was deleted while it was enabled. systemd lists none of
/// them.
pub fn dead_links(roots: &[PathBuf], wanted: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    links(roots)
        .filter(|link| {
            link.file_name()
                .and_then(OsStr::to_str)
                .is_some_and(&wanted)
        })
        .filter(|link| link.is_symlink() && matches!(link.try_exists(), Ok(false)))
        .collect()
}

/// What is in the folders `systemctl enable` links into.
fn links(roots: &[PathBuf]) -> impl Iterator<Item = PathBuf> {
    roots
        .iter()
        .flat_map(|root| entries(root))
        .filter(|folder| {
            folder
                .extension()
                .is_some_and(|kind| LINK_FOLDERS.iter().any(|known| kind == *known))
        })
        .flat_map(|folder| entries(&folder))
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    match folder.read_dir() {
        Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                tracing::debug!("{} was not read: {error}", folder.display());
            }

            Vec::new()
        }
    }
}
