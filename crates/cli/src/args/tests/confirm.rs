use super::super::{Command, Confirm};
use super::parse;
use crate::confirm::Asking;

fn confirm(argv: &[&str]) -> Option<Confirm> {
    parse(argv).unwrap().command.unwrap().confirm()
}

#[test]
fn a_change_takes_json_next_to_yes_or_dry_run() {
    let Some(Command::Update(update)) = parse(&["update", "--json", "--yes"]).unwrap().command
    else {
        panic!("not update");
    };

    assert!(update.confirm.json);
    assert!(update.confirm.yes);
    assert!(confirm(&["update"]).is_some_and(|confirm| !confirm.json));
}

#[test]
fn json_without_an_answer_cannot_go_on() {
    let unanswered = Confirm {
        json: true,
        ..Confirm::default()
    };

    let yes = Confirm {
        yes: true,
        ..unanswered
    };

    let dry_run = Confirm {
        dry_run: true,
        ..unanswered
    };

    assert!(unanswered.cannot_ask());
    assert!(!yes.cannot_ask());
    assert!(!dry_run.cannot_ask());
    assert!(!Confirm::default().cannot_ask());
}

#[test]
fn every_change_hands_out_its_question() {
    for argv in [
        &["update", "--json", "--yes"][..],
        &["services", "restart", "sshd.service", "--json", "--yes"],
        &["kernels", "install", "linux-lts", "--json", "--yes"],
        &["users", "remove", "ada", "--json", "--yes"],
        &["boot", "param", "add", "quiet", "--json", "--yes"],
        &["configs", "edit", "pacman-config", "--json", "--yes"],
        &["network", "radio", "wifi", "off", "--json", "--yes"],
    ] {
        assert!(
            confirm(argv).is_some_and(|confirm| confirm.json),
            "{argv:?}"
        );
    }

    assert!(confirm(&["status", "--json"]).is_none());
    assert!(confirm(&["kernels", "list", "--json"]).is_none());
}

#[test]
fn a_radio_switch_takes_a_dry_run() {
    assert!(
        confirm(&["network", "radio", "flight", "on", "--dry-run"])
            .is_some_and(|confirm| confirm.dry_run)
    );
    parse(&["network", "radio", "wifi", "on", "--dry-run", "--yes"]).unwrap_err();
}

#[test]
fn settings_set_takes_a_dry_run() {
    use crate::args::{Group, SettingsCommand};

    let cli = parse(&["settings", "set", "aur", "on", "--dry-run"]).unwrap();
    let Some(Command::Settings(Group(SettingsCommand::Set(set)))) = cli.command else {
        panic!("not settings set");
    };

    assert!(set.dry_run);
}

#[test]
fn yes_gives_the_answer_and_anything_else_asks() {
    let yes = Confirm {
        yes: true,
        ..Confirm::default()
    };

    assert_eq!(yes.asking(), Asking::Given);
    assert_eq!(Confirm::default().asking(), Asking::Ask);
}
