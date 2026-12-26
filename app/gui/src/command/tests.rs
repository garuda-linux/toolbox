use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Event, InputState, Key, KeyboardShortcut, Modifiers};
use strum::VariantArray as _;
use toolbox_state::diagnostics::{Known, redact};

use super::shortcuts::{consume, ranked};
use super::{AppCommand, Command, ConsoleCommand, DiagnosticsCommand, UiCommand, channel};
use crate::page::PageId;

#[test]
fn the_first_nine_pages_have_a_digit_and_the_rest_none() {
    assert_eq!(
        UiCommand::Navigate(PageId::Home).shortcut(),
        Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Num1))
    );
    assert_eq!(
        UiCommand::Navigate(PageId::Kernels).shortcut(),
        Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Num9))
    );
    assert_eq!(UiCommand::Navigate(PageId::About).shortcut(), None);
}

#[test]
fn no_two_commands_share_a_shortcut() {
    let commands = PageId::VARIANTS
        .iter()
        .copied()
        .map(UiCommand::Navigate)
        .chain(UiCommand::actions());

    let shortcuts: Vec<String> = commands
        .filter_map(UiCommand::shortcut)
        .map(|shortcut| format!("{shortcut:?}"))
        .collect();

    let distinct: BTreeSet<&String> = shortcuts.iter().collect();

    assert_eq!(distinct.len(), shortcuts.len());
}

#[test]
fn sending_after_the_app_is_gone_does_nothing() {
    let (sender, receiver) = channel();
    drop(receiver);

    sender.send(UiCommand::ToggleSidebar);
}

fn pressing(modifiers: Modifiers, key: Key) -> InputState {
    typing(modifiers, key, None)
}

fn typing(modifiers: Modifiers, key: Key, physical_key: Option<Key>) -> InputState {
    let mut input = InputState::default();
    input.modifiers = modifiers;
    input.events.push(Event::Key {
        key,
        physical_key,
        pressed: true,
        repeat: false,
        modifiers,
    });
    input
}

#[test]
fn a_text_field_keeps_the_keys_that_edit_text() {
    let bound = || {
        vec![
            (KeyboardShortcut::new(Modifiers::NONE, Key::Space), "play"),
            (KeyboardShortcut::new(Modifiers::COMMAND, Key::Z), "undo"),
        ]
    };

    let mut space = pressing(Modifiers::NONE, Key::Space);
    let mut undo = pressing(Modifiers::COMMAND, Key::Z);
    assert_eq!(
        consume(&mut space, true, &ranked(bound()), |_| false),
        [""; 0]
    );
    assert_eq!(
        consume(&mut undo, true, &ranked(bound()), |_| false),
        [""; 0]
    );

    let mut unfocused = pressing(Modifiers::NONE, Key::Space);
    assert_eq!(
        consume(&mut unfocused, false, &ranked(bound()), |_| false),
        ["play"]
    );
}

#[test]
fn the_app_shortcuts_still_work_in_a_text_field() {
    let mut input = pressing(Modifiers::COMMAND, Key::Num9);

    assert_eq!(
        UiCommand::pressed(&mut input, true),
        [UiCommand::Navigate(PageId::Kernels)]
    );
}

#[test]
fn the_shortcut_with_the_most_modifiers_takes_the_press() {
    let bound = || {
        vec![
            (KeyboardShortcut::new(Modifiers::COMMAND, Key::S), "save"),
            (
                KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S),
                "save as",
            ),
        ]
    };

    let mut both = pressing(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
    let mut one = pressing(Modifiers::COMMAND, Key::S);

    assert_eq!(
        consume(&mut both, false, &ranked(bound()), |_| false),
        ["save as"]
    );
    assert_eq!(
        consume(&mut one, false, &ranked(bound()), |_| false),
        ["save"]
    );
}

/// What the shortcuts make of Ctrl+`key` pressed twice in one frame, each
/// press a repeat or not.
fn held(key: Key, repeats: [bool; 2]) -> Vec<UiCommand> {
    let mut input = InputState::default();
    input.events = repeats
        .map(|repeat| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::COMMAND,
        })
        .into();

    let commands = UiCommand::pressed(&mut input, false);
    assert!(input.events.is_empty(), "{key:?} goes on to a widget");
    commands
}

#[test]
fn a_held_shortcut_runs_once() {
    for (key, command) in [
        (Key::Enter, UiCommand::Apply),
        (Key::J, UiCommand::ToggleConsole),
        (Key::B, UiCommand::ToggleSidebar),
    ] {
        assert_eq!(held(key, [true, true]), []);
        assert_eq!(held(key, [false, true]), [command]);
    }
}

#[test]
fn a_held_zoom_key_goes_on() {
    for (key, zoom) in [
        (Key::Plus, UiCommand::ZoomIn),
        (Key::Equals, UiCommand::ZoomIn),
        (Key::Minus, UiCommand::ZoomOut),
    ] {
        assert_eq!(held(key, [true, true]), [zoom]);
    }
}

/// Shift and the comma key type a semicolon on a German keyboard and `<` on
/// a US one, which egui knows no key for and reports as the comma.
#[test]
fn the_settings_shortcut_works_whatever_shift_and_the_comma_type() {
    let shifted = Modifiers::COMMAND | Modifiers::SHIFT;
    let settings = [UiCommand::Navigate(PageId::Settings)];
    for typed in [Key::Semicolon, Key::Comma] {
        let mut input = typing(shifted, typed, Some(Key::Comma));
        assert_eq!(UiCommand::pressed(&mut input, false), settings);
        assert!(input.events.is_empty(), "the press goes on to a widget");
    }

    // The semicolon of a US keyboard is another key.
    let mut other = typing(shifted, Key::Semicolon, Some(Key::Semicolon));
    assert_eq!(UiCommand::pressed(&mut other, false), []);

    let mut unshifted = typing(Modifiers::COMMAND, Key::Comma, Some(Key::Comma));
    assert_eq!(UiCommand::pressed(&mut unshifted, false), []);
}

#[test]
fn a_sent_command_knows_the_line_that_sent_it() {
    let (sender, receiver) = channel();

    let line = line!() + 1;
    sender.send(UiCommand::ToggleSidebar);

    let sent = receiver.drain().next().unwrap();
    assert_eq!(sent.from.line(), line);
    assert!(sent.from.file().ends_with("command/tests.rs"));
}

#[test]
fn console_input_is_logged_by_its_length_alone() {
    let typed = Command::App(AppCommand::ConsoleInput(b"hunter2\r".to_vec()));

    assert_eq!(typed.for_log(), "ConsoleInput(8 bytes)");
    assert_eq!(Command::Ui(UiCommand::Apply).for_log(), "Ui(Apply)");
}

#[test]
fn a_shared_text_is_logged_by_its_length_alone() {
    let text = Arc::new(redact("token=s3cret\n", &Known::default()));

    let output = Command::from(ConsoleCommand::Share(Arc::clone(&text)));
    let report = Command::from(DiagnosticsCommand::Upload(text));

    assert_eq!(output.for_log(), "App(Console(Share(Redacted(13 bytes))))");
    assert_eq!(
        report.for_log(),
        "App(Diagnostics(Upload(Redacted(13 bytes))))"
    );
}

#[test]
fn ctrl_f_focuses_the_search_also_from_a_text_field() {
    let mut input = pressing(Modifiers::COMMAND, Key::F);

    assert_eq!(
        UiCommand::pressed(&mut input, true),
        [UiCommand::FocusSearch]
    );
}

#[test]
fn f1_alone_opens_the_guide_on_the_open_page() {
    let mut input = pressing(Modifiers::NONE, Key::F1);

    assert_eq!(UiCommand::pressed(&mut input, false), [UiCommand::Help]);
}

#[test]
fn only_a_digit_shortcut_is_taken_from_the_terminal() {
    for (page, key) in PageId::VARIANTS.iter().zip([
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ]) {
        let mut input = pressing(Modifiers::COMMAND, key);
        assert_eq!(
            UiCommand::pressed_over_terminal(&mut input),
            [UiCommand::Navigate(*page)]
        );
        assert!(input.events.is_empty(), "{key:?} goes on to the program");
    }

    for key in [Key::C, Key::K, Key::Q, Key::Enter, Key::Plus] {
        let mut input = pressing(Modifiers::COMMAND, key);
        assert_eq!(UiCommand::pressed_over_terminal(&mut input), []);
        assert_eq!(input.events.len(), 1, "{key:?} is the program's");
    }
}
