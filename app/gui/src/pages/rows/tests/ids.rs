//! A banner that comes or goes leaves the control below it its focus.

use egui::Ui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::pages::rows::first_read_failed_banner;
use crate::pages::{PageContext, PageView, plan_running};
use crate::snapshot::SnapshotRead;
use crate::testing::{PageFixture, PageState};

/// The banners pages share above a button of its own automatic id.
struct Shared;

impl PageView for Shared {
    fn header(&mut self, _ui: &mut Ui, _context: &PageContext<'_>) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        plan_running(ui, context);
        first_read_failed_banner(ui, context);
        _ = ui.button("Below");
    }
}

fn assert_keeps_the_focus(change: impl Fn(&mut PageFixture), banner: &str) {
    let mut harness: Harness<'_, PageState<Shared>> = PageFixture::default().harness(Shared);
    harness.run();
    harness.get_by_label("Below").focus();
    harness.run();

    change(&mut harness.state_mut().fixture);
    harness.run();

    assert!(harness.query_by_label(banner).is_some(), "no {banner}");
    assert!(harness.get_by_label("Below").is_focused(), "{banner} came");
}

#[test]
fn the_start_of_a_run_keeps_the_focus() {
    assert_keeps_the_focus(
        |fixture| fixture.busy = true,
        "Changes are being applied. You can go on once they are done.",
    );
}

#[test]
fn a_failed_first_read_keeps_the_focus() {
    assert_keeps_the_focus(
        |fixture| fixture.snapshot_read = SnapshotRead::FirstFailed,
        "The system could not be read",
    );
}
