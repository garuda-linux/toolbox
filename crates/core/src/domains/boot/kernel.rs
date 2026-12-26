#[cfg(test)]
mod tests;

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use toolbox_plan::{
    Initramfs, KernelParameters, ParametersChange, ParametersChangeError, PlannedAction,
    PlymouthTheme, RootAction,
};
use toolbox_state::boot::SdBootKernel;

use super::parameters::ParameterCodes;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};
use crate::{ChangeSet, Snapshot, SummaryCode};

const PARAMETERS: ParameterCodes = ParameterCodes {
    add: SummaryCode::SdbootParametersAdd,
    remove: SummaryCode::SdbootParametersRemove,
    change: SummaryCode::SdbootParametersChange,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KernelKey {
    Parameters,
    PlymouthTheme,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "kebab-case")]
pub enum KernelSetting {
    Parameters(ParametersChange),
    PlymouthTheme(PlymouthTheme),
}

/// What systemd-boot builds into its UKIs. One domain for the command
/// line and the Plymouth theme, so both share one rebuild at the end.
#[derive(Debug)]
pub struct SdBootKernelDomain;

impl KernelSetting {
    pub const fn key(&self) -> KernelKey {
        match self {
            Self::Parameters(_) => KernelKey::Parameters,
            Self::PlymouthTheme(_) => KernelKey::PlymouthTheme,
        }
    }
}

impl SdBootKernelDomain {
    pub(crate) fn want(changes: &mut ChangeSet, setting: KernelSetting, snapshot: &Snapshot) {
        changes.want::<Self>(setting.key(), setting, snapshot);
    }

    pub(crate) fn parameters_change(changes: &ChangeSet) -> Option<&ParametersChange> {
        match changes.wish::<Self>(&KernelKey::Parameters) {
            Some(KernelSetting::Parameters(change)) => Some(change),
            Some(KernelSetting::PlymouthTheme(_)) | None => None,
        }
    }

    /// The line of `kernel` with the queued change. `None` without one.
    pub(crate) fn queued_parameters(
        kernel: &SdBootKernel,
        changes: &ChangeSet,
    ) -> Option<Result<KernelParameters, ParametersChangeError>> {
        Self::parameters_change(changes).map(|change| change.on(kernel.cmdline.parameters.as_ref()))
    }

    pub(crate) fn queued_theme(changes: &ChangeSet) -> Option<PlymouthTheme> {
        match changes.wish::<Self>(&KernelKey::PlymouthTheme) {
            Some(KernelSetting::PlymouthTheme(theme)) => Some(theme.clone()),
            Some(KernelSetting::Parameters(_)) | None => None,
        }
    }
}

impl Domain for SdBootKernelDomain {
    type Item = KernelKey;
    type State = SdBootKernel;
    type Wish = KernelSetting;

    const ID: &'static str = "sdboot-kernel";
    /// After the loader settings: a failed one leaves the slow rebuild
    /// undone.
    const STAGE: Stage = Stage::BOOT.after(11);
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::SdbootParametersAdd,
        SummaryCode::SdbootParametersChange,
        SummaryCode::SdbootParametersRemove,
        SummaryCode::SdbootPlymouthTheme,
    ];
    const GUARDS: Guarded = Guarded::By(&[Guard::Grub, Guard::Plymouth]);

    fn fits(item: &KernelKey, wish: &KernelSetting) -> bool {
        wish.key() == *item
    }

    fn is_satisfied(_item: &KernelKey, wish: &KernelSetting, state: &SdBootKernel) -> bool {
        match wish {
            KernelSetting::Parameters(change) => {
                change.is_met_by(state.cmdline.parameters.as_ref())
            }
            KernelSetting::PlymouthTheme(theme) => state.theme.as_ref() == Some(theme),
        }
    }

    fn plan(changes: &[(&KernelKey, &KernelSetting)]) -> Vec<Staged> {
        let settings = changes.iter().map(|(_, wish)| match wish {
            KernelSetting::Parameters(parameters) => RootAction::SetKernelCmdline {
                parameters: parameters.clone(),
            },
            KernelSetting::PlymouthTheme(theme) => RootAction::SelectPlymouthTheme {
                theme: theme.clone(),
            },
        });

        let initramfs = if changes
            .iter()
            .any(|(item, _)| **item == KernelKey::PlymouthTheme)
        {
            Initramfs::Rebuild
        } else {
            Initramfs::Keep
        };

        settings
            .chain([RootAction::RebuildUkis { initramfs }])
            .map(|action| Staged::at(Self::STAGE, PlannedAction::Root(action)))
            .collect()
    }

    fn key(item: &KernelKey) -> Cow<'_, str> {
        Cow::Borrowed(match item {
            KernelKey::Parameters => "parameters",
            KernelKey::PlymouthTheme => "plymouth-theme",
        })
    }

    fn summary(_item: &KernelKey, wish: &KernelSetting) -> Summary {
        match wish {
            KernelSetting::Parameters(change) => PARAMETERS.summary(change),
            KernelSetting::PlymouthTheme(theme) => {
                Summary::of(SummaryCode::SdbootPlymouthTheme, theme.as_str())
            }
        }
    }
}
