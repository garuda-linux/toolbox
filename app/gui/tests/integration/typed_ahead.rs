//! A slow frame hands over a shortcut or click together with what the user
//! did right after it. What it opened gets all of it.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tokio::runtime::Runtime;
use toolbox_gui::packages::SampleAur;
use toolbox_gui::{App, Setup};

use crate::common::launch;
use crate::packages;

const PALETTE: &str = "Command Palette";
const SEARCH: &str = "Search packages";

/// Enough for each event to get its frame, however long a read takes.
const FRAMES: usize = 12;

fn key(key: Key, modifiers: Modifiers) -> [Event; 2] {
    [true, false].map(|pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    })
}

fn typed(text: &str) -> impl Iterator<Item = Event> {
    text.chars().map(|letter| Event::Text(letter.to_string()))
}

fn click(at: Pos2) -> [Event; 3] {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };

    [Event::PointerMoved(at), button(true), button(false)]
}

/// All of `events` in one frame.
fn at_once(harness: &mut Harness<'static, App>, events: impl IntoIterator<Item = Event>) {
    harness.input_mut().events.extend(events);
    harness.run_steps(FRAMES);
}

fn value(harness: &Harness<'static, App>, field: &str) -> Option<String> {
    let node = harness.query_by_role_and_label(Role::TextInput, field)?;
    node.accesskit_node().value()
}

#[test]
fn text_typed_right_after_the_palettes_shortcut_searches_in_it() {
    let mut harness = launch(Setup::default());

    let events = key(Key::K, Modifiers::COMMAND)
        .into_iter()
        .chain(typed("setup as"));

    at_once(&mut harness, events);

    assert_eq!(value(&harness, PALETTE).as_deref(), Some("setup as"));
}

#[test]
fn a_shortcut_right_after_escape_works_once_the_palette_is_gone() {
    let mut harness = launch(Setup::default());

    at_once(&mut harness, key(Key::K, Modifiers::COMMAND));

    let events = key(Key::Escape, Modifiers::NONE)
        .into_iter()
        .chain(key(Key::Num6, Modifiers::COMMAND));

    at_once(&mut harness, events);

    assert_eq!(value(&harness, PALETTE), None);
    assert!(value(&harness, SEARCH).is_some());
}

/// The app whose package list is still to be read.
fn unread() -> (Harness<'static, App>, Runtime) {
    packages::launch(Theme::Dark, None, false, Arc::new(SampleAur))
}

#[test]
fn a_page_its_search_and_the_text_in_one_go_search_on_the_page() {
    let (mut harness, _runtime) = unread();

    let events = key(Key::Num6, Modifiers::COMMAND)
        .into_iter()
        .chain(key(Key::F, Modifiers::COMMAND))
        .chain(typed("gim"));

    at_once(&mut harness, events);

    assert_eq!(value(&harness, SEARCH).as_deref(), Some("gim"));
}

fn place_of_the_search() -> Pos2 {
    let (mut harness, _runtime) = unread();
    at_once(&mut harness, key(Key::Num6, Modifiers::COMMAND));

    harness
        .get_by_role_and_label(Role::TextInput, SEARCH)
        .rect()
        .center()
}

#[test]
fn a_click_right_after_the_click_on_a_page_lands_on_the_new_page() {
    let field = place_of_the_search();
    let (mut harness, _runtime) = unread();
    let entry = harness
        .get_by_role_and_label(Role::Tab, "Packages")
        .rect()
        .center();

    let events = click(entry)
        .into_iter()
        .chain(click(field))
        .chain(typed("gim"));

    at_once(&mut harness, events);

    assert_eq!(value(&harness, SEARCH).as_deref(), Some("gim"));
}
