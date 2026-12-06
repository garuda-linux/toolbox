#[cfg(test)]
mod tests;

use serde::Serialize;
use strum::VariantArray as _;
use toolbox_plan::{
    DefaultEntry, GrubKey, GrubMenu, GrubPicture, GrubThemeFile, GrubTimeout, KernelParameters,
    LoaderEntryId, MenuEntry, MenuEntryId, PlymouthTheme,
};
use toolbox_state::boot::{CurrentGrub, PlymouthState, SdBootKernel};
use toolbox_text::OutsideText;

use super::{Flag, Machine, PictureSource, free_parameters, is_protected, shown};
use crate::domains::{GrubDefaults, PlymouthThemes, SdBootKernelDomain};
use crate::{ChangeSet, Single, Snapshot};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct EntryRow {
    #[serde(rename = "id")]
    pub entry: BootEntryId,
    pub title: OutsideText,
    pub parent: Option<OutsideText>,
}

/// What `boot set default` takes, as the boot loader names it. Plain text
/// in JSON, as both kinds are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum BootEntryId {
    Grub(MenuEntryId),
    SdBoot(LoaderEntryId),
}

impl BootEntryId {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Grub(id) => id.as_str(),
            Self::SdBoot(id) => id.as_str(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    Failed,
    Missing,
    Loading,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Probed {
    pub grub_failed: bool,
    pub read: bool,
}

/// What the page shows of the kernel command line with the queue on top,
/// plus the GRUB file's settings where GRUB boots. Built once per frame, as
/// `shown` clones the file's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    loader: Loader,
    parameters_editable: bool,
    parameter_items: Vec<String>,
    flags: Vec<Flag>,
    flags_queued: Vec<Flag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Loader {
    Grub(GrubPart),
    /// Only the kernel card reads the page: systemd-boot has its own menu
    /// card.
    SdBoot,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is its own switch or state of the GRUB file the page shows"
)]
struct GrubPart {
    /// `None` without the file, where GRUB is not the boot loader.
    default: Option<Result<DefaultEntry, OutsideText>>,
    remember: bool,
    /// `None` when the file names no timeout and GRUB takes its own.
    timeout: Option<GrubTimeout>,
    submenus: bool,
    os_prober: bool,
    background: Option<Result<GrubPicture, OutsideText>>,
    background_from_theme: bool,
    theme: Option<Result<GrubThemeFile, OutsideText>>,
}

impl Default for Loader {
    fn default() -> Self {
        Self::Grub(GrubPart::default())
    }
}

impl Page {
    pub fn read(snapshot: &Snapshot, changes: &ChangeSet) -> Self {
        if let Some(kernel) = super::kernel(snapshot) {
            return Self::sdboot(kernel, changes);
        }

        let Some(queued) = shown(snapshot, changes) else {
            return Self::default();
        };

        let flags = set_flags(queued.parameters.as_ref());
        let current = if changes.is_empty() {
            flags.clone()
        } else {
            let before = shown(snapshot, &ChangeSet::default());

            set_flags(before.as_ref().and_then(|shown| shown.parameters.as_ref()))
        };

        Self {
            flags_queued: differing(&flags, &current),
            parameters_editable: queued.parameters.is_some(),
            parameter_items: items(queued.parameters.as_ref()),
            flags,
            loader: Loader::Grub(GrubPart {
                remember: queued.remember,
                timeout: queued.timeout,
                submenus: queued.submenus,
                os_prober: queued.os_prober,
                background_from_theme: queued.background_source == PictureSource::Theme,
                background: queued.background,
                theme: queued.theme,
                default: Some(queued.default),
            }),
        }
    }

    fn sdboot(kernel: &SdBootKernel, changes: &ChangeSet) -> Self {
        let current = kernel.cmdline.parameters.as_ref();
        let queued = SdBootKernelDomain::queued_parameters(changes);
        let list = queued.as_ref().or(current);
        let flags = set_flags(list);

        Self {
            loader: Loader::SdBoot,
            parameters_editable: list.is_some(),
            parameter_items: items(list),
            flags_queued: differing(&flags, &set_flags(current)),
            flags,
        }
    }

    const fn grub(&self) -> Option<&GrubPart> {
        match &self.loader {
            Loader::Grub(grub) => Some(grub),
            Loader::SdBoot => None,
        }
    }

    pub fn removable(&self, item: &str) -> bool {
        !(self.loader == Loader::SdBoot && is_protected(item))
    }

    pub fn flag(&self, flag: Flag) -> bool {
        self.flags.contains(&flag)
    }

    pub fn remember(&self) -> bool {
        self.grub().is_some_and(|grub| grub.remember)
    }

    /// Seconds clamped to what the timeout field offers. GRUB waits for a
    /// key on any negative number.
    pub fn timeout(&self) -> Option<GrubTimeout> {
        self.grub()?.timeout
    }

    pub fn submenus(&self) -> bool {
        self.grub().is_some_and(|grub| grub.submenus)
    }

    pub fn os_prober(&self) -> bool {
        self.grub().is_some_and(|grub| grub.os_prober)
    }

    pub const fn parameters_editable(&self) -> bool {
        self.parameters_editable
    }

    pub fn parameter_items(&self) -> &[String] {
        &self.parameter_items
    }

    /// The switches whose queued command line differs from the current
    /// one, so each switch can mark its own change.
    pub fn flags_queued(&self) -> &[Flag] {
        &self.flags_queued
    }

    /// The picture the page shows, `None` for none.
    pub fn background(&self) -> Option<&str> {
        self.grub()?
            .background
            .as_ref()
            .map(toolbox_text::checked_text)
    }

    pub fn background_from_theme(&self) -> bool {
        self.grub().is_some_and(|grub| grub.background_from_theme)
    }

    /// The theme the page shows, `None` for none.
    pub fn theme(&self) -> Option<&str> {
        self.grub()?.theme.as_ref().map(toolbox_text::checked_text)
    }

    /// The entry the menu's default select shows, `None` when GRUB boots
    /// the last one or nothing is known.
    pub fn entry_value<'page>(&'page self, menu: Option<&'page GrubMenu>) -> Option<&'page str> {
        self.listed_entry(menu).map_or_else(
            || {
                if self.boots_saved_entry() {
                    None
                } else {
                    self.default_text()
                }
            },
            |entry| Some(entry.id.as_str()),
        )
    }

    pub fn entry_listed(&self, menu: Option<&GrubMenu>) -> bool {
        self.listed_entry(menu).is_some()
    }

    fn default_text(&self) -> Option<&str> {
        self.grub()?
            .default
            .as_ref()
            .map(toolbox_text::checked_text)
    }

    /// `GRUB_DEFAULT=saved`: GRUB boots the entry `grub-set-default` or,
    /// with [`Self::remember`], the last boot stored.
    pub fn boots_saved_entry(&self) -> bool {
        self.grub()
            .is_some_and(|grub| matches!(grub.default, Some(Ok(DefaultEntry::Saved))))
    }

    fn listed_entry<'menu>(&self, menu: Option<&'menu GrubMenu>) -> Option<&'menu MenuEntry> {
        menu.and_then(|menu| menu.find(self.default_text().unwrap_or_default()))
            .filter(|entry| !entry.submenu && !self.boots_saved_entry())
    }
}

fn set_flags(list: Option<&KernelParameters>) -> Vec<Flag> {
    Flag::VARIANTS
        .iter()
        .copied()
        .filter(|flag| list.is_some_and(|list| flag.is_set(list)))
        .collect()
}

fn items(list: Option<&KernelParameters>) -> Vec<String> {
    list.map_or_else(Vec::new, free_parameters)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn differing(flags: &[Flag], current: &[Flag]) -> Vec<Flag> {
    Flag::VARIANTS
        .iter()
        .copied()
        .filter(|flag| flags.contains(flag) != current.contains(flag))
        .collect()
}

pub fn state(snapshot: &Snapshot, probed: Probed) -> Readiness {
    if super::grub(snapshot).is_ok() {
        Readiness::Ready
    } else if probed.grub_failed {
        Readiness::Failed
    } else if probed.read {
        Readiness::Missing
    } else {
        Readiness::Loading
    }
}

pub fn virtual_machine(snapshot: &Snapshot) -> bool {
    snapshot
        .part::<Machine>()
        .is_some_and(|machine| *machine == Machine::Virtual)
}

pub fn entries(menu: Option<&GrubMenu>) -> Vec<EntryRow> {
    menu.map(|menu| {
        menu.entries
            .iter()
            .filter(|entry| !entry.submenu)
            .map(|entry| EntryRow {
                entry: BootEntryId::Grub(entry.id.clone()),
                title: entry.title.clone(),
                parent: entry.parent.clone(),
            })
            .collect()
    })
    .unwrap_or_default()
}

pub fn parameters_line(snapshot: &Snapshot) -> String {
    if let Some(kernel) = super::kernel(snapshot) {
        return kernel.cmdline.line.clone();
    }

    snapshot
        .part::<CurrentGrub>()
        .map(|grub| match &grub.0.kernel_parameters {
            Ok(parameters) => parameters.to_string(),
            Err(written) => written.to_string(),
        })
        .unwrap_or_default()
}

pub fn parameters_queued(changes: &ChangeSet) -> bool {
    is_queued(changes, GrubKey::KernelParameters)
        || SdBootKernelDomain::queued_parameters(changes).is_some()
}

pub fn plymouth_installed(snapshot: &Snapshot) -> bool {
    snapshot.part::<PlymouthState>().is_some()
}

pub fn plymouth_themes(snapshot: &Snapshot) -> Vec<String> {
    snapshot
        .part::<PlymouthState>()
        .map(|state| {
            state
                .themes
                .iter()
                .map(PlymouthTheme::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn plymouth_current(snapshot: &Snapshot) -> Option<PlymouthTheme> {
    snapshot.part::<PlymouthState>()?.current.clone()
}

pub fn plymouth_theme_queued(changes: &ChangeSet) -> Option<PlymouthTheme> {
    changes
        .wish::<PlymouthThemes>(&Single)
        .cloned()
        .or_else(|| SdBootKernelDomain::queued_theme(changes))
}

pub fn plymouth_shown(snapshot: &Snapshot, changes: &ChangeSet) -> Option<PlymouthTheme> {
    plymouth_theme_queued(changes).or_else(|| plymouth_current(snapshot))
}

pub fn is_queued(changes: &ChangeSet, key: GrubKey) -> bool {
    GrubDefaults::queued(changes, key).is_some()
}
