//! Who takes Escape. A dialog, an open list or menu and the Changes
//! popover lie over the page and the Console, so each of them takes it
//! first. egui closes a list or menu on Escape where it draws it without
//! taking the key, and one drawn before the page closes in the same pass,
//! so a list open as the pass began counts as open.

use egui::{Context, Id, Key, Modifiers, Popup, Ui};

/// Before anything of the window is drawn.
pub(super) fn begin(ctx: &Context) {
    let open = Popup::is_any_open(ctx);
    ctx.data_mut(|data| data.insert_temp(open_at_start(), open));
}

/// Whether Escape is left for the page or the Console: no dialog, no open
/// list or menu and no Changes popover.
pub fn free(ctx: &Context) -> bool {
    let dialog = ctx.memory(|memory| memory.top_modal_layer().is_some());
    let list = Popup::is_any_open(ctx)
        || ctx.data(|data| data.get_temp::<bool>(open_at_start()).unwrap_or(false));

    !dialog && !list && !super::changes::popover_shows(ctx)
}

/// Escape for a page that goes back by it, once nothing over the page
/// answers the key itself.
pub fn take(ui: &Ui) -> bool {
    free(ui.ctx()) && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
}

fn open_at_start() -> Id {
    Id::unique("toolbox_gui::escape::list_open_at_start")
}
