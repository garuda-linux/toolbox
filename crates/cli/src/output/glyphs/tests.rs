use std::ffi::OsString;

use toolbox_plan::Area;

use super::{Glyph, GlyphEnv, Glyphs};
use crate::output::{Paint, Style};

const UTF8: (&str, &str) = ("LANG", "de_DE.UTF-8");

fn chosen(variables: &[(&str, &str)], nerd_font: bool) -> Glyphs {
    let lookup = |key: &str| {
        variables
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| OsString::from(value))
    };

    GlyphEnv::read(lookup).glyphs(|| nerd_font)
}

#[test]
fn a_nerd_font_on_a_local_utf8_terminal_gives_its_glyphs() {
    assert_eq!(
        chosen(&[UTF8, ("TERM", "xterm-256color")], true),
        Glyphs::Nerd
    );
    assert_eq!(chosen(&[UTF8], false), Glyphs::Unicode);
}

#[test]
fn ssh_and_the_linux_console_stay_with_unicode() {
    assert_eq!(
        chosen(
            &[UTF8, ("SSH_CONNECTION", "10.0.0.2 51000 10.0.0.1 22")],
            true
        ),
        Glyphs::Unicode
    );
    assert_eq!(chosen(&[UTF8, ("TERM", "linux")], true), Glyphs::Unicode);
}

#[test]
fn the_font_is_not_asked_for_where_it_cannot_count() {
    let lookup = |key: &str| (key == "TERM").then(|| OsString::from("linux"));
    let utf8 = |key: &str| {
        (key == "LANG")
            .then(|| OsString::from("C.UTF-8"))
            .or_else(|| lookup(key))
    };

    assert_eq!(
        GlyphEnv::read(utf8).glyphs(|| panic!("fc-list must not run")),
        Glyphs::Unicode
    );
}

#[test]
fn a_locale_without_utf8_gives_ascii() {
    assert_eq!(chosen(&[("LANG", "C")], true), Glyphs::Ascii);
    assert_eq!(chosen(&[], true), Glyphs::Ascii);
    assert_eq!(
        chosen(&[("LC_ALL", "POSIX"), ("LANG", "en_US.UTF-8")], true),
        Glyphs::Ascii,
        "LC_ALL wins over LANG"
    );
    assert_eq!(
        chosen(&[("LC_CTYPE", "en_US.utf8")], false),
        Glyphs::Unicode
    );
}

#[test]
fn the_variable_overrides_the_guess() {
    assert_eq!(
        chosen(&[("GARUDA_TOOLBOX_GLYPHS", "ascii"), UTF8], true),
        Glyphs::Ascii
    );
    assert_eq!(
        chosen(&[("GARUDA_TOOLBOX_GLYPHS", "nerd"), ("LANG", "C")], false),
        Glyphs::Nerd
    );
    assert_eq!(
        chosen(&[("GARUDA_TOOLBOX_GLYPHS", "unicode")], false),
        Glyphs::Unicode
    );
    assert_eq!(
        chosen(&[("GARUDA_TOOLBOX_GLYPHS", "emoji"), UTF8], false),
        Glyphs::Unicode,
        "an unknown value is left out"
    );
}

#[test]
fn an_unknown_value_is_named_with_the_three_sets() {
    let lookup = |value: &'static str| {
        move |key: &str| (key == "GARUDA_TOOLBOX_GLYPHS").then(|| OsString::from(value))
    };

    assert_eq!(
        GlyphEnv::unknown(lookup("bogus")).as_deref(),
        Some(
            "GARUDA_TOOLBOX_GLYPHS=bogus names no glyph set, it takes one of nerd, unicode, ascii"
        )
    );
    assert_eq!(GlyphEnv::unknown(lookup("ascii")), None);
    assert_eq!(GlyphEnv::unknown(lookup("")), None);
}

#[test]
fn each_set_has_its_signs() {
    let signs = |glyphs: Glyphs| {
        [
            Glyph::Done,
            Glyph::Failed,
            Glyph::Cancelled,
            Glyph::Running,
            Glyph::NotRun,
            Glyph::Title,
            Glyph::Question,
            Glyph::Separator,
            Glyph::Gutter,
            Glyph::Branch,
            Glyph::LastBranch,
        ]
        .map(|glyph| glyphs.sign(glyph))
    };

    assert_eq!(
        signs(Glyphs::Unicode),
        ["✓", "✗", "⊘", "●", "○", "◆", "◇", "·", "│", "├─", "└─"]
    );
    assert_eq!(
        signs(Glyphs::Ascii),
        ["+", "x", "-", "*", "o", "#", "?", "-", "|", "|-", "`-"]
    );
    assert_eq!(
        signs(Glyphs::Nerd),
        [
            "\u{f00c}", "\u{f00d}", "\u{f05e}", "●", "○", "◆", "◇", "·", "│", "├─", "└─"
        ]
    );
}

#[test]
fn a_sign_takes_its_colour_on_a_terminal_only() {
    let paint = Paint::new(Style::Color).glyphs(Glyphs::Unicode);

    assert_eq!(paint.sign(Glyph::Done), "\u{1b}[32m✓\u{1b}[0m");
    assert_eq!(paint.sign(Glyph::Failed), "\u{1b}[31m✗\u{1b}[0m");
    assert_eq!(paint.sign(Glyph::Gutter), "\u{1b}[2m│\u{1b}[0m");
    assert_eq!(
        Paint::new(Style::Plain)
            .glyphs(Glyphs::Ascii)
            .sign(Glyph::Done),
        "+"
    );
}

#[test]
fn only_nerd_glyphs_have_an_icon_per_area() {
    let icons = [
        Area::Packages,
        Area::Services,
        Area::Users,
        Area::Boot,
        Area::Network,
        Area::ConfigFiles,
        Area::UpdateRepair,
        Area::Diagnostics,
    ]
    .map(|area| Glyphs::Nerd.icon(area));

    assert_eq!(
        icons,
        [
            "\u{f1b2}", "\u{f085}", "\u{f0c0}", "\u{f011}", "\u{f1eb}", "\u{f15c}", "\u{f0ad}",
            "\u{f0f1}"
        ]
        .map(Some)
    );
    assert_eq!(Glyphs::Unicode.icon(Area::Boot), None);
    assert_eq!(Glyphs::Ascii.icon(Area::Boot), None);
}

#[test]
fn a_starting_step_shows_its_icon_in_place_of_the_dot() {
    let nerd = Paint::new(Style::Plain).glyphs(Glyphs::Nerd);
    let unicode = Paint::new(Style::Color).glyphs(Glyphs::Unicode);

    assert_eq!(nerd.running(Area::Boot), "\u{f011}");
    assert_eq!(unicode.running(Area::Boot), "\u{1b}[36m●\u{1b}[0m");
}

/// The mark at the end of a program's line the terminal would wrap.
#[test]
fn a_cut_line_ends_in_an_ellipsis_or_three_dots() {
    assert_eq!(Glyphs::Unicode.sign(Glyph::Cut), "…");
    assert_eq!(Glyphs::Nerd.sign(Glyph::Cut), "…");
    assert_eq!(Glyphs::Ascii.sign(Glyph::Cut), "...");
    assert_eq!(
        Paint::new(Style::Color).glyph(Glyph::Cut),
        "…",
        "never painted"
    );
}
