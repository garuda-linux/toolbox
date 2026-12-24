//! Where the focus goes once a menu or a dropdown list closed.

use egui::accesskit::Role;
use egui::{Id, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::super::focus::{focus_from_keyboard, keyboard_focus};
use super::super::super::{
    ListItem, Modal, RowHeights, RowList, Select, menu_button, menu_item, row_menu,
};
use crate::testing::{fill_under, focused, harness, keys_in_one_frame};

#[derive(Default)]
struct Dropdown {
    picked: Option<usize>,
    marked: bool,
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

fn dropdown() -> Harness<'static, Dropdown> {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |ui, state: &mut Dropdown| {
            _ = ui.button("Before");
            let sort = Select::new("Sort by", &[("Name", None), ("Size", None)])
                .selected(Some(0))
                .show(ui);

            state.picked = sort.value.or(state.picked);
            state.marked = focus_from_keyboard(ui, &sort.response);
        },
        Dropdown::default(),
    );

    harness.run();
    harness
}

fn press<State>(harness: &mut Harness<'_, State>, keys: &[Key]) {
    for &key in keys {
        harness.key_press(key);
        harness.run();
    }
}

fn options(harness: &Harness<'_, Dropdown>) -> usize {
    harness.query_all_by_role(Role::ListBoxOption).count()
}

fn option<'tree>(
    harness: &'tree Harness<'_, Dropdown>,
    name: &'static str,
) -> egui_kittest::Node<'tree> {
    harness.get_by_role_and_label(Role::ListBoxOption, name)
}

#[test]
fn escape_gives_the_focus_back_to_the_dropdown() {
    let mut harness = dropdown();
    press(&mut harness, &[Key::Tab, Key::Tab, Key::Space]);
    press(&mut harness, &[Key::ArrowDown]);
    assert_eq!(options(&harness), 2);

    press(&mut harness, &[Key::Escape]);

    assert_eq!(options(&harness), 0);
    assert_eq!(focused(&harness).as_deref(), Some("Sort by"));
    assert!(harness.state().marked, "the focus shows no mark");

    press(&mut harness, &[Key::Space]);
    assert_eq!(options(&harness), 2, "Space opens the list again");
}

#[test]
fn an_option_picked_with_enter_gives_the_focus_back_to_the_dropdown() {
    let mut harness = dropdown();
    press(&mut harness, &[Key::Tab, Key::Tab, Key::Space]);
    press(&mut harness, &[Key::ArrowDown, Key::ArrowDown, Key::Enter]);

    assert_eq!(harness.state().picked, Some(1));
    assert_eq!(focused(&harness).as_deref(), Some("Sort by"));
    assert!(harness.state().marked, "the focus shows no mark");
}

#[test]
fn home_and_end_reach_the_ends_of_an_open_dropdown() {
    let mut harness = dropdown();
    press(&mut harness, &[Key::Tab, Key::Tab, Key::Space]);
    let last = option(&harness, "Size").rect().center();
    let at_rest = fill_under(&harness, last);

    press(&mut harness, &[Key::End]);
    assert!(option(&harness, "Size").is_focused());
    assert_ne!(fill_under(&harness, last), at_rest, "End shows no mark");

    press(&mut harness, &[Key::Home]);
    assert!(option(&harness, "Name").is_focused());
    assert_eq!(fill_under(&harness, last), at_rest);
}

#[test]
fn every_arrow_of_a_slow_frame_counts_in_an_open_dropdown() {
    let mut harness = dropdown();
    press(&mut harness, &[Key::Tab, Key::Tab, Key::Space]);
    keys_in_one_frame(&mut harness, &[Key::ArrowDown, Key::ArrowDown]);
    assert!(option(&harness, "Size").is_focused());
}

#[test]
fn an_option_picked_with_the_pointer_leaves_no_mark_on_the_dropdown() {
    let mut harness = dropdown();
    harness
        .get_by_role_and_label(Role::ComboBox, "Sort by")
        .click();
    harness.run();
    harness.get_by_label("Size").click();
    harness.run();

    assert_eq!(harness.state().picked, Some(1));
    assert!(!harness.state().marked);
}

/// Escape closes one layer, the list and not the dialog it is in.
#[test]
fn escape_in_a_dialogs_dropdown_leaves_the_dialog_open() {
    let mut harness = harness(600.0, 400.0).build_ui_state(
        |ui, closed: &mut bool| {
            let shown = Modal::new(Id::unique("edit"), "Edit").show(ui.ctx(), |ui| {
                Select::new("Shell", &[("bash", None), ("fish", None)]).show(ui);
            });

            *closed |= shown.closed;
        },
        false,
    );

    harness.run();
    press(&mut harness, &[Key::Tab, Key::Space, Key::Escape]);

    assert!(!*harness.state(), "the dialog closed with its list");
    assert_eq!(focused(&harness).as_deref(), Some("Shell"));
}

fn rows() -> Harness<'static, bool> {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |ui, picked: &mut bool| {
            let rows = [Row("alpha"), Row("beta")];
            let list = RowList::new("rows", "Rows", RowHeights::Fixed(44.0));
            list.show(ui, &rows, |ui, Row(name), row| {
                row_menu(ui, row, &format!("More for {name}"), |ui| {
                    *picked |= menu_item(ui, "Copy").clicked();
                });
            });
        },
        false,
    );

    harness.run();
    harness
}

#[test]
fn escape_gives_the_focus_back_to_the_menu_button() {
    let mut harness = rows();
    press(&mut harness, &[Key::Tab, Key::Tab, Key::Enter]);
    press(&mut harness, &[Key::ArrowDown, Key::Escape]);

    assert!(harness.query_by_label("Copy").is_none());
    assert_eq!(focused(&harness).as_deref(), Some("More for alpha"));
}

/// The menu that just opened holds no focus yet, its button does.
#[test]
fn home_and_end_reach_the_ends_of_a_menu() {
    let mut harness = harness(400.0, 300.0).build_ui(|ui| {
        menu_button(ui, "More", |ui| {
            ui.add_enabled_ui(false, |ui| menu_item(ui, "Open"));
            for name in ["Copy", "Share", "Clear"] {
                _ = menu_item(ui, name);
            }
        });
    });

    harness.run();
    press(&mut harness, &[Key::Tab, Key::Enter]);

    for (key, entry) in [
        (Key::End, "Clear"),
        (Key::Home, "Copy"),
        (Key::ArrowDown, "Share"),
        (Key::End, "Clear"),
    ] {
        press(&mut harness, &[key]);

        assert_eq!(focused(&harness).as_deref(), Some(entry), "{key:?}");
        assert!(keyboard_focus(&harness.ctx).is_some(), "{key:?}");
    }
}

#[test]
fn escape_after_shift_f10_gives_the_focus_back_to_the_menu_button() {
    let mut harness = rows();
    press(&mut harness, &[Key::Tab]);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    harness.run();
    assert!(harness.query_by_label("Copy").is_some());

    press(&mut harness, &[Key::ArrowDown, Key::Escape]);

    assert_eq!(focused(&harness).as_deref(), Some("More for alpha"));
}

#[test]
fn a_right_clicks_menu_gives_the_focus_to_the_rows_menu_button() {
    for close in [Key::Escape, Key::Enter] {
        let mut harness = rows();
        harness
            .get_by_role_and_label(Role::ListItem, "beta")
            .click_secondary();
        harness.run();
        assert!(harness.query_by_label("Copy").is_some());

        press(&mut harness, &[Key::ArrowDown, close]);

        assert!(harness.query_by_label("Copy").is_none());
        assert_eq!(*harness.state(), close == Key::Enter);
        assert_eq!(
            focused(&harness).as_deref(),
            Some("More for beta"),
            "after {close:?}"
        );
    }
}
