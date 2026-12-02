use clap::Parser as _;
use toolbox_cli::args::Cli;

use super::{Reads, json_read, reads};

fn command(args: &[&str]) -> toolbox_cli::args::Command {
    Cli::try_parse_from(core::iter::once("garuda-toolbox").chain(args.iter().copied()))
        .unwrap()
        .command
        .unwrap()
}

fn read(args: &[&str]) -> bool {
    json_read(&command(args))
}

#[test]
fn a_read_with_json_is_one() {
    assert!(read(&["status", "--json"]));
    assert!(read(&["services", "list", "--json"]));
    assert!(read(&["settings", "get", "language", "--json"]));
    assert!(read(&["network", "public-address", "--json"]));
}

#[test]
fn text_and_changes_are_not() {
    assert!(!read(&["status"]));
    assert!(!read(&[
        "services",
        "start",
        "sshd.service",
        "--json",
        "--yes"
    ]));
}

#[test]
fn a_read_without_json_reads_as_text_and_a_change_not_at_all() {
    assert_eq!(reads(&command(&["services", "list"])), Some(Reads::Text));
    assert_eq!(reads(&command(&["status", "--json"])), Some(Reads::Json));
    assert_eq!(
        reads(&command(&["services", "start", "sshd.service", "--yes"])),
        None
    );
}
