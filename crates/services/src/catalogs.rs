//! The catalogs the pages show, loaded once at start. A broken one only
//! empties its page, with the reason: the app runs on.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use toolbox_catalog::{
    APPS, COMPONENTS, Check, ColourSchemeCatalog, GAMING, LoadProblem, SETTINGS, SETUP,
    SkelCatalog, ToggleCatalog, ToggleEntry,
};
use toolbox_core::features::discover::{Apps, icon_name};
use toolbox_core::features::toggles::offered;
use toolbox_core::{ChangeView, Summary};
pub use toolbox_exec::Build;
use toolbox_state::parts::OfferedConfigs;

/// The variable that names the catalog folder, for tests and odd installs.
const DIR_VARIABLE: &str = "GARUDA_TOOLBOX_CATALOG_DIR";

/// Where the catalog and its files are read from. A release reads only
/// what it installed, so no variable of the caller swaps what the pages
/// offer.
pub const DATA_SOURCE: Build = if cfg!(debug_assertions) || cfg!(feature = "selftest") {
    Build::Development
} else {
    Build::Release
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum CatalogId {
    Components,
    Gaming,
    /// System Tweaks' toggles.
    Settings,
    Setup,
}

/// One toggle catalog: its page shows it and the snapshot reads the config
/// files it edits.
#[derive(Debug)]
pub struct Toggles {
    pub catalog: Result<ToggleCatalog, LoadProblem>,
    pub icon_dir: PathBuf,
}

/// The Discover categories, one catalog each. A broken one is left out
/// with its reason, the others still show.
#[derive(Debug, Default)]
pub struct AppCatalogs {
    pub apps: Apps,
    /// Why some categories could not be loaded, `None` when all did.
    pub problem: Option<LoadProblem>,
}

/// Every catalog of the pages. The default is empty, for tests that show
/// no catalog page.
#[derive(Debug)]
pub struct Catalogs {
    pub components: Toggles,
    pub gaming: Toggles,
    pub settings: Toggles,
    pub setup: Toggles,
    pub apps: AppCatalogs,
    /// What Maintenance resets from `/etc/skel`.
    pub skel: Result<SkelCatalog, LoadProblem>,
    /// The app's own colour schemes. Without them the window keeps the
    /// desktop's colours.
    pub colour_schemes: Result<ColourSchemeCatalog, LoadProblem>,
}

impl Default for Toggles {
    fn default() -> Self {
        Self {
            catalog: Ok(ToggleCatalog::default()),
            icon_dir: PathBuf::new(),
        }
    }
}

impl Default for Catalogs {
    fn default() -> Self {
        Self {
            components: Toggles::default(),
            gaming: Toggles::default(),
            settings: Toggles::default(),
            setup: Toggles::default(),
            apps: AppCatalogs::default(),
            skel: Ok(SkelCatalog::default()),
            colour_schemes: Ok(ColourSchemeCatalog::default()),
        }
    }
}

impl Catalogs {
    pub fn load(dir: &Path) -> Self {
        Self {
            components: Toggles::load(dir, CatalogId::Components.file()),
            gaming: Toggles::load(dir, CatalogId::Gaming.file()),
            settings: Toggles::load(dir, CatalogId::Settings.file()),
            setup: Toggles::load(dir, CatalogId::Setup.file()),
            apps: AppCatalogs::load(dir),
            skel: SkelCatalog::load(dir)
                .inspect_err(|error| tracing::warn!("the settings reset is unavailable: {error}"))
                .map_err(|error| LoadProblem::from(&error)),
            colour_schemes: ColourSchemeCatalog::load(dir)
                .inspect_err(|error| tracing::warn!("the colour schemes are unavailable: {error}"))
                .map_err(|error| LoadProblem::from(&error)),
        }
    }

    pub const fn get(&self, id: CatalogId) -> &Toggles {
        match id {
            CatalogId::Components => &self.components,
            CatalogId::Gaming => &self.gaming,
            CatalogId::Settings => &self.settings,
            CatalogId::Setup => &self.setup,
        }
    }

    /// The config file edits the catalogs offer. The snapshot reads their
    /// files, and a restored change is held against them.
    pub fn configs(&self) -> OfferedConfigs {
        let configs = self
            .loaded()
            .flat_map(ToggleCatalog::config_edits)
            .map(|(entry, edit)| offered(entry, edit));

        OfferedConfigs {
            configs: configs.collect(),
            lacks_catalog: self
                .toggles()
                .iter()
                .any(|toggles| toggles.catalog.is_err()),
        }
    }

    /// Every name an icon theme may have a picture under for an entry of
    /// the catalogs, each once.
    pub fn app_icon_names(&self) -> Vec<String> {
        let names: BTreeSet<String> = self
            .loaded()
            .flat_map(ToggleCatalog::entries)
            .flat_map(icon_names)
            .collect();

        names.into_iter().collect()
    }

    /// The toggle catalogs that loaded, in the order of their pages.
    pub fn loaded(&self) -> impl Iterator<Item = &ToggleCatalog> {
        self.toggles()
            .into_iter()
            .filter_map(|toggles| toggles.catalog.as_ref().ok())
    }

    const fn toggles(&self) -> [&Toggles; 4] {
        [&self.components, &self.settings, &self.gaming, &self.setup]
    }

    /// `views` with the title a catalog gives a package in place of the
    /// package's name, as its row on the page had it.
    pub fn name_packages(&self, mut views: Vec<ChangeView>) -> Vec<ChangeView> {
        for view in &mut views {
            if view.names_package() {
                self.name_package(&view.key, &mut view.summary);
            }
        }

        views
    }

    fn name_package(&self, package: &str, summary: &mut Summary) {
        let installs = |entry: &&ToggleEntry| match entry.check() {
            Check::Package(name) => name.as_str() == package,
            Check::Service(_) | Check::UserService(_) | Check::Group(_) | Check::UserConfig(_) => {
                false
            }
        };

        if let Some(entry) = self
            .loaded()
            .flat_map(ToggleCatalog::entries)
            .find(installs)
        {
            summary.entry = Some(entry.id().clone());
            return;
        }

        if let Some(app) = self.apps.apps.all().map(|hit| hit.entry).find(installs) {
            summary.values = vec![app.title().to_owned()];
        }
    }

    /// The toggle catalogs that loaded and Discover's, whose entries say
    /// which queued changes belong together.
    pub fn switches(&self) -> Vec<&ToggleCatalog> {
        self.loaded().chain(self.apps.apps.catalogs()).collect()
    }
}

impl CatalogId {
    pub const fn file(self) -> &'static str {
        match self {
            Self::Components => COMPONENTS,
            Self::Gaming => GAMING,
            Self::Settings => SETTINGS,
            Self::Setup => SETUP,
        }
    }

    /// Stable code, part of the catalog texts' ids.
    pub const fn as_str(self) -> &'static str {
        self.into_str()
    }
}

impl Toggles {
    pub fn load(dir: &Path, file: &str) -> Self {
        Self {
            catalog: ToggleCatalog::load(dir, file)
                .inspect_err(|error| tracing::warn!("{file} is unavailable: {error}"))
                .map_err(|error| LoadProblem::from(&error)),
            icon_dir: ToggleCatalog::icon_dir(dir, file),
        }
    }
}

impl AppCatalogs {
    fn load(dir: &Path) -> Self {
        let mut problems = Vec::new();
        let catalogs = APPS
            .iter()
            .filter_map(|file| {
                ToggleCatalog::load(dir, file)
                    .inspect_err(|error| tracing::warn!("{file} is unavailable: {error}"))
                    .map_err(|error| problems.push(LoadProblem::from(&error)))
                    .ok()
            })
            .collect();

        Self {
            apps: Apps::new(catalogs),
            problem: LoadProblem::joined(problems),
        }
    }
}

impl Catalogs {
    /// The catalogs of the folder [`catalog_dir_from_env`] finds.
    pub fn from_env() -> Self {
        Self::load(&catalog_dir_from_env())
    }
}

/// The folder with the catalogs of this build.
pub fn catalog_dir_from_env() -> PathBuf {
    catalog_dir_in(|key| std::env::var_os(key), DATA_SOURCE)
}

/// The installed copy in a release. A development build takes the
/// variable when set and the source tree otherwise.
pub(crate) fn catalog_dir_in(lookup: impl Fn(&str) -> Option<OsString>, build: Build) -> PathBuf {
    if build == Build::Release {
        return PathBuf::from(toolbox_catalog::INSTALLED_DIR);
    }

    let dir = lookup(DIR_VARIABLE).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog"),
        PathBuf::from,
    );

    dir.canonicalize().unwrap_or(dir)
}

/// The names an icon theme may have `entry`'s picture under.
///
/// They are the file name of its bundled picture without the ending, then
/// the package it checks, also without the ending of a build, and the ids
/// KDE and GNOME give their apps.
pub fn icon_names(entry: &ToggleEntry) -> Vec<String> {
    let stem = entry
        .icon()
        .and_then(|file| Path::new(file).file_stem())
        .and_then(|stem| stem.to_str())
        .map(str::to_owned);

    let package = match entry.check() {
        Check::Package(name) => Some(name),
        Check::Service(_) | Check::UserService(_) | Check::Group(_) | Check::UserConfig(_) => None,
    };

    let of_package = package.into_iter().flat_map(|name| {
        let base = icon_name(name);

        [
            name.as_str().to_owned(),
            base.to_owned(),
            format!("org.kde.{base}"),
            format!("org.gnome.{base}"),
        ]
    });

    let mut names: Vec<String> = stem.into_iter().chain(of_package).collect();
    names.dedup();
    names
}
