//! A note the keyboard reaches is a named button, and it waits while it
//! holds the focus, as it does under the pointer.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};

use super::super::{Kind, Toasts};
use super::{later, shown, with};

fn tab_to_the_note(harness: &mut Harness<'static, Toasts>) {
    harness.key_press(Key::Tab);
    harness.step();
}

#[test]
fn the_focused_note_is_a_button_named_by_its_text() {
    let mut harness = shown(with(Kind::Error, "Firefox did not start."));
    tab_to_the_note(&mut harness);

    let focused: Vec<_> = harness
        .query_all(by())
        .filter(egui_kittest::Node::is_focused)
        .map(|node| (node.accesskit_node().role(), node.accesskit_node().label()))
        .collect();

    assert_eq!(
        focused,
        [(Role::Button, Some("Firefox did not start.".to_owned()))]
    );
}

#[test]
fn a_focused_note_keeps_it() {
    let mut harness = shown(with(Kind::Info, "Copied"));
    tab_to_the_note(&mut harness);

    later(&mut harness, 10.0);

    assert_eq!(harness.state().texts(), ["Copied"]);
}
