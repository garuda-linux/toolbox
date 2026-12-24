//! Restored memberships and group removals meet the page's guards once
//! the account files are known.

use serde_json::json;

use super::super::{Refusal, recheck_groups};
use super::{queued, snapshot};
use crate::Snapshot;
use crate::features::Why;
use crate::test_support::{count, restore_saved};

#[test]
fn a_restored_membership_the_page_refuses_is_dropped() {
    let mut changes = restore_saved(&[
        (
            "groups",
            json!({ "user": "toor", "group": "wheel" }),
            json!("on"),
        ),
        (
            "groups",
            json!({ "user": "ghost", "group": "wheel" }),
            json!("on"),
        ),
        (
            "groups",
            json!({ "user": "grace", "group": "grace" }),
            json!("off"),
        ),
        (
            "groups",
            json!({ "user": "grace", "group": "wheel" }),
            json!("on"),
        ),
    ]);

    assert_eq!(count(recheck_groups(&mut changes, &snapshot())), Some(3));
    assert_eq!(queued(&changes), ["groups grace wheel"]);
}

/// A catalog toggle may queue a group its package creates.
#[test]
fn a_restored_membership_of_a_group_still_to_come_stays() {
    for (domain, wish) in [("packages", json!("on")), ("new-groups", json!(null))] {
        let mut changes = restore_saved(&[
            (domain, json!("docker"), wish),
            (
                "groups",
                json!({ "user": "ada", "group": "docker" }),
                json!("on"),
            ),
        ]);

        assert_eq!(
            count(recheck_groups(&mut changes, &snapshot())),
            Some(0),
            "{domain}"
        );
        assert_eq!(changes.len(), 2, "{domain}");
    }
}

#[test]
fn a_membership_of_a_group_nothing_queued_creates_is_dropped() {
    let mut changes = restore_saved(&[
        ("packages", json!("docker"), json!("off")),
        (
            "groups",
            json!({ "user": "ada", "group": "docker" }),
            json!("on"),
        ),
    ]);

    let dropped = recheck_groups(&mut changes, &snapshot()).unwrap();

    assert_eq!(
        dropped
            .into_iter()
            .map(|rejected| rejected.why)
            .collect::<Vec<_>>(),
        [Why::of(Refusal::UnknownGroup, "docker")]
    );
    assert_eq!(changes.len(), 1);
}

#[test]
fn a_restored_removal_of_a_system_or_primary_group_is_dropped() {
    let mut changes = restore_saved(&[
        ("removed-groups", json!("http"), json!(null)),
        ("removed-groups", json!("grace"), json!(null)),
        ("removed-groups", json!("makers"), json!(null)),
    ]);

    assert_eq!(count(recheck_groups(&mut changes, &snapshot())), Some(2));
    assert_eq!(queued(&changes), ["removed-groups makers"]);
}

#[test]
fn without_the_account_files_the_restored_groups_wait() {
    let mut changes = restore_saved(&[("removed-groups", json!("http"), json!(null))]);

    assert_eq!(recheck_groups(&mut changes, &Snapshot::default()), None);
    assert_eq!(changes.len(), 1);
}
