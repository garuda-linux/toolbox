//! The lead sections' chips, built when the system, the queue, the search
//! or the look change.

use egui::{Context, Ui};
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::shown::Tally;

use super::{TogglePage, shipped};
use crate::catalogs::CatalogId;
use crate::pages::toggles::{Lead, LeadChip};
use crate::pages::{PageContext, PageView};

struct Led(TogglePage);

impl PageView for Led {
    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let lead = Lead {
            chips: &one_lead,
            unread: 0,
            show: &|_, _, _| false,
        };

        self.0.ui(ui, context, Some(&lead));
    }
}

fn one_lead(ctx: &Context, _query: &Needle) -> Vec<LeadChip> {
    let tally = Tally { on: 0, total: 1 };
    vec![LeadChip::new(ctx, "lead", "Lead".into(), tally, true)]
}

#[test]
fn a_frame_with_the_same_system_builds_no_lead_chip() {
    let page = Led(TogglePage::new(
        CatalogId::Settings,
        "page-system-settings",
        "",
    ));

    let mut harness = shipped().harness(page);
    harness.run();
    let built = harness.state().page.0.leads.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.0.leads.builds(), built);

    harness.state_mut().fixture.revision += 1;
    harness.run();
    assert_eq!(harness.state().page.0.leads.builds(), built + 1);
}
