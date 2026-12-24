//! The desktop's look files on disk: where they are, reading them, and
//! which file names count as a change worth reading again.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use toolbox_gui_kit::desktop::family::Family;
use toolbox_gui_kit::desktop::gtk::settings::{self, Settings};
use toolbox_gui_kit::desktop::{Theme, gtk, kde};
use toolbox_plan::MAX_CONFIG_BYTES;

const LOOK_FILES: [&str; 4] = ["kdeglobals", "gtk.css", "gtk-dark.css", "settings.ini"];
/// GTK reads the newest folder first.
const GTK_VERSIONS: [&str; 2] = ["gtk-4.0", "gtk-3.0"];

#[derive(Clone, Debug)]
pub struct DesktopFiles {
    config: PathBuf,
    /// `XDG_CONFIG_DIRS`, the most important first.
    config_dirs: Vec<PathBuf>,
    data_home: PathBuf,
    home: PathBuf,
    data_dirs: Vec<PathBuf>,
}

/// What the files say, before the portal is added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub desktop: Option<Theme>,
    pub prefer_dark: Option<bool>,
}

impl DesktopFiles {
    #[must_use = "the paths are only computed, nothing is read"]
    pub fn from_process() -> Self {
        Self::from_env(|key| std::env::var_os(key))
    }

    /// `lookup` answers environment variables, so tests never read the
    /// real ones.
    #[must_use = "the paths are only computed, nothing is read"]
    pub fn from_env(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let paths = toolbox_config::Paths::from_env(lookup);
        Self {
            config: paths.config_home().to_path_buf(),
            config_dirs: paths.config_dirs().to_vec(),
            data_home: paths.data_home().to_path_buf(),
            home: paths.home().to_path_buf(),
            data_dirs: paths.data_dirs().to_vec(),
        }
    }

    /// Reads what `family` keeps its look in. A missing or unreadable file
    /// counts as not there.
    pub fn read(&self, family: Family) -> Read {
        match family {
            Family::Kde => Read {
                desktop: self.kdeglobals().map(|text| kde::parse(&text)),
                prefer_dark: None,
            },
            Family::Gtk => self.read_gtk(),
            Family::Other => Read::default(),
        }
    }

    /// The `kdeglobals` layers in `KConfig`'s cascade order, the user's file
    /// last so that its entries win.
    fn kdeglobals(&self) -> Option<String> {
        let defaults = self.config.join("kdedefaults");
        let lower = self
            .config_dirs
            .iter()
            .rev()
            .filter(|dir| **dir != defaults)
            .chain(core::iter::once(&defaults));

        let layers: Vec<String> = lower
            .chain(core::iter::once(&self.config))
            .filter_map(|dir| read_text(&dir.join("kdeglobals")))
            .collect();

        (!layers.is_empty()).then(|| layers.join("\n"))
    }

    /// The folders to watch for `family`. The files are replaced by
    /// rename, so their folders are watched, not the files.
    pub fn watched_dirs(&self, family: Family) -> Vec<PathBuf> {
        match family {
            Family::Kde => vec![self.config.clone(), self.config.join("kdedefaults")],
            Family::Gtk => GTK_VERSIONS
                .iter()
                .map(|version| self.config.join(version))
                .collect(),
            Family::Other => Vec::new(),
        }
    }

    /// The folders `freedesktop-icons` searches: `icons` and `pixmaps` of
    /// every XDG data folder, `~/.icons` and `/usr/share/pixmaps`.
    pub fn icon_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self
            .data_dirs
            .iter()
            .chain([&self.data_home])
            .flat_map(|data| [data.join("icons"), data.join("pixmaps")])
            .collect();

        folders.push(self.home.join(".icons"));
        folders.push(PathBuf::from("/usr/share/pixmaps"));
        folders
    }

    fn read_gtk(&self) -> Read {
        let settings = GTK_VERSIONS
            .iter()
            .filter_map(|version| read_text(&self.config.join(version).join("settings.ini")))
            .map(|text| settings::parse(&text))
            .reduce(merged)
            .unwrap_or_default();

        let theme_css = settings
            .theme
            .as_deref()
            .and_then(|name| self.theme_css(name, settings.prefer_dark == Some(true)));

        let user_css = read_text(&self.config.join("gtk-4.0/gtk.css"));
        let found = theme_css.is_some()
            || user_css.is_some()
            || settings.font.is_some()
            || settings.icon_theme.is_some()
            || settings.enable_animations.is_some();

        let css = [theme_css, user_css]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n");

        Read {
            desktop: found.then(|| Theme {
                colors: gtk::parse(&css),
                font: settings.font,
                fixed_font: None,
                icon_theme: settings.icon_theme,
                animations: settings.enable_animations,
            }),
            prefer_dark: settings.prefer_dark,
        }
    }

    /// The `gtk.css` of the theme `name`, in GTK's search order: the
    /// user's folders, then the system's.
    fn theme_css(&self, name: &str, dark: bool) -> Option<String> {
        if name.contains('/') || name.starts_with('.') {
            return None;
        }

        let files: &[&str] = if dark {
            &["gtk-dark.css", "gtk.css"]
        } else {
            &["gtk.css"]
        };

        let mut bases = vec![self.data_home.join("themes"), self.home.join(".themes")];
        bases.extend(self.data_dirs.iter().map(|dir| dir.join("themes")));

        bases.iter().find_map(|base| {
            GTK_VERSIONS.iter().find_map(|version| {
                let folder = base.join(name).join(version);
                files.iter().find_map(|file| read_text(&folder.join(file)))
            })
        })
    }
}

pub fn is_look_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| LOOK_FILES.contains(&name))
}

/// `first` with the gaps filled from `second`.
fn merged(first: Settings, second: Settings) -> Settings {
    Settings {
        theme: first.theme.or(second.theme),
        font: first.font.or(second.font),
        icon_theme: first.icon_theme.or(second.icon_theme),
        prefer_dark: first.prefer_dark.or(second.prefer_dark),
        enable_animations: first.enable_animations.or(second.enable_animations),
    }
}

/// No look file comes near the cap of a configuration file. Most look files
/// do not exist, so only a file that is there and still unread is logged.
fn read_text(path: &Path) -> Option<String> {
    let read = fs::File::open(path)
        .and_then(|file| toolbox_fs::read_capped::<Vec<u8>>(file, MAX_CONFIG_BYTES));

    let bytes = match read {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            tracing::warn!("{} is too large to read", path.display());
            return None;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!("{} was not read: {error}", path.display());
            return None;
        }
    };

    String::from_utf8(bytes)
        .inspect_err(|_| tracing::warn!("{} is no UTF-8 text", path.display()))
        .ok()
}
