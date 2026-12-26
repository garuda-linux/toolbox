//! Home on the real system: the greeting with its stat tiles, the status once
//! checked, the dry run's sample news, the merge dialog with the self-test's
//! own copies, then a fresh check through the heading's button. A page
//! opened before comes back as a recent chip. The held suite opens the
//! window while the queue is held, as `queue apply` in a terminal holds it.

use egui::Key;
use toolbox_core::features::maintenance::{Task, queue};
use toolbox_core::{ChangeSet, SavedChanges, planned};
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::step::Step;

/// Home's banner while `queue apply` in a terminal holds the queue.
const HELD: &str = "garuda-toolbox queue apply runs in a terminal, so the queued changes are not shown yet. They come back here once it is done, together with the changes queued meanwhile.";

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    vec![
        Step::WaitGone("Reading the system…"),
        Step::tab("About"),
        Step::wait("Copy System Details"),
        Step::shortcut(Key::Num1),
        Step::WaitGone("Checking the system…"),
        Step::WaitContaining("Disk: "),
        Step::WaitContaining("Updates: "),
        Step::wait("News"),
        Step::wait("Open Toolbox sample: a new kernel series"),
        Step::wait("Manual step"),
        Step::Shot("home"),
        Step::button("Review…"),
        Step::wait("/etc/locale.gen.pacsave beside /etc/locale.gen"),
        Step::wait("The file in use is gone. The copy can take its place."),
        Step::button("Restore Saved File"),
        Step::wait("Queued: merge"),
        Step::Shot("home-merges-gone"),
        Step::button("Unqueue"),
        Step::tab("/etc/pacman.conf"),
        Step::wait("/etc/pacman.conf.pacnew beside /etc/pacman.conf"),
        Step::WaitContaining("0 of "),
        Step::radio("Take New"),
        Step::WaitContaining("1 of "),
        Step::button("Queue the Merge"),
        Step::wait("Queued: merge"),
        Step::Shot("home-merges"),
        Step::button("Unqueue"),
        Step::press(Key::Escape),
        Step::WaitGone("Files"),
        Step::click("Read Again"),
        Step::WaitGone("Checking the system…"),
        Step::wait("Next Steps"),
        Step::wait("Recently Used"),
        Step::Shot("home-checked"),
        Step::button("About"),
        Step::wait("Copy System Details"),
    ]
}

/// The window opens while the suite holds the queue. Apply waits and says
/// why, and the banner goes once the suite lets go of the queue. The change of
/// [`cut_run`] comes back marked.
#[must_use = "the steps do nothing until a suite runs them"]
pub fn held_steps() -> Vec<Step> {
    vec![
        Step::wait(HELD),
        Step::WaitGone("Reading the system…"),
        Step::Shot("home-queue-held"),
        Step::shortcut(Key::Enter),
        Step::WaitContaining(
            "Apply waits until garuda-toolbox queue apply in the terminal is done.",
        ),
        Step::ReleaseQueue,
        Step::WaitGone(HELD),
        Step::Shot("home-queue-back"),
        Step::WaitContaining("change queued"),
        Step::click("Review"),
        Step::wait("Cut off"),
        Step::Shot("home-cut-off"),
    ]
}

/// The queue a `queue apply` leaves that was killed in its first step.
pub fn cut_run() -> SavedChanges {
    let mut changes = ChangeSet::default();
    queue(
        Task::CleanPackageCache,
        Toggle::On,
        &mut changes,
        &Snapshot::default(),
    );

    let (_, owners) = planned(&changes);
    changes.started(&owners);
    changes.to_saved()
}
