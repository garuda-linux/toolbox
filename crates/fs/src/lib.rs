//! Replacing a file in one step: a temporary file beside the target,
//! written, synced and renamed over it, so a crash leaves the old file or the
//! whole new one. [`replace_at`] works below an open folder, so a symlink
//! swapped in for the folder cannot redirect the write. [`replace`] follows
//! links on the way.

#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicU64, Ordering};
use std::fs::File;
use std::io::{self, Read, Write as _};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The permission bits [`Permissions`] names, so callers need no rustix.
pub use rustix::fs::Mode;
use rustix::fs::{AtFlags, FileType, Gid, OFlags, Uid};
use rustix::io::Errno;

const NEW_FILE_FLAGS: OFlags = OFlags::WRONLY
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

const DIR_FLAGS: OFlags = OFlags::DIRECTORY
    .union(OFlags::RDONLY)
    .union(OFlags::CLOEXEC);

const PATH_FLAGS: OFlags = OFlags::DIRECTORY.union(OFlags::PATH).union(OFlags::CLOEXEC);

/// The content is never readable by more users than the result.
const PRIVATE_MODE: Mode = Mode::RUSR.union(Mode::WUSR);

/// A kept mode never carries set-id or sticky bits over to a new file.
pub const KEPT_BITS: Mode = Mode::RWXU.union(Mode::RWXG).union(Mode::RWXO);

/// Keeps two temporary names apart that read the same clock value.
static SERIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permissions {
    /// Exactly these bits, whatever the umask.
    Exactly(Mode),
    /// What the umask leaves of these bits, like a file an editor saves.
    Umask(Mode),
}

/// Whether an existing target keeps its mode. The permissions are the ones
/// a new file gets, and with `Set` every file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModeRule {
    Set(Permissions),
    KeepOr(Permissions),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub user: Uid,
    pub group: Gid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replace<'name> {
    mode: ModeRule,
    owner: Option<Owner>,
    backup: Option<&'name str>,
}

/// Whether a replace kept the old file under the backup name. `None` when
/// no backup was asked for or there was no old file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backup {
    Kept,
    None,
}

#[derive(Debug)]
pub struct Replaced {
    pub backup: Backup,
    /// The sync of the folder after the rename. Without it a crash may
    /// still bring back the old file.
    pub folder_sync: io::Result<()>,
}

impl<'name> Replace<'name> {
    #[must_use = "a replace is only described, nothing is written"]
    pub const fn new(permissions: Permissions) -> Self {
        Self {
            mode: ModeRule::Set(permissions),
            owner: None,
            backup: None,
        }
    }

    /// An existing target keeps its mode, the given one is for a new file.
    #[must_use = "a replace is only described, nothing is written"]
    pub const fn keeping_mode(mut self) -> Self {
        self.mode = match self.mode {
            ModeRule::Set(permissions) | ModeRule::KeepOr(permissions) => {
                ModeRule::KeepOr(permissions)
            }
        };
        self
    }

    #[must_use = "a replace is only described, nothing is written"]
    pub const fn owned_by(mut self, owner: Owner) -> Self {
        self.owner = Some(owner);
        self
    }

    /// The old file is hard linked under `backup` first, so the target
    /// never goes missing. A symlinked target is kept as that symlink.
    #[must_use = "a replace is only described, nothing is written"]
    pub const fn with_backup(mut self, backup: &'name str) -> Self {
        self.backup = Some(backup);
        self
    }
}

impl Replaced {
    /// # Errors
    ///
    /// When the folder could not be synced. The new file is in place.
    pub fn synced(self) -> io::Result<Backup> {
        self.folder_sync.map(|()| self.backup)
    }
}

/// A symlink at `name` is replaced itself, never followed.
///
/// # Errors
///
/// When the mode cannot be read, or writing, owning, linking or renaming
/// fails. The temporary file is removed again.
pub fn replace_at<Fd>(
    dir: Fd,
    name: &str,
    content: &[u8],
    how: &Replace<'_>,
) -> io::Result<Replaced>
where
    Fd: AsFd,
{
    let dir = dir.as_fd();
    let permissions = permissions(dir, name, how)?;
    let created = match permissions {
        Permissions::Exactly(_) => PRIVATE_MODE,
        Permissions::Umask(mode) => mode,
    };

    let temp = temp_name(name);
    let fd = rustix::fs::openat(dir, temp.as_str(), NEW_FILE_FLAGS, created)?;

    let result = fill(fd, content, permissions, how.owner)
        .and_then(|()| {
            how.backup
                .map_or(Ok(Backup::None), |backup| keep_old(dir, name, backup))
        })
        .and_then(|kept| {
            rustix::fs::renameat(dir, temp.as_str(), dir, name)?;
            Ok(kept)
        });

    let backup = match result {
        Ok(kept) => kept,
        Err(error) => {
            // Best effort: the error worth reporting is the write's.
            rustix::fs::unlinkat(dir, temp.as_str(), AtFlags::empty()).ok();
            return Err(error);
        }
    };

    Ok(Replaced {
        backup,
        folder_sync: rustix::fs::fsync(dir).map_err(io::Error::from),
    })
}

/// Links on the way to the folder are followed.
///
/// # Errors
///
/// When `path` has no file name that is text, a folder cannot be made or
/// opened, or the replace fails.
pub fn replace(path: &Path, content: &[u8], how: &Replace<'_>) -> io::Result<Replaced> {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: no file name", path.display()),
        ));
    };

    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    std::fs::create_dir_all(folder)?;

    // A folder the user may write but not read still takes the rename.
    // Only its sync then fails, which the caller hears.
    let dir: OwnedFd = match rustix::fs::open(folder, DIR_FLAGS, Mode::empty()) {
        Err(Errno::ACCESS) => rustix::fs::open(folder, PATH_FLAGS, Mode::empty())?,
        opened => opened?,
    };

    replace_at(&dir, name, content, how)
}

fn permissions(dir: BorrowedFd<'_>, name: &str, how: &Replace<'_>) -> io::Result<Permissions> {
    let new = match how.mode {
        ModeRule::Set(permissions) => return Ok(permissions),
        ModeRule::KeepOr(new) => new,
    };

    match rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink => Ok(new),
        Ok(stat) => Ok(Permissions::Exactly(
            Mode::from_raw_mode(stat.st_mode).intersection(KEPT_BITS),
        )),
        Err(Errno::NOENT) => Ok(new),
        Err(error) => Err(error.into()),
    }
}

fn fill(
    fd: OwnedFd,
    content: &[u8],
    permissions: Permissions,
    owner: Option<Owner>,
) -> io::Result<()> {
    // Before the mode, since a new owner clears set-id bits.
    if let Some(owner) = owner {
        rustix::fs::fchown(&fd, Some(owner.user), Some(owner.group))?;
    }

    // The umask (pkexec keeps the caller's) narrowed the creation mode.
    if let Permissions::Exactly(mode) = permissions {
        rustix::fs::fchmod(&fd, mode)?;
    }

    let mut file = File::from(fd);

    file.write_all(content)?;
    file.sync_all()
}

/// Hard links the current `name` to `backup` through a temporary name, so
/// an existing backup is replaced in one rename. A link never follows a
/// symlink.
fn keep_old(dir: BorrowedFd<'_>, name: &str, backup: &str) -> io::Result<Backup> {
    let temp = temp_name(backup);

    match rustix::fs::linkat(dir, name, dir, temp.as_str(), AtFlags::empty()) {
        Ok(()) => {}
        Err(Errno::NOENT) => return Ok(Backup::None),
        Err(error) => return Err(error.into()),
    }

    if let Err(error) = rustix::fs::renameat(dir, temp.as_str(), dir, backup) {
        rustix::fs::unlinkat(dir, temp.as_str(), AtFlags::empty()).ok();
        return Err(error.into());
    }

    Ok(Backup::Kept)
}

fn temp_name(name: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |age| age.as_nanos());

    format!(
        ".{name}.tmp-{}-{nanos}-{}",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    )
}

/// At most `limit` bytes of `reader`, `None` when it holds more. One byte
/// past the limit is read to tell the two apart, never more.
///
/// The buffer grows while it reads and frees what it outgrew unwiped, so a
/// secret goes through [`read_capped_secret`].
///
/// # Errors
///
/// When reading fails.
pub fn read_capped<B>(reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: Default + AsMut<Vec<u8>>,
{
    capped_into(B::default(), reader, limit)
}

/// [`read_capped`] into `limit + 1` bytes reserved before the first read.
///
/// The buffer never grows, so it leaves no freed copy of a prefix behind.
/// A `B` that wipes itself on drop then keeps the secret from lingering,
/// also when the read fails or runs past the limit.
///
/// # Errors
///
/// When the buffer cannot be reserved or reading fails.
pub fn read_capped_secret<B>(reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: Default + AsMut<Vec<u8>>,
{
    let mut content = B::default();
    content
        .as_mut()
        .try_reserve_exact(limit.saturating_add(1))?;

    capped_into(content, reader, limit)
}

fn capped_into<B>(mut content: B, reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: AsMut<Vec<u8>>,
{
    let cap = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    let read = reader.take(cap).read_to_end(content.as_mut())?;

    Ok((read <= limit).then_some(content))
}
