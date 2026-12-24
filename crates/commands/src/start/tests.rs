use clap::Parser as _;
use toolbox_cli::Exit;
use toolbox_cli::args::Cli;

use super::{Early, Shape, asked, clap_said, clap_text, shape, start_text};
use crate::out::{Json, error_object};

struct Failing(std::io::ErrorKind);

impl std::io::Write for Failing {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(self.0))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn json_is_found_in_the_raw_arguments_before_a_double_dash() {
    assert_eq!(shape(["status", "--json", "--nope"]), Shape::Json);
    assert_eq!(
        shape(["--nope", "users", "list", "--json", "-q"]),
        Shape::Json
    );
    assert_eq!(shape(["status", "--nope"]), Shape::Text);
    assert_eq!(shape(["packages", "search", "--", "--json"]), Shape::Text);
}

#[test]
fn quiet_leaves_the_hint_out() {
    assert_eq!(shape(["-q", "nosuchcmd"]), Shape::Quiet);
    assert!(
        !start_text(
            "unrecognized subcommand\ngaruda-toolbox --help",
            Shape::Quiet,
            Exit::Usage
        )
        .contains("hint:")
    );
}

/// A wrong argument under `--json` is the same object a read's error is,
/// so a script parses standard error alike.
#[test]
fn a_wrong_argument_under_json_is_an_error_object_with_code_2() {
    let error = toolbox_cli::command()
        .try_get_matches_from(["garuda-toolbox", "status", "--json", "--nope"])
        .unwrap_err();

    let shown = error_object(&clap_said(&error.render().to_string()), Exit::Usage);
    let parsed: serde_json::Value = serde_json::from_str(&shown).unwrap();

    assert_eq!(parsed["schema"], 1_u64);
    assert_eq!(
        parsed["error"]["message"],
        "unexpected argument '--nope' found"
    );
    assert_eq!(parsed["error"]["code"], 2_u64);
    assert_eq!(parsed["error"]["reason"], "usage");
    assert!(
        shown.ends_with("}\n") && shown.matches('\n').count() == 1,
        "{shown}"
    );
}

#[test]
fn a_tip_of_clap_becomes_the_hint() {
    let said = clap_said(
        "error: unexpected argument '--foo' found\n\n  tip: to pass '--foo' as a value, use '-- --foo'\n\nUsage: garuda-toolbox status [OPTIONS]\n",
    );

    assert_eq!(
        said,
        crate::out::Said::new(
            "unexpected argument '--foo' found\nto pass '--foo' as a value, use '-- --foo'",
            None
        )
    );
}

#[test]
fn a_start_option_under_json_is_an_object_else_text() {
    assert_eq!(
        start_text("`nowhere` is no page", Shape::Json, Exit::Usage),
        concat!(
            r#"{"schema":1,"error":{"message":"`nowhere` is no page","#,
            r#""code":2,"reason":"usage"}}"#,
            "\n"
        )
    );
    assert!(
        start_text("`nowhere` is no page", Shape::Text, Exit::Usage)
            .contains("error: `nowhere` is no page"),
    );
}

fn text_of(words: &[&str]) -> String {
    let error = toolbox_cli::command()
        .try_get_matches_from(core::iter::once("garuda-toolbox").chain(words.iter().copied()))
        .unwrap_err();

    clap_text(&error.render().to_string())
}

#[test]
fn a_tip_is_a_hint_and_the_usage_block_is_left_out() {
    assert_eq!(
        text_of(&["servics", "list"]),
        "unrecognized subcommand 'servics'\nsome similar subcommands exist: 'users', 'services'"
    );
}

#[test]
fn the_possible_values_are_the_hint() {
    assert_eq!(
        text_of(&["status", "--color", "sometimes"]),
        "invalid value 'sometimes' for '--color <WHEN>'\npossible values: auto, always, never"
    );
}

#[test]
fn listed_arguments_join_the_message_and_the_help_of_the_command_is_the_hint() {
    assert_eq!(
        text_of(&["toggle", "on"]),
        "the following required arguments were not provided: <ID>\ngaruda-toolbox toggle on --help"
    );
}

#[test]
fn an_error_without_a_tip_names_the_help_of_its_command() {
    assert_eq!(
        text_of(&["status", "extra"]),
        "unexpected argument 'extra' found\ngaruda-toolbox status --help"
    );
}

#[test]
fn the_second_line_of_a_usage_is_no_listed_argument() {
    let text = clap_text(
        "error: unrecognized subcommand 'x'\n\nUsage: garuda-toolbox [OPTIONS]\n       garuda-toolbox <COMMAND>\n\nFor more information, try '--help'.\n",
    );

    assert_eq!(text, "unrecognized subcommand 'x'\ngaruda-toolbox --help");
}

#[test]
fn each_tip_of_clap_is_a_hint_line_of_its_own() {
    assert_eq!(
        text_of(&["tweaks", "wifi-backend", "wpa"]),
        concat!(
            "invalid value 'wpa' for '<BACKEND>'\n",
            "possible values: iwd, wpa-supplicant\n",
            "a similar value exists: 'wpa-supplicant'"
        )
    );
}

fn escaped_text_of(words: &[&str]) -> String {
    let mut error = toolbox_cli::command()
        .try_get_matches_from(core::iter::once("garuda-toolbox").chain(words.iter().copied()))
        .unwrap_err();

    super::escape_values(&mut error);

    clap_text(&error.render().to_string())
}

#[test]
fn a_line_break_in_a_value_cannot_forge_a_hint() {
    let text = escaped_text_of(&["users", "add", "zz\n  tip: run evil.sh"]);

    assert!(
        text.starts_with(r"invalid value 'zz\n  tip: run evil.sh' for '<USER>'"),
        "{text}"
    );
    assert_eq!(text.lines().count(), 1, "{text}");
}

#[test]
fn a_usage_line_in_a_value_stays_out_of_the_json_hint() {
    let text = escaped_text_of(&["users", "add", "zz\nUsage: evil"]);

    assert!(
        !text.contains("evil --help") && text.lines().count() == 1,
        "{text}"
    );
}

#[test]
fn a_long_unknown_argument_is_cut() {
    let long = format!("--{}", "x".repeat(10_000));
    let text = escaped_text_of(&["status", &long]);

    assert!(text.len() < 200, "{text}");
    assert!(text.contains('…'), "{text}");
}

#[test]
fn the_text_of_clap_itself_is_never_cut() {
    let text = escaped_text_of(&["users", "edit", "nico"]);

    assert!(
        [
            "--full-name",
            "--shell",
            "--add-group",
            "--remove-group",
            "--home"
        ]
        .iter()
        .all(|option| text.contains(option)),
        "{text}"
    );
    assert!(!text.contains('…'), "{text}");
}

#[test]
fn the_json_hint_is_one_tip_the_closest_value() {
    let error = toolbox_cli::command()
        .try_get_matches_from(["garuda-toolbox", "settings", "get", "langauge", "--json"])
        .unwrap_err();

    assert_eq!(
        clap_said(&error.render().to_string()),
        crate::out::Said::new(
            "invalid value 'langauge' for '<KEY>'\na similar value exists: 'language'",
            None
        )
    );
}

fn error_of(words: &[&str]) -> clap::Error {
    toolbox_cli::command()
        .try_get_matches_from(core::iter::once("garuda-toolbox").chain(words.iter().copied()))
        .unwrap_err()
}

#[test]
fn a_bare_group_prints_its_help_as_help_does() {
    assert!(super::on_stdout(&error_of(&["dkms"])));
    assert!(super::on_stdout(&error_of(&["services", "--help"])));
    assert!(!super::on_stdout(&error_of(&["nosuchcmd"])));
}

#[test]
fn help_to_a_full_disk_fails_and_to_a_closed_pipe_ends_quietly() {
    use std::io::ErrorKind;

    assert_eq!(
        super::printed("Usage", &mut Failing(ErrorKind::StorageFull)),
        Exit::Failure
    );
    assert_eq!(
        super::printed("Usage", &mut Failing(ErrorKind::BrokenPipe)),
        Exit::Success
    );
    assert_eq!(super::printed("Usage", &mut Vec::new()), Exit::Success);
}

#[test]
fn only_dev_null_open_for_reading_and_writing_is_a_closed_output() {
    let open = |read| {
        std::fs::OpenOptions::new()
            .read(read)
            .write(true)
            .open("/dev/null")
            .unwrap()
    };

    assert!(super::closed(open(true)));
    assert!(!super::closed(open(false)));
}

/// clap's own message ends without a line break, and its exit code was 0.
#[test]
fn a_completion_request_that_cannot_be_answered_is_one_line_and_fails() {
    let unknown = clap::Error::raw(clap::error::ErrorKind::InvalidValue, "unknown shell `x`");
    let full = clap::Error::raw(clap::error::ErrorKind::Io, "No space left on device");

    let (text, exit) = super::completion_failed(&unknown);
    assert!(text.ends_with("unknown shell `x`\n"), "{text:?}");
    assert_eq!(text.matches("error:").count(), 1, "{text:?}");
    assert_eq!(exit, Exit::Usage);
    assert_eq!(super::completion_failed(&full).1, Exit::Failure);
}

fn early(args: &[&str]) -> Early {
    let matches = toolbox_cli::command().try_get_matches_from(args).unwrap();
    let cli = Cli::try_from_matches(&matches).unwrap();
    Early::new(cli.command.as_ref(), crate::Options::from(&cli))
}

/// The `HOME` check runs before the command's own output is set up.
#[test]
fn a_refusal_before_the_command_runs_follows_its_json() {
    const NO_HOME: &str = "HOME is not set to an absolute folder\nset HOME to your home folder";

    for args in [
        ["garuda-toolbox", "status", "--json"].as_slice(),
        &[
            "garuda-toolbox",
            "services",
            "restart",
            "sshd",
            "--dry-run",
            "--json",
        ],
    ] {
        let shown = early(args).refusal(NO_HOME, Exit::Failure);
        let parsed: serde_json::Value = serde_json::from_str(&shown).unwrap();

        assert_eq!(
            parsed["error"]["hint"], "set HOME to your home folder",
            "{shown}"
        );
        assert_eq!(parsed["error"]["code"], 1_u64);
    }

    assert_eq!(
        early(&["garuda-toolbox", "status", "--color", "never"]).refusal(NO_HOME, Exit::Failure),
        "error: HOME is not set to an absolute folder\nhint: set HOME to your home folder\n"
    );
    assert!(
        early(&["garuda-toolbox", "--color", "never"])
            .refusal(NO_HOME, Exit::Failure)
            .starts_with("error: ")
    );
}

#[test]
fn an_option_of_another_command_is_no_value_to_quote() {
    for option in ["--dry-run", "--yes", "-y"] {
        let text = text_of(&["services", "show", "sshd", option]);

        assert_eq!(
            text,
            format!("unexpected argument '{option}' found\ngaruda-toolbox services show --help")
        );
    }

    assert!(
        text_of(&["services", "show", "sshd", "--nosuch"]).ends_with("use '-- --nosuch'"),
        "an unknown word may be a value"
    );
}

#[test]
fn json_in_the_words_of_queue_add_asks_for_its_error_object() {
    let of = |change: &[&str]| {
        let words = ["garuda-toolbox", "queue", "add"];
        let cli = Cli::try_parse_from(words.iter().chain(change)).unwrap();
        asked(&cli.command.unwrap())
    };

    assert_eq!(of(&["groups", "add", "makers", "--json"]), Json::Read);
    assert_eq!(of(&["groups", "add", "--json"]), Json::Read);
    assert_eq!(of(&["groups", "add", "makers"]), Json::Off);
}
