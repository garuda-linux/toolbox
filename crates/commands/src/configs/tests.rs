use core::sync::atomic::AtomicBool;
use std::path::PathBuf;
use std::sync::Arc;

use toolbox_catalog::ConfigFileCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{ConfigEdit, Confirm};
use toolbox_cli::output::Mark;
use toolbox_core::features::configs::Target;
use toolbox_core::features::configs::session::EditedFile;
use toolbox_exec::ConfigRead;
use toolbox_plan::{
    ConfigFilePath, ConfigText, Editor, FetchRefusal, HomePath, PlannedAction, RootAction,
    UserAction, WritableConfigPath,
};
use toolbox_state::configs::{ConfigEntrySpec, Listing};
use toolbox_system::pkexec::{HelperError, Refusal};
use toolbox_system::{ConfigFileSource, ConfigReadError};

use super::{
    FileRow, Unread, edit, file_listing, read_for_edit, read_problem, unknown, write_back,
};
use crate::out::{Out, OutputSettings};
use crate::terminal::NoTerminal;

/// Reads every file as the one its links lead to.
struct LeadsTo(&'static str);

impl ConfigFileSource for LeadsTo {
    fn listing(&self, _entries: &[ConfigEntrySpec]) -> Listing {
        Listing::default()
    }

    fn read(
        &self,
        _path: &ConfigFilePath,
        _cancel: &Arc<AtomicBool>,
    ) -> Result<ConfigRead, ConfigReadError> {
        Ok(ConfigRead {
            path: ConfigFilePath::new(self.0).unwrap(),
            content: text("a\n"),
        })
    }

    fn installed(&self, _editor: Editor) -> bool {
        true
    }

    fn home_file(&self, _path: &HomePath) -> Option<PathBuf> {
        None
    }
}

#[test]
fn a_key_the_catalog_lacks_ends_as_not_available() {
    let mut out = Vec::new();
    assert_eq!(
        unknown("nope", &mut Out::new(&mut out, OutputSettings::default())),
        Exit::Unavailable
    );
    assert_eq!(out, b"", "the error and its hint go to standard error");
}

fn text(content: &str) -> ConfigText {
    ConfigText::new(content.to_owned()).unwrap()
}

fn root(path: &str) -> EditedFile {
    WritableConfigPath::try_from(ConfigFilePath::new(path).unwrap())
        .unwrap()
        .into()
}

#[test]
fn an_unchanged_copy_writes_nothing() {
    assert!(write_back(&root("/etc/pacman.conf"), &text("a\n"), text("a\n")).is_none());
}

#[test]
fn a_changed_copy_of_a_file_of_the_user_is_written_as_the_user() {
    let path = HomePath::new(".bashrc").unwrap();
    let original = text("a\n");
    let plan = write_back(&path.clone().into(), &original, text("b\n")).unwrap();

    let PlannedAction::User(UserAction::WriteHomeFile { write }) = &plan.steps()[0].action else {
        panic!("one write of the user");
    };

    assert_eq!(write.path, path);
    assert_eq!(write.original, original.fingerprint());
}

#[test]
fn a_changed_copy_is_written_against_the_original_s_fingerprint() {
    let original = text("a\n");
    let plan = write_back(&root("/etc/pacman.conf"), &original, text("b\n")).unwrap();

    let PlannedAction::Root(RootAction::WriteConfigFile { write }) = &plan.steps()[0].action else {
        panic!("one root write");
    };

    assert_eq!(write.original(), original.fingerprint());

    assert_eq!(write.content().as_str(), "b\n");
}

fn file(key: &str, admin: bool, read_only: bool) -> FileRow {
    FileRow {
        key: key.to_owned(),
        path: format!("/etc/{key}"),
        name: key.to_owned(),
        admin,
        read_only,
    }
}

#[test]
fn the_list_counts_the_files_that_need_root() {
    let rows = [
        file("pacman.conf", true, false),
        file("os-release", true, true),
        file("fish", false, false),
    ];

    let listing = file_listing(&rows.iter().collect::<Vec<_>>());

    assert_eq!(
        listing.summary.as_deref(),
        Some("3, 1 needs root, 1 read only")
    );
    assert_eq!(listing.head, ["FILE", "PATH", "NOTE"]);
    assert_eq!(listing.rows[0].mark, Mark::Blank);
    assert_eq!(
        listing.rows[1].cells,
        ["os-release", "/etc/os-release", "read only"]
    );
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox configs edit <key>")
    );
}

#[test]
fn a_failed_read_keeps_the_program_s_words_out_of_the_line() {
    assert_eq!(
        read_problem(&ConfigReadError::Failed(HelperError::Ended {
            code: Some(1_i32),
            words: "cat: Permission denied".to_owned(),
        })),
        Unread::new(
            "the file was not read",
            Some("the helper ended with exit code 1: cat: Permission denied".to_owned())
        )
    );
    assert_eq!(
        read_problem(&ConfigReadError::Cancelled),
        Unread::new("the file was not read: the read was cancelled", None)
    );
}

#[test]
fn a_refused_read_says_why_in_words() {
    assert_eq!(
        read_problem(&ConfigReadError::Refused(FetchRefusal::TooLarge)).what,
        "the file was not read: it is too large"
    );
    assert_eq!(
        read_problem(&ConfigReadError::NotRun(Refusal::NoAgent)).what,
        "the file was not read: no password dialog could appear"
    );
}

/// The helper would refuse the write, so the edit never starts.
#[test]
fn a_link_to_a_file_that_is_never_written_is_refused_before_the_edit() {
    let asked = Target::Root(ConfigFilePath::new("/etc/pacman.conf").unwrap());

    let Err(Unread { what, detail: _ }) = read_for_edit(asked, &LeadsTo("/etc/sudoers")) else {
        panic!("the edit started");
    };

    assert!(what.contains("never written"), "{what}");
}

#[test]
fn a_link_to_a_writable_file_is_edited_there() {
    let asked = Target::Root(ConfigFilePath::new("/etc/pacman.conf").unwrap());

    let (file, _) = read_for_edit(asked, &LeadsTo("/etc/hosts")).unwrap();

    assert_eq!(file.to_string(), "/etc/hosts");
}

/// An editor without a terminal fails or waits for keys nobody types.
#[test]
fn without_a_terminal_no_editor_starts() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let args = ConfigEdit {
        key: "hosts".to_owned(),
        confirm: Confirm::default(),
    };

    let mut out = Vec::new();
    let exit = edit(
        &args,
        &ConfigFileCatalog::default(),
        &Listing::default(),
        &LeadsTo("/etc/hosts"),
        &NoTerminal,
        &runtime,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::NeedsYes);
    assert_eq!(out, b"");
}
