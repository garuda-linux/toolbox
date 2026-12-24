mod copy;
mod home;

use core::sync::atomic::AtomicBool;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use toolbox_catalog::ConfigFileCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{ConfigEdit, Confirm};
use toolbox_cli::confirm::Prompt;
use toolbox_cli::output::Mark;
use toolbox_core::features::configs::PassedOver;
use toolbox_core::features::configs::session::EditedFile;
use toolbox_exec::ConfigRead;
use toolbox_plan::{
    ConfigEntryLocation, ConfigFilePath, ConfigText, Editor, EntryId, FetchRefusal, HomePath,
    PlannedAction, RootAction, UserAction, WritableConfigPath,
};
use toolbox_state::configs::{ConfigEntrySpec, Found, Listing};
use toolbox_system::pkexec::{HelperError, Refusal};
use toolbox_system::{ConfigFileSource, ConfigReadError};

use super::editor::note;
use super::unread::{read_home, too_large};
use super::{
    FileRow, Unread, edit, file_listing, read_for_edit, read_problem, show, unknown, write_back,
};
use crate::out::{Out, OutputSettings};
use crate::terminal::NoTerminal;

const HOSTS: &str = r#"
[[section]]
id = "network"
title = "Network"
icon = "network-wired"

[[section.entry]]
id = "hosts"
name = "Hosts"
path = "/etc/hosts"
"#;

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

/// A terminal that answers nothing, so the edit stops at the read.
struct Silent;

impl Prompt for Silent {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        None
    }
}

/// Refuses every read of a root-owned file the same way.
struct Refusing(fn() -> ConfigReadError);

impl ConfigFileSource for Refusing {
    fn listing(&self, _entries: &[ConfigEntrySpec]) -> Listing {
        Listing::default()
    }

    fn read(
        &self,
        _path: &ConfigFilePath,
        _cancel: &Arc<AtomicBool>,
    ) -> Result<ConfigRead, ConfigReadError> {
        Err((self.0)())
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

fn file(key: &str) -> FileRow {
    FileRow {
        key: key.to_owned(),
        path: format!("/etc/{key}"),
        name: key.to_owned(),
        admin: false,
        read_only: false,
    }
}

#[test]
fn the_list_counts_the_files_that_need_root() {
    let rows = [
        FileRow {
            admin: true,
            ..file("pacman.conf")
        },
        FileRow {
            admin: true,
            read_only: true,
            ..file("os-release")
        },
        file("fish"),
    ];

    let listing = file_listing(&rows.iter().collect::<Vec<_>>());

    assert_eq!(
        listing.summary.as_deref(),
        Some("3, 1 needs root, 1 read only")
    );
    assert_eq!(listing.head, ["KEY", "PATH", "NOTE"]);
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
    let asked = ConfigEntryLocation::Root(ConfigFilePath::new("/etc/pacman.conf").unwrap());

    let Err(Unread {
        what,
        detail: _,
        exit: _,
    }) = read_for_edit(asked, &LeadsTo("/etc/sudoers"))
    else {
        panic!("the edit started");
    };

    assert!(what.contains("never written"), "{what}");
}

#[test]
fn a_link_to_a_writable_file_is_edited_there() {
    let asked = ConfigEntryLocation::Root(ConfigFilePath::new("/etc/pacman.conf").unwrap());

    let (file, _) = read_for_edit(asked, &LeadsTo("/etc/hosts")).unwrap();

    assert_eq!(file.to_string(), "/etc/hosts");
}

/// `configs edit <key>` without a terminal, of a catalog with the file
/// `hosts`.
fn edit_without_terminal(catalog: &str, key: &str) -> (Exit, Vec<u8>) {
    let catalog = ConfigFileCatalog::parse(catalog, "test.toml").unwrap();
    let mut listing = Listing::default();
    listing.insert(EntryId::new("hosts").unwrap(), Found::File { link: None });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let args = ConfigEdit {
        key: key.to_owned(),
        confirm: Confirm::default(),
    };

    let mut out = Vec::new();
    let exit = edit(
        &args,
        &catalog,
        &listing,
        &LeadsTo("/etc/hosts"),
        &NoTerminal,
        &runtime,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    (exit, out)
}

/// An editor without a terminal fails or waits for keys nobody types.
#[test]
fn without_a_terminal_no_editor_starts() {
    assert_eq!(
        edit_without_terminal(HOSTS, "hosts"),
        (Exit::NeedsYes, Vec::new())
    );
}

/// A wrong name or a file the page never edits is said before the
/// terminal is asked for, as a terminal would not change the answer.
#[test]
fn the_name_and_the_read_only_rule_come_before_the_terminal() {
    let read_only = format!(
        "{}read_only = true\n",
        HOSTS.replace("/etc/hosts", "/etc/sudoers")
    );

    assert_eq!(edit_without_terminal(HOSTS, "nope").0, Exit::Unavailable);
    assert_eq!(edit_without_terminal(&read_only, "hosts").0, Exit::PageRule);
}

/// The exit codes of `configs show hosts` and `configs edit hosts`.
fn show_and_edit(source: &Refusing) -> (Exit, Exit) {
    let catalog = ConfigFileCatalog::parse(HOSTS, "test.toml").unwrap();
    let mut listing = Listing::default();
    listing.insert(EntryId::new("hosts").unwrap(), Found::File { link: None });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut out = Vec::new();
    let mut out = Out::new(&mut out, OutputSettings::default());

    let shown = show("hosts", &catalog, &listing, source, &mut out);
    let args = ConfigEdit {
        key: "hosts".to_owned(),
        confirm: Confirm::default(),
    };

    let edited = edit(
        &args, &catalog, &listing, source, &Silent, &runtime, &mut out,
    );

    (shown, edited)
}

#[test]
fn show_and_edit_end_alike_for_each_refusal() {
    let denied = Refusing(|| ConfigReadError::NotRun(Refusal::Denied));
    let too_large = Refusing(|| ConfigReadError::Refused(FetchRefusal::TooLarge));
    let missing = Refusing(|| ConfigReadError::Refused(FetchRefusal::Missing));

    assert_eq!(show_and_edit(&denied), (Exit::Refused, Exit::Refused));
    assert_eq!(show_and_edit(&too_large), (Exit::PageRule, Exit::PageRule));
    assert_eq!(
        show_and_edit(&missing),
        (Exit::Unavailable, Exit::Unavailable)
    );
}

#[test]
fn a_too_large_file_names_its_size_the_limit_and_a_pager() {
    let path = Path::new("/etc/hosts");

    assert_eq!(
        too_large(path, Some(14_000_000)),
        Unread::new(
            "the file was not read: it is 13.4 MiB, larger than the limit of 1.0 MiB\n\
             view it with a pager, such as `less /etc/hosts`",
            None
        )
        .exit(Exit::PageRule)
    );
    assert_eq!(
        too_large(path, None).what,
        "the file was not read: it is larger than the limit of 1.0 MiB\n\
         view it with a pager, such as `less /etc/hosts`"
    );
}

#[test]
fn a_passed_over_editor_is_named_with_the_one_used_instead() {
    let kate = PassedOver {
        variable: "EDITOR",
        value: "kate",
        listed: false,
    };

    let vi = PassedOver {
        variable: "VISUAL",
        value: "vi",
        listed: true,
    };

    assert_eq!(
        note(&kate, Editor::Micro),
        "$EDITOR is `kate`, which configs edit does not start, using micro instead"
    );
    assert_eq!(
        note(&vi, Editor::Nano),
        "$VISUAL is `vi`, which is not installed, using nano instead"
    );
}

#[test]
fn a_home_file_over_the_limit_is_refused_with_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("big.conf");
    std::fs::write(&file, "a".repeat(3 << 20)).unwrap();

    let refused = read_home(&file).unwrap_err();

    assert_eq!(refused.exit, Exit::PageRule);
    assert!(refused.what.contains("it is 3.0 MiB"), "{}", refused.what);
}
