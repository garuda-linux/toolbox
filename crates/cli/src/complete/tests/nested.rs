use std::ffi::OsString;

use super::super::Quoting;
use super::super::nested::{blank_window_values, help_commands, queued};

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| (*word).to_owned()).collect()
}

/// What `queue add` offers after `line`.
fn offered(line: &[&str]) -> Vec<String> {
    let line = [&["garuda-toolbox", "queue", "add"], line].concat();

    queued(super::fake, Quoting::AsIs, &words(&line))
        .iter()
        .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn help_offers_the_commands_below_the_typed_ones() {
    assert_eq!(
        help_commands(&words(&["garuda-toolbox", "help", "services", "st"])),
        ["start", "stop"]
    );

    let top = help_commands(&words(&["garuda-toolbox", "help", ""]));
    assert!(top.contains(&"services".to_owned()), "{top:?}");
    assert_eq!(
        help_commands(&words(&["garuda-toolbox", "help", "nosuch", ""])),
        Vec::<String>::new()
    );
}

#[test]
fn queue_add_completes_the_change_as_the_command_itself() {
    assert_eq!(offered(&["toggle", "on", "pipe"]), ["pipewire-support"]);
    assert!(offered(&["to"]).contains(&"toggle".to_owned()));
}

#[test]
fn a_page_named_like_a_command_leaves_the_action_to_its_completer() {
    for page in ["services", "diagnostics"] {
        let mut line = ["garuda-toolbox", "--page", page, "--action", ""].map(OsString::from);
        blank_window_values(&mut line, 4);
        let line: Vec<&str> = line.iter().filter_map(|word| word.to_str()).collect();

        assert_eq!(super::completed(&line), Vec::<String>::new());
    }
}

#[test]
fn the_word_at_the_cursor_is_kept() {
    let mut line = ["garuda-toolbox", "--page", "serv"].map(OsString::from);

    blank_window_values(&mut line, 2);

    assert_eq!(line[2], "serv");
}

#[test]
fn queue_add_offers_only_the_commands_it_takes() {
    let commands = |line: &[&str]| -> Vec<String> {
        offered(line)
            .into_iter()
            .filter(|name| !name.starts_with('-'))
            .collect()
    };

    let top = commands(&[""]);
    for taken in ["toggle", "services", "boot", "network"] {
        assert!(top.contains(&taken.to_owned()), "{taken}: {top:?}");
    }

    for refused in [
        "status",
        "pages",
        "queue",
        "help",
        "update",
        "bootrepair",
        "boot-repair",
    ] {
        assert!(!top.contains(&refused.to_owned()), "{refused}: {top:?}");
    }

    assert_eq!(
        commands(&["services", ""]),
        ["enable", "disable", "mask", "unmask"]
    );
    assert_eq!(commands(&["network", ""]), ["drivers"]);
    assert_eq!(
        commands(&["--color", "always", "network", "drivers", ""]),
        ["blacklist", "allow"]
    );
    assert_eq!(
        commands(&["packages", "uninstall", "fire"]),
        commands(&["packages", "remove", "fire"])
    );
    assert_eq!(commands(&["sta"]), Vec::<String>::new());
    assert_eq!(commands(&["services", "start", ""]), Vec::<String>::new());
}

#[test]
fn queue_add_offers_no_option_that_belongs_to_queue_apply() {
    let options = ["--", "-"].map(|typed| offered(&["services", "enable", typed]));
    let options = options.concat();

    assert!(options.contains(&"--user".to_owned()), "{options:?}");
    for refused in ["--yes", "-y", "--dry-run", "--json"] {
        assert!(
            !options.contains(&refused.to_owned()),
            "{refused}: {options:?}"
        );
    }
}

#[test]
fn queue_add_offers_no_option_of_the_window() {
    let options = offered(&["--"]);

    assert!(options.contains(&"--color".to_owned()), "{options:?}");
    for refused in [
        "--page",
        "--action",
        "--setup-assistant",
        "--boot-repair",
        "--version",
    ] {
        assert!(
            !options.contains(&refused.to_owned()),
            "{refused}: {options:?}"
        );
    }

    assert!(!offered(&["-"]).contains(&"-V".to_owned()));
}
