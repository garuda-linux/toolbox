use std::ffi::OsString;

use super::super::{ColorEnv, ColorMode, Stream, Style, style};

fn env(set: &[(&str, &str)]) -> ColorEnv {
    ColorEnv::read(|key| {
        set.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| OsString::from(value))
    })
}

#[test]
fn colour_only_on_a_terminal_without_no_color() {
    assert_eq!(
        style(ColorMode::Auto, env(&[]), Stream::Terminal),
        Style::Color
    );
    assert_eq!(style(ColorMode::Auto, env(&[]), Stream::Pipe), Style::Plain);
    assert_eq!(
        style(ColorMode::Auto, env(&[("NO_COLOR", "1")]), Stream::Terminal),
        Style::Plain
    );
}

#[test]
fn an_empty_no_color_does_not_count() {
    assert_eq!(
        style(ColorMode::Auto, env(&[("NO_COLOR", "")]), Stream::Terminal),
        Style::Color
    );
}

#[test]
fn the_flag_wins_over_the_terminal_and_no_color() {
    assert_eq!(
        style(ColorMode::Always, env(&[("NO_COLOR", "1")]), Stream::Pipe),
        Style::Color
    );
    assert_eq!(
        style(ColorMode::Never, env(&[]), Stream::Terminal),
        Style::Plain
    );
}

#[test]
fn a_force_variable_colours_a_pipe() {
    for force in ["CLICOLOR_FORCE", "FORCE_COLOR"] {
        assert_eq!(
            style(ColorMode::Auto, env(&[(force, "1")]), Stream::Pipe),
            Style::Color
        );
        assert_eq!(
            style(
                ColorMode::Auto,
                env(&[(force, "1"), ("NO_COLOR", "1")]),
                Stream::Pipe
            ),
            Style::Color
        );
        assert_eq!(
            style(ColorMode::Auto, env(&[(force, "0")]), Stream::Pipe),
            Style::Plain
        );
    }
}

#[test]
fn a_dumb_terminal_and_clicolor_0_get_no_colour() {
    assert_eq!(
        style(ColorMode::Auto, env(&[("TERM", "dumb")]), Stream::Terminal),
        Style::Plain
    );
    assert_eq!(
        style(ColorMode::Auto, env(&[("CLICOLOR", "0")]), Stream::Terminal),
        Style::Plain
    );
    assert_eq!(
        style(ColorMode::Auto, env(&[("CLICOLOR", "1")]), Stream::Terminal),
        Style::Color
    );
    assert_eq!(
        style(
            ColorMode::Always,
            env(&[("TERM", "dumb")]),
            Stream::Terminal
        ),
        Style::Color
    );
}

#[test]
fn clicolor_force_wins_over_clicolor_0() {
    assert_eq!(
        style(
            ColorMode::Auto,
            env(&[("CLICOLOR", "0"), ("CLICOLOR_FORCE", "1")]),
            Stream::Terminal
        ),
        Style::Color
    );
}
