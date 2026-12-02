use clap::Parser as _;

use super::{Mode, Task};

fn mode(args: &[&str]) -> Mode {
    let Ok(Task::I18nImport(import)) = Task::try_parse_from(args) else {
        panic!("{args:?} is no import");
    };

    import.mode()
}

#[test]
fn an_import_writes_lists_or_checks() {
    assert_eq!(mode(&["xtask", "i18n-import"]), Mode::Write);
    assert_eq!(mode(&["xtask", "i18n-import", "--dry-run"]), Mode::DryRun);
    assert_eq!(mode(&["xtask", "i18n-import", "--check"]), Mode::Check);
}

#[test]
fn an_import_does_not_check_and_list_at_once() {
    Task::try_parse_from(["xtask", "i18n-import", "--check", "--dry-run"]).unwrap_err();
}
