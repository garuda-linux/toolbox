//! The Packages page's reads through libalpm: the index of every package
//! and the details of one.

use std::collections::BTreeMap;
use std::sync::Arc;

use alpm::{AlpmList, Dep, PackageReason, Pkg, SigLevel};
use toolbox_plan::PackageName;
use toolbox_state::packages::{
    IndexEntry, InstallReason, Installed, InstalledDetails, LocalNode, OptionalDependency, Origin,
    PackageDetails, PackageIndex,
};
use toolbox_state::parts::UnreadRepositories;
use toolbox_text::OutsideText;

use super::pacman_conf::PacmanConf;
use super::sync::SyncRead;
use super::{Libalpm, description, failed, open, open_local, size};
use crate::error::{ProbeError, Subject};

pub trait PackageIndexSource: Send + Sync {
    /// Every package the sync databases offer and every installed one,
    /// sorted by name, with the installed packages' dependency graph.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager or without a
    /// configured repository, a failed [`ProbeError`] when the local
    /// database cannot be read.
    fn index(&self) -> Result<PackageIndex, ProbeError>;

    /// One package, from the local database when it is installed, else
    /// from the first repository that offers it. `None` when neither has
    /// it.
    ///
    /// # Errors
    ///
    /// As [`PackageIndexSource::index`].
    fn details(&self, package: &PackageName) -> Result<Option<PackageDetails>, ProbeError>;
}

/// What the index keeps of an installed package until it is matched
/// against the offered ones.
struct LocalFacts {
    installed: Installed,
    description: OutsideText,
    size: u64,
}

impl Libalpm {
    /// Every installed package with its version and why it is there, read
    /// from the local database alone.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager, a failed
    /// [`ProbeError`] when the local database cannot be read.
    pub fn installed_versions(&self) -> Result<BTreeMap<PackageName, Installed>, ProbeError> {
        let handle = open_local(&self.conf()?)?;

        Ok(handle
            .localdb()
            .pkgs()
            .iter()
            .filter_map(|package| {
                let name = PackageName::new(package.name()).ok()?;

                Some((name, version_and_reason(package)))
            })
            .collect())
    }

    /// The offered packages. Without one readable database every repository
    /// of `conf` is unread, as the installed packages are known all the same.
    fn synced(&self, conf: &PacmanConf) -> Arc<SyncRead> {
        self.sync.read(conf, || open(conf)).unwrap_or_else(|error| {
            tracing::warn!("no package database could be read: {error}");
            Arc::new(SyncRead {
                unread: UnreadRepositories(conf.repos.clone()),
                ..SyncRead::default()
            })
        })
    }
}

impl PackageIndexSource for Libalpm {
    fn index(&self) -> Result<PackageIndex, ProbeError> {
        let conf = self.conf()?;

        if conf.repos.is_empty() {
            return Err(ProbeError::Unavailable);
        }

        let handle = open_local(&conf)?;
        let sync = self.synced(&conf);
        let mut local = Vec::new();
        let mut facts = BTreeMap::new();

        for package in handle.localdb().pkgs() {
            let Some(node) = local_node(package) else {
                continue;
            };

            let name = node.name.clone();
            local.push(node);
            facts.insert(
                name,
                LocalFacts {
                    installed: version_and_reason(package),
                    description: description(package),
                    size: size(package),
                },
            );
        }

        let mut entries: Vec<IndexEntry> = sync
            .entries
            .iter()
            .map(|offered| {
                let mut entry = offered.clone();
                if let Some(found) = facts.remove(&entry.name) {
                    entry.size = found.size;
                    entry.installed = Some(found.installed);
                }

                entry
            })
            .collect();

        entries.extend(facts.into_iter().map(|(name, found)| IndexEntry {
            name,
            description: found.description,
            version: found.installed.version.clone(),
            origin: unoffered(&sync),
            size: found.size,
            installed: Some(found.installed),
        }));
        entries.sort_by(|left, right| left.name.cmp(&right.name));

        Ok(PackageIndex {
            entries,
            local,
            unread: sync.unread.clone(),
        })
    }

    /// The cached sync read names the repository and version, so only a
    /// package that is not installed opens one sync database, its own.
    fn details(&self, package: &PackageName) -> Result<Option<PackageDetails>, ProbeError> {
        let conf = self.conf()?;
        let handle = open_local(&conf)?;
        let sync = self.synced(&conf);
        let offered = sync.entries.iter().find(|entry| entry.name == *package);
        let name = package.as_str();
        let local = handle.localdb().pkg(name).ok();

        let shown: &Pkg = match (local, offered.map(|entry| &entry.origin)) {
            (Some(installed), _) => installed,
            (None, Some(Origin::Repository(repo))) => handle
                .register_syncdb(repo.as_str(), SigLevel::NONE)
                .and_then(|db| db.pkg(name))
                .map_err(failed(|| Subject::Data(repo.clone())))?,
            (None, _) => return Ok(None),
        };

        let (origin, version) = offered.map_or_else(
            || (unoffered(&sync), shown.version().to_string()),
            |entry| (entry.origin.clone(), entry.version.clone()),
        );

        Ok(Some(PackageDetails {
            name: package.clone(),
            description: description(shown),
            version,
            origin,
            size: size(shown),
            url: shown.url().map(toolbox_text::plain),
            licenses: shown.licenses().iter().map(toolbox_text::plain).collect(),
            groups: shown.groups().iter().map(toolbox_text::plain).collect(),
            depends: strings(shown.depends()),
            optional: shown
                .optdepends()
                .iter()
                // A name no package can have links to nothing.
                .filter_map(|dep| {
                    Some(OptionalDependency {
                        name: PackageName::new(dep.name()).ok()?,
                        reason: toolbox_text::plain(dep.desc().unwrap_or_default()),
                    })
                })
                .collect(),
            required_by: local
                .map(|installed| {
                    installed
                        .required_by()
                        .iter()
                        .map(toolbox_text::plain)
                        .collect()
                })
                .unwrap_or_default(),
            provides: strings(shown.provides()),
            conflicts: strings(shown.conflicts()),
            replaces: strings(shown.replaces()),
            installed: local.map(|installed| installed_details(installed)),
        }))
    }
}

/// The origin of an installed package `sync` does not offer. Without every
/// repository read, one of the others may.
const fn unoffered(sync: &SyncRead) -> Origin {
    if sync.unread.0.is_empty() {
        Origin::Foreign
    } else {
        Origin::Unread
    }
}

fn version_and_reason(package: &Pkg) -> Installed {
    Installed {
        version: package.version().to_string(),
        reason: reason(package.reason()),
    }
}

fn installed_details(package: &Pkg) -> InstalledDetails {
    InstalledDetails {
        version: package.version().to_string(),
        reason: reason(package.reason()),
        date: package
            .install_date()
            .and_then(|seconds| jiff::Timestamp::from_second(seconds).ok()),
        files: package
            .files()
            .files()
            .iter()
            .map(|file| toolbox_text::plain(&format!("/{}", String::from_utf8_lossy(file.name()))))
            .collect(),
    }
}

/// `None` for a name that is no `PackageName`, which no removal can name.
pub(super) fn local_node(package: &Pkg) -> Option<LocalNode> {
    Some(LocalNode {
        name: PackageName::new(package.name()).ok()?,
        depends: strings(package.depends()),
        provides: strings(package.provides()),
        optional: package
            .optdepends()
            .iter()
            .map(|dep| dep.name().to_owned())
            .collect(),
        reason: reason(package.reason()),
    })
}

fn strings(dependencies: AlpmList<&Dep>) -> Vec<String> {
    dependencies.iter().map(ToString::to_string).collect()
}

const fn reason(reason: PackageReason) -> InstallReason {
    match reason {
        PackageReason::Explicit => InstallReason::Explicit,
        PackageReason::Depend => InstallReason::Dependency,
    }
}
