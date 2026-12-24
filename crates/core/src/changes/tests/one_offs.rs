//! `drop_done_one_offs` plans each one-off change alone and drops it when
//! all those actions succeeded in the batch. That holds only while the
//! planner keeps a one-off change's actions as they are inside a batch,
//! never merged with another change's.

use toolbox_plan::{DkmsBuild, DkmsModuleName, DkmsVersion, KernelRelease, Toggle};

use crate::domain::{Domain as _, Queued};
use crate::domains::{AccountLocks, DkmsBuilds, Packages};
use crate::features::maintenance::{Operation, Operations, Task};
use crate::test_support::{all_steps_succeeded, package, user_name};
use crate::{ChangeSet, Snapshot};

fn build(module: &str) -> DkmsBuild {
    DkmsBuild {
        module: DkmsModuleName::new(module).unwrap(),
        version: DkmsVersion::new("1.0").unwrap(),
        kernel: KernelRelease::new("6.12.9-1-lts").unwrap(),
    }
}

/// Two changes of every one-off domain in one batch with other work.
fn batch() -> ChangeSet {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<DkmsBuilds>(build("vboxhost"), Queued, &empty);
    changes.want::<DkmsBuilds>(build("acpi_call"), Queued, &empty);
    changes.want::<AccountLocks>(user_name("nina"), Toggle::On, &empty);
    changes.want::<AccountLocks>(user_name("ada"), Toggle::Off, &empty);
    Operations::want(&mut changes, Task::RemoveOrphans, &empty);
    Operations::want(&mut changes, Task::CleanPackageCache, &empty);
    changes.want::<Packages>(package("linux-lts-headers"), Toggle::On, &empty);
    changes
}

#[test]
fn every_one_off_change_leaves_the_queue_once_the_whole_batch_succeeded() {
    let mut changes = batch();

    all_steps_succeeded(&mut changes);

    assert_eq!(changes.queued::<DkmsBuilds>(), []);
    assert_eq!(changes.queued::<AccountLocks>(), []);
    assert!(
        changes
            .wish::<Operations>(&Operation::RemoveOrphans)
            .is_none()
    );
    assert!(
        changes
            .wish::<Operations>(&Operation::CleanPackageCache)
            .is_none()
    );
    assert_eq!(
        changes.queued_iter::<Packages>().count(),
        1,
        "a state change waits for the next probe"
    );
}

/// The domains of [`batch`] are one-offs, which only then leave the queue.
#[test]
fn the_batch_domains_are_one_offs() {
    assert_eq!(
        [
            AccountLocks::ONE_OFF,
            DkmsBuilds::ONE_OFF,
            Operations::ONE_OFF
        ],
        [true; 3]
    );
}
