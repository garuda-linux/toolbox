//! The desktop's look for the app: its files, its portal settings, and a
//! task that sends a new [`DesktopLook`] when either changes.

pub mod files;
pub mod follow;
pub mod font_files;
pub mod icon_files;
mod portal;

use std::sync::Arc;

use egui::FontDefinitions;
use toolbox_gui_kit::desktop::FontSpec;
use toolbox_gui_kit::desktop::look::{Look, Sources};
use toolbox_gui_kit::fonts::{self, FontFile, UiFaces};
use toolbox_gui_kit::icons::ThemeIcons;

use self::icon_files::AppIcons;

/// Found off the UI thread, so the frame never scans the font folders.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopLook {
    pub look: Look,
    /// Shared, as each look change hands the frame a copy and the fonts
    /// are megabytes.
    pub ui_fonts: Arc<UiFaces>,
    pub fixed_font: Option<Arc<FontFile>>,
    pub emoji_font: Option<Arc<FontFile>>,
    pub icons: Option<Arc<ThemeIcons>>,
    pub app_icons: Option<Arc<AppIcons>>,
}

impl Default for DesktopLook {
    fn default() -> Self {
        Self {
            look: Look::resolve(Sources::default()),
            ui_fonts: Arc::default(),
            fixed_font: None,
            emoji_font: None,
            icons: None,
            app_icons: None,
        }
    }
}

/// The fonts a look puts in egui's atlas, so a look that names the same
/// ones does not rebuild it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fonts {
    pub ui: Option<FontSpec>,
    pub fixed: Option<FontSpec>,
    pub emoji: Emoji,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Emoji {
    #[default]
    Missing,
    Found,
}

impl Fonts {
    pub fn of(desktop: &DesktopLook) -> Self {
        Self {
            ui: desktop.look.font.clone(),
            fixed: desktop.look.fixed_font.clone(),
            emoji: if desktop.emoji_font.is_some() {
                Emoji::Found
            } else {
                Emoji::Missing
            },
        }
    }
}

#[must_use = "the definitions do nothing until set on the context"]
pub fn font_definitions(desktop: &DesktopLook) -> FontDefinitions {
    let mut definitions = fonts::definitions(&desktop.ui_fonts, desktop.fixed_font.as_deref());
    if let Some(emoji) = &desktop.emoji_font {
        fonts::add_fallback(&mut definitions, emoji);
    }

    definitions
}
