//! The guards of restored boot changes.

use toolbox_plan::{GrubKey, PlymouthTheme};
use toolbox_state::boot::PlymouthState;

use super::{Refusal, grub, kernel, plymouth_has};
use crate::domains::{GrubDefaults, KernelKey, KernelSetting, PlymouthThemes, SdBootKernelDomain};
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Snapshot};

/// Drops every queued theme Plymouth does not have installed.
///
/// `None` without the list of installed themes: nothing can be checked
/// then and everything stays.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    snapshot.part::<PlymouthState>()?;

    let mut dropped = reject_refused::<PlymouthThemes>(changes, |_, theme, _| {
        (!plymouth_has(theme, snapshot)).then(|| unknown(theme))
    });

    dropped.extend(reject_refused::<SdBootKernelDomain>(
        changes,
        |_, wish, _| match wish {
            KernelSetting::PlymouthTheme(theme) if !plymouth_has(theme, snapshot) => {
                Some(unknown(theme))
            }
            KernelSetting::PlymouthTheme(_) | KernelSetting::Parameters(_) => None,
        },
    ));

    Some(dropped)
}

fn unknown(theme: &PlymouthTheme) -> Why {
    Why::of(Refusal::UnknownTheme, theme.as_str())
}

/// Drops a queued command line when the file holds one the page leaves
/// alone ([`Refusal::CustomCommandLine`]), on GRUB and on systemd-boot.
///
/// `None` without the file.
pub fn recheck_grub(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    if let Some(kernel) = kernel(snapshot) {
        let custom = kernel.cmdline.parameters.is_none();
        return Some(reject_refused::<SdBootKernelDomain>(
            changes,
            |key, _, _| {
                (custom && *key == KernelKey::Parameters)
                    .then(|| Why::of(Refusal::CustomKernelCmdline, ""))
            },
        ));
    }

    let custom = grub(snapshot).ok()?.kernel_parameters.is_err();
    Some(reject_refused::<GrubDefaults>(changes, |key, _, _| {
        (custom && *key == GrubKey::KernelParameters)
            .then(|| Why::of(Refusal::CustomCommandLine, ""))
    }))
}
