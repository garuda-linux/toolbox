//! Only root may read the ESP, so the helper hands out settings and
//! entries, never a file's text.

mod bootctl;
mod change;
mod entry;
mod esp;
mod pe;
mod settings;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use self::bootctl::{bootctl_default, default_only};
pub use self::change::{InvalidLoaderChangeError, LoaderChange, LoaderKey, LoaderSetting};
pub use self::entry::{EntryKind, LoaderEntry};
pub use self::esp::{EspPlace, esp_place};
pub use self::pe::{HEADER_BYTES, Section, sections};
pub use self::settings::{LoaderSettings, LoaderTimeout};
use crate::protocol::{DecodeError, decode};
use crate::{KernelRelease, LoaderEntryId};

pub const LOADER_CONF: &str = "loader/loader.conf";
/// Relative to `/`. kernel-install builds it into every UKI.
pub const KERNEL_CMDLINE: &str = "etc/kernel/cmdline";
pub const UKI_FOLDER: &str = "EFI/Linux";
pub const ENTRIES_FOLDER: &str = "loader/entries";

/// Far more than a real ESP holds, so the answer stays small.
pub const MAX_ENTRIES: usize = 256;

/// A decoded menu is cut to [`MAX_ENTRIES`] like a read one, so no answer
/// hands on more.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RawSdBootMenu")]
pub struct SdBootMenu {
    pub settings: LoaderSettings,
    pub entries: Vec<LoaderEntry>,
    /// systemd-boot's own default, as `bootctl` names it. `None` while
    /// bootctl did not answer.
    pub default: Option<LoaderEntryId>,
    /// Entry files that could not be read or are no entry.
    pub skipped: usize,
    /// Entries past [`MAX_ENTRIES`], left out.
    pub cut: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSdBootMenu {
    settings: LoaderSettings,
    entries: Vec<LoaderEntry>,
    #[serde(default)]
    default: Option<LoaderEntryId>,
    skipped: usize,
    cut: usize,
}

impl From<RawSdBootMenu> for SdBootMenu {
    fn from(raw: RawSdBootMenu) -> Self {
        let mut menu = Self {
            settings: raw.settings,
            entries: raw.entries,
            default: raw.default,
            skipped: raw.skipped,
            cut: raw.cut,
        };

        menu.cut_to_limit();
        menu
    }
}

impl SdBootMenu {
    /// # Errors
    ///
    /// [`DecodeError`] for anything but a menu.
    pub fn parse(line: &str) -> Result<Self, DecodeError> {
        decode(line)
    }

    pub fn cut_to_limit(&mut self) {
        let over = self.entries.len().saturating_sub(MAX_ENTRIES);

        self.entries.truncate(MAX_ENTRIES);
        self.cut = self.cut.saturating_add(over);
    }

    pub fn choosable(&self) -> impl Iterator<Item = &LoaderEntry> {
        self.entries.iter().filter(|entry| !entry.is_snapshot())
    }

    pub fn kernel_entry(&self, release: &KernelRelease) -> Option<&LoaderEntry> {
        self.choosable()
            .find(|entry| !entry.is_fallback() && entry.uname.as_ref() == Some(release))
    }
}

/// Whether `/etc/kernel/install.conf` makes kernel-install build UKIs.
pub fn is_uki_layout(install_conf: &str) -> bool {
    install_conf.lines().any(|line| line.trim() == "layout=uki")
}
