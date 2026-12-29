use egui::{Id, TextEdit};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::focus::focus_from_keyboard;
use super::super::{ButtonKind, Confirmation, Modal, confirm_buttons, text_field};
use crate::testing::{focused, harness};

fn page() -> Harness<'static, bool> {
    let mut harness = harness(600.0, 400.0).build_ui_state(
        |ui, open: &mut bool| {
            if ui.button("Remove all…").clicked() {
                *open = true;
            }

            _ = ui.button("Something else");
            if !*open {
                return;
            }

            let outcome = Modal::new(Id::unique("ask"), "Remove all changes")
                .title_bar("Close")
                .show(ui.ctx(), |ui| {
                    confirm_buttons(ui, "Keep", "Remove all", ButtonKind::Danger)
                });

            if outcome.closed || outcome.inner.is_some() {
                *open = false;
            }
        },
        false,
    );

    harness.run();
    harness
}

fn open_by_keyboard(harness: &mut Harness<'static, bool>) {
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert_eq!(focused(harness).as_deref(), Some("Remove all…"));
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.run();
}

fn focused_any(harness: &Harness<'static, bool>) -> bool {
    harness
        .query_all(egui_kittest::kittest::by())
        .any(|node| node.accesskit_node().is_focused())
}

fn tab(harness: &mut Harness<'static, bool>) -> Option<String> {
    harness.key_press(egui::Key::Tab);
    harness.run();

    focused(harness)
}

#[test]
fn a_dialog_takes_the_focus_without_putting_it_on_a_control() {
    let mut harness = page();
    open_by_keyboard(&mut harness);

    let now = focused(&harness);
    assert!(focused_any(&harness), "nothing took the focus");
    assert!(
        !matches!(
            now.as_deref(),
            Some("Close" | "Keep" | "Remove all" | "Remove all…" | "Something else")
        ),
        "a control took the focus when the dialog opened: {now:?}"
    );
}

#[test]
fn tab_from_an_opened_question_reaches_the_answer_then_cycles_its_controls() {
    let mut harness = page();
    open_by_keyboard(&mut harness);

    let order: Vec<_> = core::iter::repeat_with(|| tab(&mut harness))
        .take(4)
        .collect();

    assert_eq!(
        order,
        ["Remove all", "Keep", "Close", "Remove all"].map(|name| Some(name.to_owned())),
        "Tab must not stop on the dialog itself again"
    );
}

#[test]
fn shift_tab_from_an_opened_dialog_stays_in_it() {
    let mut harness = page();
    open_by_keyboard(&mut harness);

    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();

    let now = focused(&harness);
    assert!(
        matches!(now.as_deref(), Some("Close" | "Keep" | "Remove all")),
        "Shift+Tab left the dialog: {now:?}"
    );
}

#[test]
fn closing_a_dialog_gives_the_focus_back_to_its_opener() {
    let mut harness = page();
    open_by_keyboard(&mut harness);

    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.run();

    assert!(!*harness.state(), "Escape left the dialog open");
    assert_eq!(focused(&harness).as_deref(), Some("Remove all…"));
}

#[test]
fn a_form_opens_with_the_focus_in_its_first_field() {
    let mut harness = harness(600.0, 400.0).build_ui_state(
        |ui, (open, name, home): &mut (bool, String, String)| {
            *open |= ui.button("Add…").clicked();
            if !*open {
                return;
            }

            Modal::new(Id::unique("add"), "Add a user")
                .title_bar("Close")
                .show(ui.ctx(), |ui| {
                    for (text, label) in [(name, "Name"), (home, "Home")] {
                        text_field(ui, TextEdit::singleline(text)).accessible_name(label);
                    }

                    confirm_buttons(ui, "Cancel", "Add", ButtonKind::Primary)
                });
        },
        (false, String::new(), String::new()),
    );

    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("Name"));

    harness.key_press(egui::Key::Tab);
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("Home"));

    harness.run();
    assert_eq!(
        focused(&harness).as_deref(),
        Some("Home"),
        "the field took it back"
    );
}

/// The focus is no use to someone at the keyboard who cannot see it.
#[test]
fn the_opener_shows_its_focus_after_a_key_closed_the_dialog_and_not_after_a_click() {
    let build = || {
        let mut harness = harness(600.0, 400.0).build_ui_state(
            |ui, (open, marked): &mut (bool, bool)| {
                let opener = ui.button("Remove all…");
                *open |= opener.clicked();
                *marked = focus_from_keyboard(ui, &opener);
                if *open {
                    let ask = Modal::new(Id::unique("ask"), "Remove all changes")
                        .title_bar("Close")
                        .show(ui.ctx(), |_| {});

                    *open = !ask.closed;
                }
            },
            (false, false),
        );

        harness.run();
        harness.key_press(egui::Key::Tab);
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        harness
    };

    let mut keyed = build();
    keyed.key_press(egui::Key::Escape);
    keyed.run();
    assert_eq!(focused(&keyed).as_deref(), Some("Remove all…"));
    assert!(keyed.state().1, "no mark after Escape");

    let mut clicked = build();
    clicked.get_by_label("Close").click();
    clicked.run();
    assert_eq!(focused(&clicked).as_deref(), Some("Remove all…"));
    assert!(!clicked.state().1, "a mark after a click");
}

/// The repeats of a held key: more presses with no release between them.
fn hold<State>(harness: &mut Harness<'_, State>, key: egui::Key) {
    for _ in 0_u8..6 {
        harness.key_down(key);
        harness.run();
    }
}

/// A dialog whose affirmative answer is the one Enter gives.
fn asks_to_run() -> Harness<'static, (bool, u32)> {
    let mut harness = harness(600.0, 400.0).build_ui_state(
        |ui, (open, runs): &mut (bool, u32)| {
            if ui.button("Run…").clicked() {
                *open = true;
            }

            if !*open {
                return;
            }

            let outcome = Modal::new(Id::unique("run"), "Run it").show(ui.ctx(), |ui| {
                confirm_buttons(ui, "Cancel", "Run", ButtonKind::Primary)
            });

            *runs += u32::from(outcome.inner == Some(Confirmation::Confirmed));
            *open = !outcome.closed && outcome.inner.is_none();
        },
        (false, 0),
    );

    harness.run();
    harness.get_by_label("Run…").focus();
    harness.run();
    harness
}

#[test]
fn a_held_key_that_opened_a_dialog_answers_it_only_once_pressed_again() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let mut harness = asks_to_run();

        hold(&mut harness, key);
        assert_eq!(*harness.state(), (true, 0), "{key:?}");

        harness.key_up(key);
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(*harness.state(), (false, 1), "{key:?}");
    }
}

#[test]
fn a_held_key_that_opened_a_dialog_presses_no_button_the_focus_moves_to() {
    let mut harness = asks_to_run();
    hold(&mut harness, egui::Key::Enter);

    harness.get_by_label("Run").focus();
    hold(&mut harness, egui::Key::Enter);
    assert_eq!(*harness.state(), (true, 0));

    // Up and down again within one frame is another press.
    harness.key_up(egui::Key::Enter);
    harness.key_down(egui::Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), (false, 1));
}

/// The dialog closes in one pass and hands the focus back inside egui's
/// hook at the end of the next, with the key that answered it still down.
#[test]
fn a_dialog_the_first_held_key_answers_gives_the_focus_back() {
    let mut harness = asks_to_run();
    harness.get_by_label("Run…").click();
    harness.run();
    assert!(harness.state().0, "the click opened the dialog");

    hold(&mut harness, egui::Key::Enter);

    assert_eq!(*harness.state(), (false, 1));
    assert_eq!(focused(&harness).as_deref(), Some("Run…"));
}

/// Space as the window sends it, with the letter it types.
fn type_space<State>(harness: &mut Harness<'_, State>) {
    harness.key_down(egui::Key::Space);
    harness.event(egui::Event::Text(" ".to_owned()));
    harness.run();
}

#[test]
fn a_held_space_that_opened_a_form_types_nothing_into_its_first_field() {
    let mut harness = harness(600.0, 400.0).build_ui_state(
        |ui, (open, name): &mut (bool, String)| {
            *open |= ui.button("Add…").clicked();
            if *open {
                Modal::new(Id::unique("add"), "Add a user").show(ui.ctx(), |ui| {
                    text_field(ui, TextEdit::singleline(name)).accessible_name("Name");
                });
            }
        },
        (false, String::new()),
    );

    harness.get_by_label("Add…").focus();
    harness.run();

    for _ in 0_u8..6 {
        type_space(&mut harness);
    }

    assert_eq!(focused(&harness).as_deref(), Some("Name"));
    assert_eq!(harness.state().1, "");

    harness.key_up(egui::Key::Space);
    type_space(&mut harness);
    assert_eq!(harness.state().1, " ");
}
