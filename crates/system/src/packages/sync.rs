//! One read of the sync databases, kept until a database file changes.
//! libalpm unpacks a whole database to list it, which takes far longer
//! than anything else the snapshot probes do, and the files only change
//! with `pacman -Sy`.

use core::borrow::Borrow;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use alpm::{Alpm, Db, SigLevel};
use jiff::Timestamp;
use parking_lot::Mutex;
use toolbox_plan::PackageName;
use toolbox_state::kernels::RepoPackage;
use toolbox_state::packages::{IndexEntry, OfferedLinks, Origin};
use toolbox_state::parts::{SyncPackages, UnreadRepositories};

use super::links::{self, Node};
use super::pacman_conf::PacmanConf;
use super::{LINUX, description, failed, size};
use crate::error::{ProbeError, SourceError, Subject};
use crate::files;

/// What tar writes at least, so an empty repository has a database of
/// this many zeros when nothing compresses it.
const TAR_RECORD: u64 = 10_240;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct SyncRead {
    pub offered: SyncPackages,
    /// The packages whose name starts with `linux`, repositories in the
    /// order of `pacman.conf`, names sorted within one, as `pacman -Ss`
    /// lists them.
    pub linux: Vec<RepoPackage>,
    /// Every offered package once, from the first repository that has
    /// it, not yet matched against the installed ones.
    pub entries: Vec<IndexEntry>,
    pub links: Arc<OfferedLinks>,
    /// What the links were made of, for the conflicts with the installed
    /// packages.
    pub nodes: Vec<Node>,
    /// The configured repositories without a database, or with one that
    /// cannot be read. Their packages are in no field above.
    pub unread: UnreadRepositories,
}

/// A configured repository and its synced database file, `None` without
/// one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Database {
    repo: String,
    file: Option<DatabaseFile>,
}

/// What tells a new download from the old one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DatabaseFile {
    modified: Option<Timestamp>,
    size: u64,
}

#[derive(Debug, Default)]
pub(super) struct SyncCache {
    last: Mutex<Option<(Vec<Database>, Arc<SyncRead>)>>,
}

impl SyncCache {
    /// The packages of the databases `conf` names, read again only when a
    /// database file changed. Probes that ask at the same time wait for
    /// one read instead of starting their own. `handle` is called only when
    /// the kept read is out of date, so a reused read opens nothing.
    pub fn read<H>(
        &self,
        conf: &PacmanConf,
        handle: impl FnOnce() -> Result<H, ProbeError>,
    ) -> Result<Arc<SyncRead>, ProbeError>
    where
        H: Borrow<Alpm>,
    {
        let sync = conf.db_path.join("sync");
        let synced: Vec<Database> = conf
            .repos
            .iter()
            .map(|repo| Database {
                repo: repo.clone(),
                file: database_file(&sync, repo),
            })
            .collect();

        if synced.iter().all(|database| database.file.is_none()) {
            return Err(ProbeError::Unavailable);
        }

        let mut last = self.last.lock();

        if let Some((_, read)) = last.as_ref().filter(|(databases, _)| *databases == synced) {
            return Ok(Arc::clone(read));
        }

        let read = Arc::new(read(handle()?.borrow(), &synced)?);

        *last = Some((synced, Arc::clone(&read)));
        drop(last);
        Ok(read)
    }
}

fn database_path(sync: &Path, repo: &str) -> PathBuf {
    sync.join(format!("{repo}.db"))
}

/// Refuses a database that is a pipe or a folder, before pacman opens it
/// and waits for a writer that never comes.
///
/// # Errors
///
/// [`SourceError::NotAFile`] for the first such database.
pub(super) fn refuse_non_files(conf: &PacmanConf) -> Result<(), ProbeError> {
    let sync = conf.db_path.join("sync");

    conf.repos
        .iter()
        .map(|repo| database_path(&sync, repo))
        .find(|path| std::fs::metadata(path).is_ok_and(|kind| !kind.is_file()))
        .map_or(Ok(()), |path| {
            Err(ProbeError::Failed(SourceError::NotAFile { path }))
        })
}

fn database_file(sync: &Path, repo: &str) -> Option<DatabaseFile> {
    let path = database_path(sync, repo);
    let metadata = files::present(&path, std::fs::metadata(&path))?;

    metadata.is_file().then(|| DatabaseFile {
        modified: metadata
            .modified()
            .ok()
            .and_then(|time| Timestamp::try_from(time).ok()),
        size: metadata.len(),
    })
}

/// The database, once libalpm could list it.
fn opened<'handle>(handle: &'handle Alpm, database: &Database) -> Result<&'handle Db, alpm::Error> {
    let Some(file) = &database.file else {
        return Err(alpm::Error::DbNotFound);
    };

    // Signatures matter when pacman installs from the database. To
    // read it, one whose key is not trusted here will do.
    let db = handle.register_syncdb(database.repo.as_str(), SigLevel::NONE)?;
    db.is_valid()?;

    // A broken or cut file lists nothing, as an empty repository does.
    // libalpm's error tells them apart, but for a file a full or failed
    // disk left without a byte written.
    if db.pkgs().is_empty() {
        let error = handle.last_error();

        if !error.ok() {
            return Err(error);
        }

        let path = database_path(&Path::new(handle.dbpath()).join("sync"), &database.repo);
        if file.size == 0 || (file.size > TAR_RECORD && starts_with_zero(&path).unwrap_or(true)) {
            return Err(alpm::Error::DbInvalid);
        }
    }

    Ok(db)
}

fn starts_with_zero(path: &Path) -> io::Result<bool> {
    let mut first = [0];
    File::open(path)?.read_exact(&mut first)?;
    Ok(first == [0])
}

/// # Errors
///
/// A failed [`ProbeError`] when none of the databases can be read.
fn read(handle: &Alpm, synced: &[Database]) -> Result<SyncRead, ProbeError> {
    let mut offered = BTreeSet::new();
    let mut linux = Vec::new();
    let mut entries = Vec::new();
    let mut nodes = Vec::new();
    let mut unread = Vec::new();
    let mut broken = None;

    for database in synced {
        let repo = database.repo.as_str();
        let db = match opened(handle, database) {
            Ok(db) => db,
            Err(error) => {
                tracing::warn!("the database of {repo} could not be read: {error}");
                unread.push(repo.to_owned());
                broken = Some((repo, error));
                continue;
            }
        };

        let mut kernels = Vec::new();

        for package in db.pkgs() {
            let Ok(name) = PackageName::new(package.name()) else {
                tracing::debug!("skipped the package name {}", package.name());
                continue;
            };

            if name.as_str().starts_with(LINUX) {
                kernels.push(RepoPackage {
                    repo: repo.to_owned(),
                    name: name.clone(),
                    version: package.version().to_string(),
                    description: description(package),
                });
            }

            // pacman installs from the first repository that has a name.
            if offered.insert(name.clone()) {
                nodes.extend(Node::of(package));
                entries.push(IndexEntry {
                    name,
                    description: description(package),
                    version: package.version().to_string(),
                    origin: Origin::Repository(repo.to_owned()),
                    size: size(package),
                    installed: None,
                });
            }
        }

        kernels.sort_by(|left, right| left.name.cmp(&right.name));
        linux.extend(kernels);
    }

    if unread.len() == synced.len()
        && let Some((repo, error)) = broken
    {
        return Err(failed(|| Subject::Data(repo.to_owned()))(error));
    }

    Ok(SyncRead {
        offered: SyncPackages(offered),
        linux,
        entries,
        links: Arc::new(links::offered(&nodes)),
        nodes,
        unread: UnreadRepositories(unread),
    })
}
