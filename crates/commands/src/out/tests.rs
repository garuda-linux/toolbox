use toolbox_cli::Exit;
use toolbox_cli::output::{ColorMode, GlyphEnv, Glyphs, Hints, Paint, Style};

use super::text::echoed;
use super::{Json, Out, OutputSettings, Said, error_object, failure, failure_text, say_error};

const PLAIN: Paint = Paint::new(Style::Plain);

const FORGED: &str = "x\u{1b}]0;pwn\u{7}y\nhint: fake";

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            color: ColorMode::Auto,
            width: None,
            quiet: false,
            verbose: false,
            json: Json::Off,
            glyphs: GlyphEnv::Fixed(Glyphs::Unicode),
        }
    }
}

#[test]
fn a_failure_is_one_line_and_a_hint() {
    let text = failure_text(
        PLAIN,
        "updates could not be read",
        Some("==> ERROR: no fakeroot"),
        false,
    );

    assert_eq!(
        text,
        "error: updates could not be read\nhint: add --verbose to see the program's own words\n"
    );
}

#[test]
fn verbose_shows_the_programs_words_under_the_line() {
    let text = failure_text(
        PLAIN,
        "updates could not be read",
        Some("==> ERROR: no fakeroot\n"),
        true,
    );

    assert_eq!(
        text,
        "error: updates could not be read\n    ==> ERROR: no fakeroot\n"
    );
}

#[test]
fn a_failure_without_words_needs_no_hint() {
    assert_eq!(
        failure_text(PLAIN, "gone", Some(" "), false),
        "error: gone\n"
    );
}

#[test]
fn an_error_under_json_is_an_error_line() {
    assert_eq!(
        super::said_text(PLAIN, "no unit sshd"),
        "error: no unit sshd\n"
    );
    assert_eq!(
        crate::apply::error_line("no unit sshd", None),
        "{\"schema\":1,\"event\":\"error\",\"message\":\"no unit sshd\"}\n"
    );
}

#[test]
fn quiet_leaves_the_hint_out() {
    let quiet = PLAIN.hints(Hints::Hidden);

    assert_eq!(
        failure_text(
            quiet,
            "updates could not be read",
            Some("no fakeroot"),
            false
        ),
        "error: updates could not be read\n"
    );
    assert_eq!(quiet.hint("try again"), "");
    assert_eq!(
        super::said_text(quiet, "no unit sshd\ndid you mean `sshd.service`?"),
        "error: no unit sshd\n"
    );
}

#[test]
fn a_hint_of_an_error_gets_its_own_line() {
    assert_eq!(
        super::said_text(PLAIN, "no unit sshd\ndid you mean `sshd.service`?"),
        "error: no unit sshd\nhint: did you mean `sshd.service`?\n"
    );
}

/// A read's `--json` keeps standard output for its JSON, so its error is
/// an object on standard error, with the exit code the command ends with.
#[test]
fn a_read_error_under_json_is_an_object_with_its_exit_code() {
    let said = Said::new("no unit sshd\ndid you mean `sshd.service`?", None);

    assert_eq!(
        error_object(&said, Exit::Unavailable),
        concat!(
            r#"{"schema":1,"error":{"message":"no unit sshd","#,
            r#""hint":"did you mean `sshd.service`?","code":5,"reason":"unavailable"}}"#,
            "\n"
        )
    );
}

#[test]
fn a_read_failure_under_json_carries_the_program_text() {
    let said = Said::new("updates could not be read", Some("no fakeroot\n"));

    assert_eq!(
        error_object(&said, Exit::Failure),
        concat!(
            r#"{"schema":1,"error":{"message":"updates could not be read","#,
            r#""detail":"no fakeroot\n","code":1,"reason":"failure"}}"#,
            "\n"
        )
    );
}

/// Under any `--json` standard error holds the JSON objects alone, so a
/// script parses every line of it. A change's `error` lines come from its
/// run alone.
#[test]
fn an_error_under_any_json_is_kept_for_the_object_alone() {
    use super::{Json, Sink, sink};

    assert_eq!(sink(Json::Read), Sink::Kept);
    assert_eq!(sink(Json::Lines), Sink::Kept);
    assert_eq!(sink(Json::Off), Sink::Text);
}

#[test]
fn every_line_after_the_first_is_a_hint_line() {
    assert_eq!(
        super::said_text(
            PLAIN,
            "no unit\npossible values: a, b\na similar value exists: 'a'"
        ),
        "error: no unit\nhint: possible values: a, b\nhint: a similar value exists: 'a'\n"
    );
}

#[test]
fn ascii_glyphs_reach_lists_and_the_spinner() {
    use toolbox_cli::output::{Mark, Row};

    use crate::spinner::Spin;

    let settings = OutputSettings {
        color: ColorMode::Never,
        width: core::num::NonZeroUsize::new(26),
        glyphs: GlyphEnv::Fixed(Glyphs::Ascii),
        ..OutputSettings::default()
    };

    let row = Row::new(Mark::On, ["sshd", "the OpenSSH server daemon"]);
    let text = super::paint(settings).list("S", None, &[], &[row]);

    assert_eq!(text, "S\n\n  sshd  the OpenSSH ser...\n");
    assert_eq!(
        Out::new(&mut Vec::new(), settings).spin(),
        Spin::Shown(Glyphs::Ascii)
    );
}

#[test]
fn a_wait_left_out_moves_the_start_of_the_closing_time() {
    let mut written = Vec::new();
    let mut out = Out::new(&mut written, OutputSettings::default());
    let begun = out.begun();

    out.left_out(core::time::Duration::from_secs(5));

    assert_eq!(out.begun() - begun, core::time::Duration::from_secs(5));
}

#[test]
fn a_typed_value_cannot_forge_a_hint_line() {
    let text = format!("no config file is called `{FORGED}`\nsee `configs list`");

    assert_eq!(
        echoed(&text, &[FORGED.to_owned()]),
        "no config file is called `x\\u{1b}]0;pwn\\u{7}y\\nhint: fake`\nsee `configs list`"
    );
}

#[test]
fn every_error_and_hint_leaves_out_what_steers_the_terminal() {
    let text = failure_text(PLAIN, "bad `a\u{1b}[31mred`\nhint \u{7}", None, false);
    let said = error_object(&Said::new("bad `a\u{1b}[31mred`", None), Exit::Usage);

    assert_eq!(text, "error: bad `a\\u{1b}[31mred`\nhint: hint \\u{7}\n");
    assert!(said.contains(r"a\\u{1b}[31mred"), "{said}");
}

/// A test reads every error a command says, not only those a run gathers.
#[test]
fn an_error_and_a_failure_go_where_the_errors_go() {
    let mut stdout = Vec::new();
    let mut errors = Vec::new();
    let mut out = Out::new(&mut stdout, OutputSettings::default()).with_errors(&mut errors);

    say_error(&mut out, "the unit is masked");
    failure(
        &mut out,
        "the router could not be read",
        Some("no route table"),
    );
    drop(out);

    let said = String::from_utf8(errors).unwrap();
    assert!(said.contains("error: the unit is masked"), "{said}");
    assert!(
        said.contains("error: the router could not be read"),
        "{said}"
    );
    assert_eq!(stdout, b"");
}

#[test]
fn a_hidden_character_is_spelled_out_in_a_typed_word_and_elsewhere() {
    let typed = "\u{202e}no ffo".to_owned();

    assert_eq!(
        echoed(
            &format!("`{typed}` is neither on nor off\u{2066}"),
            &[typed]
        ),
        r"`\u{202e}no ffo` is neither on nor off\u{2066}"
    );
}

/// As clap's own errors cut a value, so a megabyte of argument is not
/// echoed whole.
#[test]
fn an_overlong_typed_word_is_cut() {
    let typed = "a".repeat(5000);

    assert_eq!(
        echoed(&format!("no config file is called `{typed}`"), &[typed]),
        format!("no config file is called `{}…`", "a".repeat(64))
    );
}
