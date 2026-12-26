//! The question before Apply about services the session needs.

use egui::Key;
use egui_kittest::SnapshotResults;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{Packages, SystemUnitMasks};
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::queued;
use crate::common::launch;

#[test]
fn one_question_lists_every_service_the_session_needs() {
    let mut changes = ChangeSet::default();
    let system = Snapshot::default();
    changes.want::<Packages>("firefox".parse().unwrap(), Toggle::On, &system);
    for unit in ["NetworkManager.service", "sddm.service"] {
        changes.want::<SystemUnitMasks>(unit.parse().unwrap(), Toggle::On, &system);
    }

    let mut results = SnapshotResults::new();
    let mut harness = launch(queued(changes));
    harness.get_by_label("Apply").click();
    harness.run();
    harness.get_by_label("Apply 3 Changes").click();
    harness.run();
    results.add(harness.try_snapshot("changes/asks_first_dark"));

    toolbox_gui::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.run();
    results.add(harness.try_snapshot("changes/asks_first_german"));

    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("3 Änderungen übernehmen").is_some());
}
