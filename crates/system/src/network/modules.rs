//! Kernel modules from files: `/proc/modules` for what is loaded,
//! `modules.dep` of the running kernel for what can be loaded, and the
//! modprobe folders for what is blacklisted.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs::DirEntry;
use std::io;
use std::path::{Path, PathBuf};

use toolbox_plan::{MODPROBE_BLACKLIST, blacklist_entry};
use toolbox_state::network::{BlacklistEntry, ModuleFacts, loaded_modules, network_modules};
use toolbox_text::plain;

use crate::error::{ProbeError, SourceError, from_io};
use crate::files;
use crate::kernels::{MODULES, running_release};

const PROC_MODULES: &str = "proc/modules";
const MODULES_DEP: &str = "modules.dep";

/// Where modprobe reads its configuration, first match first.
const MODPROBE_FOLDERS: [&str; 3] = ["etc/modprobe.d", "run/modprobe.d", "usr/lib/modprobe.d"];
const CONF: &str = "conf";

pub trait ModuleSource: Send + Sync {
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/proc/modules`,
    /// a failed [`ProbeError`] when a file that exists cannot be read.
    fn facts(&self) -> Result<ModuleFacts, ProbeError>;
}

/// [`ModuleSource`] from the files below a root folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemModules {
    root: PathBuf,
}

impl SystemModules {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::new("/")
    }

    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `modules.dep` of the running kernel. `None` once an update removed
    /// that kernel's folder: until the restart nothing can be loaded
    /// anyway. A release that names no folder reads no file either.
    fn modules_dep(&self) -> Result<Option<String>, ProbeError> {
        let release = match running_release(&self.root) {
            Ok(release) => release,
            Err(ProbeError::Failed(
                SourceError::Invalid { what: _, error: _ } | SourceError::Missing(_),
            )) => {
                return Ok(None);
            }
            Err(error) => return Err(error),
        };

        files::read_optional(
            &self
                .root
                .join(MODULES)
                .join(release.as_str())
                .join(MODULES_DEP),
        )
    }

    fn blacklists(&self) -> Result<Vec<BlacklistEntry>, ProbeError> {
        let mut seen = BTreeSet::new();
        let mut entries = Vec::new();

        for folder in MODPROBE_FOLDERS {
            for file in conf_files(&self.root.join(folder))? {
                // modprobe reads one file per name, from the first folder.
                if !seen.insert(file.file_name().map(ToOwned::to_owned)) {
                    continue;
                }

                let shown = self.shown_path(&file);
                let own = shown.trim_start_matches('/') == MODPROBE_BLACKLIST;
                let text = match files::read_lossy(&file) {
                    Ok(text) => text,
                    // A file can vanish between the listing and the read.
                    Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => return Err(from_io(file.display(), error)),
                };

                entries.extend(text.lines().filter_map(blacklist_entry).map(|module| {
                    BlacklistEntry {
                        module,
                        file: plain(&shown),
                        own,
                    }
                }));
            }
        }

        Ok(entries)
    }

    fn shown_path(&self, file: &Path) -> String {
        let relative = file.strip_prefix(&self.root).unwrap_or(file);

        format!("/{}", relative.display())
    }
}

impl ModuleSource for SystemModules {
    fn facts(&self) -> Result<ModuleFacts, ProbeError> {
        let loaded = files::read(&self.root.join(PROC_MODULES))?;
        let modules_dep = self.modules_dep()?;

        Ok(ModuleFacts {
            loaded: loaded_modules(&loaded),
            modules: modules_dep
                .as_deref()
                .map(network_modules)
                .unwrap_or_default(),
            blacklists: self.blacklists()?,
        })
    }
}

/// A missing folder has none.
fn conf_files(folder: &Path) -> Result<Vec<PathBuf>, ProbeError> {
    let entries = match files::entries(folder) {
        Err(ProbeError::Unavailable) => return Ok(Vec::new()),
        read => read?,
    };

    let mut found: Vec<PathBuf> = entries
        .iter()
        .map(DirEntry::path)
        .filter(|path| path.extension().is_some_and(|extension| extension == CONF))
        .collect();

    found.sort();
    Ok(found)
}
