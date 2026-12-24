use super::*;

/// The guards that hold the queue back change what Apply says, so a guard
/// that ran moves the revision even when it dropped no change.
#[test]
fn a_snapshot_that_only_runs_guards_moves_the_revision() {
    let mut queue = Queue::restored_in_memory(two_packages());
    let start = queue.revision();

    queue.meet(&package_parts());
    let met = queue.revision();
    queue.meet(&package_parts());

    assert_eq!(keys(&queue), ["firefox", "vlc"]);
    assert_ne!(met, start);
    assert_eq!(queue.revision(), met);
}
