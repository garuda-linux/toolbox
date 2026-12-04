//! Icons by freedesktop name. Each constant embeds its bundled file, so a
//! missing one fails the build, as Rerun's `re_ui` icons do.

#[macro_use]
mod macros;
mod cache;
mod ink;
mod loader;
mod mask;
mod picture;
mod row;
pub mod svg;
mod table;
#[cfg(test)]
mod tests;
mod theme;

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use egui::{Color32, Context, Image};

use self::ink::{has_text_parts, inked_image};
pub use self::loader::{ThemeLoader, warm};
pub use self::picture::picture_uri;
pub use self::table::*;
use self::theme::Ink;
pub use self::theme::{ThemeIcons, theme_in_use, use_theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    name: &'static str,
    /// The file's name in the desktop theme, which also keys its bundled
    /// copy, so a glyph and a colour icon of one name never collide.
    theme: &'static str,
    bundled: &'static [u8],
    kind: Kind,
    /// The bundled file's URI in egui's bytes.
    uri: &'static str,
}

/// A glyph and an action are monochrome: their file is a mask the tint
/// colours. A colour icon keeps its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Glyph,
    Action,
    Colour,
}

impl Icon {
    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub const fn bundled(&self) -> &'static [u8] {
        self.bundled
    }

    /// The file to ask for in the desktop theme.
    pub const fn theme_name(&self) -> &'static str {
        self.theme
    }

    /// Whether the icon is a monochrome glyph that takes the tint.
    pub const fn is_glyph(&self) -> bool {
        !matches!(self.kind, Kind::Colour)
    }

    /// A monochrome action icon, which asks the theme for its plain name.
    const fn is_action(&self) -> bool {
        matches!(self.kind, Kind::Action)
    }

    /// The colour icon a row draws for this glyph (`row::of_row`), or the
    /// glyph itself where Breeze has no colour file for it.
    #[must_use = "the row icon is what gets drawn"]
    pub fn for_row(self) -> Self {
        if self.is_glyph() {
            row::of_row(self)
        } else {
            self
        }
    }

    /// The theme's file as it is, or the bundled one. A glyph takes
    /// `tint`. A colour icon keeps its colours, and its text parts (the
    /// `ColorScheme-Text` class and `currentColor`) take `tint` as the ink,
    /// so a selected entry shows its own text colour. The caller adds the
    /// alt text, see the `UiExt` icon widgets.
    #[must_use = "an image does nothing until it is added to a ui"]
    pub fn image(
        &self,
        ctx: &Context,
        theme: Option<&ThemeIcons>,
        tint: Color32,
    ) -> Image<'static> {
        if let Some(file) = theme.and_then(|theme| theme.files.get(self.theme)) {
            let plain = || Image::from_bytes(file.uri.clone(), Arc::clone(&file.svg));
            return match file.ink {
                Ink::Tint => plain().tint(tint),
                Ink::Fixed => plain(),
                Ink::Text => inked_image(ctx, &file.uri, &file.svg, tint),
            };
        }

        if self.is_glyph() {
            Image::from_bytes(self.uri, self.bundled).tint(tint)
        } else if self.has_text_parts() {
            inked_image(ctx, self.uri, self.bundled, tint)
        } else {
            Image::from_bytes(self.uri, self.bundled)
        }
    }

    /// Whether the bundled file has parts the ink colours, scanned once
    /// for every bundled file.
    fn has_text_parts(self) -> bool {
        static INKED: LazyLock<BTreeSet<&'static str>> = LazyLock::new(|| {
            ALL.iter()
                .filter(|icon| has_text_parts(&String::from_utf8_lossy(icon.bundled)))
                .map(|icon| icon.uri)
                .collect()
        });

        INKED.contains(self.uri)
    }
}

/// The app's icon of that freedesktop name, for names that come as data
/// (the catalogs' section icons). A glyph wins over a colour icon of the
/// same name.
pub fn named(name: &str) -> Option<Icon> {
    let same = || ALL.into_iter().filter(|icon| icon.name == name);
    same().find(Icon::is_glyph).or_else(|| same().next())
}
