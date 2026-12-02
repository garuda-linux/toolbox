use strum::IntoEnumIterator as _;

use super::{Guard, GuardHold, ReadPart, ReadState};

const READS: [ReadState; 2] = [ReadState::Failed, ReadState::Waiting];

#[test]
fn a_failed_locks_read_says_unread_and_a_due_one_says_waiting() {
    let failed = Guard::UserLocks.hold(ReadState::Failed, ReadState::Waiting);
    let due = Guard::UserLocks.hold(ReadState::Waiting, ReadState::Waiting);

    assert_eq!(failed, GuardHold::Part(ReadPart::Locks, ReadState::Failed));
    assert_eq!(failed.text_id(), "changes-unread-locks");
    assert_eq!(due, GuardHold::Part(ReadPart::Locks, ReadState::Waiting));
    assert_eq!(due.text_id(), "changes-wait-locks");
}

#[test]
fn the_aur_read_decides_the_aur_guard_alone() {
    let failed = Guard::AurPackages.hold(ReadState::Waiting, ReadState::Failed);
    let due = Guard::AurPackages.hold(ReadState::Failed, ReadState::Waiting);

    assert_eq!(failed, GuardHold::Part(ReadPart::Aur, ReadState::Failed));
    assert_eq!(failed.text_id(), "changes-unread-aur");
    assert_eq!(due, GuardHold::Part(ReadPart::Aur, ReadState::Waiting));
    assert_eq!(due.text_id(), "changes-wait-aur");
}

#[test]
fn a_guard_without_a_read_of_its_own_waits_for_the_system() {
    let others =
        Guard::iter().filter(|guard| !matches!(guard, Guard::UserLocks | Guard::AurPackages));

    for guard in others {
        for locks in READS {
            for aur in READS {
                let hold = guard.hold(locks, aur);
                assert_eq!(hold, GuardHold::System, "{guard:?}");
                assert_eq!(hold.text_id(), "changes-wait-read", "{guard:?}");
            }
        }
    }
}
