use toolbox_cli::output::Style;

use super::{long_help, named};

struct Full;

impl std::io::Write for Full {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(std::io::ErrorKind::StorageFull))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn coloured_help_keeps_its_escape_codes() {
    let command = toolbox_cli::command();

    assert!(long_help(&command, Style::Color).contains("\u{1b}["));
}

fn plain_help_of(words: &[&str]) -> String {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let command = named(&words).expect("a command");

    long_help(&command, Style::Plain)
}

#[test]
fn a_subcommand_help_names_the_whole_command() {
    let text = plain_help_of(&["toggle", "on"]);

    assert!(text.contains("Usage: garuda-toolbox toggle on "), "{text}");
}

#[test]
fn a_subcommand_help_has_the_global_flags_and_examples() {
    let text = plain_help_of(&["toggle"]);

    assert!(text.contains("--no-pager"), "{text}");
    assert!(text.contains("Examples:"), "{text}");
}

#[test]
fn a_word_that_is_no_command_finds_nothing() {
    assert_eq!(
        named(&["nosuch".to_owned()]).unwrap_err().to_string(),
        "`garuda-toolbox` has no command `nosuch`"
    );
}

#[test]
fn plain_help_has_none() {
    let command = toolbox_cli::command();
    let text = long_help(&command, Style::Plain);

    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("Usage"));
}

/// The end of the run says a lost output, so the hook says nothing itself.
#[test]
fn a_lost_completion_hook_is_left_to_the_end_of_the_run() {
    let mut full = Full;
    let mut out = crate::out::Out::new(&mut full, crate::out::OutputSettings::default());
    let cli = toolbox_cli::args::Cli::try_from_words(["garuda-toolbox", "completions", "bash"]);
    let Some(toolbox_cli::args::Command::Completions(args)) = cli.unwrap().command else {
        panic!("not completions");
    };

    assert_eq!(
        super::completions(&args, &mut out),
        toolbox_cli::Exit::Success
    );
    assert_eq!(out.finish().failed, Some(std::io::ErrorKind::StorageFull));
}

#[test]
fn a_typo_of_a_command_hints_at_the_close_one() {
    assert_eq!(
        named(&["servics".to_owned()]).unwrap_err().to_string(),
        "`garuda-toolbox` has no command `servics`\ndid you mean `services`?"
    );
}

/// `help` is no group, so a word after it names the command it lacks.
#[test]
fn a_word_after_a_command_without_subcommands_names_that_command() {
    assert_eq!(
        named(&["help".to_owned(), "help".to_owned()])
            .unwrap_err()
            .to_string(),
        "`garuda-toolbox help` has no command `help`"
    );
}
