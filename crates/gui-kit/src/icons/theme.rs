//! The desktop theme's own files for the app's icons.

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Context, Id};

use super::Icon;
use super::loader::THEME_URI;
use super::mask::{mask, paints_in_colours};

/// The icon files a desktop theme has for the app's icons, read off the
/// UI thread, keyed by theme name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeIcons {
    theme: String,
    pub(super) files: BTreeMap<&'static str, ThemeFile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ThemeFile {
    pub(super) svg: Arc<[u8]>,
    pub(super) tinted: bool,
    /// Made once here, so drawing the icon formats nothing.
    pub(super) uri: String,
}

impl ThemeIcons {
    pub fn new(theme: &str) -> Self {
        Self {
            theme: theme.to_owned(),
            files: BTreeMap::new(),
        }
    }

    /// A glyph's file is a mask: white where it paints, so the tint leaves
    /// only shape and alpha (a symbolic shield would keep a green check). A
    /// colour icon keeps its colours, and a `currentColor` part of it takes
    /// the ink, as in the bundled copies. An action icon drops a colour
    /// file, so its bundled glyph is drawn.
    pub fn insert(&mut self, icon: Icon, file: Arc<[u8]>) {
        let text = String::from_utf8_lossy(&file);

        // Tela circle has `help-about` only as a colour app icon, whose
        // mask would be a blot of the tint.
        if icon.is_action() && paints_in_colours(&text) {
            return;
        }

        let svg = if icon.is_glyph() {
            Arc::from(mask(&text).into_bytes())
        } else {
            file
        };

        self.files.insert(
            icon.theme,
            ThemeFile {
                svg,
                tinted: icon.is_glyph(),
                uri: format!("{THEME_URI}{}/{}.svg", self.theme, icon.theme),
            },
        );
    }

    pub fn theme(&self) -> &str {
        &self.theme
    }
}

/// Makes `icons` the desktop theme every icon widget draws from. `None`
/// leaves the bundled glyphs.
pub fn use_theme(ctx: &Context, icons: Option<Arc<ThemeIcons>>) {
    ctx.data_mut(|data| match icons {
        Some(icons) => {
            data.insert_temp(theme_id(), icons);
        }
        None => data.remove::<Arc<ThemeIcons>>(theme_id()),
    });
}

pub fn theme_in_use(ctx: &Context) -> Option<Arc<ThemeIcons>> {
    ctx.data(|data| data.get_temp(theme_id()))
}

fn theme_id() -> Id {
    Id::unique("toolbox_gui_kit::icons::theme")
}
