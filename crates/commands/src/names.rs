//! The names tab completion offers and "did you mean" picks from, read
//! from the live system.
//!
//! [`of`] is the [`toolbox_cli::complete::Source`] the binary hands to
//! the completion. It reads only what the user may read: no helper, no
//! root, no password dialog. A part that cannot be read gives no names.

#[cfg(test)]
mod tests;

mod aur;
mod boot;
mod cache;
mod offered;
mod removable;

use core::time::Duration;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use toolbox_catalog::{ColourSchemeCatalog, ConfigFileCatalog, SKEL_ROOT, SchemeMode};
use toolbox_cli::args::{BootKey, SettingKey, TogglePage};
use toolbox_cli::complete::{Masking, Names, PackState, Shade};
use toolbox_cli::suggest::did_you_mean;
use toolbox_config::LogLevel;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::view::plymouth_themes;
use toolbox_core::features::maintenance::RunTask;
use toolbox_plan::{ConfigFilePath, PackageName, UnitScope, VariantArray as _};
use toolbox_services::catalogs::catalog_dir_from_env;
use toolbox_services::configs::specs;
use toolbox_services::i18n;
use toolbox_services::page::PageId;
use toolbox_state::Snapshot;
use toolbox_state::parts::AvailableShells;
use toolbox_state::services::UnitMask;
use toolbox_system::systemd::{Systemd, UnitLister as _};
use toolbox_system::{
    AccountSource as _, BootSource as _, ConfigFileSource as _, EtcAccounts, EtcLocales,
    HelperFetch, Libalpm, LocaleSource as _, ModuleSource as _, PackageSource as _, ProbeError,
    SyncSource as _, SystemBoot, SystemConfigFiles, SystemModules,
};

use self::boot::{boot_entry_names, kernels};
pub use self::boot::{installed_kernel_names, kernel_names, parameter_names};
#[cfg(test)]
use self::removable::installed_app_ids;
use self::removable::{enabled_locale_names, installed_apps};
use super::locales::{PackRow, pack_rows};
use super::{catalogs, guide, lists};
use crate::change::Refused;
use crate::lists::ServiceRow;

/// A completion that waits longer than this for systemd gives no names.
const SYSTEMD_WAIT: Duration = Duration::from_secs(2);

/// For reads that never ask for a password, such as the config files'
/// listing.
pub struct NoHelper;

impl HelperFetch for NoHelper {
    fn fetch_command(&self, _path: &ConfigFilePath) -> Command {
        Command::new("/usr/bin/false")
    }
}

/// The names of a kind as the system has them now. A list from the last
/// ten seconds stands in, since a shell may ask once per Tab. The AUR's
/// list stands in until its copy changes.
pub fn of(names: Names) -> Vec<String> {
    if names == Names::AurPackages {
        return aur::of();
    }

    let now = cache::now();
    if let Some(found) = cache::lookup(names, now) {
        return found;
    }

    let found = read(names);
    cache::store(names, now, &found);
    found
}

fn read(names: Names) -> Vec<String> {
    match names {
        Names::Services(scope, masking) => services(scope, masking),
        Names::Switches => offered::switches(None),
        Names::Apps => offered::apps(),
        Names::Kernels => kernel_names(&kernels()),
        Names::InstalledKernels => installed_kernel_names(&kernels()),
        Names::Locales => locale_names(&with(EtcLocales::system().supported())),
        Names::Users => user_names(&with(EtcAccounts::system().accounts())),
        Names::Groups => group_names(&with(EtcAccounts::system().accounts())),
        Names::ConfigFiles => config_keys(),
        Names::Tasks => RunTask::all().map(|task| task.key().to_owned()).collect(),
        Names::BootEntries => boot_entry_names(),
        Names::Drivers => driver_names(&with(SystemModules::system().facts())),
        Names::Pages => page_names(),
        Names::AppCategories => app_categories(),
        Names::Shells => EtcAccounts::system()
            .available_shells()
            .map(|shells| shell_names(&shells))
            .unwrap_or_default(),
        Names::OnOff => ["on", "off"].map(str::to_owned).to_vec(),
        Names::LogLevels => LogLevel::VARIANTS
            .iter()
            .map(|&level| <&str>::from(level).to_owned())
            .collect(),
        Names::BootKeys => keys::<BootKey>(),
        Names::SettingKeys => keys::<SettingKey>(),
        Names::ColourSchemes(shade) => catalogs()
            .colour_schemes
            .map(|catalog| scheme_names(&catalog, mode(shade)))
            .unwrap_or_default(),
        Names::Languages => language_names(),
        Names::BootValues | Names::SettingValues | Names::Pictures => Vec::new(),
        Names::OfferedPackages => Libalpm::system()
            .offered()
            .map(|offered| package_names(&offered.0))
            .unwrap_or_default(),
        Names::InstalledPackages => Libalpm::system()
            .installed()
            .map(|installed| package_names(&installed.0))
            .unwrap_or_default(),
        Names::AurPackages => aur::of(),
        Names::LanguagePacks(state) => {
            let rows = pack_rows(&with_locales(offered::packages()), &ChangeSet::default());
            pack_names(&rows.unwrap_or_default(), state)
        }
        Names::GuidePages => guide_pages(),
        Names::SetupChoices => offered::switches(Some(TogglePage::Setup)),
        Names::KernelParameters => parameter_names(&with(SystemBoot::system().grub())),
        Names::ResetEntries => catalogs()
            .skel
            .map(|catalog| super::reset::ids(&catalog, Path::new(SKEL_ROOT)))
            .unwrap_or_default(),
        Names::InstalledApps => installed_apps(),
        Names::EnabledLocales => enabled_locale_names(&with_locales(Snapshot::default())),
        Names::PlymouthThemes => plymouth_themes(&with(SystemBoot::system().plymouth()))
            .iter()
            .map(ToString::to_string)
            .collect(),
        Names::UpdateCheckWords => vec!["never".to_owned()],
    }
}

pub fn package_names(packages: &BTreeSet<PackageName>) -> Vec<String> {
    packages
        .iter()
        .map(|package| package.as_str().to_owned())
        .collect()
}

pub fn pack_names(rows: &[PackRow], state: PackState) -> Vec<String> {
    rows.iter()
        .filter(|row| row.installed == (state == PackState::Installed))
        .map(|row| row.package.as_str().to_owned())
        .collect()
}

pub fn guide_pages() -> Vec<String> {
    toolbox_guide::embedded()
        .pages()
        .iter()
        .map(|page| guide::name_of(page).to_owned())
        .collect()
}

/// `snapshot` with the supported and the enabled locales.
fn with_locales(mut snapshot: Snapshot) -> Snapshot {
    let locales = EtcLocales::system();

    if let Ok(supported) = locales.supported() {
        snapshot.insert(supported);
    }

    if let Ok(enabled) = locales.enabled() {
        snapshot.insert(enabled);
    }

    snapshot
}

/// The App Catalog's categories, the file name of each catalog.
pub fn app_categories() -> Vec<String> {
    toolbox_catalog::APPS
        .iter()
        .filter_map(|path| path.rsplit('/').next()?.strip_suffix(".toml"))
        .map(str::to_owned)
        .collect()
}

/// `category` as one of [`app_categories`].
///
/// # Errors
///
/// [`Refused::Usage`] with the closest category as a hint, else all of
/// them.
pub fn app_category(category: &str) -> Result<(), Refused> {
    let known = app_categories();
    if known.iter().any(|name| name == category) {
        return Ok(());
    }

    let hint = did_you_mean(category, known.iter().map(String::as_str))
        .unwrap_or_else(|| format!("the categories are {}", known.join(", ")));

    Err(Refused::Usage(format!(
        "no app category is called `{category}`\n{hint}"
    )))
}

/// The shells `/etc/shells` allows, as a full path.
pub fn shell_names(shells: &AvailableShells) -> Vec<String> {
    shells
        .0
        .iter()
        .map(|shell| shell.as_str().to_owned())
        .collect()
}

fn keys<T>() -> Vec<String>
where
    T: clap::ValueEnum,
{
    T::value_variants()
        .iter()
        .filter_map(clap::ValueEnum::to_possible_value)
        .map(|value| value.get_name().to_owned())
        .collect()
}

/// The locales as the locales commands take them, `de_DE.UTF-8`.
pub fn locale_names(snapshot: &Snapshot) -> Vec<String> {
    toolbox_core::features::locales::all_rows(snapshot, &ChangeSet::default())
        .into_iter()
        .map(|row| row.entry.locale.to_string())
        .collect()
}

pub fn user_names(snapshot: &Snapshot) -> Vec<String> {
    let rows = lists::users(snapshot).unwrap_or_default();

    lists::people(rows, lists::Shown::People)
        .0
        .into_iter()
        .map(|row| row.name.as_str().to_owned())
        .collect()
}

pub fn group_names(snapshot: &Snapshot) -> Vec<String> {
    lists::groups(snapshot)
        .unwrap_or_default()
        .into_iter()
        .map(|row| row.name.as_str().to_owned())
        .collect()
}

fn driver_names(snapshot: &Snapshot) -> Vec<String> {
    snapshot
        .part()
        .map(|facts| toolbox_core::features::network::driver_rows(facts, &ChangeSet::default()))
        .unwrap_or_default()
        .into_iter()
        .map(|row| row.name.as_str().to_owned())
        .collect()
}

pub fn page_names() -> Vec<String> {
    PageId::VARIANTS
        .iter()
        .map(|page| page.slug().to_owned())
        .collect()
}

/// A snapshot of the one part that was read, else an empty one.
fn with<T>(found: Result<T, ProbeError>) -> Snapshot
where
    T: toolbox_state::Part,
{
    let mut snapshot = Snapshot::default();
    if let Ok(part) = found {
        snapshot.insert(part);
    }

    snapshot
}

fn services(scope: UnitScope, masking: Masking) -> Vec<String> {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return Vec::new();
    };

    let listed =
        runtime.block_on(async { tokio::time::timeout(SYSTEMD_WAIT, Systemd.list(scope)).await });

    match listed {
        Ok(Ok(units)) => unit_names(&lists::services(Arc::unwrap_or_clone(units)), masking),
        Ok(Err(_)) | Err(_) => Vec::new(),
    }
}

pub fn unit_names(rows: &[ServiceRow], masking: Masking) -> Vec<String> {
    let acted_on = |row: &&ServiceRow| {
        let mask = row.file_state.mask();
        match masking {
            Masking::Any => true,
            Masking::Unmasked => !mask.is_on(),
            Masking::Masked => mask == UnitMask::Lasting,
        }
    };

    lists::listing::shown_units(rows.iter().filter(acted_on).map(|row| &row.name))
}

pub fn config_keys() -> Vec<String> {
    let Ok(catalog) = ConfigFileCatalog::load(&catalog_dir_from_env()) else {
        return Vec::new();
    };

    let listing = SystemConfigFiles::system(NoHelper).listing(&specs(&catalog));
    super::configs::files(&catalog, &listing)
        .into_iter()
        .map(|row| row.key)
        .collect()
}

fn language_names() -> Vec<String> {
    core::iter::once("system")
        .chain(i18n::offered().iter().map(|(code, _)| code.as_str()))
        .map(str::to_owned)
        .collect()
}

/// `system` and the colour schemes of dark or light mode, as
/// `settings set` takes them.
pub fn scheme_names(catalog: &ColourSchemeCatalog, mode: SchemeMode) -> Vec<String> {
    core::iter::once("system".to_owned())
        .chain(catalog.of(mode).map(|scheme| scheme.id().to_string()))
        .collect()
}

const fn mode(shade: Shade) -> SchemeMode {
    match shade {
        Shade::Dark => SchemeMode::Dark,
        Shade::Light => SchemeMode::Light,
    }
}
