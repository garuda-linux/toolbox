//! Fixed programs with fixed arguments, no shell.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::run;
use crate::procedure::{Builtin, Command, InitramfsRoot, Invocation, Program};
use crate::sdboot::LoaderChange;
use crate::{GRUB_CONFIG, GrubSettings, KernelParameters, PlymouthTheme};

/// Whether a UKI rebuild builds the initramfs first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Initramfs {
    Rebuild,
    Keep,
}

pub(super) fn set_grub_settings(settings: &GrubSettings) -> Vec<Invocation> {
    vec![Invocation::Builtin(Builtin::EditGrubDefaults(
        settings.clone(),
    ))]
}

/// What Arch's `update-grub` runs in a login shell, whose `LANG` makes
/// grub-mkconfig write the menu's language. Its failure fails the step:
/// the menu then still is the old one.
pub(super) fn generate_grub_config() -> Vec<Invocation> {
    vec![run(Command::new(Program::GrubMkconfig)
        .args(["-o".to_owned(), format!("/{GRUB_CONFIG}")])
        .system_lang())]
}

/// The initramfs holds the theme, so it is built again. Not with `-R`,
/// which always runs mkinitcpio. The program knows no `--`: the name's
/// rule keeps a `-` from its start.
pub(super) fn set_plymouth_theme(theme: &PlymouthTheme) -> Vec<Invocation> {
    vec![plymouth_theme(theme), system_initramfs()]
}

pub(super) fn plymouth_theme(theme: &PlymouthTheme) -> Invocation {
    run(Command::new(Program::PlymouthSetDefaultTheme).args([theme.as_str()]))
}

pub(super) fn set_kernel_cmdline(parameters: &KernelParameters) -> Vec<Invocation> {
    vec![Invocation::Builtin(Builtin::WriteKernelCmdline(
        parameters.clone(),
    ))]
}

/// Garuda's script hands kernel-install `/boot/initramfs-<kernel>.img`,
/// so a new theme needs that file built first.
pub(super) fn rebuild_ukis(initramfs: Initramfs) -> Vec<Invocation> {
    let ukis = Invocation::Builtin(Builtin::RebuildUkis {
        root: InitramfsRoot::System,
    });

    match initramfs {
        Initramfs::Rebuild => vec![system_initramfs(), ukis],
        Initramfs::Keep => vec![ukis],
    }
}

const fn system_initramfs() -> Invocation {
    Invocation::Builtin(Builtin::RebuildInitramfs {
        root: InitramfsRoot::System,
    })
}

pub(super) fn set_loader_settings(settings: &LoaderChange) -> Vec<Invocation> {
    vec![Invocation::Builtin(Builtin::EditLoaderConf(
        settings.clone(),
    ))]
}
