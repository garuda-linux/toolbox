use strum::IntoEnumIterator as _;

use super::{Guard, GuardHold, ReadPart, ReadState, ReadStates};

const DUE: ReadStates = ReadStates {
    accounts: ReadState::Waiting,
    locks: ReadState::Waiting,
    aur: ReadState::Waiting,
    system: ReadState::Waiting,
};

const FAILED: ReadStates = ReadStates {
    accounts: ReadState::Failed,
    locks: ReadState::Failed,
    aur: ReadState::Failed,
    system: ReadState::Failed,
};

#[test]
fn a_failed_locks_read_says_unread_and_a_due_one_says_waiting() {
    let failed = Guard::UserLocks.hold(ReadStates {
        locks: ReadState::Failed,
        ..DUE
    });

    let due = Guard::UserLocks.hold(DUE);

    assert_eq!(failed, GuardHold::Part(ReadPart::Locks, ReadState::Failed));
    assert_eq!(failed.text_id(), "changes-unread-locks");
    assert_eq!(due, GuardHold::Part(ReadPart::Locks, ReadState::Waiting));
    assert_eq!(due.text_id(), "changes-wait-locks");
}

#[test]
fn the_aur_read_decides_the_aur_guard_alone() {
    let failed = Guard::AurPackages.hold(ReadStates {
        aur: ReadState::Failed,
        ..DUE
    });

    let due = Guard::AurPackages.hold(ReadStates {
        aur: ReadState::Waiting,
        ..FAILED
    });

    assert_eq!(failed, GuardHold::Part(ReadPart::Aur, ReadState::Failed));
    assert_eq!(failed.text_id(), "changes-unread-aur");
    assert_eq!(due, GuardHold::Part(ReadPart::Aur, ReadState::Waiting));
    assert_eq!(due.text_id(), "changes-wait-aur");
}

#[test]
fn unread_accounts_are_named_and_due_ones_wait_for_the_system() {
    for guard in [Guard::Users, Guard::Memberships, Guard::NewGroups] {
        let failed = guard.hold(ReadStates {
            accounts: ReadState::Failed,
            ..DUE
        });

        assert_eq!(failed.text_id(), "changes-unread-accounts", "{guard:?}");
        assert_eq!(guard.hold(DUE), GuardHold::System, "{guard:?}");
    }
}

#[test]
fn an_unread_part_of_the_system_is_no_wait_for_the_first_read() {
    for guard in [Guard::SystemMasks, Guard::UserMasks, Guard::Upgrade] {
        assert_eq!(guard.hold(FAILED).text_id(), "changes-unread-system");
        assert_eq!(guard.hold(DUE), GuardHold::System, "{guard:?}");
    }
}

#[test]
fn a_guard_without_a_read_of_its_own_waits_for_the_system() {
    let others = Guard::iter().filter(|guard| {
        !matches!(
            guard,
            Guard::Users
                | Guard::Memberships
                | Guard::NewGroups
                | Guard::UserLocks
                | Guard::AurPackages
                | Guard::SystemMasks
                | Guard::UserMasks
                | Guard::Upgrade
        )
    });

    for guard in others {
        for reads in [DUE, FAILED] {
            let hold = guard.hold(reads);

            assert_eq!(hold, GuardHold::System, "{guard:?}");
            assert_eq!(hold.text_id(), "changes-wait-read", "{guard:?}");
        }
    }
}
