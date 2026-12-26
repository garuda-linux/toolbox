//! The app learns from it before anything runs whether standard output is
//! JSON Lines only.

use clap::Args;

use crate::confirm::Asking;

#[derive(Clone, Copy, Debug, Default, Args)]
pub struct Read {
    /// Print JSON instead of text, for scripts.
    #[arg(long)]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, Default, Args)]
pub struct Confirm {
    /// Do not ask, carry the change out. Needed without a terminal.
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Print the plan and stop, without asking and without changing
    /// anything.
    #[arg(long, conflicts_with = "yes")]
    pub dry_run: bool,

    /// Print JSON Lines instead of text, for scripts. Needs `--yes` or
    /// `--dry-run`.
    #[arg(long)]
    pub json: bool,
}

impl Confirm {
    /// `--json` without `--yes` or `--dry-run`: the question cannot be
    /// asked, as its answer would land among the JSON lines.
    pub const fn cannot_ask(self) -> bool {
        self.json && !self.yes && !self.dry_run
    }

    pub const fn asking(self) -> Asking {
        Asking::of_yes(self.yes)
    }
}
