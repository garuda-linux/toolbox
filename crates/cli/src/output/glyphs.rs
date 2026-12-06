//! The signs of a change's plan and run. Nerd Font glyphs need the font,
//! which a remote terminal or the Linux console cannot be assumed to have.
//! A locale without UTF-8 gets plain ASCII.

#[cfg(test)]
mod tests;

use std::ffi::OsString;

use anstyle::{AnsiColor, Color};
use toolbox_plan::Area;

use super::{BOLD, DIM};

/// Names the set and wins over the guess.
const VARIABLE: &str = "GARUDA_TOOLBOX_GLYPHS";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glyphs {
    Nerd,
    #[default]
    Unicode,
    Ascii,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Done,
    Failed,
    Cancelled,
    Running,
    NotRun,
    Title,
    Question,
    /// Between a title and its summary.
    Separator,
    Gutter,
    Branch,
    LastBranch,
    /// The end of a line cut at the edge of the terminal.
    Cut,
}

/// What the environment says of the signs. Fontconfig is not part of it,
/// so it is asked only where a plan is shown on a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphEnv {
    Fixed(Glyphs),
    /// A local terminal with a UTF-8 locale: Nerd Font glyphs if one is
    /// installed, else Unicode.
    NerdIfInstalled,
}

impl GlyphEnv {
    /// The variables as `lookup` finds them, usually `std::env::var_os`.
    pub fn read(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let value = |key: &str| lookup(key).filter(|value| !value.is_empty());

        match value(VARIABLE).as_ref().and_then(|value| value.to_str()) {
            Some("nerd") => return Self::Fixed(Glyphs::Nerd),
            Some("unicode") => return Self::Fixed(Glyphs::Unicode),
            Some("ascii") => return Self::Fixed(Glyphs::Ascii),
            Some(_) | None => {}
        }

        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(value);
        let utf8 = locale.is_some_and(|locale| {
            let locale = locale.to_string_lossy().to_ascii_lowercase();
            locale.contains("utf-8") || locale.contains("utf8")
        });

        if !utf8 {
            return Self::Fixed(Glyphs::Ascii);
        }

        let local =
            value("SSH_CONNECTION").is_none() && value("TERM").is_none_or(|term| term != "linux");

        if local {
            Self::NerdIfInstalled
        } else {
            Self::Fixed(Glyphs::Unicode)
        }
    }

    /// The set, with `nerd_font` asking fontconfig only where its answer
    /// counts.
    pub fn glyphs(self, nerd_font: impl FnOnce() -> bool) -> Glyphs {
        match self {
            Self::Fixed(glyphs) => glyphs,
            Self::NerdIfInstalled if nerd_font() => Glyphs::Nerd,
            Self::NerdIfInstalled => Glyphs::Unicode,
        }
    }
}

impl Glyphs {
    pub const fn sign(self, glyph: Glyph) -> &'static str {
        match (self, glyph) {
            (Self::Nerd, Glyph::Done) => "\u{f00c}",
            (Self::Nerd, Glyph::Failed) => "\u{f00d}",
            (Self::Nerd, Glyph::Cancelled) => "\u{f05e}",
            (Self::Unicode, Glyph::Done) => "✓",
            (Self::Unicode, Glyph::Failed) => "✗",
            (Self::Unicode, Glyph::Cancelled) => "⊘",
            (Self::Nerd | Self::Unicode, Glyph::Running) => "●",
            (Self::Nerd | Self::Unicode, Glyph::NotRun) => "○",
            (Self::Nerd | Self::Unicode, Glyph::Title) => "◆",
            (Self::Nerd | Self::Unicode, Glyph::Question) => "◇",
            (Self::Nerd | Self::Unicode, Glyph::Separator) => "·",
            (Self::Nerd | Self::Unicode, Glyph::Gutter) => "│",
            (Self::Nerd | Self::Unicode, Glyph::Branch) => "├─",
            (Self::Nerd | Self::Unicode, Glyph::LastBranch) => "└─",
            (Self::Nerd | Self::Unicode, Glyph::Cut) => "…",
            (Self::Ascii, Glyph::Done) => "+",
            (Self::Ascii, Glyph::Failed) => "x",
            (Self::Ascii, Glyph::Cancelled | Glyph::Separator) => "-",
            (Self::Ascii, Glyph::Running) => "*",
            (Self::Ascii, Glyph::NotRun) => "o",
            (Self::Ascii, Glyph::Title) => "#",
            (Self::Ascii, Glyph::Question) => "?",
            (Self::Ascii, Glyph::Gutter) => "|",
            (Self::Ascii, Glyph::Branch) => "|-",
            (Self::Ascii, Glyph::LastBranch) => "`-",
            (Self::Ascii, Glyph::Cut) => "...",
        }
    }

    /// The Nerd Font icon of a step that changes `area`. The other sets
    /// have none, a step starts with its dot there.
    pub const fn icon(self, area: Area) -> Option<&'static str> {
        let Self::Nerd = self else {
            return None;
        };

        Some(match area {
            Area::Packages => "\u{f1b2}",
            Area::Services => "\u{f085}",
            Area::Users => "\u{f0c0}",
            Area::Boot => "\u{f011}",
            Area::Network => "\u{f1eb}",
            Area::ConfigFiles => "\u{f15c}",
            Area::UpdateRepair => "\u{f0ad}",
            Area::Diagnostics => "\u{f0f1}",
        })
    }
}

impl Glyph {
    pub(super) const fn look(self) -> anstyle::Style {
        let hue = match self {
            Self::Done => AnsiColor::Green,
            Self::Failed => AnsiColor::Red,
            Self::Cancelled => AnsiColor::Yellow,
            Self::Running => AnsiColor::Cyan,
            Self::Title | Self::Question => return BOLD,
            Self::NotRun
            | Self::Separator
            | Self::Gutter
            | Self::Branch
            | Self::LastBranch
            | Self::Cut => {
                return DIM;
            }
        };

        anstyle::Style::new().fg_color(Some(Color::Ansi(hue)))
    }
}
