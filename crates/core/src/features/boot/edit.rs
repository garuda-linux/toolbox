//! A value from the Boot options page, checked against its rule and
//! queued. The window and the CLI hand their raw values in here, so a
//! broken one names the same rule in each.

#[cfg(test)]
mod tests;

use toolbox_plan::{
    GrubPicture, GrubSetting, GrubThemeFile, GrubTimeout, InvalidNameError, KernelParameter,
    MenuEntryId, PlymouthTheme, Reason, Toggle,
};

use super::{
    Flag, Refusal, add_parameter, remove_parameter, set, set_default, set_flag, set_plymouth_theme,
    set_remember, shown,
};
use crate::features::{ReasonCode, RefusalText as _};
use crate::{ChangeSet, Snapshot};

/// One change the page asks for, as the user typed or picked it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Default(String),
    /// Seconds, 0 to 300, or -1 for a menu that waits for a key.
    Timeout(i64),
    /// `fallback` is the entry that stays the default when remembering
    /// is switched off again.
    Remember {
        on: Toggle,
        fallback: String,
    },
    Submenus(Toggle),
    OsProber(Toggle),
    /// `confirmed` once the user said yes to a risky one.
    AddParameter {
        text: String,
        confirmed: bool,
    },
    RemoveParameter(String),
    Flag(Flag, Toggle),
    /// A picture's full path. `None` takes the picture away.
    Background(Option<String>),
    /// A `theme.txt`'s full path. `None` takes the theme away.
    Theme(Option<String>),
    PlymouthTheme(PlymouthTheme),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BootEditError {
    #[error("the change is refused: {}", <&str>::from(.0))]
    Refused(Refusal),
    #[error(transparent)]
    Invalid(#[from] InvalidNameError),
    #[error("the number is out of range")]
    OutOfRange,
    /// One of `RISKY_PARAMETERS` that the user has not confirmed yet.
    #[error("the parameter waits for a confirmation")]
    NeedsConfirm,
}

impl Edit {
    /// The value as the user gave it, for a refusal that names it. A
    /// switch has none.
    pub fn value(&self) -> String {
        match self {
            Self::Default(text)
            | Self::AddParameter { text, confirmed: _ }
            | Self::RemoveParameter(text)
            | Self::Background(Some(text))
            | Self::Theme(Some(text))
            | Self::Remember {
                on: _,
                fallback: text,
            } => text.clone(),
            Self::Timeout(seconds) => seconds.to_string(),
            Self::PlymouthTheme(theme) => theme.to_string(),
            Self::Submenus(_)
            | Self::OsProber(_)
            | Self::Flag(_, _)
            | Self::Background(None)
            | Self::Theme(None) => String::new(),
        }
    }
}

/// What the page keeps of an [`BootEditError`]: what names the text, without
/// the parts no text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditCode {
    Refused(Refusal),
    /// The rule the value breaks. A number out of range breaks
    /// [`ReasonCode::Invalid`].
    Rule(ReasonCode),
    NeedsConfirm,
}

impl EditCode {
    /// Asks the user instead of refusing.
    pub fn needs_confirm(self) -> bool {
        self == Self::NeedsConfirm
    }
}

impl From<EditCode> for &'static str {
    fn from(code: EditCode) -> Self {
        match code {
            EditCode::Refused(refusal) => refusal.code(),
            EditCode::Rule(rule) => rule.code(),
            EditCode::NeedsConfirm => "needs-confirm",
        }
    }
}

impl BootEditError {
    pub const fn code(&self) -> EditCode {
        match self {
            Self::Refused(refusal) => EditCode::Refused(*refusal),
            Self::Invalid(error) => EditCode::Rule(rule(error)),
            Self::OutOfRange => EditCode::Rule(ReasonCode::Invalid),
            Self::NeedsConfirm => EditCode::NeedsConfirm,
        }
    }
}

/// # Errors
///
/// When the value breaks its rule, or the system or the queue refuses it.
pub fn edit(
    change: Edit,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), BootEditError> {
    let queued = match change {
        Edit::Default(id) => {
            let entry = MenuEntryId::new(id)?;

            if shown(snapshot, changes).is_some_and(|shown| shown.remember) {
                return Err(BootEditError::Refused(Refusal::Remembers));
            }

            set_default(entry, changes, snapshot)
        }
        Edit::Timeout(seconds) => {
            let timeout = GrubTimeout::new(seconds).map_err(|_out| BootEditError::OutOfRange)?;
            set(GrubSetting::Timeout(timeout), changes, snapshot)
        }
        Edit::Remember { on, fallback } => {
            set_remember(on, MenuEntryId::new(fallback)?, changes, snapshot)
        }
        Edit::Submenus(on) => set(GrubSetting::Submenus(on), changes, snapshot),
        Edit::OsProber(on) => set(GrubSetting::OsProber(on), changes, snapshot),
        Edit::AddParameter { text, confirmed } => {
            let parameter = KernelParameter::new(text)?;

            if parameter.is_risky() && !confirmed {
                return Err(BootEditError::NeedsConfirm);
            }

            add_parameter(parameter, changes, snapshot)
        }
        Edit::RemoveParameter(text) => remove_parameter(&text, changes, snapshot),
        Edit::Flag(flag, wish) => set_flag(flag, wish, changes, snapshot),
        Edit::Background(path) => {
            let picture = path.map(GrubPicture::new).transpose()?;
            set(GrubSetting::Background(picture), changes, snapshot)
        }
        Edit::Theme(path) => set(
            GrubSetting::Theme(path.map(GrubThemeFile::new).transpose()?),
            changes,
            snapshot,
        ),
        Edit::PlymouthTheme(name) => set_plymouth_theme(name, changes, snapshot),
    };

    queued.map_err(BootEditError::Refused)
}

const fn rule(error: &InvalidNameError) -> ReasonCode {
    match error.reason() {
        // The page words a character the same wherever it stands.
        Reason::InvalidStart(_) => ReasonCode::InvalidCharacter,
        reason @ (Reason::Empty
        | Reason::TooLong { max: _ }
        | Reason::InvalidCharacter(_)
        | Reason::InvalidComponent
        | Reason::WrongFileType
        | Reason::UnknownUnitType
        | Reason::UnknownDevice) => ReasonCode::of(reason),
    }
}
