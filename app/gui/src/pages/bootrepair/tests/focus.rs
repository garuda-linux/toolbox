//! A note comes and goes without taking the focus of a control below it.

use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::bootrepair::Refusal;
use toolbox_core::features::bootrepair::page::{Offer, Progress};

use super::{live, page, sample, shows};
use crate::bootrepair::BootRepair;
use crate::pages::bootrepair::BootRepairPage;

const BELOW: &str = "Reinstall the Boot Loader…";

fn assert_keeps_the_focus(noted: BootRepair, note: &str) {
    let mut harness = page(live(), BootRepairPage::default());
    harness.get_by_label(BELOW).focus();
    harness.run();

    for (repair, there) in [(noted, true), (live(), false)] {
        harness.state_mut().fixture.services.boot_repair = repair;
        harness.run();

        assert_eq!(shows(&harness, note), there, "{note}");
        assert!(
            harness.get_by_label(BELOW).is_focused(),
            "{note}, shown: {there}"
        );
    }
}

#[test]
fn the_line_of_a_run_keeps_the_focus() {
    let done = BootRepair::showing(Offer::Live, sample(), Progress::Succeeded);

    assert_keeps_the_focus(done, "The repair finished without an error");
}

#[test]
fn a_refusal_keeps_the_focus() {
    let mut refused = live();
    refused.set_refusal(Some(Refusal::InUse));

    assert_keeps_the_focus(refused, "The running system uses this disk");
}

#[test]
fn the_test_mode_keeps_the_focus() {
    let test = BootRepair::showing(Offer::Test, sample(), Progress::None);

    assert_keeps_the_focus(test, "Test mode");
}
