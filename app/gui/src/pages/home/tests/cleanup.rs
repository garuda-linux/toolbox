//! What the clean-up row queues and takes back.

use std::sync::Arc;

use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::features::maintenance::{Operation, Task, queue};
use toolbox_gui_kit::Loadable;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_system::Facts;

use super::{GB, facts, page, status};
use crate::command::{Command, MaintenanceCommand};
use crate::testing::PageFixture;

/// What a click on `label` sends with `orphans` installed and six
/// gigabytes in the package cache.
fn sent(orphans: &[&str], changes: ChangeSet, label: &str) -> Vec<Command> {
    let names = orphans.iter().map(|name| PackageName::new(*name).unwrap());
    let mut harness = page(PageFixture {
        status: Some(Loadable::Loaded(Arc::new(status()))),
        facts: Some(Loadable::Loaded(Arc::new(Facts {
            orphans: Ok(names.collect()),
            package_cache: Ok(6 * GB),
            ..facts()
        }))),
        changes,
        ..PageFixture::default()
    });

    harness.get_by_label(label).click();
    harness.run();
    harness.state().fixture.sent()
}

fn wishes(operations: &[Operation], on: Toggle) -> Vec<Command> {
    operations
        .iter()
        .map(|&operation| Command::from(MaintenanceCommand::Queue { operation, on }))
        .collect()
}

#[test]
fn without_an_orphan_only_the_cache_is_queued() {
    assert_eq!(
        sent(&[], ChangeSet::default(), "Queue Clean-up"),
        wishes(&[Operation::CleanPackageCache], Toggle::On)
    );
}

#[test]
fn an_orphan_is_queued_with_the_cache() {
    assert_eq!(
        sent(&["old-lib"], ChangeSet::default(), "Queue Clean-up"),
        wishes(
            &[Operation::RemoveOrphans, Operation::CleanPackageCache],
            Toggle::On
        )
    );
}

/// The orphans may be gone since they were queued.
#[test]
fn taking_it_back_takes_both() {
    let mut changes = ChangeSet::default();
    let snapshot = Snapshot::default();
    queue(Task::RemoveOrphans, Toggle::On, &mut changes, &snapshot);

    assert_eq!(
        sent(&[], changes, "Don't Clean Up"),
        wishes(
            &[Operation::RemoveOrphans, Operation::CleanPackageCache],
            Toggle::Off
        )
    );
}
