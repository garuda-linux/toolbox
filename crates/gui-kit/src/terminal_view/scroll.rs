//! Keys that read back through the output once no program takes them.

use egui::{Event, EventFilter, Id, Key, Modifiers, Ui};
use toolbox_terminal::Terminal;

/// The arrows would move the focus on. Tab and Escape stay the app's.
const LOCKED: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: false,
    vertical_arrows: true,
    escape: false,
};

/// Scrolls the output of the focused terminal `id`. One that fits its
/// screen leaves the arrows to the focus.
pub fn by_keys(ui: &Ui, id: Id, terminal: &mut Terminal, events: &[Event]) {
    let history = i32::try_from(terminal.history_len()).unwrap_or(i32::MAX);
    if history == 0_i32 {
        return;
    }

    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, LOCKED));

    // The last line read stays in sight.
    let page = i32::from(terminal.size().rows).saturating_sub(1).max(1_i32);
    for event in events {
        let Event::Key {
            key,
            pressed: true,
            modifiers: Modifiers::NONE,
            physical_key: _,
            repeat: _,
        } = *event
        else {
            continue;
        };

        let lines = [
            (Key::ArrowUp, 1_i32),
            (Key::ArrowDown, -1_i32),
            (Key::PageUp, page),
            (Key::PageDown, -page),
            (Key::Home, history),
            (Key::End, -history),
        ];

        if let Some((_, lines)) = lines.into_iter().find(|(scrolls, _)| *scrolls == key) {
            terminal.scroll(lines);
        }
    }
}
