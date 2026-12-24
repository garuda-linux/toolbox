//! The commands that print text of their own, which `--json` cannot hold.

#[cfg(test)]
mod tests;

use toolbox_cli::Exit;
use toolbox_cli::args::{Command, ConfigsCommand, Group, MergesCommand, NetworkCommand};

use crate::out::{Said, error_object};

/// The error object of `--json` on such a command, a wrong argument as for
/// `diagnostics`.
pub fn json_refused(command: &Command) -> Option<String> {
    let (name, json) = text_only(command)?;

    json.then(|| {
        let message = format!("{name} prints its output as text, leave out --json");
        error_object(&Said::new(&message, None), Exit::Usage)
    })
}

/// The command's name and whether `--json` was given.
const fn text_only(command: &Command) -> Option<(&'static str, bool)> {
    if let Command::Network(Group(network)) = command {
        return match network {
            NetworkCommand::Ping(args) => Some(("ping", args.json)),
            NetworkCommand::Traceroute(args) => Some(("traceroute", args.json)),
            NetworkCommand::Show(_)
            | NetworkCommand::Radio(_)
            | NetworkCommand::Drivers(_)
            | NetworkCommand::PublicAddress(_) => None,
        };
    }

    if let Command::Configs(ConfigsCommand::Show(args)) = command {
        return Some(("configs show", args.json));
    }

    let Command::Merges(MergesCommand::Show(args)) = command else {
        return None;
    };

    Some(("merges show", args.json))
}
