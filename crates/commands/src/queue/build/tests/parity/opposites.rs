//! `queue add` counts what waits: the opposite of a queued change takes
//! it back, and a repeated one changes nothing.

use clap::Parser as _;
use toolbox_cli::args::Cli;
use toolbox_core::ChangeSet;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::parts::{EnabledUnits, MaskedUnits, OwnBlacklist};

use super::super::Copy;
use super::{COMMANDS, catalogs, system, system_for};
use crate::change::Refused;
use crate::queue::add::queueable;
use crate::queue::build::{Sources, build};

const OPPOSITES: &[(&[&str], &[&str])] = &[
    (
        &["services", "enable", "sshd.service"],
        &["services", "disable", "sshd.service"],
    ),
    (
        &["services", "mask", "cups.service"],
        &["services", "unmask", "cups.service"],
    ),
    (&["users", "lock", "guest"], &["users", "unlock", "guest"]),
    (
        &["users", "edit", "hopper", "--add-group", "wheel"],
        &["users", "edit", "hopper", "--remove-group", "wheel"],
    ),
    (&["groups", "remove", "media"], &["groups", "add", "media"]),
    (
        &["network", "drivers", "blacklist", "r8169"],
        &["network", "drivers", "allow", "r8169"],
    ),
    (
        &["boot", "param", "add", "nowatchdog"],
        &["boot", "param", "remove", "nowatchdog"],
    ),
    (
        &["boot", "set", "timeout", "3"],
        &["boot", "set", "timeout", "5"],
    ),
];

fn add(words: &[&str], snapshot: &Snapshot, changes: &mut ChangeSet) -> Result<(), Refused> {
    let catalogs = catalogs();
    let sources = Sources {
        catalogs: &catalogs,
        system: &system::reads(),
        aur: &Copy::default(),
    };

    let argv = core::iter::once("garuda-toolbox").chain(words.iter().copied());
    let command = Cli::try_parse_from(argv).unwrap().command.unwrap();
    build(&queueable(&command).unwrap(), &sources, snapshot, changes)
}

/// The states a wish is compared with, beside those the parity test needs.
fn with_states(mut snapshot: Snapshot) -> Snapshot {
    snapshot.insert(EnabledUnits::default());
    snapshot.insert(MaskedUnits::default());
    snapshot.insert(OwnBlacklist::default());
    snapshot.insert(AccountLockFlags(
        ["ada", "guest"]
            .map(|user| (user.parse().unwrap(), Toggle::Off))
            .into(),
    ));
    snapshot
}

#[test]
fn the_opposite_of_a_queued_change_takes_it_back() {
    let snapshot = with_states(system::grub_install());

    for (first, opposite) in OPPOSITES {
        let mut changes = ChangeSet::default();
        add(first, &snapshot, &mut changes).unwrap();
        assert!(!changes.is_empty(), "{first:?} queued nothing");

        add(opposite, &snapshot, &mut changes).unwrap();
        assert!(
            changes.is_empty(),
            "{opposite:?} left {:?}",
            changes.views()
        );
    }
}

#[test]
fn a_change_that_waits_already_stays_when_it_is_added_again() {
    for (domain, words) in COMMANDS {
        let snapshot = system_for(domain);
        let mut changes = ChangeSet::default();
        add(words, &snapshot, &mut changes).unwrap();
        let once = changes.to_saved().changes;

        // The groups domain refuses a second new group of one name.
        let answer = add(words, &snapshot, &mut changes);
        assert_eq!(changes.to_saved().changes, once, "{domain}: {answer:?}");
    }
}
