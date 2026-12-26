//! One part of a step's procedure, as the helper runs it.

use std::fmt;

use super::{Builtin, Command, RootBuiltin, Shown};
use crate::SecretInput;
use crate::protocol::Leftover;

/// `B` are the builtins of the side it runs on, the helper's unless named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation<B = RootBuiltin> {
    Run(Command),
    /// [`Invocation::Run`] that also runs after an earlier one failed, and
    /// not after a cancel. For work on several things that have nothing to
    /// do with each other. The step still reports the first failure.
    RunRegardless(Command),
    /// [`Invocation::Run`] for a program that also answers with an exit
    /// code that is no failure. That code ends the part well and the step
    /// says what it means.
    RunAccepting {
        command: Command,
        accepted: Accepted,
    },
    /// [`Invocation::Run`] for a program that ends with 0 even when it did
    /// not do its work. Its own words in the output fail the part.
    RunUnlessPrinted {
        command: Command,
        failure: PrintedFailure,
    },
    /// Runs `query`, then `run` with every line of the query's output as an
    /// extra argument, and again while the query names new targets.
    /// Skipped when the query prints nothing.
    RunWithTargetsFrom {
        query: Command,
        run: Command,
    },
    /// Runs `run` with each line `test` prints as an argument. Skipped when
    /// `test` prints nothing.
    RunWithUnmetFrom {
        test: Command,
        run: Command,
    },
    /// Runs `query` with the names of the packages, then `run` with each
    /// name it printed as an argument. Skipped when it prints nothing. The
    /// executor refuses a protected name and any name that was not asked.
    RunWithOrphansFrom {
        query: Command,
        run: Command,
    },
    /// Runs `preview`, whose lines name every package `run` removes, and
    /// fails the step without running `run` when one is protected.
    RunUnlessItRemovesProtected {
        preview: Command,
        run: Command,
    },
    /// Runs `preview`, whose lines name every package a later step removes,
    /// then `run` against a view of pacman's database without them. Fails
    /// the step without running `run` when one is protected.
    DownloadBeforeRemoval {
        preview: Command,
        run: Command,
    },
    Builtin(B),
    /// Runs the `systemctl show` again and again, for about a second at
    /// most, and fails when a unit it names failed. systemd starts most
    /// services without waiting for what they do next, so `systemctl start`
    /// ends with 0 for one that ends with an error at once.
    WatchStart(Command),
    /// Runs even when an earlier invocation of the same step failed or was
    /// cancelled, and cannot be cancelled itself. For work that must undo a
    /// temporary state, such as starting a service the step stopped. The
    /// step still reports the earlier failure.
    Always(Command),
    /// [`Invocation::Always`] that undoes what a repair set up. It runs
    /// only when the invocation at `undoes` in the same procedure
    /// succeeded, so nothing that was never set up is undone. When it
    /// fails, the step's outcome names the `leftover`.
    Cleanup {
        command: Command,
        leftover: Leftover,
        undoes: usize,
    },
    /// Runs `command` without a terminal and writes `input` to its
    /// standard input: how a secret reaches a program. `None` while the
    /// secret has not arrived, which fails the step.
    Feed {
        command: Command,
        input: Option<SecretInput>,
    },
}

/// An exit code other than 0 that ends a part well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub code: i32,
    /// Shown after `#` by `queue show` and said in the step's output
    /// when the program ended with `code`.
    pub means: &'static str,
    /// Text whose appearance in the output turns `code` back into a
    /// failure: the program crashed with the code it also answers with.
    pub unless_printed: Option<&'static str>,
}

/// How a program that ends with 0 says it did not do its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintedFailure {
    /// Text whose appearance in the output fails the part.
    pub marker: &'static str,
    /// Shown after `#` by `queue show` and said in the step's output
    /// when the marker came.
    pub means: &'static str,
}

impl<B: Builtin> fmt::Display for Invocation<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_command(f, Shown::WithNotes)?;
        self.why().map_or(Ok(()), |why| write!(f, "  # {why}"))
    }
}

impl<B: Builtin> Invocation<B> {
    /// The part's command as the Console shows it, without its note.
    pub fn command(&self) -> String {
        fmt::from_fn(|out| self.write_command(out, Shown::Commands)).to_string()
    }

    /// Why the part runs, after `#` in the output of `queue show`.
    pub fn why(&self) -> Option<&'static str> {
        match self {
            Self::RunWithTargetsFrom { query: _, run: _ } => Some("again until it prints nothing"),
            Self::RunWithUnmetFrom { test: _, run: _ } => Some(
                "only the packages pacman -T names as missing, so an installed one keeps its install reason",
            ),
            Self::RunWithOrphansFrom { query: _, run: _ } => Some(
                "only the names pacman -Qdtq lists, installed as dependencies and required by nothing, never with -s",
            ),
            Self::DownloadBeforeRemoval { preview: _, run: _ } => {
                Some("before anything is removed, with the dependencies the removal takes along")
            }
            Self::Always(_) => Some("always, even after a failure"),
            Self::Cleanup {
                command: _,
                leftover: _,
                undoes: _,
            } => Some("once it was set up, even after a failure"),
            Self::Feed {
                command: _,
                input: _,
            } => Some("the secret arrives on its standard input"),
            Self::RunAccepting {
                command: _,
                accepted,
            } => Some(accepted.means),
            Self::RunUnlessPrinted {
                command: _,
                failure,
            } => Some(failure.means),
            Self::WatchStart(_) => {
                Some("again for up to a second, fails when a service failed right after its start")
            }
            Self::Builtin(builtin) => builtin.why(),
            Self::Run(_)
            | Self::RunRegardless(_)
            | Self::RunUnlessItRemovesProtected { preview: _, run: _ } => None,
        }
    }

    fn write_command(&self, out: &mut fmt::Formatter<'_>, shown: Shown) -> fmt::Result {
        match self {
            // The preview changes nothing, so the command shown is what runs.
            Self::Run(command)
            | Self::RunRegardless(command)
            | Self::RunAccepting {
                command,
                accepted: _,
            }
            | Self::RunUnlessPrinted {
                command,
                failure: _,
            }
            | Self::RunUnlessItRemovesProtected {
                preview: _,
                run: command,
            }
            | Self::DownloadBeforeRemoval {
                preview: _,
                run: command,
            }
            | Self::Always(command)
            | Self::WatchStart(command)
            | Self::Cleanup {
                command,
                leftover: _,
                undoes: _,
            }
            | Self::Feed { command, input: _ } => fmt::Display::fmt(command, out),
            Self::RunWithTargetsFrom { query: test, run }
            | Self::RunWithUnmetFrom { test, run }
            | Self::RunWithOrphansFrom { query: test, run } => {
                write!(out, "{run} $({test})")
            }
            Self::Builtin(builtin) => builtin.write_command(out, shown),
        }
    }
}
