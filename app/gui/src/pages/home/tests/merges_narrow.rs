//! The merge dialog in the narrow windows of a tiling desktop.

use egui::accesskit::Role;
use egui::{Key, pos2, vec2};
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::{press_until, tab_into, wheel_at};

use super::Shown;
use super::merges::{click, opened, pair};
use super::merges_many::{self, three};
use crate::testing::small_window::{
    assert_answers_in_sight, assert_page_keys_scroll, show_smallest_german, shows_above,
};

const HEIGHT: f32 = 700.0;
/// The window's margin beside a dialog and the dialog's own padding.
const EDGE: f32 = 32.0;
const PICKER: &str = "Dateien";
const FIRST: &str = "first line";
const LAST: &str = "line 59";

pub(super) fn in_german(mut harness: Shown, width: f32) -> Shown {
    crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.set_size(vec2(width, HEIGHT));
    harness.run();
    harness
}

pub(super) fn assert_inside(harness: &Shown, button: &str) {
    let window = harness.ctx.content_rect();
    let button = harness.get_by_role_and_label(Role::Button, button).rect();
    assert!(
        window.shrink(EDGE - 1.0).contains_rect(button),
        "{button:?} in a window of {window:?}"
    );
}

#[test]
fn a_narrow_window_lists_the_files_in_a_dropdown() {
    let mut harness = three();
    assert!(harness.query_by_role(Role::ComboBox).is_none());

    harness.set_size(vec2(480.0, HEIGHT));
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());

    click(&mut harness, Role::ComboBox, "Files");
    click(&mut harness, Role::ListBoxOption, "/etc/locale.gen");

    assert!(harness.query_by_label("Saved File").is_some());
}

/// The window decides between the list and the dropdown, not the smaller
/// dialog of a copy without a comparison.
#[test]
fn a_copy_without_a_comparison_keeps_the_list() {
    let harness = opened(vec![pair(None)]);

    assert!(harness.query_by_role(Role::Tab).is_some());
    assert!(harness.query_by_role(Role::ComboBox).is_none());
}

#[test]
fn the_answers_stay_inside_a_narrow_dialog() {
    let mut harness = in_german(three(), 640.0);
    assert_inside(&harness, "Zusammenführung vormerken");
    assert_inside(&harness, "Abbrechen");

    harness.set_size(vec2(480.0, HEIGHT));
    harness.run();
    assert_inside(&harness, "Zusammenführung vormerken");
    assert_inside(&harness, "Abbrechen");
    harness.snapshot("home/merges_narrow_dark");
}

/// Two long files in the smallest window.
fn long_files(times: f32) -> Shown {
    let file = |value: &str| {
        let options = (0_u8..60).map(|line| format!("option{line}={value}\nline {line}\n"));
        format!("{FIRST}\n{}", options.collect::<Vec<_>>().concat())
    };

    let copy = "/etc/long.conf.pacnew";
    let mut harness = opened(vec![merges_many::pair(copy, &file("new"), &file("old"))]);
    show_smallest_german(&mut harness, times);
    harness
}

fn in_sight(harness: &Shown, label: &str) -> bool {
    shows_above(harness, "common-cancel", label)
}

/// Whether the files show the line, which lies under the words above them
/// once it is scrolled out.
fn in_files(harness: &Shown, line: &str) -> bool {
    let names = harness.get_by_label("Aktuelle Datei").rect();
    in_sight(harness, line) && harness.get_by_label(line).rect().top() >= names.bottom()
}

#[test]
fn the_keys_reach_the_picker_and_both_ends_of_the_files() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = long_files(times);
        assert!(in_sight(&harness, PICKER), "font times {times}");
        assert_answers_in_sight(&harness, &["home-merges-queue-picks", "common-cancel"]);

        assert_page_keys_scroll(&mut harness, "common-cancel", [FIRST, LAST]);
        assert_page_keys_scroll(&mut harness, "common-cancel", [PICKER, LAST]);

        for (key, line) in [(Key::End, LAST), (Key::Home, FIRST)] {
            let reached = (0..2_u8).any(|_| {
                harness.key_press(key);
                harness.run();

                in_files(&harness, line)
            });

            assert!(reached, "font times {times}: {key:?} does not show {line}");
        }
    }
}

#[test]
fn the_wheel_reaches_the_picker_and_both_ends_of_the_files() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = long_files(times);
        for (turn, line) in [(-900.0, LAST), (900.0, FIRST), (900.0, PICKER)] {
            let reached = (0..30_u8).any(|_| {
                wheel_at(&mut harness, pos2(300.0, 300.0), turn);

                in_sight(&harness, line) && (line == PICKER || in_files(&harness, line))
            });

            assert!(reached, "font times {times}: {line} stays out of sight");
        }
    }
}

#[test]
fn tab_brings_the_picks_into_sight() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = long_files(times);
        harness.key_press(Key::End);
        harness.run();

        for pick in ["Alle beibehalten", "Ergebnis bearbeiten…"] {
            assert!(press_until(&mut harness, Key::Tab, Role::Button, pick));
            assert!(in_sight(&harness, pick), "font times {times}: {pick}");
        }

        harness.key_press(Key::Tab);
        harness.run();
        let mut radios = harness.query_all_by_role(Role::RadioButton);
        let side = radios.find(egui_kittest::Node::is_focused).unwrap().rect();
        let names = harness.get_by_label("Aktuelle Datei").rect();
        let answer = harness.get_by_label("Abbrechen").rect();
        assert!(
            side.top() >= names.bottom() && side.bottom() <= answer.top(),
            "font times {times}: {side:?}"
        );
    }
}

#[test]
fn the_picker_keeps_the_focus_for_a_file_without_a_comparison() {
    let mut harness = opened(vec![
        merges_many::pair("/etc/one.pacnew", "new\n", "old\n"),
        merges_many::pair("/etc/two.pacnew", "same\n", "same\n"),
    ]);

    harness.set_size(vec2(480.0, HEIGHT));
    harness.run();
    assert!(tab_into(&mut harness, Role::ComboBox));
    harness.key_press(Key::Enter);
    harness.run();

    let option = Role::ListBoxOption;
    assert!(press_until(
        &mut harness,
        Key::ArrowDown,
        option,
        "/etc/two"
    ));
    harness.key_press(Key::Enter);
    harness.run();

    assert!(harness.query_by_label("Remove the Copy").is_some());
    assert!(harness.get_by_role(Role::ComboBox).is_focused());
}

#[test]
fn the_next_file_starts_at_its_names() {
    let mut harness = three();
    show_smallest_german(&mut harness, 1.5);
    harness.set_size(vec2(760.0, 480.0));
    harness.run();

    let top = |shown: &Shown, copy| shown.get_by_label_contains(copy).rect().top();
    let first = top(&harness, "pacman.conf.pacnew zu");
    for _ in 0..3_u8 {
        harness.key_press(Key::End);
        harness.run();
    }

    assert!(top(&harness, "pacman.conf.pacnew zu") < first, "End stays");

    merges_many::show(&mut harness, "/etc/default/grub");
    let next = top(&harness, "grub.pacnew zu");
    assert!((next - first).abs() < 1.0, "{next}, not {first}");
}
