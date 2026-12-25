#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use toolbox_plan::sdboot::{LoaderSettings, SdBootMenu, is_uki_layout};
use toolbox_plan::{GrubState, KernelParameters, KernelRelease, LoaderEntryId, PlymouthTheme};

use crate::Snapshot;

/// efivarfs puts the variable's attributes before its value.
const ATTRIBUTE_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootLoader {
    Grub,
    SystemdBoot,
    Unknown,
}

/// Whether `/etc/default/grub` exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrubDefaults {
    Present,
    Missing,
}

impl BootLoader {
    /// `LoaderInfo` names the loader that started this boot, so it wins over
    /// files another loader left behind.
    pub fn detect(
        loader_info: Option<&[u8]>,
        grub_defaults: GrubDefaults,
        install_conf: Option<&str>,
    ) -> Self {
        let name = loader_info.and_then(loader_name).unwrap_or_default();
        if name.starts_with("systemd-boot ") {
            return Self::SystemdBoot;
        }

        if !name.starts_with("GRUB ") && install_conf.is_some_and(is_uki_layout) {
            Self::SystemdBoot
        } else if grub_defaults == GrubDefaults::Present {
            Self::Grub
        } else {
            Self::Unknown
        }
    }

    /// Whether systemd-boot started the system, `false` until that is read.
    pub fn is_sdboot(snapshot: &Snapshot) -> bool {
        snapshot.part::<Self>() == Some(&Self::SystemdBoot)
    }
}

/// The command line kernel-install builds into every UKI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelCmdline {
    /// `None` when a word cannot be written back word for word, such as a
    /// quoted value: the page leaves the line alone then.
    pub parameters: Option<KernelParameters>,
    pub line: String,
    pub source: CmdlineSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmdlineSource {
    /// `/etc/kernel/cmdline`.
    KernelFile,
    /// `/proc/cmdline`, because `/etc/kernel/cmdline` is missing and
    /// kernel-install takes the running one then.
    Running,
}

impl KernelCmdline {
    pub fn read(text: &str, source: CmdlineSource) -> Self {
        Self {
            parameters: KernelParameters::parse(text),
            line: text.trim().to_owned(),
            source,
        }
    }
}

/// One part for both, because one UKI rebuild carries a new command line
/// and a new Plymouth theme alike. Only on systemd-boot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdBootKernel {
    pub cmdline: KernelCmdline,
    /// `None` without Plymouth or without a theme named.
    pub theme: Option<PlymouthTheme>,
}

/// The menu of systemd-boot as far as a change compares with it. Only root
/// may read the ESP, so this joins the snapshot once the Boot page's menu
/// read brings it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrentLoader {
    pub settings: LoaderSettings,
    /// The kernel release each image holds, which its file name may lack.
    pub releases: BTreeMap<LoaderEntryId, KernelRelease>,
}

/// What `/etc/default/grub` says. Missing from the snapshot on a system
/// without the file: GRUB is not its boot loader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentGrub(pub GrubState);

/// The installed Plymouth themes and the one in use. Missing from the
/// snapshot without Plymouth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlymouthState {
    pub themes: Vec<PlymouthTheme>,
    /// `None` when no config file names one.
    pub current: Option<PlymouthTheme>,
}

/// What the system runs on. The boot splash works in a limited way in a
/// virtual machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    Virtual,
    Physical,
}

impl From<&SdBootMenu> for CurrentLoader {
    fn from(menu: &SdBootMenu) -> Self {
        Self {
            settings: menu.settings.clone(),
            releases: menu
                .entries
                .iter()
                .filter_map(|entry| Some((entry.id.clone(), entry.uname.clone()?)))
                .collect(),
        }
    }
}

impl crate::Part for CurrentGrub {}
impl crate::Part for CurrentLoader {}
impl crate::Part for PlymouthState {}
impl crate::Part for SdBootKernel {}
impl crate::Part for BootLoader {}
impl crate::Part for Machine {}

fn loader_name(variable: &[u8]) -> Option<String> {
    let units = variable
        .get(ATTRIBUTE_BYTES..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0);

    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .ok()
}

/// Whether GRUB booted a Btrfs snapshot, whose root subvolume lies under
/// `.snapshots`.
pub fn booted_from_snapshot(cmdline: &str) -> bool {
    cmdline.contains(".snapshots")
}
