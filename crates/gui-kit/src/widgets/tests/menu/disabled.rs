//! An open menu or list goes with the page it belongs to. A popup is an area
//! of its own, which egui keeps usable when the Ui under it is disabled.

use egui::accesskit::Role;
use egui::{Popup, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::super::{ListItem, RowHeights, RowList, Select, menu_item, row_menu};
use crate::testing::harness;

#[derive(Clone, Copy, Debug)]
enum Page {
    Idle,
    Busy,
}

struct Row(&'static str);

impl ListItem for Row {
    fn key(&self) -> &str {
        self.0
    }

    fn name(&self) -> &str {
        self.0
    }
}

fn shown(content: impl Fn(&mut Ui) + 'static) -> Harness<'static, Page> {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        move |ui, page: &mut Page| {
            if matches!(page, Page::Busy) {
                ui.disable();
            }

            content(ui);
        },
        Page::Idle,
    );

    harness.run();
    harness
}

/// Opens the popup of `opener`, then disables the page under it, and
/// expects no `entry` left, also once the page is enabled again.
fn assert_closes_with_its_page(
    harness: &mut Harness<'_, Page>,
    (role, name): (Role, &str),
    entry: Role,
) {
    harness.get_by_role_and_label(role, name).click();
    harness.run();
    assert!(harness.query_all_by_role(entry).count() > 0, "never opened");

    for page in [Page::Busy, Page::Idle] {
        *harness.state_mut() = page;
        harness.run();
        assert_eq!(harness.query_all_by_role(entry).count(), 0, "{page:?}");
        assert!(!Popup::is_any_open(&harness.ctx), "{page:?}");
    }
}

#[test]
fn an_open_dropdown_closes_when_its_page_is_disabled() {
    let mut harness = shown(|ui| {
        _ = Select::new("Sort by", &[("Name", None), ("Size", None)])
            .selected(Some(0))
            .show(ui);
    });

    assert_closes_with_its_page(
        &mut harness,
        (Role::ComboBox, "Sort by"),
        Role::ListBoxOption,
    );
}

#[test]
fn an_open_row_menu_closes_when_its_page_is_disabled() {
    let mut harness = shown(|ui| {
        RowList::new("units", "Units", RowHeights::Fixed(44.0)).show(
            ui,
            &[Row("alpha")],
            |ui, _, row| {
                row_menu(ui, row, "More actions", |ui| drop(menu_item(ui, "Copy")));
            },
        );
    });

    assert_closes_with_its_page(&mut harness, (Role::Button, "More actions"), Role::MenuItem);
}
