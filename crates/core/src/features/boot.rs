//! The boot options: `/etc/default/grub` on GRUB, `loader.conf` and
//! `/etc/kernel/cmdline` on systemd-boot. A parameter change queues only
//! the words it adds and removes.

mod default;
pub mod edit;
mod flags;
mod picture;
mod recheck;
mod sdboot;
#[cfg(test)]
mod tests;
pub mod view;

use std::sync::LazyLock;

pub use default::leaving_beside_default;
pub(crate) use default::{default_queued, set_default};
pub use flags::Flag;
pub(crate) use flags::free_parameters;
pub use picture::PictureSource;
pub(crate) use recheck::{recheck, recheck_grub};
pub(crate) use sdboot::is_protected;
pub use sdboot::{kernel, kernel_default, set_loader, wanted_loader};
use toolbox_plan::{
    DefaultEntry, GrubKey, GrubPicture, GrubSetting, GrubState, GrubThemeFile, GrubTimeout,
    KernelParameter, KernelParameters, KnownPackage, MenuEntryId, PackageName, ParametersChange,
    ParametersChangeError, PlymouthTheme, Toggle,
};
use toolbox_state::boot::{BootLoader, CurrentGrub, Machine, PlymouthState};
use toolbox_state::parts::InstalledPackages;
use toolbox_text::OutsideText;

use crate::domains::{GrubDefaults, KernelSetting, Packages, PlymouthThemes, SdBootKernelDomain};
use crate::{ChangeSet, Single, Snapshot};

/// The fallback of a remembered default: GRUB's first entry.
pub const FIRST_ENTRY: &str = "0";

static PLYMOUTH_PACKAGE: LazyLock<PackageName> =
    LazyLock::new(|| const { KnownPackage::new("plymouth") }.name());

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// No `/etc/default/grub`, so GRUB is not the boot loader.
    Unavailable,
    /// Quotes, a `$` or a second line with `+=` cannot be written back word
    /// for word, so the page leaves the line alone.
    CustomCommandLine,
    TooManyParameters,
    UnknownTheme,
    /// systemd-boot without `/etc/kernel/cmdline` or kernel-install.
    NoKernelCmdline,
    /// [`Refusal::CustomCommandLine`] of `/etc/kernel/cmdline`.
    CustomKernelCmdline,
    /// The entry booted last starts, so the page offers no default
    /// entry until remembering is off.
    Remembers,
    /// The entry leaves the menu with its kernel, which waits for its
    /// removal.
    KernelLeaving,
    /// See [`is_protected`].
    ProtectedParameter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub default: Result<DefaultEntry, OutsideText>,
    /// GRUB boots the entry it booted last.
    pub remember: bool,
    /// `None` when the file's value is no number.
    pub timeout: Option<GrubTimeout>,
    /// `None` when the page leaves the command line alone.
    pub parameters: Option<KernelParameters>,
    pub submenus: Toggle,
    pub os_prober: Toggle,
    /// `None` for no picture at all.
    pub background: Option<Result<GrubPicture, OutsideText>>,
    /// The page cannot take the theme's picture away.
    pub background_source: PictureSource,
    pub theme: Option<Result<GrubThemeFile, OutsideText>>,
}

/// # Errors
///
/// [`Refusal::Unavailable`] on a system without `/etc/default/grub`.
pub fn grub(snapshot: &Snapshot) -> Result<&GrubState, Refusal> {
    snapshot
        .part::<CurrentGrub>()
        .map(|current| &current.0)
        .ok_or(Refusal::Unavailable)
}

/// `None` without `/etc/default/grub`.
pub fn shown(snapshot: &Snapshot, changes: &ChangeSet) -> Option<Shown> {
    let state = grub(snapshot).ok()?;
    let mut shown = Shown {
        default: state.default.clone(),
        remember: state.save_default.is_on(),
        timeout: state.timeout,
        parameters: state.kernel_parameters.clone().ok(),
        submenus: state.submenus,
        os_prober: state.os_prober,
        background: state.shown_background().cloned(),
        background_source: PictureSource::of(state.background_is_from_theme()),
        theme: state.theme.clone(),
    };

    for (_, setting) in changes.queued::<GrubDefaults>() {
        match setting {
            GrubSetting::Default(entry) => shown.default = Ok(entry),
            GrubSetting::Timeout(timeout) => shown.timeout = Some(timeout),
            GrubSetting::KernelParameters(change) => {
                shown.parameters = change.on(state.kernel_parameters.as_ref().ok()).ok();
            }
            GrubSetting::Submenus(on) => shown.submenus = on,
            GrubSetting::SaveDefault(on) => shown.remember = on.is_on(),
            GrubSetting::OsProber(on) => shown.os_prober = on,
            GrubSetting::Background(picture) => {
                shown.background_source =
                    PictureSource::of(picture.is_none() && state.menu_picture.is_some());
                shown.background = picture.map(Ok).or_else(|| state.menu_picture.clone());
            }
            GrubSetting::Theme(theme) => shown.theme = theme.map(Ok),
        }
    }

    Some(shown)
}

/// Takes the queued change back when the file already holds the value.
///
/// # Errors
///
/// [`Refusal::Unavailable`] without `/etc/default/grub`.
pub fn set(
    setting: GrubSetting,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    grub(snapshot)?;
    GrubDefaults::want(changes, setting, snapshot);
    Ok(())
}

/// Off needs an entry to boot again: `fallback` when the file names none.
///
/// # Errors
///
/// [`Refusal::Unavailable`] without `/etc/default/grub`.
pub(crate) fn set_remember(
    wish: Toggle,
    fallback: MenuEntryId,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let state = grub(snapshot)?;
    let default = if wish.is_on() {
        DefaultEntry::Saved
    } else {
        match &state.default {
            Ok(DefaultEntry::Entry(entry)) => DefaultEntry::Entry(entry.clone()),
            Ok(DefaultEntry::Saved) | Err(_) => DefaultEntry::Entry(fallback),
        }
    };

    set(GrubSetting::SaveDefault(wish), changes, snapshot)?;
    set(GrubSetting::Default(default), changes, snapshot)
}

/// # Errors
///
/// [`Refusal::Unavailable`] or [`Refusal::NoKernelCmdline`] without the boot
/// loader's file, [`Refusal::CustomCommandLine`] or
/// [`Refusal::CustomKernelCmdline`] when the page leaves the line alone, and
/// [`Refusal::TooManyParameters`] when the queued words no longer fit.
fn parameters(snapshot: &Snapshot, changes: &ChangeSet) -> Result<KernelParameters, Refusal> {
    if BootLoader::is_sdboot(snapshot) {
        return sdboot::parameters(snapshot, changes);
    }

    let state = grub(snapshot)?;

    let now = state.kernel_parameters.as_ref().ok();

    if let Some(GrubSetting::KernelParameters(queued)) =
        GrubDefaults::queued(changes, GrubKey::KernelParameters)
    {
        return queued
            .on(now)
            .map_err(|error| refused(error, Refusal::CustomCommandLine));
    }

    now.cloned().ok_or(Refusal::CustomCommandLine)
}

/// # Errors
///
/// As [`parameters`], and [`Refusal::TooManyParameters`] for a full list.
pub(crate) fn add_parameter(
    parameter: KernelParameter,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let list = parameters(snapshot, changes)?;
    let list = with(list, parameter, snapshot)?;

    set_parameters(&list, changes, snapshot)
}

/// A parameter the system's line has goes back to its place there, so
/// taking it off and putting it on again leaves nothing queued.
fn with(
    list: KernelParameters,
    parameter: KernelParameter,
    snapshot: &Snapshot,
) -> Result<KernelParameters, Refusal> {
    list.with_as_in(parameter, line(snapshot)?)
        .map_err(|_full| Refusal::TooManyParameters)
}

/// The system's own line.
///
/// # Errors
///
/// As [`parameters`].
fn line(snapshot: &Snapshot) -> Result<&KernelParameters, Refusal> {
    kernel(snapshot).map_or_else(
        || {
            let line = grub(snapshot)?.kernel_parameters.as_ref();
            line.map_err(|_custom| Refusal::CustomCommandLine)
        },
        |kernel| {
            let line = kernel.cmdline.parameters.as_ref();
            line.ok_or(Refusal::CustomKernelCmdline)
        },
    )
}

/// # Errors
///
/// As [`parameters`], and [`Refusal::ProtectedParameter`] on systemd-boot
/// for one [`is_protected`] names.
pub(crate) fn remove_parameter(
    parameter: &str,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let list = parameters(snapshot, changes)?;

    if BootLoader::is_sdboot(snapshot) && is_protected(parameter) {
        return Err(Refusal::ProtectedParameter);
    }

    set_parameters(&list.removing(parameter), changes, snapshot)
}

const fn refused(error: ParametersChangeError, custom: Refusal) -> Refusal {
    match error {
        ParametersChangeError::Custom => custom,
        ParametersChangeError::Invalid(_) => Refusal::TooManyParameters,
    }
}

/// Queues the words that turn the system's line into `list`.
fn set_parameters(
    list: &KernelParameters,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let change = ParametersChange::between(line(snapshot)?, list);

    if kernel(snapshot).is_some() {
        SdBootKernelDomain::want(changes, KernelSetting::Parameters(change), snapshot);
        Ok(())
    } else {
        set(GrubSetting::KernelParameters(change), changes, snapshot)
    }
}

/// The splash also queues the Plymouth package while it is missing, and
/// takes that back when the splash goes off.
///
/// # Errors
///
/// As [`add_parameter`].
pub(crate) fn set_flag(
    flag: Flag,
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let current = parameters(snapshot, changes)?;
    let list = if wish.is_on() {
        let own: Vec<_> = line(snapshot)?
            .iter()
            .filter(|word| !flag.is_set(&current) && flag.matches(word.as_str()))
            .cloned()
            .collect();

        if own.is_empty() {
            let unified = flag.unified(current);
            with(unified, flag.kernel_parameter().clone(), snapshot)?
        } else {
            own.into_iter()
                .try_fold(current, |list, word| with(list, word, snapshot))?
        }
    } else {
        flag.stripped(current)
    };

    set_parameters(&list, changes, snapshot)?;

    if flag == Flag::Splash {
        want_plymouth(wish, changes, snapshot);
    }

    Ok(())
}

/// # Errors
///
/// [`Refusal::UnknownTheme`] unless Plymouth has that theme installed.
fn set_plymouth_theme(
    theme: PlymouthTheme,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    if !plymouth_has(&theme, snapshot) {
        return Err(Refusal::UnknownTheme);
    }

    if BootLoader::is_sdboot(snapshot) {
        SdBootKernelDomain::want(changes, KernelSetting::PlymouthTheme(theme), snapshot);
    } else {
        changes.want::<PlymouthThemes>(Single, theme, snapshot);
    }

    Ok(())
}

fn plymouth_has(theme: &PlymouthTheme, snapshot: &Snapshot) -> bool {
    snapshot
        .part::<PlymouthState>()
        .is_some_and(|state| state.themes.contains(theme))
}

pub fn plymouth_queued(changes: &ChangeSet) -> bool {
    changes.wish::<Packages>(&PLYMOUTH_PACKAGE) == Some(&Toggle::On)
}

/// Without the installed package list nothing is queued, and the page
/// reports Plymouth as missing.
fn want_plymouth(wish: Toggle, changes: &mut ChangeSet, snapshot: &Snapshot) {
    let Some(installed) = snapshot.part::<InstalledPackages>() else {
        return;
    };

    if installed.0.contains(&*PLYMOUTH_PACKAGE) {
        return;
    }

    if wish.is_on() {
        changes.want::<Packages>(PLYMOUTH_PACKAGE.clone(), Toggle::On, snapshot);
    } else if plymouth_queued(changes) {
        changes.remove::<Packages>(&PLYMOUTH_PACKAGE);
    } else {
        // Nothing of the page's own is queued for the package.
    }
}
