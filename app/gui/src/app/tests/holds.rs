//! Why Apply waits is built once per change of what it is made of.

use egui_kittest::Harness;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;

use crate::app::{App, Setup};

#[test]
fn a_frame_with_nothing_new_builds_no_hold_and_a_queue_edit_does() {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();
    let built = harness.state().holds.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().holds.builds(), built);

    harness
        .state_mut()
        .queue
        .edit(&Snapshot::default(), |changes, snapshot| {
            changes.want::<Packages>(PackageName::new("vlc").unwrap(), Toggle::On, snapshot);
        });
    harness.step();

    assert_eq!(harness.state().holds.builds(), built + 1);
}
