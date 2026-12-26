use clap::Parser as _;
use strum::VariantArray as _;
use toolbox_cli::args::Cli;
use toolbox_core::features::maintenance::page::Repair;
use toolbox_services::page::PageId;

use super::{AtOnce, COMMANDS, at_once, every_at_once};

/// Every domain has a command or a reason why not, and no line names a
/// domain that is gone.
#[test]
fn every_kind_of_queued_change_has_a_command() {
    let mut listed: Vec<&str> = COMMANDS.iter().map(|(id, _command)| *id).collect();

    listed.sort_unstable();

    assert_eq!(
        listed,
        toolbox_core::domains::all().ids(),
        "each domain needs its line in `COMMANDS`"
    );
}

#[test]
fn every_listed_command_is_one_the_binary_takes() {
    let queued = COMMANDS.iter().map(|(_id, command)| *command);

    for command in queued.chain(every_at_once()) {
        let argv = core::iter::once("garuda-toolbox").chain(command.iter().copied());
        let parsed = Cli::try_parse_from(argv);

        assert!(
            parsed.as_ref().is_ok_and(|cli| cli.command.is_some()),
            "`{}` is no command: {:?}",
            command.join(" "),
            parsed.err()
        );
    }
}

#[test]
fn a_page_names_its_commands_or_why_it_needs_none() {
    for page in PageId::VARIANTS {
        let named = match at_once(*page) {
            AtOnce::Commands(commands) => !commands.is_empty(),
            AtOnce::Nothing { why } => !why.is_empty(),
        };

        assert!(named, "{page:?}");
    }
}

#[test]
fn every_repair_of_maintenance_is_listed() {
    let AtOnce::Commands(listed) = at_once(PageId::Maintenance) else {
        panic!("Maintenance runs repairs at once");
    };

    for repair in Repair::all() {
        let command = ["maintenance", "run", repair.key()];

        assert!(listed.contains(&command.as_slice()), "{command:?}");
    }
}
