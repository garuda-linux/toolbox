//! Where an account lives and which number it gets: the home folder of
//! `useradd -d` and `usermod -d`, and the user id of `useradd -u`. Both
//! land in `/etc/passwd` and in the argv of a program that runs as root.

#[cfg(test)]
mod tests;

use core::ops::RangeInclusive;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::component::{InvalidPathShapeError, PathShape, has_plain_components};
use crate::procedure::FIRST_USER_ID;

/// `PATH_MAX` is far larger, but no home folder lives that deep.
const MAX_HOME_BYTES: usize = 255;

/// `:` separates the fields of `/etc/passwd`.
const HOME_SHAPE: PathShape = PathShape::new(MAX_HOME_BYTES).refusing(|character| character == ':');

/// Elsewhere usermod and useradd would put files the user owns into a
/// tree root trusts, such as `/etc/systemd/system`, `/var/lib` or `/opt`,
/// or below a shared folder such as `/tmp`.
const HOME_ROOTS: [&str; 2] = ["/home/", "/srv/"];

/// `SYS_UID_MAX` and `UID_MAX` of `/etc/login.defs`: system accounts end
/// below the first, accounts of people at the second.
const LAST_SYSTEM_USER_ID: u32 = 999;
pub const LAST_USER_ID: u32 = 60_000;

/// The accounts of people. Root, system accounts and `nobody` lie outside.
pub const PEOPLE: RangeInclusive<u32> = FIRST_USER_ID..=LAST_USER_ID;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case", prefix = "home-", const_into_str)]
pub enum InvalidHomeDirectoryError {
    #[error("the home folder is empty")]
    Empty,
    #[error("the home folder is longer than {max} bytes")]
    TooLong { max: usize },
    #[error("the home folder is not an absolute path")]
    NotAbsolute,
    #[error("the home folder contains `{}`", crate::shown::ShownChar(*.0))]
    InvalidCharacter(char),
    #[error("the home folder has an empty, `.` or `..` component")]
    InvalidComponent,
    #[error("the home folder starts or ends with a blank")]
    OuterBlank,
    #[error("the home folder is not below /home or /srv")]
    OutsideRoots,
}

/// By hand, so each shared reason keeps its own variant and code.
impl From<InvalidPathShapeError> for InvalidHomeDirectoryError {
    fn from(shape: InvalidPathShapeError) -> Self {
        match shape {
            InvalidPathShapeError::Empty => Self::Empty,
            InvalidPathShapeError::TooLong { max } => Self::TooLong { max },
            InvalidPathShapeError::InvalidCharacter(character) => Self::InvalidCharacter(character),
            InvalidPathShapeError::InvalidComponent(_) => Self::InvalidComponent,
        }
    }
}

/// An absolute path below one of the [`HOME_ROOTS`] such as `/home/ada`,
/// without `..`.
///
/// It starts with `/`, so it can never be read as an option. It holds no
/// `:` (the separator of `/etc/passwd`) and no hidden character, and
/// every part between two `/` is a plain name, so the path names one
/// folder and nothing above it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HomeDirectory(String);

validated_string!(HomeDirectory, InvalidHomeDirectoryError);

impl HomeDirectory {
    /// # Errors
    ///
    /// [`InvalidHomeDirectoryError`] for an empty, overlong or relative path,
    /// `/` itself, one with a control character or `:`, with blanks
    /// around it, with an empty, `.` or `..` component (which covers
    /// `//` and a trailing `/`), or outside the [`HOME_ROOTS`].
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidHomeDirectoryError> {
        let value = value.into();

        HOME_SHAPE.check_text(&value)?;

        if value.trim() != value {
            return Err(InvalidHomeDirectoryError::OuterBlank);
        }

        let Some(rest) = value.strip_prefix('/') else {
            return Err(InvalidHomeDirectoryError::NotAbsolute);
        };

        if !has_plain_components(rest) {
            return Err(InvalidHomeDirectoryError::InvalidComponent);
        }

        if !HOME_ROOTS.iter().any(|root| value.starts_with(root)) {
            return Err(InvalidHomeDirectoryError::OutsideRoots);
        }

        Ok(Self(value))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the user id {0} is not between 1 and {LAST_USER_ID}")]
pub struct InvalidUserIdError(pub u32);

/// A user id a new account may ask for: never 0, never above `UID_MAX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UserId(u32);

impl UserId {
    /// # Errors
    ///
    /// [`InvalidUserIdError`] for 0 and for a number above [`LAST_USER_ID`].
    pub const fn new(value: u32) -> Result<Self, InvalidUserIdError> {
        if value == 0 || value > LAST_USER_ID {
            Err(InvalidUserIdError(value))
        } else {
            Ok(Self(value))
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    /// In the range useradd keeps for the accounts of services.
    pub const fn is_system(self) -> bool {
        self.0 <= LAST_SYSTEM_USER_ID
    }
}

impl core::fmt::Display for UserId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
    }
}

impl Serialize for UserId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u32(self.0)
    }
}

impl<'de> Deserialize<'de> for UserId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(u32::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "path",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum NewHome {
    /// useradd picks the path (`/home/<name>`) and makes the folder from
    /// `/etc/skel`.
    #[default]
    Standard,
    At(HomeDirectory),
    /// No folder is made. The account still names useradd's default path.
    Absent,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeChange {
    pub home: HomeDirectory,
    pub files: HomeFiles,
    /// Where the files were when the move was asked for. A move that was cut
    /// off has replaced it in `/etc/passwd`. The helper only looks at it.
    /// `None` without a move, for a folder no [`HomeDirectory`] fits, and in
    /// a queue saved before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<HomeDirectory>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HomeFiles {
    Move,
    /// Only the account's entry changes.
    Leave,
}
