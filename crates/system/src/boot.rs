//! What the Boot options page reads. The boot menus of GRUB and
//! systemd-boot are no parts of the snapshot: their files are usually
//! root's alone, so reading one may start the root helper, which only
//! happens when the page asks.

#[cfg(test)]
mod tests;

mod sdboot;

use core::fmt;
use core::sync::atomic::AtomicBool;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use toolbox_exec::{Environment, locate_program};
use toolbox_plan::procedure::Program;
use toolbox_plan::protocol::{MAX_LINE_BYTES, ReadKind};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{
    EFI_FIRMWARE, GRUB_CONFIG, GRUB_DEFAULTS, GrubMenu, GrubPlatform, GrubState, PlymouthTheme, ini,
};
use toolbox_state::boot::{BootLoader, CurrentGrub, KernelCmdline, Machine, PlymouthState};

use crate::diagnostics::HelperReads;
use crate::error::{MissingFactError, ProbeError, SourceError, Subject};
use crate::pkexec::{self, HelperError, HelperRun, Refusal};
use crate::{command, files};

const GRUB_MKCONFIG: &str = "usr/bin/grub-mkconfig";
const PLYMOUTH_THEMES: &str = "usr/share/plymouth/themes";
/// The administrator's choice, then the distribution's.
const PLYMOUTH_CONFIGS: [&str; 2] = [
    "etc/plymouth/plymouthd.conf",
    "usr/share/plymouth/plymouthd.defaults",
];

pub trait BootSource: Send + Sync {
    /// The variables of `/etc/default/grub`.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without the file (GRUB is not the boot
    /// loader), a failed [`ProbeError`] when it cannot be read, or
    /// when it is gone from a system that boots with GRUB.
    fn grub(&self) -> Result<CurrentGrub, ProbeError>;

    /// The installed Plymouth themes and the one in use.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without Plymouth's theme folder.
    fn plymouth(&self) -> Result<PlymouthState, ProbeError>;

    /// Whether the system runs in a virtual machine.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `systemd-detect-virt`.
    fn virtual_machine(&self) -> Result<Machine, ProbeError>;

    /// # Errors
    ///
    /// A failed [`ProbeError`] when a file that names the loader cannot be
    /// read.
    fn loader(&self) -> Result<BootLoader, ProbeError>;

    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/etc/kernel/cmdline`.
    fn kernel_cmdline(&self) -> Result<KernelCmdline, ProbeError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuRead {
    Known(GrubMenu),
    SdBoot(SdBootMenu),
    /// No `grub.cfg`: GRUB never generated a menu here.
    Missing,
    /// pkexec did not run the helper.
    Refused(Refusal),
    /// Why the menu is not known: the helper failed.
    Unknown(HelperError),
    /// The user may read the menu, yet it could not be read.
    Unreadable(io::ErrorKind),
    /// The caller set the cancel flag while the helper ran.
    Cancelled,
}

/// Reads the boot menu. Blocks and may start the root helper, so call it
/// off the GUI thread and only when the page asks.
pub trait BootMenuSource: Send + Sync {
    /// The menu. A read through the helper waits for the password dialog
    /// until `cancel` is set.
    fn menu(&self, cancel: &Arc<AtomicBool>) -> MenuRead;
}

/// [`BootSource`] from the files below a root folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemBoot {
    root: PathBuf,
    detect_virt: PathBuf,
}

/// [`BootMenuSource`]: the app reads `grub.cfg` itself where the user
/// may, and asks the helper's `read grub-menu` where the system says no.
pub struct SystemBootMenu {
    root: PathBuf,
    helper: Arc<dyn HelperReads>,
}

impl fmt::Debug for SystemBootMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemBootMenu")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl SystemBoot {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::new(
            "/",
            locate_program(Program::SystemdDetectVirt, Environment::Inherited),
        )
    }

    /// Another root folder and detection program, for tests.
    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(root: impl Into<PathBuf>, detect_virt: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            detect_virt: detect_virt.into(),
        }
    }

    /// A system with GRUB's programs and a menu they wrote, and no other
    /// loader that started it, lost the file at `path`. Any other system
    /// without it boots with something else. A file nobody can look up counts
    /// as there, so the read fails instead of hiding GRUB.
    fn without_defaults(&self, path: &Path) -> ProbeError {
        let other_loader = matches!(self.loader(), Ok(BootLoader::SystemdBoot));
        let written = [GRUB_CONFIG, GRUB_MKCONFIG]
            .iter()
            .all(|file| self.root.join(file).try_exists().unwrap_or(true));

        if other_loader || !written {
            return ProbeError::Unavailable;
        }

        ProbeError::Failed(SourceError::Io {
            what: Subject::Data(path.display().to_string()),
            error: Arc::new(io::ErrorKind::NotFound.into()),
        })
    }

    /// The theme a Plymouth config names, when it is installed.
    fn named_theme(
        &self,
        config: &str,
        installed: &[PlymouthTheme],
    ) -> Result<Option<PlymouthTheme>, ProbeError> {
        Ok(files::read_optional(&self.root.join(config))?
            .and_then(|text| theme_of(&text))
            .filter(|theme| installed.contains(theme)))
    }
}

impl BootSource for SystemBoot {
    fn grub(&self) -> Result<CurrentGrub, ProbeError> {
        let path = self.root.join(GRUB_DEFAULTS);
        let Some(text) = files::read_optional(&path)? else {
            return Err(self.without_defaults(&path));
        };

        if is_no_grub_file(&text) {
            return Err(SourceError::Missing(MissingFactError::Entries { path }).into());
        }

        Ok(CurrentGrub(GrubState::read(&text)))
    }

    /// A theme is a folder with a `<name>.plymouth` file of its name, as
    /// `plymouth-set-default-theme --list` takes it.
    fn plymouth(&self) -> Result<PlymouthState, ProbeError> {
        let mut themes: Vec<PlymouthTheme> = files::entries(&self.root.join(PLYMOUTH_THEMES))?
            .into_iter()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;

                entry
                    .path()
                    .join(format!("{name}.plymouth"))
                    .is_file()
                    .then_some(name)
            })
            .filter_map(|name| PlymouthTheme::new(name).ok())
            .collect();

        themes.sort();

        let current = PLYMOUTH_CONFIGS
            .into_iter()
            .find_map(|config| self.named_theme(config, &themes).transpose())
            .transpose()?;

        Ok(PlymouthState { themes, current })
    }

    /// `--vm` leaves containers out: it exits with 0 and names the
    /// hypervisor only in a virtual machine.
    fn virtual_machine(&self) -> Result<Machine, ProbeError> {
        let finished = command::run_local(self.detect_virt.as_os_str(), &["--vm"])?;
        let named = !matches!(finished.stdout.trim(), "" | "none");

        Ok(if finished.status.success() && named {
            Machine::Virtual
        } else {
            Machine::Physical
        })
    }

    fn loader(&self) -> Result<BootLoader, ProbeError> {
        sdboot::loader(&self.root)
    }

    fn kernel_cmdline(&self) -> Result<KernelCmdline, ProbeError> {
        sdboot::kernel_cmdline(&self.root)
    }
}

impl SystemBootMenu {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system(helper: Arc<dyn HelperReads>) -> Self {
        Self::new(Path::new("/"), helper)
    }

    /// Another root folder, for tests.
    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(root: &Path, helper: Arc<dyn HelperReads>) -> Self {
        Self {
            root: root.to_owned(),
            helper,
        }
    }

    /// The helper's answer is decoded into the same type it was made
    /// from, so anything but a menu is refused whole.
    fn ask_helper<T, E>(
        &self,
        kind: ReadKind,
        cancel: &Arc<AtomicBool>,
        parse: fn(&str) -> Result<T, E>,
        wrap: fn(T) -> MenuRead,
    ) -> MenuRead {
        let mut command = self.helper.read_command(kind);

        match pkexec::ask(&mut command, MAX_LINE_BYTES, cancel) {
            HelperRun::Answered(line) => {
                parse(line.trim_end()).map_or(MenuRead::Unknown(HelperError::Unreadable), wrap)
            }
            HelperRun::Refused(refusal) => MenuRead::Refused(refusal.into()),
            HelperRun::Failed(reason) => MenuRead::Unknown(reason),
            HelperRun::Cancelled => MenuRead::Cancelled,
        }
    }
}

impl BootMenuSource for SystemBootMenu {
    fn menu(&self, cancel: &Arc<AtomicBool>) -> MenuRead {
        match sdboot::loader(&self.root) {
            Ok(BootLoader::SystemdBoot) => return self.sdboot_menu(cancel),
            Ok(BootLoader::Grub | BootLoader::Unknown) => {}
            Err(ProbeError::Failed(SourceError::Io { what: _, error })) => {
                return MenuRead::Unreadable(error.kind());
            }
            Err(_) => return MenuRead::Unreadable(io::ErrorKind::Other),
        }

        match files::read_lossy(&self.root.join(GRUB_CONFIG)) {
            Ok(config) => {
                MenuRead::Known(GrubMenu::for_platform(&config, grub_platform(&self.root)))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => MenuRead::Missing,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                self.ask_helper(ReadKind::GrubMenu, cancel, GrubMenu::parse, MenuRead::Known)
            }
            Err(error) => MenuRead::Unreadable(error.kind()),
        }
    }
}

/// The firmware the system below `root` started on, which picks the
/// branches of `grub.cfg` GRUB shows.
#[must_use = "it only reads the firmware folder"]
pub fn grub_platform(root: &Path) -> GrubPlatform {
    GrubPlatform::from_efi_firmware(root.join(EFI_FIRMWARE).is_dir())
}

/// The file is a shell script, so any line may stand in it. One that has
/// lines and names no variable of GRUB in any, not even in a comment, is
/// something else. An empty file is one with GRUB's defaults.
fn is_no_grub_file(text: &str) -> bool {
    let says_something = text
        .lines()
        .map(str::trim)
        .any(|line| !line.is_empty() && !line.starts_with('#'));

    says_something && !text.contains("GRUB_")
}

/// The `Theme=` of a Plymouth config, whatever its section.
fn theme_of(config: &str) -> Option<PlymouthTheme> {
    let (_, _, name) = ini::entries(config).find(|&(_, key, _)| key == "Theme")?;

    PlymouthTheme::new(name).ok()
}
