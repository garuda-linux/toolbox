//! The copies pacman leaves beside its backup files.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config_file::{ConfigFilePath, ConfigText, Fingerprint, InvalidConfigFilePathError};
use crate::procedure::{Command, Program};
use crate::shown::Shown;

/// pacman's local database, relative to `/`.
pub const PACMAN_LOCAL: &str = "var/lib/pacman/local";

pub const PACKAGE_FILES: &str = "files";

pub const SNAPSHOT_DESCRIPTION: &str = "Garuda Toolbox: before merging configuration files";

pub const SNAPPER_ROOT_CONFIG: &str = "etc/snapper/configs/root";

/// The endings pacman gives a copy. [`CopyKind::OlderSave`] has a number
/// after its own.
pub const COPY_SUFFIXES: [(&str, CopyKind); 3] = [
    (".pacnew", CopyKind::New),
    (".pacsave", CopyKind::Saved),
    (".pacorig", CopyKind::Orig),
];

const BACKUP_SECTION: &str = "%BACKUP%";

const SUDOERS: &str = "/etc/sudoers";

const SUDOERS_D: &str = "/etc/sudoers.d/";

const MERGE_WHY: &str =
    "only when pacman lists the file as a backup file and neither file changed meanwhile";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum CopyKind {
    /// `.pacnew`
    New,
    /// `.pacsave`
    Saved,
    /// `.pacsave.1` and up: pacdiff leaves them alone, only removing one
    /// makes sense.
    OlderSave,
    /// `.pacorig`
    Orig,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidMergeCopyError {
    #[error(transparent)]
    Path(#[from] InvalidConfigFilePathError),
    #[error("`{}` is no copy pacman leaves beside a configuration file", Shown::new(.0))]
    NoCopy(String),
}

/// `current` is the mark of the file in use as the user saw it, `None`
/// when it was gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Resolution {
    /// Removes the copy.
    KeepCurrent { current: Option<Fingerprint> },
    /// Puts the copy in the file's place.
    TakeCopy { current: Option<Fingerprint> },
    /// Writes the text in the file's place and removes the copy.
    Merged {
        text: ConfigText,
        current: Fingerprint,
    },
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MergeCopy {
    path: ConfigFilePath,
    original: ConfigFilePath,
    kind: CopyKind,
}

/// What to do with a copy, and the mark of the copy as the user saw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeChoice {
    pub resolution: Resolution,
    pub copy: Fingerprint,
}

/// Decoding refuses a choice the copy does not allow, see
/// [`MergeChoice::fits`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawMergeResolve")]
pub struct MergeResolve {
    copy: MergeCopy,
    choice: MergeChoice,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{}` cannot be resolved this way", Shown::new(.0.path.as_str()))]
pub struct UnfitChoiceError(MergeCopy);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMergeResolve {
    copy: MergeCopy,
    choice: MergeChoice,
}

impl MergeCopy {
    /// # Errors
    ///
    /// [`InvalidMergeCopyError`] for a path that is no [`ConfigFilePath`], or
    /// whose name does not end like one of pacman's copies.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidMergeCopyError> {
        let path = ConfigFilePath::new(value)?;
        let Some((kind, original)) = split_copy(path.as_str()) else {
            return Err(InvalidMergeCopyError::NoCopy(path.to_string()));
        };

        let original = ConfigFilePath::new(original)?;

        Ok(Self {
            path,
            original,
            kind,
        })
    }

    pub const fn path(&self) -> &ConfigFilePath {
        &self.path
    }

    /// The file in use the copy belongs to.
    pub const fn original(&self) -> &ConfigFilePath {
        &self.original
    }

    pub const fn kind(&self) -> CopyKind {
        self.kind
    }

    pub fn as_str(&self) -> &str {
        self.path.as_str()
    }
}

impl fmt::Debug for MergeCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.path.as_str(), f)
    }
}

impl fmt::Display for MergeCopy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.path.as_str())
    }
}

impl TryFrom<String> for MergeCopy {
    type Error = InvalidMergeCopyError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl core::str::FromStr for MergeCopy {
    type Err = InvalidMergeCopyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for MergeCopy {
    fn as_ref(&self) -> &str {
        self.path.as_str()
    }
}

impl From<MergeCopy> for String {
    fn from(copy: MergeCopy) -> Self {
        copy.path.as_str().to_owned()
    }
}

impl Resolution {
    /// The mark the file in use must still have, `None` when it must still
    /// be gone.
    pub const fn current(&self) -> Option<Fingerprint> {
        match self {
            Self::KeepCurrent { current } | Self::TakeCopy { current } => *current,
            Self::Merged { text: _, current } => Some(*current),
        }
    }
}

impl MergeChoice {
    /// An older save can only go, and a text can only be merged with a
    /// file that is there.
    pub const fn fits(&self, copy: &MergeCopy) -> bool {
        let older = matches!(copy.kind, CopyKind::OlderSave);

        match &self.resolution {
            Resolution::KeepCurrent { current: _ } => true,
            Resolution::TakeCopy { current: _ }
            | Resolution::Merged {
                text: _,
                current: _,
            } => !older,
        }
    }
}

impl TryFrom<RawMergeResolve> for MergeResolve {
    type Error = UnfitChoiceError;

    fn try_from(raw: RawMergeResolve) -> Result<Self, Self::Error> {
        Self::new(raw.copy, raw.choice)
    }
}

impl MergeResolve {
    /// # Errors
    ///
    /// [`UnfitChoiceError`] for a choice the copy does not allow, see
    /// [`MergeChoice::fits`].
    pub fn new(copy: MergeCopy, choice: MergeChoice) -> Result<Self, UnfitChoiceError> {
        if !choice.fits(&copy) {
            return Err(UnfitChoiceError(copy));
        }

        Ok(Self { copy, choice })
    }

    pub const fn copy(&self) -> &MergeCopy {
        &self.copy
    }

    pub const fn choice(&self) -> &MergeChoice {
        &self.choice
    }

    /// The step as the Console shows it, without its note.
    pub fn command(&self) -> String {
        let copy = &self.copy.path;
        let original = &self.copy.original;
        let backup = original.backup();

        let command = match &self.choice.resolution {
            Resolution::KeepCurrent { current: _ } => format!("rm {copy}"),
            Resolution::TakeCopy { current: None } => format!("mv {copy} {original}"),
            Resolution::TakeCopy { current: Some(_) } => {
                format!("replace {original} with {copy}, the old one kept as /{backup}")
            }
            Resolution::Merged { text, current: _ } => format!(
                "write {original} ({} bytes, merged with {copy}), the old one kept as /{backup}, then rm {copy}",
                text.as_str().len()
            ),
        };

        match self.syntax_check() {
            Some(check) => format!(
                "{command}, if {} -c accepts the new text",
                check.program().name()
            ),
            None => command,
        }
    }

    /// sudo refuses every rule while one sudoers file does not parse, so a
    /// broken one would lock out the repair.
    pub fn syntax_check(&self) -> Option<Command> {
        let puts_text = !matches!(
            self.choice.resolution,
            Resolution::KeepCurrent { current: _ }
        );

        let original = self.copy.original.as_str();
        let sudoers = original == SUDOERS
            || original
                .strip_prefix(SUDOERS_D)
                .is_some_and(|name| !name.contains('/'));

        (puts_text && sudoers).then(|| Command::new(Program::Visudo).args(["-c", "-f", "-"]))
    }

    pub const fn why() -> &'static str {
        MERGE_WHY
    }
}

impl fmt::Display for MergeResolve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  # {MERGE_WHY}", self.command())
    }
}

/// The paths of a `files` list's `%BACKUP%` part, relative to `/`.
pub fn backup_files(files: &str) -> impl Iterator<Item = &str> {
    files
        .lines()
        .skip_while(|line| *line != BACKUP_SECTION)
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split('\t').next())
}

/// The package of a folder in [`PACMAN_LOCAL`], such as `mpv-1:0.41.0-7`.
/// The version and the release hold no `-`. `None` for a name without them,
/// as `ALPM_DB_VERSION`.
pub fn installed_package(folder: &str) -> Option<&str> {
    folder.rsplitn(3, '-').nth(2)
}

pub fn lists_backup(files: &str, original: &ConfigFilePath) -> bool {
    backup_files(files).any(|path| path == original.relative())
}

/// `--no-dbus`, as the helper runs as root without a session. The number
/// cleanup removes old snapshots of this kind, as it does for snap-pac's.
pub fn snapshot() -> Command {
    Command::new(Program::Snapper).args([
        "--no-dbus",
        "-c",
        "root",
        "create",
        "--cleanup-algorithm",
        "number",
        "--description",
        SNAPSHOT_DESCRIPTION,
    ])
}

fn split_copy(path: &str) -> Option<(CopyKind, &str)> {
    if let Some((original, kind)) = COPY_SUFFIXES
        .iter()
        .find_map(|(suffix, kind)| path.strip_suffix(suffix).map(|original| (original, *kind)))
    {
        return Some((kind, original));
    }

    let (rest, number) = path.rsplit_once('.')?;
    let original = rest.strip_suffix(".pacsave")?;

    (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((CopyKind::OlderSave, original))
}
