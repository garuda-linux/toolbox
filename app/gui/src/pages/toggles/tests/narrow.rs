//! The cards of a narrow page end on one line.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable as _;

use super::page;
use crate::catalogs::CatalogId;

/// Beside the collapsed sidebar of a window 480 px wide, and of one 360 px
/// wide. The tag "Benötigt Leistungsoptimierungen" is wider than its line.
#[test]
fn a_long_tag_is_cut_instead_of_widening_its_card() {
    for width in [420.0, 304.0] {
        let mut harness = page(CatalogId::Settings, "");
        crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
        harness.set_size(vec2(width, 3000.0));
        harness.run();

        let mut ends: Vec<f32> = harness
            .get_all_by_role(Role::ListItem)
            .map(|row| row.rect().right())
            .collect();

        ends.sort_by(f32::total_cmp);
        ends.dedup_by(|one, other| (*one - *other).abs() < 0.5);
        assert_eq!(ends.len(), 1, "at {width} px the rows end at {ends:?}");
    }
}
