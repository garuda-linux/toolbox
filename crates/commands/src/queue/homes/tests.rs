use std::fs;

use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::testing::Queue as _;
use toolbox_plan::HomeFolder;
use toolbox_state::Snapshot;
use toolbox_state::accounts::Accounts;

use super::left;

fn queued(home: HomeFolder) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>("gtu2".parse().unwrap(), home.into(), &Snapshot::default());
    changes
}

#[test]
fn the_home_of_a_user_that_is_gone_already_is_named() {
    let root = tempfile::tempdir().unwrap();
    let mut system = Snapshot::default();
    let delete = queued(HomeFolder::Delete);

    assert!(left(&delete, &system, root.path()).is_empty(), "unread");

    system.insert(Accounts::default());

    let elsewhere = left(&delete, &system, root.path());
    assert_eq!(
        elsewhere,
        [
            "gtu2 was removed already. There is no /home/gtu2 to delete, a home folder elsewhere would still be there"
        ]
    );

    fs::create_dir_all(root.path().join("home/gtu2")).unwrap();

    let stays = left(&delete, &system, root.path());
    assert_eq!(
        stays,
        ["gtu2 was removed already. Its home folder /home/gtu2 is still there and was not deleted"]
    );

    let kept = left(&queued(HomeFolder::Keep), &system, root.path());
    assert_eq!(kept, Vec::<String>::new());
}
