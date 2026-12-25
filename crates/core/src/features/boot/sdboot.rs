//! On systemd-boot the parameters live in `/etc/kernel/cmdline`, and the
//! Plymouth theme shares the rebuild of the UKIs with them.

use toolbox_plan::sdboot::{LoaderEntry, LoaderSetting, LoaderSettings, SdBootMenu};
use toolbox_plan::{KernelParameters, LoaderDefault, PackageName};
use toolbox_state::boot::{BootLoader, CurrentLoader, SdBootKernel};
use toolbox_state::kernels::KernelReleases;

use super::default::loader_leaves;
use super::{Refusal, refused};
use crate::domains::{LoaderSettingsDomain, SdBootKernelDomain};
use crate::{ChangeSet, Snapshot};

/// Whether the page keeps `parameter`: `root` and `rootflags` name the root
/// file system, `rw` mounts it writable. A bare name counts too, as a removal
/// by name takes every value.
pub fn is_protected(parameter: &str) -> bool {
    let name = parameter
        .split_once('=')
        .map_or(parameter, |(name, _)| name);

    parameter == "rw" || matches!(name, "root" | "rootflags")
}

/// `None` on GRUB, and on systemd-boot while the command line is unread or
/// could not be read.
pub fn kernel(snapshot: &Snapshot) -> Option<&SdBootKernel> {
    snapshot
        .part::<SdBootKernel>()
        .filter(|_| BootLoader::is_sdboot(snapshot))
}

pub(super) fn parameters(
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<KernelParameters, Refusal> {
    let kernel = kernel(snapshot).ok_or(Refusal::NoKernelCmdline)?;

    SdBootKernelDomain::queued_parameters(kernel, changes).map_or_else(
        || {
            let parameters = kernel.cmdline.parameters.clone();
            parameters.ok_or(Refusal::CustomKernelCmdline)
        },
        |queued| queued.map_err(|error| refused(error, Refusal::CustomKernelCmdline)),
    )
}

/// `None` for a kernel that is not installed or has no image yet.
pub fn kernel_default(
    menu: &SdBootMenu,
    kernel: &PackageName,
    snapshot: &Snapshot,
) -> Option<LoaderDefault> {
    let release = snapshot.part::<KernelReleases>()?.0.get(kernel)?;

    menu.kernel_entry(release).map(LoaderEntry::default_pattern)
}

/// The loader settings as the page shows them: the file's, each one a
/// queued change overrides.
pub fn wanted_loader(file: &LoaderSettings, changes: &ChangeSet) -> LoaderSettings {
    let mut settings = file.clone();

    for (_, setting) in changes.queued_iter::<LoaderSettingsDomain>() {
        match setting {
            LoaderSetting::Timeout(timeout) => settings.timeout = *timeout,
            LoaderSetting::Default(default) => settings.default.clone_from(default),
            LoaderSetting::Editor(on) => settings.editor = *on,
            LoaderSetting::AutoEntries(on) => settings.auto_entries = *on,
            LoaderSetting::AutoFirmware(on) => settings.auto_firmware = *on,
        }
    }

    settings
}

/// Queues a setting of systemd-boot's `loader.conf`, for the window and
/// the command line alike.
///
/// # Errors
///
/// [`Refusal::Remembers`] for a default entry, which would switch
/// remembering off without a word, and [`Refusal::KernelLeaving`].
pub fn set_loader(
    setting: LoaderSetting,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    if let LoaderSetting::Default(Some(default)) = &setting
        && !default.is_saved()
    {
        if remembers(changes, snapshot) {
            return Err(Refusal::Remembers);
        }

        if loader_leaves(default, changes, snapshot) {
            return Err(Refusal::KernelLeaving);
        }
    }

    LoaderSettingsDomain::want(changes, setting, snapshot);
    Ok(())
}

fn remembers(changes: &ChangeSet, snapshot: &Snapshot) -> bool {
    let file = snapshot
        .part::<CurrentLoader>()
        .map_or_else(LoaderSettings::default, |loader| loader.settings.clone());

    wanted_loader(&file, changes)
        .default
        .is_some_and(|default| default.is_saved())
}
