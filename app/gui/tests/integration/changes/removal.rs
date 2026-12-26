//! Where the focus goes after a row of the popover was removed by the
//! keyboard.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, AurWish, Locales};
use toolbox_core::testing::Queue as _;
use toolbox_gui::App;
use toolbox_gui_kit::testing::{focused, lines_in, press_until, push_click, tinted_rects};
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::keyboard_focus;
use toolbox_plan::{LocaleEntry, Toggle};
use toolbox_state::Snapshot;

use super::{app_with, moving_app, queued, review};
use crate::common::{launch, palette};

/// The one change of [`app_with`] that the tests below remove.
const REMOVE: &str = "Remove “Install firefox”";

/// Tab presses that reach any control of the Home page.
const REACH: u8 = 60;

/// The label of the button that holds the focus.
fn focused_label(harness: &Harness<'static, App>) -> Option<String> {
    let focused = harness
        .query_all(by().role(Role::Button))
        .find(egui_kittest::Node::is_focused)?;

    focused.accesskit_node().label()
}

/// A build waiting for its order, with its note, then a language for
/// each of `locales`, with the popover open on them. Returns the labels
/// of their remove buttons too.
fn noted_queue(locales: &[&str]) -> (Harness<'static, App>, Vec<String>) {
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>(
        "yay-bin".parse().unwrap(),
        AurWish::Waiting,
        &Snapshot::default(),
    );
    for line in locales {
        let entry = LocaleEntry::parse(line).unwrap();
        changes.want::<Locales>(entry, Toggle::On, &Snapshot::default());
    }

    let mut harness = launch(queued(changes));
    review(&mut harness);
    let removes = harness
        .query_all_by_label_contains("Remove “")
        .filter_map(|node| node.accesskit_node().label())
        .collect();

    (harness, removes)
}

fn remove_by_keyboard(harness: &mut Harness<'static, App>, remove: &str) {
    assert!(press_until(harness, Key::Tab, Role::Button, remove));
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.query_by_label(remove).is_none(), "{remove} is gone");
}

/// The rows below a build's note take the place of a removed row, and the
/// focus goes on to the remove button of the row that took it.
#[test]
fn a_removal_by_keyboard_leaves_the_focus_on_the_next_rows_remove_button() {
    let (mut harness, removes) = noted_queue(&["de_DE.UTF-8 UTF-8", "fr_FR.UTF-8 UTF-8"]);

    remove_by_keyboard(&mut harness, &removes[1]);

    assert_eq!(focused_label(&harness).as_ref(), Some(&removes[2]));
}

/// The focus handed on after a key shows, as a Tab's would.
#[test]
fn the_next_rows_remove_button_shows_its_focus_after_a_removal_by_keyboard() {
    let (mut harness, removes) = noted_queue(&["de_DE.UTF-8 UTF-8", "fr_FR.UTF-8 UTF-8"]);
    remove_by_keyboard(&mut harness, &removes[1]);

    assert!(shows_focus(&harness, &removes[2]));
    assert!(!shows_focus(&harness, &removes[0]), "an unfocused button");
}

fn tab_to(harness: &mut Harness<'static, App>, label: &str) {
    for _ in 0..REACH {
        if focused(harness).as_deref() == Some(label) {
            return;
        }

        harness.key_press(Key::Tab);
        harness.run();
    }

    panic!("Tab never reached {label}");
}

/// The popover lies over the page, so its last change gone the focus
/// goes back to what had it before it opened, as after a dialog.
#[test]
fn removing_the_last_change_by_keyboard_gives_the_focus_back_to_the_page_control_that_had_it() {
    let mut harness = app_with(&["firefox"]);
    let opener = "Disk: Not known";
    tab_to(&mut harness, opener);
    palette(&mut harness, "Review Changes");
    harness.key_press(Key::Enter);
    harness.run();

    remove_by_keyboard(&mut harness, REMOVE);

    assert!(harness.query_by_label_contains("queued").is_none());
    assert_eq!(focused(&harness).as_deref(), Some(opener));
    assert!(tile_shows_focus(&harness, opener));
}

#[test]
fn a_list_opened_from_the_palette_takes_the_focus_and_escape_gives_it_back() {
    let mut harness = app_with(&["firefox", "vlc"]);
    let opener = "Disk: Not known";
    tab_to(&mut harness, opener);
    palette(&mut harness, "Review Changes");
    harness.key_press(Key::Enter);
    harness.run();
    assert!(keyboard_focus(&harness.ctx).is_some());
    assert_ne!(
        focused(&harness).as_deref(),
        Some(REMOVE),
        "a stray Enter would remove the change"
    );

    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some(REMOVE));

    harness.key_press(Key::Escape);
    harness.run();

    assert!(harness.query_by_label(REMOVE).is_none());
    assert_eq!(focused(&harness).as_deref(), Some(opener));
    assert!(tile_shows_focus(&harness, opener));
}

/// The footer goes with the last change, and with it the Review that
/// opened the popover, so the focus goes to the page's first control.
#[test]
fn removing_the_last_change_by_keyboard_focuses_the_page_when_the_opener_is_gone() {
    let mut harness = app_with(&["firefox"]);
    tab_to(&mut harness, "Review");
    harness.key_press(Key::Space);
    harness.run();

    remove_by_keyboard(&mut harness, REMOVE);

    assert!(harness.query_by_label("Review").is_none());
    let first = "Updates: Not known";
    assert_eq!(focused(&harness).as_deref(), Some(first));
    assert!(tile_shows_focus(&harness, first));
}

/// Whether the tile `label` draws the focus line along its bottom.
fn tile_shows_focus(harness: &Harness<'static, App>, label: &str) -> bool {
    let tile = harness.get_by_label(label).rect();
    let highlight = tokens::current(&harness.ctx).accent_tint;
    lines_in(harness, highlight)
        .iter()
        .any(|[start, end]| tile.contains(start.lerp(*end, 0.5)))
}

#[test]
fn removing_the_last_change_by_pointer_moves_no_focus() {
    let mut harness = app_with(&["firefox"]);
    review(&mut harness);
    harness.get_by_label(REMOVE).click();
    harness.run();

    assert!(harness.query_by_label_contains("queued").is_none());
    assert_eq!(focused(&harness), None);
}

/// Whether the button `label` paints its glyph in the focus colour.
fn shows_focus(harness: &Harness<'static, App>, label: &str) -> bool {
    let button = harness.get_by_label(label).rect();
    let focus_ink = tokens::current(&harness.ctx).on_focus;
    tinted_rects(harness, focus_ink)
        .iter()
        .any(|glyph| button.contains(glyph.center()))
}

#[test]
fn a_removal_of_the_last_row_by_keyboard_leaves_the_focus_on_the_new_last_row() {
    let (mut harness, removes) = noted_queue(&["de_DE.UTF-8 UTF-8"]);

    remove_by_keyboard(&mut harness, &removes[1]);

    assert_eq!(focused_label(&harness).as_ref(), Some(&removes[0]));
}

/// The list stands on the footer, so the row above slides under the
/// pointer once its lower neighbour is gone.
#[test]
fn a_double_click_on_a_remove_button_drops_one_change() {
    let mut harness = moving_app(&["firefox", "vlc"]);
    review(&mut harness);
    let lower = harness.get_by_label("Remove “Install vlc”").rect().center();

    push_click(&mut harness, lower);
    harness.run_steps(8);
    let upper = harness.get_by_label(REMOVE).rect();
    assert!(upper.contains(lower), "{upper:?} slid to {lower:?}");
    push_click(&mut harness, lower);
    harness.run();

    assert!(harness.query_by_label("1 change queued").is_some());
    assert!(harness.query_by_label(REMOVE).is_some());
}

/// The focus moves on to the next row, whose button a repeat would press.
#[test]
fn a_key_held_on_a_remove_button_drops_one_change() {
    for key in [Key::Enter, Key::Space] {
        let (mut harness, removes) = noted_queue(&["de_DE.UTF-8 UTF-8", "fr_FR.UTF-8 UTF-8"]);
        let found = press_until(&mut harness, Key::Tab, Role::Button, &removes[0]);
        assert!(found);
        for _ in 0..8_u8 {
            harness.key_down(key);
            harness.step();
        }

        let left = harness.query_all_by_label_contains("Remove “").count();
        assert_eq!(left, 2, "{key:?}");
        assert_eq!(focused_label(&harness).as_ref(), Some(&removes[1]));
    }
}
