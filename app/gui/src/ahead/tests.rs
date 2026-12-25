use egui::{Event, Key, Modifiers, PointerButton, Pos2};

use super::Ahead;

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

fn frames(events: Vec<Event>) -> Vec<Vec<Event>> {
    let mut ahead = Ahead::default();
    let mut events = events;
    let mut frames = Vec::new();
    loop {
        ahead.pass(&mut events, false);
        frames.push(core::mem::take(&mut events));
        if ahead.held.is_empty() {
            return frames;
        }
    }
}

#[test]
fn plain_typing_is_never_split() {
    let events = vec![
        key(Key::A, true, Modifiers::NONE),
        text("a"),
        key(Key::A, false, Modifiers::NONE),
        key(Key::Space, true, Modifiers::NONE),
        text(" "),
    ];

    assert_eq!(frames(events.clone()), [events]);
}

#[test]
fn a_shortcut_alone_keeps_its_key_release() {
    let events = vec![
        key(Key::K, true, Modifiers::COMMAND),
        key(Key::K, false, Modifiers::COMMAND),
    ];

    assert_eq!(frames(events.clone()), [events]);
}

#[test]
fn what_follows_tab_waits_a_frame_and_no_event_is_lost() {
    let tab = key(Key::Tab, true, Modifiers::NONE);

    assert_eq!(
        frames(vec![text("a"), tab.clone(), text("b"), text("c")]),
        [vec![text("a"), tab], vec![], vec![text("b"), text("c")]]
    );
}

#[test]
fn a_press_after_a_click_waits_a_frame() {
    let button = |pressed| Event::PointerButton {
        pos: Pos2::ZERO,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };

    let click = [button(true), button(false)];

    assert_eq!(
        frames([click.clone(), click.clone()].concat()),
        [click.to_vec(), vec![], click.to_vec()]
    );
}

#[test]
fn a_frame_that_settles_holds_the_input_back_once() {
    let mut ahead = Ahead::default();
    let mut events = vec![text("a")];

    ahead.pass(&mut events, true);
    assert_eq!(events, []);

    ahead.pass(&mut events, false);
    assert_eq!(events, [text("a")]);
}
