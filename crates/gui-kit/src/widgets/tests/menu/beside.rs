//! A click beside an open menu closes it and presses nothing under it.

use egui::{Sense, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::super::{ButtonKind, PillButton, Select, menu_button, menu_item};
use crate::testing::{click_at, harness};

/// `opener` above a button far below what it opens, whose clicks count.
fn over_a_button(opener: fn(&mut Ui)) -> Harness<'static, u8> {
    let mut harness = harness(300.0, 400.0).build_ui_state(
        move |ui, clicks: &mut u8| {
            opener(ui);
            ui.add_space(250.0);
            if PillButton::new("Install", ButtonKind::Soft)
                .show(ui)
                .clicked()
            {
                *clicks += 1;
            }
        },
        0,
    );

    harness.run();
    harness
}

fn click_install(harness: &mut Harness<'static, u8>) {
    let install = harness.get_by_label("Install").rect().center();
    click_at(harness, install);
}

fn assert_only_closes(harness: &mut Harness<'static, u8>, entry: &str) {
    assert!(harness.query_by_label(entry).is_some(), "open");

    click_install(harness);
    assert!(harness.query_by_label(entry).is_none(), "closed");
    assert_eq!(*harness.state(), 0);

    click_install(harness);
    assert_eq!(*harness.state(), 1, "a click of its own");
}

#[test]
fn a_click_beside_a_button_menu_only_closes_it() {
    let mut harness = over_a_button(|ui| {
        menu_button(ui, "More actions", |ui| drop(menu_item(ui, "Copy")));
    });

    harness.get_by_label("More actions").click();
    harness.run();

    assert_only_closes(&mut harness, "Copy");
}

#[test]
fn a_click_beside_a_dropdown_list_only_closes_it() {
    let mut harness = over_a_button(|ui| {
        _ = Select::new("Sort by", &[("Name", None), ("Size", None)]).show(ui);
    });

    harness.get_by_label("Sort by").click();
    harness.run();

    assert_only_closes(&mut harness, "Size");
}

#[test]
fn a_double_click_on_an_entry_presses_nothing_under_the_menu() {
    let mut harness = harness(300.0, 400.0).with_step_dt(0.05).build_ui_state(
        |ui, clicks: &mut u8| {
            let under = ui.interact(ui.max_rect(), ui.scope_id().with("under"), Sense::click());
            if under.clicked() {
                *clicks += 1;
            }

            menu_button(ui, "More actions", |ui| drop(menu_item(ui, "Copy")));
        },
        0,
    );

    harness.get_by_label("More actions").click();
    harness.run();
    let entry = harness.get_by_label("Copy").rect().center();
    click_at(&mut harness, entry);
    assert!(harness.query_by_label("Copy").is_none(), "closed");
    assert_eq!(*harness.state(), 0);

    click_at(&mut harness, entry);
    assert_eq!(*harness.state(), 0, "the second of a double click");

    harness.run_steps(10);
    click_at(&mut harness, entry);
    assert_eq!(*harness.state(), 1, "a click of its own");
}
