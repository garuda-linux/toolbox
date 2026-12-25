//! The counts of the Shell and network section, on its heading and its
//! chip, and the pickers before the system was read.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_state::Snapshot;

use super::{Shown, TweaksPage, shipped};
use crate::testing::PageFixture;

const PICKERS: [&str; 3] = ["Login shell", "DNS server", "Wi-Fi backend"];

fn unread() -> Shown {
    let mut harness = PageFixture {
        probed: false,
        snapshot: Snapshot::default().into(),
        ..shipped()
    }
    .harness(TweaksPage::default());

    harness.run();
    harness
}

/// The text beside the Shell and network heading, if any.
fn heading_count(harness: &Shown) -> Option<String> {
    let heading = harness
        .get_by_role_and_label(Role::Heading, "Shell and Network")
        .rect();

    harness
        .query_all_by_label_contains("/")
        .filter(|label| {
            let rect = label.rect();
            rect.left() > heading.right()
                && (rect.center().y - heading.center().y).abs() < heading.height()
        })
        .find_map(|label| {
            let node = label.accesskit_node();
            node.label().or_else(|| node.value())
        })
}

fn chip_label(harness: &Shown) -> String {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|button| button.accesskit_node().label())
        .find(|label| label.starts_with("Shell and Network"))
        .expect("the section has a chip")
}

#[test]
fn before_the_first_probe_the_pickers_rest_and_say_their_state_is_not_known() {
    let harness = unread();

    for picker in PICKERS {
        let node = harness.get_by_role_and_label(Role::ComboBox, picker);
        let node = node.accesskit_node();

        assert!(node.is_disabled(), "{picker} takes clicks");
        assert_eq!(node.value().as_deref(), Some("Not known"), "{picker}");
    }
}

/// The section is mostly pickers, which are never on or off, so a count of
/// its one switch would stand over rows it does not count.
#[test]
fn a_section_of_pickers_has_no_count() {
    let uncounted = |shown: &Shown| {
        let chip = chip_label(shown);
        assert_eq!(heading_count(shown), None);
        assert!(!chip.contains('/'), "{chip}");
    };

    uncounted(&unread());
    uncounted(&shipped().harness(TweaksPage::default()));
}
