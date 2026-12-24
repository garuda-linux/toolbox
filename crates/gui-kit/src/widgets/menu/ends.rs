//! Home and End in an open menu, which egui moves no focus with.

use egui::{Id, Key, Modifiers, Ui};

use super::current_menu_id;

/// The first and the last entry the menu under a key drew in this pass.
#[derive(Clone, Copy, Debug)]
struct Ends {
    first: Id,
    last: Id,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum End {
    First,
    Last,
}

/// The end this pass's keys ask for. Read before the entries are drawn, as
/// the last pass's entries must not answer for them.
pub(super) fn asked(ui: &Ui, menu: Id) -> Option<End> {
    ui.data_mut(|data| data.remove::<Ends>(menu.with("ends")));
    ui.input_mut(|input| {
        let first = input.consume_key(Modifiers::NONE, Key::Home);
        let last = input.consume_key(Modifiers::NONE, Key::End);
        match (first, last) {
            (_, true) => Some(End::Last),
            (true, false) => Some(End::First),
            (false, false) => None,
        }
    })
}

/// Notes `entry`, which can be picked, for the menu it is drawn in.
pub(super) fn note(ui: &Ui, entry: Id) {
    ui.data_mut(|data| {
        let Some(menu) = data.get_temp::<Id>(current_menu_id()) else {
            return;
        };

        let id = menu.with("ends");
        let first = data.get_temp::<Ends>(id).map_or(entry, |ends| ends.first);
        data.insert_temp(id, Ends { first, last: entry });
    });
}

pub(super) fn focus(ui: &Ui, menu: Id, end: End) {
    let Some(ends) = ui.data(|data| data.get_temp::<Ends>(menu.with("ends"))) else {
        return;
    };

    let entry = match end {
        End::First => ends.first,
        End::Last => ends.last,
    };

    ui.memory_mut(|memory| memory.request_focus(entry));
}
