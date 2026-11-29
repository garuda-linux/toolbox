//! The window's own menu, for a desktop that shows no global menu.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::app::{App, Setup};
use crate::page::PageId;

#[test]
fn the_sidebar_menu_holds_the_global_menus_entries_without_the_pages() {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();

    harness.get_by_role_and_label(Role::Button, "Menu").click();
    harness.run();

    let review = harness.get_by_role_and_label(Role::MenuItem, "Review and Apply…");
    assert!(review.accesskit_node().is_disabled());
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Report Bug…")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Kernels")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::MenuItem, "About Garuda Toolbox")
        .click();
    harness.run();

    assert_eq!(harness.state().state.page, PageId::About);
}
