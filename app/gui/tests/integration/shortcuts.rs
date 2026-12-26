mod dialog;
mod terminal;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup, StartState};

use crate::common::{launch, launch_in, palette, press_ctrl as press};
use crate::shell::SETUP;

const PALETTE: &str = "Command Palette";

#[test]
fn ctrl_b_toggles_the_sidebar() {
    let mut harness = launch(Setup::default());

    press(&mut harness, Key::B);
    assert!(harness.query_by_label("Expand sidebar").is_some());

    press(&mut harness, Key::B);
    assert!(harness.query_by_label("Collapse sidebar").is_some());
}

#[test]
fn ctrl_and_a_digit_opens_that_page() {
    let mut harness = launch(Setup::default());

    press(&mut harness, Key::Num3);

    assert_eq!(harness.query_all_by_label("Components").count(), 2);
}

#[test]
fn ctrl_j_toggles_the_console() {
    let mut harness = launch(Setup::default());

    press(&mut harness, Key::J);
    assert!(
        harness
            .query_by_label("No changes are being applied")
            .is_some()
    );

    press(&mut harness, Key::J);
    assert!(
        harness
            .query_by_label("No changes are being applied")
            .is_none()
    );
}

#[test]
fn the_palette_opens_a_page_by_typing_part_of_its_name() {
    let mut harness = launch(Setup::default());

    palette(&mut harness, "setup as");
    harness.key_press(Key::Enter);
    harness.run();

    assert_eq!(harness.query_all_by_label("Setup Assistant").count(), 2);
    assert!(harness.query_by_label(SETUP).is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PALETTE)
            .is_none()
    );
}

#[test]
fn the_palette_runs_a_command() {
    let mut harness = launch(Setup::default());

    palette(&mut harness, "console");
    harness.key_press(Key::Enter);
    harness.run();

    assert!(
        harness
            .query_by_label("No changes are being applied")
            .is_some()
    );
}

#[test]
fn escape_closes_the_palette() {
    let mut harness = launch(Setup::default());

    press(&mut harness, Key::K);
    harness.key_press(Key::Escape);
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PALETTE)
            .is_none()
    );
}

#[test]
fn ctrl_f_puts_the_cursor_into_the_page_search() {
    // The search shows once a list exists, so the units are read first.
    let (mut harness, _runtime) = crate::services::services();

    press(&mut harness, Key::F);

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn arrow_keys_move_the_palette_row_that_enter_takes() {
    let mut harness = launch(Setup::default());

    palette(&mut harness, "ser");
    harness.key_press(Key::ArrowDown);
    harness.run();

    assert_eq!(marked_rows(&harness), ["Users and Groups"]);
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, PALETTE)
            .accesskit_node()
            .is_focused_in_tree(),
        "the typing goes on"
    );

    harness.key_press(Key::Enter);
    harness.run();

    assert_eq!(harness.query_all_by_label("Users and Groups").count(), 2);
}

#[test]
fn clearing_the_palette_search_marks_the_first_row_again() {
    let mut harness = launch(Setup::default());
    press(&mut harness, Key::K);
    harness.run();
    let first = marked_rows(&harness);

    harness
        .get_by_role_and_label(Role::TextInput, PALETTE)
        .type_text("ser");
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Clear Search")
        .click();
    harness.run();

    assert_eq!(marked_rows(&harness), first);
}

fn row_top(harness: &Harness<'_, App>, name: &str) -> f32 {
    harness
        .get_by_role_and_label(Role::ListBoxOption, name)
        .rect()
        .top()
}

#[test]
fn the_palette_list_starts_at_the_top_when_it_opens_again() {
    let mut harness = launch(Setup::default());
    press(&mut harness, Key::K);
    let first = marked_rows(&harness).concat();
    let top = row_top(&harness, &first);

    harness.key_press(Key::ArrowUp);
    harness.run();
    assert!(row_top(&harness, &first) < top, "the last row scrolled in");
    harness.key_press(Key::Escape);
    harness.run();
    press(&mut harness, Key::K);

    assert_eq!(row_top(&harness, &first), top);
}

#[test]
fn the_palette_list_starts_at_the_top_when_the_text_changes() {
    let mut harness = launch(Setup::default());
    press(&mut harness, Key::K);
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, PALETTE)
        .type_text("e");
    harness.run();

    let first = marked_rows(&harness).concat();
    assert!(row_top(&harness, &first) > palette_field(&harness).bottom());
}

fn marked_rows(harness: &Harness<'_, App>) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Dialog, PALETTE)
        .query_all_by_role(Role::ListBoxOption)
        .filter(|row| row.accesskit_node().is_selected() == Some(true))
        .filter_map(|row| row.accesskit_node().label())
        .collect()
}

fn palette_field(harness: &Harness<'_, App>) -> egui::Rect {
    harness
        .get_by_role_and_label(Role::TextInput, PALETTE)
        .rect()
}

/// The palette hangs from the top, so a shorter list leaves the field
/// where the eye is.
#[test]
fn the_palette_field_stays_put_as_the_list_shortens() {
    let mut harness = launch(Setup::default());
    press(&mut harness, Key::K);
    harness.run();
    let full = palette_field(&harness);

    harness
        .get_by_role_and_label(Role::TextInput, PALETTE)
        .type_text("zzzz");
    harness.run();

    assert_eq!(palette_field(&harness), full);
}

#[test]
fn the_palette_lists_pages_and_commands_under_their_labels() {
    let mut harness = launch(Setup::default());
    press(&mut harness, Key::K);

    let dialog = harness.get_by_role_and_label(Role::Dialog, PALETTE);
    let labels: Vec<String> = dialog
        .query_all_by_role(Role::Label)
        .filter_map(|node| node.accesskit_node().value())
        .collect();

    assert!(labels.iter().any(|label| label == "Pages"), "{labels:?}");
    assert!(labels.iter().any(|label| label == "Commands"), "{labels:?}");
}

/// The shortcut shows as one cap per key, and a screen reader still hears
/// it after the name.
#[test]
fn a_palette_shortcut_shows_as_keycaps() {
    let mut harness = launch(Setup::default());
    palette(&mut harness, "console");

    let named = harness
        .query_all_by_label_contains("Toggle Console")
        .filter_map(|node| node.accesskit_node().label())
        .any(|label| label.starts_with("Toggle Console ") && label.ends_with('J'));

    assert!(named, "the row's name ends in its shortcut");
    assert!(toolbox_gui_kit::testing::painted_text(&harness, "J").is_some());
}

#[test]
fn a_hovered_palette_row_is_the_one_marked_until_a_key_moves_the_mark() {
    let mut harness = launch(Setup::default());
    palette(&mut harness, "ser");

    harness
        .get_by_role_and_label(Role::Dialog, PALETTE)
        .get_by_role_and_label(Role::ListBoxOption, "Users and Groups")
        .hover();
    harness.run();
    assert_eq!(marked_rows(&harness), ["Users and Groups"]);

    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_ne!(
        marked_rows(&harness),
        ["Users and Groups"],
        "a resting pointer leaves the key's mark"
    );
}

#[test]
fn a_narrow_window_starts_with_the_sidebar_folded_and_ctrl_b_unfolds_it() {
    let mut harness = launch_in(
        toolbox_gui_kit::testing::harness(600.0, 600.0),
        Setup::default(),
    );

    assert!(harness.query_by_label("Expand sidebar").is_some());

    press(&mut harness, Key::B);
    assert!(harness.query_by_label("Collapse sidebar").is_some());
}

#[test]
fn f1_opens_the_guide_on_the_page_it_was_pressed_on() {
    let mut harness = launch(Setup {
        start: StartState {
            open: Some(toolbox_services::page::PageId::Kernels),
            ..StartState::default()
        },
        ..Setup::default()
    });

    harness.key_press(Key::F1);
    harness.run();

    assert!(
        harness.query_all_by_role(Role::Heading).any(|node| node
            .accesskit_node()
            .label()
            .as_deref()
            == Some("Install a kernel"))
    );
    assert!(harness.query_by_label("Open Kernels").is_some());
}

#[cfg(debug_assertions)]
#[test]
fn f12_flips_the_debug_overlay_also_over_a_dialog() {
    use toolbox_gui::debug_overlay::showing;

    let mut harness = launch(Setup::default());
    harness.key_press(Key::F12);
    harness.run();
    assert!(showing(&harness.ctx));

    press(&mut harness, Key::K);
    harness.key_press(Key::F12);
    harness.run();
    assert!(!showing(&harness.ctx), "the palette is open");
}
