//! Escape over the open details goes to an open list or the Changes
//! popover first, and the details stay.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::App;

use super::{chip, discover};

fn open_details(harness: &mut Harness<'static, App>, title: &str) {
    harness
        .get_all_by_role(Role::ListItem)
        .find(|row| {
            row.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(title))
        })
        .unwrap()
        .click();
    harness.run();

    assert!(
        harness.query_by_label("Website").is_some(),
        "the details open"
    );
}

#[test]
fn escape_closes_the_open_sort_list_and_the_details_stay() {
    let (mut harness, _runtime) = discover();
    chip(&mut harness, "Internet");
    open_details(&mut harness, "Firefox");

    harness
        .get_by_role_and_label(Role::ComboBox, "Sort apps")
        .click();
    harness.run();
    assert!(
        harness
            .query_all_by_role(Role::ListBoxOption)
            .next()
            .is_some()
    );

    harness.key_press(Key::Escape);
    harness.run();

    assert!(
        harness
            .query_all_by_role(Role::ListBoxOption)
            .next()
            .is_none()
    );
    assert!(harness.query_by_label("Website").is_some());
}

#[test]
fn escape_closes_the_changes_popover_and_the_details_stay() {
    let (mut harness, _runtime) = discover();
    chip(&mut harness, "Internet");
    harness
        .get_by_role_and_label(Role::Button, "Install Firefox")
        .click();
    harness.run();
    open_details(&mut harness, "Firefox");

    harness.get_by_label("Review").click();
    harness.run();
    assert!(harness.query_by_label("Queued Changes").is_some());

    harness.key_press(Key::Escape);
    harness.run();

    assert!(harness.query_by_label("Queued Changes").is_none());
    assert!(harness.query_by_label("Website").is_some());
}
