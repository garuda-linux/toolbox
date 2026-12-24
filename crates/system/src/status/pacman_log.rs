//! When pacman last finished a full system upgrade, from `/var/log/pacman.log`.

mod recent;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use jiff::{SignedDuration, Timestamp};
pub use recent::RecentLogSource;

use super::timestamp::parse_timestamp;
use crate::error::{MissingFactError, ProbeError, SourceError, from_io};

/// Relative to the root, so every reader of the log joins it to the root
/// it was given, and a test root holds its own copy.
pub const PACMAN_LOG: &str = "var/log/pacman.log";

/// The last upgrade is nearly always this close to the end. The log of an
/// old system has tens of megabytes.
const TAIL_BYTES: u64 = 64 * 1024;
/// How much more is read when the end holds no upgrade.
const WIDEN_BY: u64 = 4;

/// What pacman writes after every install, removal or upgrade that went
/// through. A failed transaction writes `transaction failed` instead.
const COMPLETED: &str = "[ALPM] transaction completed";
/// What `pacman -Su` writes before its transaction. A `pacman -U` of one
/// package or an install is no update of the system.
const UPGRADE: &str = "[PACMAN] starting full system upgrade";
/// What every pacman run writes first, so a transaction after it belongs
/// to another run.
const RUNNING: &str = "[PACMAN] Running ";

/// How far a clock that is set a little wrong may put an update ahead.
const AHEAD: SignedDuration = SignedDuration::from_hours(24);

pub trait UpdateLogSource: Send + Sync {
    /// The time the last full system upgrade completed its transaction,
    /// `None` when the log holds none.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] when the log is missing or not readable
    /// for the user, a failed [`ProbeError`] when reading it breaks off or
    /// the update lies in the future.
    fn last_update(&self) -> Result<Option<Timestamp>, ProbeError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacmanLog {
    path: PathBuf,
}

impl PacmanLog {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::new(Path::new("/").join(PACMAN_LOG))
    }

    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl UpdateLogSource for PacmanLog {
    /// The log is world readable on a stock system, so no password is
    /// asked. A closed `/var/log` reads as not available.
    fn last_update(&self) -> Result<Option<Timestamp>, ProbeError> {
        let mut file = open_log(&self.path)?;

        let last =
            last_in_tail(&mut file, TAIL_BYTES).map_err(|error| unreadable(&self.path, error))?;

        if last.is_some_and(|last| last.duration_since(Timestamp::now()) > AHEAD) {
            return Err(SourceError::Missing(MissingFactError::UpdateAhead {
                path: self.path.clone(),
            })
            .into());
        }

        Ok(last)
    }
}

/// Opens the log as a file. A folder opens fine, and what reading it gives
/// depends on the file system (tmpfs seeks to 0 and reads nothing, a "no
/// update"). A pipe is refused before the open, which would wait for a writer.
fn open_log(path: &Path) -> Result<File, ProbeError> {
    let kind = std::fs::metadata(path).map_err(|error| unreadable(path, error))?;

    if !kind.is_file() {
        return Err(ProbeError::Failed(SourceError::NotAFile {
            path: path.to_path_buf(),
        }));
    }

    File::open(path).map_err(|error| unreadable(path, error))
}

/// The reader of the whole lines in the last bytes of a log `length` bytes
/// long, from the line that holds `start` on.
fn whole_lines<L>(log: &mut L, length: u64, start: u64) -> io::Result<BufReader<io::Take<&mut L>>>
where
    L: Read + Seek,
{
    // One byte early: the line that is skipped is then only a line
    // break when the window starts at a line.
    log.seek(SeekFrom::Start(start.saturating_sub(1)))?;

    let mut tail = BufReader::new(log.by_ref().take(length - start.saturating_sub(1)));

    if start > 0 {
        tail.skip_until(b'\n')?;
    }

    Ok(tail)
}

/// The last `window` bytes of `log` from the first whole line on, as
/// lossy UTF-8: scriptlets print anything.
pub fn tail_text<L>(log: &mut L, window: u64) -> io::Result<String>
where
    L: Read + Seek,
{
    let length = log.seek(SeekFrom::End(0))?;
    let start = length.saturating_sub(window);

    let mut bytes = Vec::new();
    whole_lines(log, length, start)?.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn last_in_tail<L>(log: &mut L, window: u64) -> io::Result<Option<Timestamp>>
where
    L: Read + Seek,
{
    let length = log.seek(SeekFrom::End(0))?;
    let mut window = window.max(1);

    loop {
        let start = length.saturating_sub(window);
        let last = last_completed(whole_lines(log, length, start)?)?;

        if last.is_some() || start == 0 {
            return Ok(last);
        }

        window = window.saturating_mul(WIDEN_BY);
    }
}

/// Lines are read as lossy UTF-8: scriptlets print anything, and one bad
/// byte must not hide the lines after it. Lines whose timestamp cannot be
/// read are skipped.
fn last_completed<R>(log: R) -> io::Result<Option<Timestamp>>
where
    R: BufRead,
{
    let mut last = None;
    let mut upgrading = false;

    for line in log.split(b'\n') {
        let line = line?;
        let text = String::from_utf8_lossy(&line);
        let Some((stamp, message)) = stamped(&text) else {
            continue;
        };

        match message {
            UPGRADE => upgrading = true,
            COMPLETED if upgrading => {
                upgrading = false;
                last = parse_timestamp(stamp).or(last);
            }
            other if other.starts_with(RUNNING) => upgrading = false,
            _ => {}
        }
    }

    Ok(last)
}

/// `[timestamp] message`, the message trimmed.
fn stamped(line: &str) -> Option<(&str, &str)> {
    let (stamp, message) = line.strip_prefix('[')?.split_once(']')?;

    Some((stamp, message.trim()))
}

fn unreadable(path: &Path, error: io::Error) -> ProbeError {
    if error.kind() == io::ErrorKind::PermissionDenied {
        tracing::info!("{}: {error}", path.display());
        ProbeError::Unavailable
    } else {
        from_io(path.display(), error)
    }
}
