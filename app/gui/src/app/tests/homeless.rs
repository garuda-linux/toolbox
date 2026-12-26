//! Without a home the queue has no file, and one dialog says so.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::app::{App, Setup, StartState};

const NAMES_HOME: &str = "HOME";

fn app(homeless: bool) -> Harness<'static, App> {
    let mut harness = Harness::builder().build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                start: StartState {
                    homeless,
                    ..StartState::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    harness
}

#[test]
fn a_queue_without_a_file_is_told_once() {
    let mut harness = app(true);
    assert_eq!(harness.query_all_by_label_contains(NAMES_HOME).count(), 1);

    harness.get_by_label("Close").click();
    harness.run();

    assert!(harness.query_by_label_contains(NAMES_HOME).is_none());
}

#[test]
fn a_queue_with_a_file_opens_no_dialog() {
    let harness = app(false);

    assert!(harness.query_by_label_contains(NAMES_HOME).is_none());
}
