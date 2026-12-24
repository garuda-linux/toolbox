use zbus::{Message, ObjectPath};

use super::super::{MANAGER_INTERFACE, MANAGER_PATH};
use super::{RELISTING, tells_an_unlisted_unit};

/// The signal `member` of the manager, with the arguments its interface
/// declares.
fn signal<B>(member: &str, body: &B) -> Message
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    Message::signal(MANAGER_PATH, MANAGER_INTERFACE, member)
        .build(body)
        .unwrap()
}

#[test]
fn a_scope_or_a_mount_that_comes_and_goes_lists_nothing() {
    let path = ObjectPath::try_from("/org/freedesktop/systemd1/unit/x").unwrap();
    for (unit, unlisted) in [
        ("session-4.scope", true),
        ("run-user-1000.mount", true),
        ("sshd.service", false),
        ("cups.socket", false),
    ] {
        for member in ["UnitNew", "UnitRemoved"] {
            let signal = signal(member, &(unit, &path));
            assert_eq!(tells_an_unlisted_unit(&signal), unlisted, "{member} {unit}");
        }

        let ended = signal("JobRemoved", &(7_u32, &path, unit, "done"));
        assert_eq!(tells_an_unlisted_unit(&ended), unlisted, "{unit}");
    }

    assert!(!tells_an_unlisted_unit(&signal("UnitFilesChanged", &())));
    assert!(!tells_an_unlisted_unit(&signal("Reloading", &true)));
}

/// A burst of property changes from every running timer must not list
/// again, and a job's start comes with its end.
#[test]
fn only_changes_of_the_units_and_their_files_list_again() {
    for quiet in ["PropertiesChanged", "JobNew", "StartupFinished"] {
        assert!(!RELISTING.contains(&quiet), "{quiet}");
    }

    assert!(RELISTING.contains(&"JobRemoved"));
    assert!(RELISTING.contains(&"UnitFilesChanged"));
}
