use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;
use toolbox_cli::output::{Paint, Style};
use toolbox_config::Settings;

use super::set_in;
use crate::out::{Json, Out, OutputSettings, warning_text};
use crate::settings::{unusable, unusable_text};

/// A broken file under `--json` leaves standard output to the JSON of the
/// command, its note goes to standard error as an object.
#[test]
fn an_unusable_file_under_json_does_not_write_to_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    std::fs::write(&file, "this is = not [toml").unwrap();
    let problem = Settings::load(&file).problem.unwrap();

    let mut stdout = Vec::new();
    let settings = OutputSettings {
        json: Json::Read,
        ..OutputSettings::default()
    };

    unusable(&problem, &Out::new(&mut stdout, settings));

    assert_eq!(stdout, Vec::<u8>::new());
}

/// One bad value would be dropped by a save, so that file is refused too.
#[test]
fn set_refuses_a_file_with_one_bad_value_and_leaves_it() {
    let text = "[general]\nlog_level = \"debug\"\n[colours]\ndark_scheme = \"a/b\"\n";
    let (exit, saved, _) = set_in(Some(text), SettingKey::UpdateCheck, "30");

    assert_eq!(exit, Exit::Failure);
    assert_eq!(saved.as_deref(), Some(text));
}

/// A value that the file gave is shown, so the note cannot say the
/// defaults are, and the file's bytes never reach the terminal raw.
#[test]
fn the_note_of_an_unusable_file_names_what_stands_in_and_escapes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    std::fs::write(&file, "[general]\nlog_level = \"\u{1b}[31m\"\n").unwrap();
    let problem = Settings::load(&file).problem.unwrap();

    let (what, raw) = unusable_text(&problem);
    let text = warning_text(Paint::new(Style::Plain), &what, &raw, true);

    assert!(
        text.contains("defaults stand in for what it cannot use"),
        "{text}"
    );
    assert!(!text.contains('\u{1b}'), "{text}");
}

/// The parser's dump of the file is several lines long, so it waits for
/// `--verbose` as the words of a program do when `set` fails.
#[test]
fn a_file_the_parser_refuses_is_one_warning_and_its_words_wait_for_verbose() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    std::fs::write(&file, "general = [\n").unwrap();
    let problem = Settings::load(&file).problem.unwrap();
    let (what, raw) = unusable_text(&problem);
    let plain = Paint::new(Style::Plain);

    assert_eq!(
        warning_text(plain, &what, &raw, false),
        format!(
            "warning: the settings file {} cannot be used in full, defaults stand in for what it cannot use\n\
             hint: add --verbose to see the program's own words\n",
            file.display()
        )
    );
    assert!(
        warning_text(plain, &what, &raw, true).contains("unclosed array"),
        "{raw}"
    );
}
