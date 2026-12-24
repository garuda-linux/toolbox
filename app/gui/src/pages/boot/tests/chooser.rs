//! Choose on a desktop whose file dialog cannot open.

use egui_kittest::kittest::Queryable as _;

use super::{grub_system, menu, page, ready};
use crate::boot::Boot;

const FAILED: &str = "The file dialog could not open";

#[test]
fn a_dialog_that_could_not_open_is_named_beside_the_file_rows() {
    let harness = page(
        grub_system(),
        Boot::showing(menu(), None, None).with_failed_chooser(),
    );

    assert!(harness.query_by_label_contains(FAILED).is_some());
}

#[test]
fn without_a_failed_dialog_no_banner_shows() {
    let harness = page(grub_system(), Boot::showing(menu(), None, None));

    assert!(harness.query_by_label_contains(FAILED).is_none());
}

/// The banner answers the button, which is there to try again.
#[test]
fn the_banner_keeps_the_focus_of_the_button_it_answers() {
    const CHOOSE: &str = "Choose GRUB background picture";

    let mut harness = ready();
    harness.get_by_label(CHOOSE).focus();
    harness.run();

    for failed in [true, false] {
        let boot = Boot::showing(menu(), None, None);
        harness.state_mut().fixture.services.boot = if failed {
            boot.with_failed_chooser()
        } else {
            boot
        };

        harness.run();

        assert_eq!(
            harness.query_by_label_contains(FAILED).is_some(),
            failed,
            "the banner"
        );
        assert!(harness.get_by_label(CHOOSE).is_focused(), "{failed}");
    }
}
