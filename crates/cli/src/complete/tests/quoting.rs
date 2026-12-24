use std::ffi::{OsStr, OsString};

use clap_complete::engine::complete;

use super::super::shell::{Quoting, quoted, unquoted};
use super::super::{Names, VAR, command};

const MEMTEST: &str = "Memory Tester (memtest86+)";
const SUBMENU: &str = "gnulinux-advanced-1>gnulinux-linux-lts-advanced-1";

#[test]
fn bash_gets_entries_it_can_insert_as_one_word() {
    assert_eq!(quoted(MEMTEST), r"Memory\ Tester\ \(memtest86+\)");
    assert_eq!(
        quoted(SUBMENU),
        r"gnulinux-advanced-1\>gnulinux-linux-lts-advanced-1"
    );
    assert_eq!(quoted("sshd.service"), "sshd.service");
    assert_eq!(quoted("/usr/bin/fish"), "/usr/bin/fish");
}

#[test]
fn a_word_typed_with_quotes_or_backslashes_matches_as_meant() {
    assert_eq!(unquoted(r"Memory\ Te"), "Memory Te");
    assert_eq!(unquoted(r#""Memory Te"#), "Memory Te");
    assert_eq!(unquoted("'Memory Te'"), "Memory Te");
    assert_eq!(unquoted("linux-"), "linux-");
}

fn entries(_: Names) -> Vec<String> {
    vec![MEMTEST.to_owned(), SUBMENU.to_owned()]
}

/// clap removes `COMPLETE` before any completer runs, so the shell must
/// come from the request alone.
fn completed_for(shell: &str, word: &str) -> Vec<String> {
    let mut cmd = command(entries, Quoting::of(OsStr::new(shell)));
    cmd.build();
    let line = ["garuda-toolbox", "maintenance", "run", word].map(OsString::from);

    complete(&mut cmd, line.to_vec(), 3, None)
        .unwrap()
        .iter()
        .map(|candidate| candidate.get_value().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_bash_request_gets_entries_quoted_without_the_variable() {
    assert_eq!(std::env::var_os(VAR), None);

    for bash in ["bash", "/usr/bin/bash"] {
        assert_eq!(
            completed_for(bash, r"Memory\ Te"),
            [r"Memory\ Tester\ \(memtest86+\)"]
        );
        assert_eq!(
            completed_for(bash, "gnu"),
            [r"gnulinux-advanced-1\>gnulinux-linux-lts-advanced-1"]
        );
    }

    assert_eq!(completed_for("zsh", "Memory Te"), [MEMTEST]);
}
