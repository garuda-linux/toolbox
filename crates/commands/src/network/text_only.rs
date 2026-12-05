//! The tools that print their own text, which `--json` cannot hold.

use toolbox_cli::Exit;
use toolbox_cli::args::{Command, Group, NetworkCommand};

use crate::out::{Said, error_object};

/// The error object of `ping --json` and `traceroute --json`, a wrong
/// argument as for `diagnostics`, as both print the program's own text.
pub fn json_refused(command: &Command) -> Option<String> {
    let Command::Network(Group(command)) = command else {
        return None;
    };

    let (tool, json) = match command {
        NetworkCommand::Ping(args) => ("ping", args.json),
        NetworkCommand::Traceroute(args) => ("traceroute", args.json),
        NetworkCommand::Show(_)
        | NetworkCommand::Radio(_)
        | NetworkCommand::Drivers(_)
        | NetworkCommand::PublicAddress(_) => return None,
    };

    json.then(|| {
        let message = format!("{tool} prints its output as text, leave out --json");
        error_object(&Said::new(&message, None), Exit::Usage)
    })
}
