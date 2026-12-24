use clap::Parser as _;

use super::{ImportMode, Task, write_file};

fn mode(args: &[&str]) -> ImportMode {
    let Ok(Task::I18nImport(import)) = Task::try_parse_from(args) else {
        panic!("{args:?} is no import");
    };

    import.mode()
}

#[test]
fn an_import_writes_lists_or_checks() {
    assert_eq!(mode(&["xtask", "i18n-import"]), ImportMode::Write);
    assert_eq!(
        mode(&["xtask", "i18n-import", "--dry-run"]),
        ImportMode::DryRun
    );
    assert_eq!(
        mode(&["xtask", "i18n-import", "--check"]),
        ImportMode::Check
    );
}

#[test]
fn an_import_does_not_check_and_list_at_once() {
    Task::try_parse_from(["xtask", "i18n-import", "--check", "--dry-run"]).unwrap_err();
}

#[test]
fn a_written_file_replaces_the_old_one_in_a_new_folder_and_leaves_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("de-DE");
    let path = folder.join("catalog.ftl");

    write_file(&path, "old").unwrap();
    write_file(&path, "new").unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_file_that_cannot_be_written_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("taken");
    std::fs::create_dir_all(&path).unwrap();

    write_file(&path, "text").unwrap_err();

    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
