//! Boot options: the variables of `/etc/default/grub` and the Plymouth
//! theme, and on systemd-boot the loader's settings and what its UKIs
//! build in. All go through the root helper, the GRUB variables as one
//! typed edit of the file with one `grub-mkconfig` after it.

#[cfg(test)]
mod tests;

mod kernel;
mod loader;
mod parameters;

use std::borrow::Cow;

use toolbox_plan::{
    DefaultEntry, GrubKey, GrubSetting, GrubSettings, PlannedAction, PlymouthTheme, RootAction,
};
use toolbox_state::boot::{CurrentGrub, PlymouthState};

pub use self::kernel::{KernelKey, KernelSetting, SdBootKernelDomain};
pub use self::loader::LoaderSettingsDomain;
use self::parameters::ParameterCodes;
use super::each;
use crate::domain::{Domain, Single, Stage, Staged, Summary};
use crate::features::boot::FIRST_ENTRY;
use crate::features::{Guard, Guarded};
use crate::{ChangeSet, Snapshot, SummaryCode};

const GRUB_PARAMETERS: ParameterCodes = ParameterCodes {
    add: SummaryCode::GrubParametersAdd,
    remove: SummaryCode::GrubParametersRemove,
    change: SummaryCode::GrubParametersChange,
};

/// The variables of `/etc/default/grub`, each queued under its
/// [`GrubKey`] with the [`GrubSetting`] it should get as the wish.
#[derive(Debug)]
pub struct GrubDefaults;

impl GrubDefaults {
    pub fn queued(changes: &ChangeSet, key: GrubKey) -> Option<GrubSetting> {
        changes.wish::<Self>(&key).cloned()
    }

    /// Queues `setting` under its own variable.
    pub(crate) fn want(changes: &mut ChangeSet, setting: GrubSetting, snapshot: &Snapshot) {
        changes.want::<Self>(setting.key(), setting, snapshot);
    }
}

/// After [`GrubDefaults`], so a failed GRUB step leaves the slow rebuild
/// of the initramfs undone.
#[derive(Debug)]
pub struct PlymouthThemes;

impl Domain for GrubDefaults {
    type Item = GrubKey;
    type State = CurrentGrub;
    type Wish = GrubSetting;

    const ID: &'static str = "grub-settings";
    const STAGE: Stage = Stage::BOOT;
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::GrubBackground,
        SummaryCode::GrubBackgroundNone,
        SummaryCode::GrubDefault,
        SummaryCode::GrubDefaultFirst,
        SummaryCode::GrubDefaultSaved,
        SummaryCode::GrubOsProberOff,
        SummaryCode::GrubOsProberOn,
        SummaryCode::GrubParametersAdd,
        SummaryCode::GrubParametersChange,
        SummaryCode::GrubParametersRemove,
        SummaryCode::GrubSaveDefaultOff,
        SummaryCode::GrubSaveDefaultOn,
        SummaryCode::GrubSubmenusOff,
        SummaryCode::GrubSubmenusOn,
        SummaryCode::GrubTheme,
        SummaryCode::GrubThemeNone,
        SummaryCode::GrubTimeout,
        SummaryCode::GrubTimeoutKey,
        SummaryCode::GrubTimeoutNone,
    ];
    const GUARDS: Guarded = Guarded::By(&[Guard::Grub]);

    fn fits(item: &GrubKey, wish: &GrubSetting) -> bool {
        wish.key() == *item
    }

    fn is_satisfied(_item: &GrubKey, wish: &GrubSetting, state: &CurrentGrub) -> bool {
        wish.is_met_by(&state.0)
    }

    /// One edit of the file for every queued variable, then one
    /// `grub-mkconfig`: it reads the whole file each time it runs.
    fn plan(changes: &[(&GrubKey, &GrubSetting)]) -> Vec<Staged> {
        let wishes = changes.iter().map(|(_, wish)| (*wish).clone()).collect();

        GrubSettings::new(wishes).map_or_else(
            |_nothing_queued| Vec::new(),
            |settings| {
                [
                    RootAction::SetGrubSettings { settings },
                    RootAction::GenerateGrubConfig,
                ]
                .map(|action| Staged::at(Self::STAGE, PlannedAction::Root(action)))
                .into()
            },
        )
    }

    fn key(item: &GrubKey) -> Cow<'_, str> {
        Cow::Borrowed(item.into_str())
    }

    fn summary(_item: &GrubKey, wish: &GrubSetting) -> Summary {
        let switch = |on: bool, yes, no| Summary::plain(if on { yes } else { no });
        let named = |value: Option<String>, some, none| {
            value.map_or_else(|| Summary::plain(none), |text| Summary::of(some, text))
        };

        match wish {
            GrubSetting::Default(DefaultEntry::Saved) => {
                Summary::plain(SummaryCode::GrubDefaultSaved)
            }
            GrubSetting::Default(DefaultEntry::Entry(entry)) if entry.as_str() == FIRST_ENTRY => {
                Summary::plain(SummaryCode::GrubDefaultFirst)
            }
            GrubSetting::Default(DefaultEntry::Entry(entry)) => {
                Summary::of(SummaryCode::GrubDefault, entry.as_str())
            }
            GrubSetting::Timeout(timeout) => match timeout.seconds() {
                None => Summary::plain(SummaryCode::GrubTimeoutKey),
                Some(0) => Summary::plain(SummaryCode::GrubTimeoutNone),
                Some(seconds) => Summary::of(SummaryCode::GrubTimeout, seconds.to_string()),
            },
            GrubSetting::KernelParameters(change) => GRUB_PARAMETERS.summary(change),
            GrubSetting::Submenus(on) => switch(
                on.is_on(),
                SummaryCode::GrubSubmenusOn,
                SummaryCode::GrubSubmenusOff,
            ),
            GrubSetting::SaveDefault(on) => switch(
                on.is_on(),
                SummaryCode::GrubSaveDefaultOn,
                SummaryCode::GrubSaveDefaultOff,
            ),
            GrubSetting::OsProber(on) => switch(
                on.is_on(),
                SummaryCode::GrubOsProberOn,
                SummaryCode::GrubOsProberOff,
            ),
            GrubSetting::Background(picture) => named(
                picture.as_ref().map(ToString::to_string),
                SummaryCode::GrubBackground,
                SummaryCode::GrubBackgroundNone,
            ),
            GrubSetting::Theme(theme) => named(
                theme.as_ref().map(ToString::to_string),
                SummaryCode::GrubTheme,
                SummaryCode::GrubThemeNone,
            ),
        }
    }
}

impl Domain for PlymouthThemes {
    type Item = Single;
    type State = PlymouthState;
    type Wish = PlymouthTheme;

    const ID: &'static str = "plymouth-theme";
    const STAGE: Stage = Stage::BOOT.after(10);
    const CODES: &'static [SummaryCode] = &[SummaryCode::PlymouthTheme];
    const GUARDS: Guarded = Guarded::By(&[Guard::Plymouth]);

    fn is_satisfied(_item: &Single, wish: &PlymouthTheme, state: &PlymouthState) -> bool {
        state.current.as_ref() == Some(wish)
    }

    fn plan(changes: &[(&Single, &PlymouthTheme)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |_, theme| {
            RootAction::SetPlymouthTheme {
                theme: theme.clone(),
            }
        })
    }

    fn key(_item: &Single) -> Cow<'_, str> {
        super::single_key::<Self>()
    }

    fn summary(_item: &Single, wish: &PlymouthTheme) -> Summary {
        Summary::of(SummaryCode::PlymouthTheme, wish.to_string())
    }
}
