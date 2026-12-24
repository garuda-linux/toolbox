//! The shell a completion request names.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::Path;

use clap::error::ErrorKind;
use clap_complete::env::Shells;

/// Read from the request before clap runs, as clap removes the variable
/// before it calls any completer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quoting {
    Bash,
    AsIs,
}

impl Quoting {
    pub(super) fn of(shell: &OsStr) -> Self {
        if stem(shell) == "bash" {
            Self::Bash
        } else {
            Self::AsIs
        }
    }
}

/// clap names an unknown shell as an I/O error, which reads as a failed
/// write. Only the file name counts, as `$SHELL` may be given.
///
/// # Errors
///
/// A usage error with clap's words.
pub(super) fn requested_shell(name: &OsStr) -> clap::error::Result<()> {
    let stem = stem(name);

    let shells = Shells::builtins();
    let known: Vec<_> = shells.names().map(|shell| format!("`{shell}`")).collect();
    let text = format!(
        "unknown shell `{stem}`, expected one of {}",
        known.join(", ")
    );

    shells
        .completer(&stem)
        .map(|_| ())
        .ok_or_else(|| clap::Error::raw(ErrorKind::InvalidValue, text))
}

fn stem(name: &OsStr) -> Cow<'_, str> {
    Path::new(name)
        .file_stem()
        .unwrap_or(name)
        .to_string_lossy()
}

/// Bash inserts a candidate as it is, so a space, `>` or a parenthesis in
/// it would split the word or redirect the line. Fish and zsh quote a
/// candidate themselves.
pub(super) fn quoted(name: &str) -> String {
    let mut quoted = String::with_capacity(name.len());
    for char in name.chars() {
        if !(char.is_alphanumeric() || "-_./:=@%+,^".contains(char)) {
            quoted.push('\\');
        }

        quoted.push(char);
    }

    quoted
}

/// The word bash hands over as typed, without the quotes and backslashes
/// that only make it one word.
pub(super) fn unquoted(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    let mut chars = word.chars();
    while let Some(char) = chars.next() {
        match char {
            '\\' => plain.extend(chars.next()),
            '"' | '\'' => {}
            other => plain.push(other),
        }
    }

    plain
}
