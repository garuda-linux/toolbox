//! One package's changes from pacman's log, for its details.

#[cfg(test)]
mod tests;

use jiff::{Timestamp, civil};
use toolbox_plan::PackageName;

const ALPM: &str = "] [ALPM] ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryAction {
    Installed,
    Upgraded,
    Downgraded,
    Reinstalled,
    Removed,
}

/// When pacman wrote a line. Older logs name no zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTime {
    /// `2023-03-17T09:12:08+0100`.
    Instant(Timestamp),
    /// `2019-10-23 15:43`, in the zone the system had then.
    Local(civil::DateTime),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub when: LogTime,
    pub action: HistoryAction,
    /// One version, or `old -> new`.
    pub versions: String,
}

impl LogTime {
    fn parse(text: &str) -> Option<Self> {
        if text.contains('T') {
            text.parse().ok().map(Self::Instant)
        } else {
            text.parse().ok().map(Self::Local)
        }
    }
}

/// The changes of `package` in `log`, newest first.
pub fn history(log: &str, package: &PackageName) -> Vec<HistoryEntry> {
    let mut entries: Vec<HistoryEntry> = log
        .lines()
        .filter_map(|line| entry(line, package.as_str()))
        .collect();

    entries.reverse();
    entries
}

/// `[when] [ALPM] <action> <package> (<versions>)`, for `package` alone.
fn entry(line: &str, package: &str) -> Option<HistoryEntry> {
    let (when, rest) = line.strip_prefix('[')?.split_once(ALPM)?;
    let (verb, rest) = rest.split_once(' ')?;
    let versions = rest
        .strip_prefix(package)?
        .strip_prefix(" (")?
        .strip_suffix(')')?;

    let action = match verb {
        "installed" => HistoryAction::Installed,
        "upgraded" => HistoryAction::Upgraded,
        "downgraded" => HistoryAction::Downgraded,
        "reinstalled" => HistoryAction::Reinstalled,
        "removed" => HistoryAction::Removed,
        _ => return None,
    };

    Some(HistoryEntry {
        when: LogTime::parse(when)?,
        action,
        versions: versions.to_owned(),
    })
}
