//! The settings the Boot options page may change in `/etc/default/grub`,
//! each with the variable it stands for and the values it gets.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use toolbox_text::OutsideText;

use super::change::{ParametersChange, ParametersChangeError};
use super::defaults::{grub_text, grub_value, set_grub_value, unset_grub_value};
use super::parameters::KernelParameters;
use super::timeout::GrubTimeout;
use crate::{GrubPicture, GrubThemeFile, InvalidNameError, MenuEntryId, Toggle};

/// What `GRUB_DEFAULT` holds when GRUB boots the entry it booted last.
const SAVED: &str = "saved";

/// What GRUB boots when `GRUB_DEFAULT` is unset.
const FIRST_ENTRY: &str = "0";

/// Every spelling `grub-mkconfig` takes as "no submenus".
const SUBMENUS_OFF: [&str; 3] = ["y", "yes", "true"];

/// No variable of GRUB itself: garuda-boot-options writes its background
/// picture there.
const MENU_PICTURE: &str = "GRUB_MENU_PICTURE";

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum GrubKey {
    Default,
    Timeout,
    KernelParameters,
    Submenus,
    SaveDefault,
    OsProber,
    Background,
    Theme,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DefaultEntry {
    /// The one booted last (needs `GRUB_SAVEDEFAULT`).
    Saved,
    Entry(MenuEntryId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "key",
    content = "value",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum GrubSetting {
    Default(DefaultEntry),
    Timeout(GrubTimeout),
    KernelParameters(ParametersChange),
    /// Off writes `GRUB_DISABLE_SUBMENU=y`: every entry in the top menu.
    Submenus(#[serde(with = "crate::toggle::as_bool")] Toggle),
    SaveDefault(#[serde(with = "crate::toggle::as_bool")] Toggle),
    /// On writes `GRUB_DISABLE_OS_PROBER=false`.
    OsProber(#[serde(with = "crate::toggle::as_bool")] Toggle),
    /// `None` comments the variable out.
    Background(Option<GrubPicture>),
    Theme(Option<GrubThemeFile>),
}

/// A list that is empty or sets one variable twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidGrubSettingsError {
    #[error("no GRUB setting to change")]
    Empty,
    #[error("{0} is set twice")]
    Repeated(&'static str),
}

/// The settings of one edit of the file: at least one, each variable once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<GrubSetting>", into = "Vec<GrubSetting>")]
pub struct GrubSettings(Vec<GrubSetting>);

/// A value that its rule does not take stays outside text, so it is shown and
/// never passed to a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrubState {
    /// `GRUB_DEFAULT`, `0` when the file sets none. Outside text when it is
    /// neither `saved` nor a menu entry name, such as a position.
    pub default: Result<DefaultEntry, OutsideText>,
    /// As GRUB reads it, past 300 seconds cut to what the page offers.
    /// `None` for a value that is no number.
    pub timeout: Option<GrubTimeout>,
    /// `GRUB_CMDLINE_LINUX_DEFAULT` as words. Outside text as written when
    /// one of them is no [`KernelParameter`] or only a shell can tell (a
    /// `$` or a `+=`), which the page then leaves alone.
    pub kernel_parameters: Result<KernelParameters, OutsideText>,
    pub submenus: Toggle,
    pub save_default: Toggle,
    pub os_prober: Toggle,
    /// `GRUB_BACKGROUND` as written, `None` for none.
    pub background: Option<Result<GrubPicture, OutsideText>>,
    /// `GRUB_MENU_PICTURE`, which garuda-boot-options writes. `None` when
    /// the file has none, as Garuda ships it.
    pub menu_picture: Option<Result<GrubPicture, OutsideText>>,
    /// `GRUB_THEME` as written, `None` for none.
    pub theme: Option<Result<GrubThemeFile, OutsideText>>,
}

impl GrubKey {
    pub const fn variable(self) -> &'static str {
        match self {
            Self::Default => "GRUB_DEFAULT",
            Self::Timeout => "GRUB_TIMEOUT",
            Self::KernelParameters => "GRUB_CMDLINE_LINUX_DEFAULT",
            Self::Submenus => "GRUB_DISABLE_SUBMENU",
            Self::SaveDefault => "GRUB_SAVEDEFAULT",
            Self::OsProber => "GRUB_DISABLE_OS_PROBER",
            Self::Background => "GRUB_BACKGROUND",
            Self::Theme => "GRUB_THEME",
        }
    }
}

impl DefaultEntry {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Saved => SAVED,
            Self::Entry(entry) => entry.as_str(),
        }
    }
}

impl AsRef<str> for DefaultEntry {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for DefaultEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl GrubSetting {
    pub const fn key(&self) -> GrubKey {
        match self {
            Self::Default(_) => GrubKey::Default,
            Self::Timeout(_) => GrubKey::Timeout,
            Self::KernelParameters(_) => GrubKey::KernelParameters,
            Self::Submenus(_) => GrubKey::Submenus,
            Self::SaveDefault(_) => GrubKey::SaveDefault,
            Self::OsProber(_) => GrubKey::OsProber,
            Self::Background(_) => GrubKey::Background,
            Self::Theme(_) => GrubKey::Theme,
        }
    }

    /// What the variable gets in `config`. `None` when it is commented out
    /// instead.
    ///
    /// # Errors
    ///
    /// [`ParametersChangeError`] for a change of single kernel parameters
    /// that does not fit the line in `config`.
    pub(super) fn value(&self, config: &str) -> Result<Option<String>, ParametersChangeError> {
        let flag = |on: bool| if on { "true" } else { "false" };

        Ok(match self {
            Self::Default(entry) => Some(entry.as_str().to_owned()),
            Self::Timeout(seconds) => Some(seconds.to_string()),
            Self::KernelParameters(change) => {
                Some(change.on(command_line(config).as_ref().ok())?.to_string())
            }
            Self::Submenus(shown) => Some(if shown.is_on() { "n" } else { "y" }.to_owned()),
            Self::SaveDefault(on) => Some(flag(on.is_on()).to_owned()),
            Self::OsProber(on) => Some(flag(!on.is_on()).to_owned()),
            Self::Background(picture) => picture.as_ref().map(ToString::to_string),
            Self::Theme(theme) => theme.as_ref().map(ToString::to_string),
        })
    }

    /// `config` with this setting, every other byte kept.
    ///
    /// # Errors
    ///
    /// [`ParametersChangeError`] when `config` holds a command line the
    /// change does not fit.
    pub fn apply(&self, config: &str) -> Result<String, ParametersChangeError> {
        let variable = self.key().variable();

        Ok(self.value(config)?.map_or_else(
            || unset_grub_value(config, variable),
            |value| set_grub_value(config, variable, &value),
        ))
    }

    /// An unset variable counts as GRUB's default for it.
    pub fn is_met_by(&self, state: &GrubState) -> bool {
        match self {
            Self::Default(entry) => state.default.as_ref() == Ok(entry),
            Self::Timeout(timeout) => state.timeout == Some(*timeout),
            Self::KernelParameters(change) => {
                change.is_met_by(state.kernel_parameters.as_ref().ok())
            }
            Self::Submenus(shown) => state.submenus == *shown,
            Self::SaveDefault(on) => state.save_default == *on,
            Self::OsProber(on) => state.os_prober == *on,
            Self::Background(picture) => {
                state.background.as_ref().map(Result::as_ref) == picture.as_ref().map(Ok)
            }
            Self::Theme(theme) => {
                state.theme.as_ref().map(Result::as_ref) == theme.as_ref().map(Ok)
            }
        }
    }
}

impl GrubSettings {
    /// # Errors
    ///
    /// [`InvalidGrubSettingsError`] for no setting or a variable set twice.
    pub fn new(settings: Vec<GrubSetting>) -> Result<Self, InvalidGrubSettingsError> {
        let mut seen = BTreeSet::new();

        if let Some(twice) = settings.iter().find(|setting| !seen.insert(setting.key())) {
            return Err(InvalidGrubSettingsError::Repeated(twice.key().variable()));
        }

        if settings.is_empty() {
            return Err(InvalidGrubSettingsError::Empty);
        }

        Ok(Self(settings))
    }

    pub(super) fn as_slice(&self) -> &[GrubSetting] {
        &self.0
    }

    /// # Errors
    ///
    /// As [`GrubSetting::apply`].
    pub fn apply(&self, config: &str) -> Result<String, ParametersChangeError> {
        self.0
            .iter()
            .try_fold(config.to_owned(), |text, setting| setting.apply(&text))
    }
}

/// `GRUB_TIMEOUT=10, #GRUB_THEME`: what the Console shows, each value
/// as a line the file does not have yet gets it.
impl fmt::Display for GrubSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, setting) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }

            let variable = setting.key().variable();

            if let GrubSetting::KernelParameters(words) = setting {
                write!(f, "{variable} {words}")?;
                continue;
            }

            // Only words need the file.
            match setting.value("").ok().flatten() {
                Some(value) => write!(f, "{variable}={}", super::defaults::written(&value, false))?,
                None => write!(f, "#{variable}")?,
            }
        }

        Ok(())
    }
}

impl TryFrom<Vec<GrubSetting>> for GrubSettings {
    type Error = InvalidGrubSettingsError;

    fn try_from(settings: Vec<GrubSetting>) -> Result<Self, Self::Error> {
        Self::new(settings)
    }
}

impl From<GrubSettings> for Vec<GrubSetting> {
    fn from(settings: GrubSettings) -> Self {
        settings.0
    }
}

impl GrubState {
    /// A value only a shell can work out counts as unset, but for the
    /// kernel command line.
    pub fn read(config: &str) -> Self {
        let value = |key: GrubKey| grub_value(config, key.variable());

        Self {
            default: default_entry(
                &value(GrubKey::Default)
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| FIRST_ENTRY.to_owned()),
            ),
            timeout: value(GrubKey::Timeout).map_or_else(
                || Some(GrubTimeout::default()),
                |text| text.trim().parse().ok().map(GrubTimeout::nearest),
            ),
            kernel_parameters: command_line(config),
            submenus: Toggle::from_on(
                !value(GrubKey::Submenus).is_some_and(|text| SUBMENUS_OFF.contains(&text.as_str())),
            ),
            save_default: Toggle::from_on(value(GrubKey::SaveDefault).as_deref() == Some("true")),
            os_prober: Toggle::from_on(value(GrubKey::OsProber).as_deref() == Some("false")),
            background: written(value(GrubKey::Background), GrubPicture::new),
            menu_picture: written(grub_value(config, MENU_PICTURE), GrubPicture::new),
            theme: written(value(GrubKey::Theme), GrubThemeFile::new),
        }
    }

    /// The picture behind the boot menu: the one `GRUB_BACKGROUND` names,
    /// else the one of the theme.
    pub fn shown_background(&self) -> Option<&Result<GrubPicture, OutsideText>> {
        self.background.as_ref().or(self.menu_picture.as_ref())
    }

    /// Whether [`Self::shown_background`] is the theme's picture, which no
    /// change of `GRUB_BACKGROUND` takes away.
    pub const fn background_is_from_theme(&self) -> bool {
        self.background.is_none() && self.menu_picture.is_some()
    }
}

/// The words of the command line in `config`, none when it has none.
/// The line as written when a word is no kernel parameter or only a shell
/// can tell.
fn command_line(config: &str) -> Result<KernelParameters, OutsideText> {
    let variable = GrubKey::KernelParameters.variable();
    let Some(written) = grub_text(config, variable) else {
        return Ok(KernelParameters::default());
    };

    let value = grub_value(config, variable);
    value
        .as_deref()
        .and_then(KernelParameters::parse)
        .ok_or_else(|| toolbox_text::plain(value.as_deref().unwrap_or(&written)))
}

/// `GRUB_DEFAULT` names `saved` or a menu entry. A position or anything
/// else the menu may match by title stays outside text, as written.
fn default_entry(text: &str) -> Result<DefaultEntry, OutsideText> {
    if text == SAVED {
        return Ok(DefaultEntry::Saved);
    }

    MenuEntryId::new(text)
        .map(DefaultEntry::Entry)
        .map_err(|_invalid| toolbox_text::plain(text))
}

/// The value of a variable as written, `None` when it is unset or empty.
fn written<T>(
    text: Option<String>,
    check: impl FnOnce(String) -> Result<T, InvalidNameError>,
) -> Option<Result<T, OutsideText>> {
    text.filter(|text| !text.is_empty())
        .map(|text| check(text).map_err(|invalid| toolbox_text::plain(&invalid.into_value())))
}
