//! The units each installed package brings, from the file lists of the
//! local database.
//!
//! libalpm would build a list of every file of the system for this. The
//! lists are searched as text instead, and a package that did not change
//! is not read again.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;
use std::time::SystemTime;
use std::{fs, io};

use parking_lot::Mutex;
use toolbox_plan::{PackageName, UnitName, installed_package};
use toolbox_state::packages::UnitOwners;

use crate::error::ProbeError;
use crate::files;

/// Follows the end of a line of the list, which names paths without the
/// first slash.
const UNITS: &str = "\nusr/lib/systemd/";

/// What the last read found, by the folder of the package.
#[derive(Debug, Default)]
pub(super) struct UnitFilesCache {
    last: Mutex<HashMap<OsString, Listed>>,
}

/// The units of one package, as its list named them at `modified`.
#[derive(Clone, Debug)]
struct Listed {
    modified: SystemTime,
    system: Vec<UnitName>,
    user: Vec<UnitName>,
}

impl UnitFilesCache {
    /// The owners of the units, from `local`, the folder of the local
    /// database. A list that cannot be read leaves its package out, so a
    /// removal of the package does not switch its units off.
    pub fn read(&self, local: &Path) -> Result<UnitOwners, ProbeError> {
        let entries = files::entries(local)?;
        let known = core::mem::take(&mut *self.last.lock());
        let mut owners = UnitOwners::default();
        let mut now = HashMap::new();

        for entry in entries {
            let folder = entry.file_name();
            let Some(package) = folder
                .to_str()
                .and_then(installed_package)
                .and_then(|name| PackageName::new(name).ok())
            else {
                continue;
            };

            let path = entry.path().join("files");
            let listed = match listed(&path, known.get(&folder)) {
                Ok(listed) => listed,
                Err(error) => {
                    if error.kind() != io::ErrorKind::NotFound {
                        tracing::debug!("the units of {package} are unknown: {error}");
                    }

                    continue;
                }
            };

            let owned = |units: &[UnitName]| {
                units
                    .iter()
                    .map(|unit| (unit.clone(), package.clone()))
                    .collect::<Vec<_>>()
            };

            owners.system.extend(owned(&listed.system));
            owners.user.extend(owned(&listed.user));
            now.insert(folder, listed);
        }

        *self.last.lock() = now;
        Ok(owners)
    }
}

/// The units of the list at `path`, from `known` when it did not change.
fn listed(path: &Path, known: Option<&Listed>) -> io::Result<Listed> {
    let modified = fs::metadata(path)?.modified()?;
    if let Some(known) = known
        && known.modified == modified
    {
        return Ok(known.clone());
    }

    let (system, user) = units(&toolbox_plan::lines::lossy(fs::read(path)?));
    Ok(Listed {
        modified,
        system,
        user,
    })
}

/// The system and the user units a file list names.
fn units(list: &str) -> (Vec<UnitName>, Vec<UnitName>) {
    let of = |folder: &str| {
        list.match_indices(UNITS)
            .filter_map(|(at, found)| list.get(at + found.len()..)?.lines().next())
            .filter_map(|path| path.strip_prefix(folder))
            .filter(|name| !name.contains('/'))
            .filter_map(|name| UnitName::new(name).ok())
            .collect()
    };

    (of("system/"), of("user/"))
}
