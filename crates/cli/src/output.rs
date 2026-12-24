//! How answers are printed: a bold title with a summary, rows marked by
//! their state, later columns dimmed, `hint:` lines. Colour and marks only
//! on a terminal that did not ask for none, JSON for scripts.

mod columns;
mod glyphs;
mod json;
mod row;
#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use std::borrow::Cow;
use std::ffi::OsString;

use anstyle::{AnsiColor, Color};
use toolbox_plan::Area;
use toolbox_text::OutsideText;
use unicode_width::UnicodeWidthStr as _;

use self::columns::{cut, fit, line, widths};
pub use self::glyphs::{Glyph, GlyphEnv, Glyphs};
pub use self::json::{json, json_line, with_schema};
pub use self::row::{Mark, Row};

const GAP: usize = 2;

/// Lines under a title start this far in.
pub const INDENT: &str = "  ";

const BOLD: anstyle::Style = anstyle::Style::new().bold();
const DIM: anstyle::Style = anstyle::Style::new().dimmed();
const BLUE: anstyle::Style = BOLD.fg_color(Some(Color::Ansi(AnsiColor::Blue)));
const RED: anstyle::Style = BOLD.fg_color(Some(Color::Ansi(AnsiColor::Red)));
const YELLOW: anstyle::Style = BOLD.fg_color(Some(Color::Ansi(AnsiColor::Yellow)));
const CYAN: anstyle::Style = BOLD.fg_color(Some(Color::Ansi(AnsiColor::Cyan)));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Plain,
    Color,
}

/// `--color`: what the user asked for, before the environment and the
/// terminal have their say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

/// The command line's look. [`Style::Plain`] paints nothing and leaves
/// the marks out.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    style: Style,
    width: Option<usize>,
    hints: Hints,
    glyphs: Glyphs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hints {
    Shown,
    /// `--quiet`.
    Hidden,
}

/// Where text goes, which decides whether `--color=auto` colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Terminal,
    Pipe,
}

impl Stream {
    pub fn of(stream: &impl std::io::IsTerminal) -> Self {
        if stream.is_terminal() {
            Self::Terminal
        } else {
            Self::Pipe
        }
    }
}

impl Paint {
    pub const fn new(style: Style) -> Self {
        Self {
            style,
            width: None,
            hints: Hints::Shown,
            glyphs: Glyphs::Unicode,
        }
    }

    /// The terminal's width in columns. A list wider than it cuts its
    /// widest column after the name, `None` cuts nothing.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn width(self, width: Option<usize>) -> Self {
        Self { width, ..self }
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn hints(self, hints: Hints) -> Self {
        Self { hints, ..self }
    }

    /// The signs of a change's plan and run.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn glyphs(self, glyphs: Glyphs) -> Self {
        Self { glyphs, ..self }
    }

    pub const fn style(self) -> Style {
        self.style
    }

    /// The sign a step of `area` starts with: its icon, else the dot.
    pub fn running(self, area: Area) -> String {
        let sign = self
            .glyphs
            .icon(area)
            .unwrap_or_else(|| self.glyphs.sign(Glyph::Running));

        self.painted(Glyph::Running.look(), sign)
    }

    /// The icon of `area`, only with Nerd Font glyphs.
    pub const fn icon(self, area: Area) -> Option<&'static str> {
        self.glyphs.icon(area)
    }

    /// `glyph` of the chosen set, in its colour on a terminal.
    pub fn sign(self, glyph: Glyph) -> String {
        self.painted(glyph.look(), self.glyphs.sign(glyph))
    }

    /// `glyph` of the chosen set without colour, for inside a program's output.
    pub const fn glyph(self, glyph: Glyph) -> &'static str {
        self.glyphs.sign(glyph)
    }

    pub const fn is_quiet(self) -> bool {
        matches!(self.hints, Hints::Hidden)
    }

    fn painted(self, look: anstyle::Style, text: &str) -> String {
        match self.style {
            Style::Plain => text.to_owned(),
            Style::Color => format!("{}{text}{}", look.render(), look.render_reset()),
        }
    }

    pub fn title(self, title: &str, summary: Option<&str>) -> String {
        let title = self.painted(BOLD, title);
        match summary {
            Some(summary) => format!("{title}  {}", self.painted(DIM, &format!("({summary})"))),
            None => title,
        }
    }

    pub fn item(self, text: &str) -> String {
        format!("{INDENT}{text}")
    }

    pub fn error(self, text: &str) -> String {
        format!("{} {text}", self.painted(RED, "error:"))
    }

    pub fn warning(self, text: &str) -> String {
        format!("{} {text}", self.painted(YELLOW, "warning:"))
    }

    /// What to do next, nothing with `--quiet`.
    pub fn hint(self, text: &str) -> String {
        if self.is_quiet() {
            return String::new();
        }

        format!("{} {text}", self.painted(CYAN, "hint:"))
    }

    /// A program's own words under the line they explain, dimmed.
    pub fn detail(self, text: &OutsideText) -> String {
        text.lines().fold(String::new(), |mut lines, line| {
            writeln!(lines, "    {}", self.painted(DIM, line)).ok();
            lines
        })
    }

    /// `text` that matters less than the words around it.
    pub fn dim(self, text: &str) -> String {
        self.painted(DIM, text)
    }

    /// `text` cut to end before the terminal's edge, with `indent` columns
    /// in front of it. Without a width it stays whole.
    pub fn fitted(self, text: &str, indent: usize) -> Cow<'_, str> {
        self.width.map_or(Cow::Borrowed(text), |width| {
            cut(
                text,
                width.saturating_sub(indent),
                self.glyphs.sign(Glyph::Cut),
            )
        })
    }

    pub fn question(self, text: &str) -> String {
        self.painted(BOLD, text)
    }

    /// A titled list: an optional header row, then the rows in columns as
    /// wide as their widest cell. On a terminal each row starts with its
    /// mark and the columns after the name are dimmed.
    pub fn list(
        self,
        title: &str,
        summary: Option<&str>,
        head: &[&str],
        rows: &[Row<'_>],
    ) -> String {
        let mut text = format!("{}\n\n", self.title(title, summary));
        if rows.is_empty() {
            writeln!(text, "{}", self.item(&self.painted(DIM, "none"))).ok();
            return text;
        }

        let head: Vec<Cow<'_, str>> = head.iter().copied().map(Cow::Borrowed).collect();
        let mut widths = widths(rows.iter().map(|row| &row.cells).chain([&head]));
        let marked = self.style == Style::Color && rows.iter().any(|row| row.mark != Mark::Blank);
        let room = if marked { "  " } else { "" };
        let ellipsis = self.glyphs.sign(Glyph::Cut);
        if let Some(width) = self.width {
            fit(&mut widths, width.saturating_sub(INDENT.len() + room.len()));
        }

        if !head.is_empty() {
            let line = line(&head, &widths, ellipsis, |cell, _| cell.to_owned());
            writeln!(text, "{INDENT}{room}{}", self.painted(DIM, &line)).ok();
        }

        for row in rows {
            let sign = match (marked, row.mark.sign(self.glyphs)) {
                (true, Some((sign, look))) => format!("{} ", self.painted(look, sign)),
                (true, None) => room.to_owned(),
                (false, _) => String::new(),
            };

            let cells = line(&row.cells, &widths, ellipsis, |cell, column| {
                if column == 0 {
                    cell.to_owned()
                } else {
                    self.painted(DIM, cell)
                }
            });

            writeln!(text, "{INDENT}{sign}{cells}").ok();
        }

        text
    }

    /// A titled section of `name  value` lines, the values lined up.
    pub fn facts(self, title: &str, facts: &[(&str, &str)]) -> String {
        let width = facts
            .iter()
            .map(|(name, _)| name.width())
            .max()
            .unwrap_or(0);

        let title = toolbox_text::plain(title);
        let mut text = format!("{}\n\n", self.title(title.as_str(), None));
        for (name, value) in facts {
            let value = toolbox_text::plain(value);
            let room = width - name.width() + GAP;
            let line = format!("{}{:room$}{value}", self.painted(DIM, name), "");
            writeln!(text, "{}", self.item(line.trim_end())).ok();
        }

        text
    }

    /// clap itself leaves colour out without a terminal or with `NO_COLOR`.
    pub(crate) const fn help() -> clap::builder::Styles {
        clap::builder::Styles::styled()
            .header(BLUE)
            .usage(BLUE)
            .literal(BOLD)
            .placeholder(anstyle::Style::new())
            .error(RED)
            .valid(BOLD)
            .invalid(YELLOW)
    }
}

/// What the environment says about colour, for `--color auto`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorEnv {
    /// `NO_COLOR` with a value (no-color.org), `CLICOLOR=0` or
    /// `TERM=dumb`: a terminal stays plain.
    pub refused: bool,
    /// `CLICOLOR_FORCE` or `FORCE_COLOR` other than `0`: even a pipe is
    /// coloured, and this wins over a refusal.
    pub forced: bool,
}

impl ColorEnv {
    /// The variables as `lookup` finds them, usually `std::env::var_os`.
    pub fn read(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let is = |key: &str, wanted: &str| lookup(key).is_some_and(|value| value == wanted);
        let set = |key: &str| lookup(key).is_some_and(|value| !value.is_empty());

        Self {
            refused: set("NO_COLOR") || is("CLICOLOR", "0") || is("TERM", "dumb"),
            forced: ["CLICOLOR_FORCE", "FORCE_COLOR"]
                .into_iter()
                .any(|key| set(key) && !is(key, "0")),
        }
    }
}

/// The look asked for. `--color` decides first: `always` colours even a
/// pipe, `never` leaves even a terminal plain. `auto`, the default,
/// colours a terminal unless `env` refuses, and a pipe when `env` forces.
pub const fn style(mode: ColorMode, env: ColorEnv, stream: Stream) -> Style {
    let coloured = match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => env.forced || (matches!(stream, Stream::Terminal) && !env.refused),
    };

    if coloured { Style::Color } else { Style::Plain }
}
