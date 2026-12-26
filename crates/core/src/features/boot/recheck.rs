//! The guards of restored boot changes. Only root may read `loader.conf`, so
//! none of them compares with it.

use toolbox_plan::{GrubKey, PlymouthTheme};
use toolbox_state::boot::{BootLoader, CurrentGrub, PlymouthState};
use toolbox_state::probes::Probe;

use super::{Refusal, kernel, plymouth_has};
use crate::domains::{
    GrubDefaults, KernelKey, KernelSetting, LoaderSettingsDomain, PlymouthThemes,
    SdBootKernelDomain,
};
use crate::features::missing::{Wait, part_or_why, reject_all};
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Snapshot};

/// Drops every queued theme Plymouth does not have installed, and all of
/// them where the installed ones cannot be read.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let installed = snapshot.part::<PlymouthState>();
    let missing = part_or_why(snapshot, installed, &[Probe::Plymouth])?.err();

    let refusal = |theme: &PlymouthTheme| {
        missing.clone().or_else(|| {
            (!plymouth_has(theme, snapshot)).then(|| Why::of(Refusal::UnknownTheme, theme.as_str()))
        })
    };

    let mut dropped = reject_refused::<PlymouthThemes>(changes, |_, theme, _| refusal(theme));

    dropped.extend(reject_refused::<SdBootKernelDomain>(
        changes,
        |_, wish, _| match wish {
            KernelSetting::PlymouthTheme(theme) => refusal(theme),
            KernelSetting::Parameters(_) => None,
        },
    ));

    Ok(dropped)
}

/// Drops a queued command line when the file holds one the page leaves
/// alone ([`Refusal::CustomCommandLine`]), on GRUB and on systemd-boot. The
/// settings of a boot loader whose file is missing all go, and those of
/// `loader.conf` where systemd-boot does not start the system or the boot
/// loader could not be read.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub fn recheck_grub(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let grub = part_or_why(snapshot, snapshot.part::<CurrentGrub>(), &[Probe::Grub])?;
    let kernel = part_or_why(
        snapshot,
        kernel(snapshot),
        &[Probe::BootLoader, Probe::KernelCmdline],
    )?;

    let loader = snapshot.part::<BootLoader>();
    let sdboot = loader.filter(|loader| **loader == BootLoader::SystemdBoot);
    let no_sdboot = part_or_why(snapshot, sdboot, &[Probe::BootLoader])?.err();

    let mut dropped = match grub {
        Ok(grub) => {
            let custom = grub.0.kernel_parameters.is_err();
            reject_refused::<GrubDefaults>(changes, |key, _, _| {
                (custom && *key == GrubKey::KernelParameters)
                    .then(|| Why::of(Refusal::CustomCommandLine, ""))
            })
        }
        Err(why) => reject_all::<GrubDefaults>(changes, &why),
    };

    dropped.extend(match kernel {
        Ok(kernel) => {
            let custom = kernel.cmdline.parameters.is_none();
            reject_refused::<SdBootKernelDomain>(changes, |key, _, _| {
                (custom && *key == KernelKey::Parameters)
                    .then(|| Why::of(Refusal::CustomKernelCmdline, ""))
            })
        }
        Err(why) => reject_all::<SdBootKernelDomain>(changes, &why),
    });

    dropped.extend(reject_refused::<LoaderSettingsDomain>(
        changes,
        |_, _, _| no_sdboot.clone(),
    ));

    Ok(dropped)
}
