use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::bootrepair::page::{Facts, Offer, Progress};
use toolbox_plan::{PartitionDevice, RepairRoot};
use toolbox_system::{DryRunRepair, RepairSource as _};

use super::{Shown, page};
use crate::bootrepair::BootRepair;
use crate::i18n;
use crate::pages::bootrepair::BootRepairPage;
use crate::testing::small_window::{assert_answers_in_sight, show_smallest_german};

const REINSTALL: &str = "repair-reinstall-confirm";

/// The longest question: a locked system, repaired from an installed one.
fn question(times: f32) -> Shown {
    let facts = Facts::Known(DryRunRepair.facts().unwrap());
    let start = BootRepairPage {
        system: Some(RepairRoot::Locked {
            partition: PartitionDevice::new("/dev/nvme0n1p1").unwrap(),
        }),
        ..BootRepairPage::default()
    };

    let repair = BootRepair::showing(Offer::Test, facts, Progress::None);
    let mut harness = page(repair, start);
    show_smallest_german(&mut harness, times);

    let ask = i18n::text(&harness.ctx, "repair-reinstall");
    harness.get_by_label(&ask).scroll_to_me();
    harness.run();
    harness.get_by_label(&ask).click();
    harness.run();
    harness
}

#[test]
fn the_smallest_window_shows_the_warning_the_focused_field_and_the_answers() {
    for times in [1.0, 1.5, 2.0] {
        let harness = question(times);
        assert_answers_in_sight(&harness, &[REINSTALL, "common-cancel"]);

        let field = harness.get_by_role(Role::PasswordInput);
        let title = harness.query_all_by_role(Role::Heading).last().unwrap();
        let warning = i18n::text(&harness.ctx, "repair-trust-disk");
        let warning = harness.get_by_label(&warning).rect();
        let confirm = i18n::text(&harness.ctx, REINSTALL);
        let answer = harness.get_by_role_and_label(Role::Button, &confirm);
        assert!(field.is_focused(), "font times {times}");
        assert!(
            title.rect().top() > 0.0 && warning.top() > title.rect().bottom(),
            "font times {times}: {:?}, {warning:?}",
            title.rect()
        );
        assert!(
            field.rect().top() > warning.bottom() && field.rect().bottom() < answer.rect().top(),
            "font times {times}: {:?}",
            field.rect()
        );
    }
}
