use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::services::Shown;
use toolbox_gui_kit::icons::colour;
use toolbox_state::services::{ActiveState, FileState, UnitInfo};

use super::{SSHD, ServicesPage, loaded, sshd, unit};
use crate::testing::paints_icon;

fn spoken_live(harness: &egui_kittest::Harness<'static, super::PageState>) -> Live {
    harness.get_by_label("Running").accesskit_node().live()
}

#[test]
fn a_failed_unit_is_read_out_at_once() {
    let failed = UnitInfo {
        active: ActiveState::Failed,
        sub_state: "failed".to_owned(),
        ..unit("bluetooth.service", "Bluetooth", FileState::Enabled)
    };

    let mut harness = loaded(vec![failed]).harness(ServicesPage::default());
    harness.state_mut().page.filter.shown = Shown::Failed;
    harness.run();

    assert!(harness.query_by_role(Role::Alert).is_some());
}

#[test]
fn only_the_focused_unit_tells_its_state_changes() {
    let mut harness = loaded(vec![sshd()]).harness(ServicesPage::default());
    harness.run();

    assert_eq!(
        spoken_live(&harness),
        Live::Off,
        "a row away from the keyboard"
    );

    harness.get_by_role_and_label(Role::ListItem, SSHD).focus();
    harness.run();

    assert_eq!(spoken_live(&harness), Live::Polite);
}

/// The focus says where the keyboard is, not how the unit is doing.
#[test]
fn the_focus_leaves_the_state_of_a_row_as_it_looks() {
    let mut harness = loaded(vec![sshd()]).harness(ServicesPage::default());
    harness.run();
    let row = harness.get_by_role_and_label(Role::ListItem, SSHD);
    let at = row.rect();
    row.focus();
    harness.run();

    assert!(!paints_icon(&harness, at, colour::DIALOG_POSITIVE));
}
