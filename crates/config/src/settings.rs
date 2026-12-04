//! The user's settings file, `settings.toml`, read and written here.
//!
//! Keys the app no longer has, such as an older version's `[appearance]`
//! blur, are skipped on load and dropped at the next save.

mod change;
#[cfg(test)]
mod tests;

use std::fmt;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toolbox_plan::SchemeId;

pub use self::change::SettingChange;
use crate::file::write_atomic;
use crate::refresh::Status;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub general: General,
    pub diagnostics: Diagnostics,
    pub services: Services,
    pub packages: Packages,
    pub status: Status,
    pub window: Window,
    pub colours: Colours,
}

/// The window's look. The blur behind it is off by default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    /// Where the compositor can blur what lies behind the window. Off
    /// keeps the window opaque.
    pub blur_desktop: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `None` follows the system locale.
    pub language: Option<Language>,
    pub log_level: LogLevel,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diagnostics {
    pub copy_to_clipboard: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Services {
    pub show_user_units: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Packages {
    /// Off by default: the list downloads from the AUR, whose packages are community scripts.
    pub show_aur: bool,
}

/// The window's Theme setting picks which one shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colours {
    /// `None` takes the desktop's dark colours.
    pub dark_scheme: Option<SchemeId>,
    /// `None` takes the desktop's light colours.
    pub light_scheme: Option<SchemeId>,
}

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::VariantArray,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl From<LogLevel> for tracing::level_filters::LevelFilter {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Error => Self::ERROR,
            LogLevel::Warn => Self::WARN,
            LogLevel::Info => Self::INFO,
            LogLevel::Debug => Self::DEBUG,
            LogLevel::Trace => Self::TRACE,
        }
    }
}

/// Read from the settings file, so it is checked strictly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Language(String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a language code such as `de` or `pt_BR`")]
pub struct LanguageError(String);

impl Language {
    /// # Errors
    ///
    /// [`LanguageError`] unless `code` is two or three letters with an
    /// optional `-` or `_` part of two to eight letters or digits.
    pub fn new(code: impl Into<String>) -> Result<Self, LanguageError> {
        let code = code.into();

        if is_language(&code) {
            Ok(Self(code))
        } else {
            Err(LanguageError(code))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Language {
    type Error = LanguageError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Language> for String {
    fn from(language: Language) -> Self {
        language.0
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("cannot read {path}: {error}")]
    Read {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error("cannot understand {path}: {error}")]
    Parse {
        path: PathBuf,
        error: toml::de::Error,
    },
    #[error("cannot encode the settings: {0}")]
    Encode(toml::ser::Error),
    #[error("cannot write {path}: {error}")]
    Write {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error("cannot lock {path}: {error}")]
    Lock {
        path: PathBuf,
        error: std::io::Error,
    },
}

impl From<toml::ser::Error> for SettingsError {
    fn from(error: toml::ser::Error) -> Self {
        Self::Encode(error)
    }
}

#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    pub problem: Option<SettingsError>,
}

/// A file with single bad fields gives the valid fields with the first error beside them.
enum Read {
    Missing,
    Whole(Settings),
    Partial(Settings, SettingsError),
}

impl Settings {
    /// A missing file is the normal first start. A broken file gives the defaults and the reason.
    /// A file with single bad fields keeps its valid fields and reports the first bad one.
    pub fn load(path: &Path) -> Loaded {
        match read(path) {
            Ok(Read::Missing) => Loaded {
                settings: Self::default(),
                problem: None,
            },
            Ok(Read::Whole(settings)) => Loaded {
                settings,
                problem: None,
            },
            Ok(Read::Partial(settings, problem)) => {
                tracing::warn!("using partly default settings: {problem}");
                Loaded {
                    settings,
                    problem: Some(problem),
                }
            }
            Err(problem) => {
                tracing::warn!("using default settings: {problem}");
                Loaded {
                    settings: Self::default(),
                    problem: Some(problem),
                }
            }
        }
    }

    /// # Errors
    ///
    /// [`SettingsError`] when the folder or the file cannot be written.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        let text = toml::to_string_pretty(self)?;

        write_atomic(path, text.as_bytes()).map_err(|error| SettingsError::Write {
            path: path.to_owned(),
            error,
        })?;
        tracing::debug!("settings saved to {}", path.display());
        Ok(())
    }

    /// Reads the file again under its lock, applies `change` and saves, so
    /// a key another process wrote since this one read the file stays. A
    /// field that does not parse is dropped, as on every save.
    ///
    /// # Errors
    ///
    /// [`SettingsError`] when the lock cannot be taken, the file cannot be
    /// read or understood at all, or not be written. Such a file stays as
    /// it is.
    pub fn update(path: &Path, change: impl FnOnce(&mut Self)) -> Result<(), SettingsError> {
        let _locked = lock(path)?;
        let mut settings = match read(path)? {
            Read::Missing => Self::default(),
            Read::Whole(settings) | Read::Partial(settings, _) => settings,
        };

        change(&mut settings);
        settings.save(path)
    }
}

/// A file of its own, as a save replaces the settings file. It stays, as
/// removing it would race.
fn lock(path: &Path) -> Result<File, SettingsError> {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    let lock_path = PathBuf::from(name);

    let locked = || -> std::io::Result<File> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }

        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(&lock_path)?;

        file.lock()?;
        Ok(file)
    };

    locked().map_err(|error| SettingsError::Lock {
        path: lock_path,
        error,
    })
}

fn read(path: &Path) -> Result<Read, SettingsError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Read::Missing),
        Err(error) => {
            return Err(SettingsError::Read {
                path: path.to_owned(),
                error,
            });
        }
    };

    match toml::from_str::<Settings>(&text) {
        Ok(settings) => Ok(Read::Whole(settings)),
        Err(error) => {
            let problem = SettingsError::Parse {
                path: path.to_owned(),
                error,
            };

            match lossy(&text) {
                Some(settings) => Ok(Read::Partial(settings, problem)),
                None => Err(problem),
            }
        }
    }
}

/// `None` when the text is no TOML table at all, or the defaults do not
/// serialise.
///
/// Each field is tested alone, so serde's rules apply and a new field needs no line here.
/// Fields absent from the serialised defaults, such as an unset `language`, are read from `text`.
fn lossy(text: &str) -> Option<Settings> {
    let given: toml::Table = toml::from_str(text).ok()?;
    let mut merged = match toml::Value::try_from(Settings::default()) {
        Ok(merged) => merged,
        Err(error) => {
            tracing::warn!("the default settings do not serialise: {error}");
            return None;
        }
    };

    for (name, section) in given {
        let toml::Value::Table(fields) = section else {
            continue;
        };

        let Some(known) = merged.get_mut(&name).and_then(toml::Value::as_table_mut) else {
            continue;
        };

        for (key, value) in fields {
            if parses_alone(&name, &key, &value) {
                known.insert(key, value);
            }
        }
    }

    merged.try_into().ok()
}

fn parses_alone(section: &str, key: &str, value: &toml::Value) -> bool {
    let mut one = toml::Table::new();
    let mut fields = toml::Table::new();

    fields.insert(key.to_owned(), value.clone());
    one.insert(section.to_owned(), toml::Value::Table(fields));

    toml::Value::Table(one).try_into::<Settings>().is_ok()
}

fn is_language(code: &str) -> bool {
    let (primary, sub) = match code.split_once(['-', '_']) {
        Some((_, rest)) if rest.contains(['-', '_']) => return false,
        Some((primary, rest)) => (primary, Some(rest)),
        None => (code, None),
    };

    if !(2..=3).contains(&primary.len())
        || !primary
            .chars()
            .all(|character| character.is_ascii_alphabetic())
    {
        return false;
    }

    sub.is_none_or(|sub| {
        (2..=8).contains(&sub.len())
            && sub
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
    })
}
