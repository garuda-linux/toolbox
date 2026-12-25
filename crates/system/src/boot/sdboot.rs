#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::io;
use std::path::Path;
use std::sync::Arc;

use toolbox_exec::{Environment, locate_program, sdboot_menu};
use toolbox_fs::absent_as_none;
use toolbox_plan::procedure::uki_rebuilds;
use toolbox_plan::protocol::{ProgramAnswer, ReadKind};
use toolbox_plan::sdboot::{KERNEL_CMDLINE, SdBootMenu, bootctl_default};
use toolbox_plan::{GRUB_DEFAULTS, LoaderEntryId};
use toolbox_state::boot::{BootLoader, CmdlineSource, GrubDefaults, KernelCmdline};

use super::{MenuRead, SystemBootMenu};
use crate::diagnostics::HelperReads;
use crate::error::{ProbeError, from_io};
use crate::host::container_marked;
use crate::pkexec::{self, HelperRun};
use crate::{command, files};

const LOADER_INFO: &str =
    "sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";
const INSTALL_CONF: &str = "etc/kernel/install.conf";
const PROC_CMDLINE: &str = "proc/cmdline";

impl SystemBootMenu {
    /// The ESP is usually root's alone, so this may start the helper.
    pub(super) fn sdboot_menu(&self, cancel: &Arc<AtomicBool>) -> MenuRead {
        match sdboot_menu(&self.root) {
            Ok(mut menu) => {
                menu.default = default_as_user();
                MenuRead::SdBoot(menu)
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                match self.ask_helper(
                    ReadKind::SdBootMenu,
                    cancel,
                    SdBootMenu::parse,
                    MenuRead::SdBoot,
                ) {
                    MenuRead::SdBoot(mut menu) => {
                        menu.default = default_through_helper(self.helper.as_ref(), cancel);
                        MenuRead::SdBoot(menu)
                    }
                    other @ (MenuRead::Known(_)
                    | MenuRead::Missing
                    | MenuRead::Refused(_)
                    | MenuRead::Unknown(_)
                    | MenuRead::Unreadable(_)
                    | MenuRead::Cancelled) => other,
                }
            }
            Err(error) => MenuRead::Unreadable(error.kind()),
        }
    }
}

/// bootctl's default, run as the user where the ESP is readable. A missing
/// or failing bootctl leaves the default unknown.
fn default_as_user() -> Option<LoaderEntryId> {
    let (program, arguments) = ReadKind::SdBootDefault.program()?;
    let path = locate_program(program, Environment::Inherited);
    let finished = command::run(path.as_os_str(), arguments)
        .inspect_err(|error| tracing::debug!("the sd-boot default stays unknown: {error}"))
        .ok()?;

    if !finished.status.success() {
        tracing::debug!("the sd-boot default stays unknown: {}", finished.failure());
        return None;
    }

    bootctl_default(&finished.stdout)
}

/// bootctl's default through the helper, where the ESP is root's alone.
/// Another answer than a run with exit code 0 leaves the default unknown.
fn default_through_helper(
    helper: &dyn HelperReads,
    cancel: &Arc<AtomicBool>,
) -> Option<LoaderEntryId> {
    let mut command = helper.read_command(ReadKind::SdBootDefault);

    match pkexec::ask(&mut command, ProgramAnswer::MAX_LINE_BYTES, cancel) {
        HelperRun::Answered(line) => match ProgramAnswer::parse(line.trim_end()) {
            Ok(ProgramAnswer::Ran {
                output,
                errors,
                code,
                truncated: _,
            }) => {
                if code == Some(0_i32) {
                    bootctl_default(&output)
                } else {
                    tracing::debug!(
                        "the sd-boot default stays unknown: bootctl ended with {code:?}: {errors}"
                    );

                    None
                }
            }
            Ok(ProgramAnswer::Missing) => None,
            Err(error) => {
                tracing::warn!("bootctl answer skipped: {error}");

                None
            }
        },
        HelperRun::Failed(error) => {
            tracing::debug!("the sd-boot default stays unknown: {error}");
            None
        }
        HelperRun::Refused(_) | HelperRun::Cancelled => None,
    }
}

/// # Errors
///
/// A failed [`ProbeError`] when `LoaderInfo`, `install.conf` or GRUB's file
/// cannot be looked up or read: a guess would show the wrong loader's page.
pub(super) fn loader(root: &Path) -> Result<BootLoader, ProbeError> {
    let info_path = root.join(LOADER_INFO);
    let info = absent_as_none(std::fs::read(&info_path))
        .map_err(|error| from_io(info_path.display(), error))?;

    let install_conf = files::read_optional(&root.join(INSTALL_CONF))?;
    let grub_path = root.join(GRUB_DEFAULTS);
    let grub_exists = grub_path
        .try_exists()
        .map_err(|error| from_io(grub_path.display(), error))?;

    let grub_defaults = if grub_exists {
        GrubDefaults::Present
    } else {
        GrubDefaults::Missing
    };

    Ok(BootLoader::detect(
        info.as_deref(),
        grub_defaults,
        install_conf.as_deref(),
    ))
}

pub(super) fn kernel_cmdline(root: &Path) -> Result<KernelCmdline, ProbeError> {
    if let Some(text) = files::read_optional(&root.join(KERNEL_CMDLINE))? {
        return Ok(KernelCmdline::read(&text, CmdlineSource::KernelFile));
    }

    // kernel-install takes the running line, other builders such as
    // NixOS' write their entries without the file.
    let builds = uki_rebuilds()
        .iter()
        .any(|command| command.program().below(root).is_file());

    // The running line in a container is the one of its host's kernel.
    if !builds || container_marked(root) {
        return Err(ProbeError::Unavailable);
    }

    files::read(&root.join(PROC_CMDLINE))
        .map(|text| KernelCmdline::read(&text, CmdlineSource::Running))
}
