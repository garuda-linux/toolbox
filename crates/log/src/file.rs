//! The size-rotated log file behind the tracing subscriber.
//!
//! One `FileLogger` owns its file: every write takes the sink lock, and
//! rotation runs under that same lock, so no second writer can interleave
//! a rename with a line. The window and a command line may append to the
//! same path, so the file's own size decides a rotation, and a logger whose
//! file another process rotated away opens the new one.

use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::Instant;

use jiff::Timestamp;
use parking_lot::Mutex;

use crate::format::{Style, format_record};
use crate::report::report;
use crate::terminal::echo;

const MAX_SIZE: u64 = 5 * 1024 * 1024;
/// Rotated files kept next to the current one (`.1` is the newest).
const KEEP: u32 = 3;

/// A sink that could not be opened is tried again this much later: a
/// state folder that appears after the start still gets its log, and a
/// broken one does not cost an open per line.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Lines kept while no file is open, so early startup notes survive until
/// the single-instance claim. Bounded, oldest goes first.
const BUFFERED_LINES: usize = 1000;

pub struct FileLogger {
    retry_after: Duration,
    // One lock for the path and the file: two locks taken in different
    // orders by `open_file` and `write_line` could deadlock.
    state: Mutex<Phase>,
    /// A command line prints its own answer, its log stays in the file.
    quiet: AtomicBool,
    /// `GARUDA_TOOLBOX_LOG` asks for the log, so the terminal gets all the
    /// filter passes. Else only warnings and errors, the rest is noise
    /// for whoever started the window.
    all: AtomicBool,
}

enum Phase {
    /// Until `open_file`.
    Buffering(VecDeque<String>),
    /// No file will ever open, so nothing is buffered either.
    StderrOnly,
    File {
        path: PathBuf,
        // Apart from `path`, so a line can reopen the file while it reads
        // the path without copying it.
        output: Output,
    },
}

struct Output {
    sink: Option<File>,
    failed: Option<Instant>,
    streak: Streak,
}

/// The log file did not open.
#[derive(Debug)]
pub struct CannotOpen {
    path: PathBuf,
    error: io::Error,
}

impl fmt::Display for CannotOpen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot open the log {}: {}",
            self.path.display(),
            self.error
        )
    }
}

impl core::error::Error for CannotOpen {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Where an open log stands, from one look at it per line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Another file is at the path now, or the open one cannot be read.
    Elsewhere,
    Full,
    Room,
}

/// A full disk fails every line, so only the first failure of a streak
/// reaches stderr.
#[derive(Default)]
struct Streak {
    failing: bool,
}

impl Streak {
    const fn failed(&mut self) -> bool {
        !core::mem::replace(&mut self.failing, true)
    }

    const fn recovered(&mut self) {
        self.failing = false;
    }
}

impl FileLogger {
    /// A logger with no file yet: lines are buffered in memory until
    /// [`Self::open_file`] runs after the single-instance claim.
    pub const fn buffered() -> Self {
        Self {
            retry_after: RETRY_AFTER,
            state: Mutex::new(Phase::Buffering(VecDeque::new())),
            quiet: AtomicBool::new(false),
            all: AtomicBool::new(false),
        }
    }

    /// Drops the buffered lines and buffers no more. Records still reach
    /// stderr. An open file stays open.
    pub fn stderr_only(&self) {
        let mut phase = self.state.lock();
        if matches!(*phase, Phase::Buffering(_)) {
            *phase = Phase::StderrOnly;
        }
    }

    /// # Errors
    ///
    /// [`CannotOpen`] for a file that did not open, for the caller to say
    /// in the form its output takes. Later lines try again.
    pub fn open_file(&self, path: &Path) -> Result<(), CannotOpen> {
        let mut phase = self.state.lock();

        let mut output = Output::closed();
        let opened = output.open(path).map_err(|error| {
            output.streak.failed();
            CannotOpen {
                path: path.to_owned(),
                error,
            }
        });

        if let Phase::Buffering(buffered) = &*phase {
            for line in buffered {
                output.write(line);
            }
        }

        *phase = Phase::File {
            path: path.to_owned(),
            output,
        };
        opened
    }

    pub fn emit(&self, level: log::Level, target: &str, message: &str) {
        let time = Timestamp::now();

        self.write_line(&format_record(time, level, target, message, Style::Plain));
        if self.echoes(level) {
            echo(time, level, target, message);
        }
    }

    pub fn quiet_terminal(&self) {
        self.quiet.store(true, Ordering::Relaxed);
    }

    pub fn echo_all(&self) {
        self.all.store(true, Ordering::Relaxed);
    }

    fn echoes(&self, level: log::Level) -> bool {
        !self.quiet.load(Ordering::Relaxed)
            && (level <= log::Level::Warn || self.all.load(Ordering::Relaxed))
    }

    fn write_line(&self, line: &str) {
        match &mut *self.state.lock() {
            Phase::StderrOnly => {}
            Phase::Buffering(buffered) => {
                if buffered.len() >= BUFFERED_LINES {
                    buffered.pop_front();
                }

                buffered.push_back(line.to_owned());
            }
            Phase::File { path, output } => output.append(path, line, self.retry_after),
        }
    }
}

impl Output {
    const fn closed() -> Self {
        Self {
            sink: None,
            failed: None,
            streak: Streak { failing: false },
        }
    }

    /// `line` at the end of the file at `path`, reopened when another
    /// process rotated it away and rotated when full.
    fn append(&mut self, path: &Path, line: &str, retry_after: Duration) {
        let mut stands = self.sink.as_ref().map(|log| standing(log, path));
        if stands == Some(Standing::Elsewhere) {
            self.reopen(path);
            stands = self.sink.as_ref().map(|log| standing(log, path));
        }

        match stands {
            Some(Standing::Full) => {
                self.sink = None;

                // A failed rotation leaves the full file in place, so it
                // waits like a failed open instead of trying on every line.
                if rotate(path) {
                    self.reopen(path);
                } else {
                    self.failed = Some(Instant::now());
                }
            }
            // Elsewhere here is the file just opened, moved at once. It
            // still takes the line.
            Some(Standing::Room | Standing::Elsewhere) => {}
            None => {
                if self
                    .failed
                    .is_none_or(|failed| failed.elapsed() >= retry_after)
                {
                    self.reopen(path);
                }
            }
        }

        self.write(line);
    }

    fn reopen(&mut self, path: &Path) {
        if let Err(error) = self.open(path)
            && self.streak.failed()
        {
            let problem = CannotOpen {
                path: path.to_owned(),
                error,
            };

            report(&problem.to_string());
        }
    }

    fn open(&mut self, path: &Path) -> io::Result<()> {
        match open_append(path) {
            Ok(sink) => {
                self.sink = Some(sink);
                self.failed = None;
                Ok(())
            }
            Err(error) => {
                self.sink = None;
                self.failed = Some(Instant::now());
                Err(error)
            }
        }
    }

    fn write(&mut self, line: &str) {
        // The failed open already started the streak and said so.
        let Some(sink) = self.sink.as_mut() else {
            return;
        };

        match sink.write_all(line.as_bytes()) {
            Ok(()) => self.streak.recovered(),
            Err(error) => {
                if self.streak.failed() {
                    report(&format!("cannot write the log: {error}"));
                }
            }
        }
    }
}

fn standing(log: &File, path: &Path) -> Standing {
    use std::os::unix::fs::MetadataExt as _;

    // toolbox-lint: allow(lost-read-error) This is the log itself, and the writer then opens the file anew.
    let Ok(open) = log.metadata() else {
        return Standing::Elsewhere;
    };

    let named = fs::symlink_metadata(path);
    if !named.is_ok_and(|named| open.dev() == named.dev() && open.ino() == named.ino()) {
        Standing::Elsewhere
    } else if open.len() >= MAX_SIZE {
        Standing::Full
    } else {
        Standing::Room
    }
}

/// Opens `path` to add to it, for its owner alone, creating it and its
/// folders. Anything else in its place is refused. A pipe put there in
/// between would wait for a reader without `NONBLOCK`.
///
/// # Errors
///
/// When a folder cannot be created or the file cannot be opened.
pub fn open_append(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};

    use rustix::fs::OFlags;

    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }

    if fs::symlink_metadata(path).is_ok_and(|meta| !meta.is_file()) {
        return Err(io::Error::other("it is no regular file"));
    }

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed())
        .open(path)?;

    // The umask or an older run may have left looser bits, and the log
    // holds paths and backtraces. Set through the open file, not the path.
    let looser = file
        .metadata()
        .is_ok_and(|meta| meta.permissions().mode() & 0o777 != 0o600);

    if looser && let Err(error) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
        report(&format!("cannot restrict {}: {error}", path.display()));
    }

    Ok(file)
}

/// `x.log` → `x.log.1` → … → `x.log.KEEP` (the oldest is dropped).
/// A logger has no channel for its own failures, so rename errors go to
/// stderr instead of vanishing. Missing older files are normal until the
/// history fills up. `false` when the current file stayed in place. A
/// failed older rename only costs history, the path is free all the same.
fn rotate(path: &Path) -> bool {
    let numbered = |n: u32| {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{n}"));
        PathBuf::from(name)
    };

    for n in (1..KEEP).rev() {
        rename_history(&numbered(n), &numbered(n + 1));
    }

    rename_history(path, &numbered(1))
}

fn rename_history(from: &Path, to: &Path) -> bool {
    match fs::rename(from, to) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => true,
        Err(error) => {
            report(&format!("cannot rotate {}: {error}", from.display()));
            false
        }
    }
}

#[cfg(test)]
mod tests;
