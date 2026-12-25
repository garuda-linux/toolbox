use toolbox_cli::args::{Confirm, UserArgs};
use toolbox_core::ChangeSet;
use toolbox_plan::{Toggle, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{AccountLockFlags, Accounts};
use toolbox_state::probes::FailedProbes;

use super::super::locks::{lock, lock_onto, with_lock_flags};
use super::{group_of, snapshot, user};
use crate::change::Refused;

fn user_args(name: &str) -> UserArgs {
    UserArgs {
        user: name.parse().unwrap(),
        confirm: Confirm::default(),
    }
}

#[test]
fn a_second_admin_is_locked_once_the_helper_named_the_lock_flags() {
    let mut system = snapshot();
    let mut accounts = system.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("grace", 1002));
    accounts.groups[3] = group_of("wheel", 998, &["ada", "grace"]);
    system.insert(accounts);
    let grace = user_args("grace");

    lock(&grace, Toggle::On, &system).unwrap_err();

    let flags = || {
        let unlocked = ["ada", "grace"].map(|name| (UserName::new(name).unwrap(), Toggle::Off));
        Some(AccountLockFlags(unlocked.into()))
    };

    let system =
        with_lock_flags(&grace, Toggle::On, &system, &ChangeSet::default(), flags).unwrap();

    lock(&grace, Toggle::On, &system).unwrap();
}

/// ada runs the command. Reading the flags may ask for a password.
#[test]
fn a_lock_of_the_own_account_is_refused_before_the_flags_are_read() {
    let ada = user_args("ada");

    let system = snapshot();
    let changes = ChangeSet::default();
    let refused = with_lock_flags(&ada, Toggle::On, &system, &changes, || {
        panic!("the flags were read")
    })
    .unwrap_err();

    assert_eq!(refused.exit(), toolbox_cli::Exit::PageRule);
}

#[test]
fn a_lock_with_the_own_account_unknown_is_refused_before_the_flags_are_read() {
    let mut system = Snapshot::default();
    system.insert(snapshot().part::<Accounts>().unwrap().clone());
    system.insert(FailedProbes::default());

    let changes = ChangeSet::default();
    let refused = with_lock_flags(&user_args("ada"), Toggle::On, &system, &changes, || {
        panic!("the flags were read")
    })
    .unwrap_err();

    assert_eq!(refused.exit(), toolbox_cli::Exit::PageRule);
    assert!(
        refused
            .message()
            .contains("which account you are logged in with")
    );
}

#[test]
fn a_lock_that_is_queued_already_reads_no_flags() {
    let hopper = user_args("hopper");

    let system = snapshot();
    let mut changes = ChangeSet::default();
    lock_onto(&hopper, Toggle::On, &system, &mut changes).unwrap();

    with_lock_flags(&hopper, Toggle::On, &system, &changes, || {
        panic!("the flags were read")
    })
    .unwrap();
}

/// hopper, not an admin, with the lock flag `hopper_locked`.
fn hopper_flags(hopper_locked: Toggle) -> Snapshot {
    let flags = [("ada", Toggle::Off), ("hopper", hopper_locked)]
        .map(|(name, locked)| (UserName::new(name).unwrap(), locked));

    let mut system = snapshot();
    system.insert(AccountLockFlags(flags.into()));
    system
}

#[test]
fn a_lock_as_it_is_already_is_nothing_to_do_now_or_in_the_queue() {
    let hopper = user_args("hopper");

    for (wish, line) in [
        (Toggle::On, "Nothing to do: hopper is locked already."),
        (Toggle::Off, "Nothing to do: hopper is not locked."),
    ] {
        let system = hopper_flags(wish);
        let now = lock(&hopper, wish, &system).unwrap_err();
        let queued = lock_onto(&hopper, wish, &system, &mut ChangeSet::default()).unwrap_err();

        for refused in [now, queued] {
            assert!(matches!(refused, Refused::NothingToDo(_)), "{refused:?}");
            assert_eq!(refused.message(), line);
        }
    }
}

#[test]
fn a_lock_as_it_is_takes_a_queued_change_back() {
    let hopper = user_args("hopper");
    let unlocked = hopper_flags(Toggle::Off);
    let mut changes = ChangeSet::default();

    lock_onto(&hopper, Toggle::Off, &unlocked, &mut changes).unwrap_err();
    lock_onto(&hopper, Toggle::On, &unlocked, &mut changes).unwrap();
    lock_onto(&hopper, Toggle::Off, &unlocked, &mut changes).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn a_system_account_is_not_unlocked() {
    let mut system = snapshot();
    let mut accounts = system.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("http", 33));
    system.insert(accounts);
    let http = user_args("http");

    let refused = lock(&http, Toggle::Off, &system).unwrap_err();

    assert_eq!(refused.exit(), toolbox_cli::Exit::PageRule);
}
