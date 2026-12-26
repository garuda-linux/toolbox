use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::Select;
use crate::testing::harness;

#[test]
fn a_select_opens_its_options_and_reports_the_pick() {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |ui, picked: &mut Option<usize>| {
            let options = [("Bash", None), ("Zsh", None), ("Fish", None)];
            if let Some(index) = Select::new("Login shell", &options)
                .selected(Some(0))
                .placeholder("None")
                .show(ui)
                .value
            {
                *picked = Some(index);
            }
        },
        None,
    );

    harness.run();
    assert!(harness.query_by_label("Zsh").is_none());

    harness
        .get_by_role_and_label(Role::ComboBox, "Login shell")
        .click();
    harness.run();
    harness.get_by_label("Zsh").click();
    harness.run();

    assert_eq!(*harness.state(), Some(1));
    assert!(harness.query_by_label("Zsh").is_none(), "the list closed");
}

#[test]
fn a_pick_without_the_pointer_closes_the_list_too() {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |ui, picked: &mut Option<usize>| {
            let options = [("Bash", None), ("Zsh", None), ("Fish", None)];
            if let Some(index) = Select::new("Login shell", &options)
                .selected(Some(0))
                .show(ui)
                .value
            {
                *picked = Some(index);
            }
        },
        None,
    );

    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Login shell")
        .click_accesskit();
    harness.run();
    harness.get_by_label("Fish").click_accesskit();
    harness.run();

    assert_eq!(*harness.state(), Some(2));
    assert!(harness.query_by_label("Fish").is_none(), "the list closed");
}

/// AT-SPI carries numbers as values only, so Orca would read no choice.
#[test]
fn a_screen_reader_hears_the_choice_as_the_description() {
    let options = [("Bash", None), ("Zsh", None)];
    let harness = harness(400.0, 300.0).build_ui(|ui| {
        Select::new("Login shell", &options)
            .selected(Some(1))
            .show(ui);
        Select::new("Sort", &options).placeholder("None").show(ui);
    });

    for (label, choice) in [("Login shell", "Zsh"), ("Sort", "None")] {
        let pill = harness.get_by_role_and_label(Role::ComboBox, label);
        assert_eq!(pill.accesskit_node().description().as_deref(), Some(choice));
    }
}
