//! Which commands read under `--json`. Their errors become objects on
//! standard error once the exit code is known, a change has its JSON Lines.

#[cfg(test)]
mod tests;

use toolbox_cli::args::{Command, Flags};

/// How a command that only reads prints its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    Json,
    Text,
}

pub const fn json_read(command: &Command) -> bool {
    matches!(reads(command), Some(Reads::Json))
}

/// `None` for a command that changes something or has no JSON form.
pub const fn reads(command: &Command) -> Option<Reads> {
    match command.flags() {
        Flags::Read(read) if read.json => Some(Reads::Json),
        Flags::Read(_) => Some(Reads::Text),
        Flags::Change(_) | Flags::Neither => None,
    }
}
