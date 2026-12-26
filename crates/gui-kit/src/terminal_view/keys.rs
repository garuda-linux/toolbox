//! Whose the keys are, and what they do in the terminal.

use egui::{Event, EventFilter, Id, Modifiers, Ui, ViewportCommand};
use toolbox_terminal::encode_paste;
use toolbox_text::OutsideText;

use super::input::{Input, translate};
use super::{TerminalView, scroll};

/// How long, in seconds, a Ctrl+Shift+V waits for eframe's paste.
const PASTE_WAIT: f64 = 1.0;

/// The keys that stay with the program while the Console has focus.
/// Ctrl+Tab leaves instead (see [`Input::Leave`]).
const LOCKED: EventFilter = EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

impl TerminalView<'_> {
    /// Moves the focus on for Ctrl+Tab and says whether it did. egui hands
    /// the focus over where the focused widget is laid out, so this comes
    /// before that.
    pub(super) fn leave(&self, ui: &Ui, events: &[Event], held: Modifiers) -> bool {
        if !self.running || !owns_keys(ui.ctx()) {
            return false;
        }

        let mode = self.terminal.key_mode();
        let direction = events
            .iter()
            .find_map(|event| match translate(event, held, mode) {
                Input::Leave(direction) => Some(direction),
                Input::Bytes(_) | Input::Copy | Input::Paste | Input::Nothing => None,
            });

        if let Some(direction) = direction {
            ui.memory_mut(|memory| memory.move_focus(direction));
        }

        direction.is_some()
    }

    /// Ctrl+Shift+V asks eframe for the clipboard, which comes back as a
    /// paste event in a following frame. The first paste after the ask is
    /// the clipboard's text. Any other is a plain Ctrl+V, which the
    /// program gets as ^V. An empty clipboard sends no paste, so the ask
    /// runs out after [`PASTE_WAIT`].
    pub(super) fn keys(
        &mut self,
        ui: &Ui,
        id: Id,
        events: &[Event],
        held: Modifiers,
        focused: bool,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        let asked_id = id.with("paste-asked");
        let now = ui.input(|input| input.time);
        let mut asked = ui
            .ctx()
            .data_mut(|data| data.remove_temp::<f64>(asked_id))
            .filter(|at| now - at < PASTE_WAIT);

        if !focused {
            return bytes;
        }

        if self.running {
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, LOCKED));
        } else {
            scroll::by_keys(ui, id, self.terminal, events);
        }

        for event in events {
            if !self.running {
                if matches!(
                    translate(event, held, self.terminal.key_mode()),
                    Input::Copy
                ) {
                    self.copy(ui);
                }

                continue;
            }
            if let Event::Paste(text) = event
                && asked.take().is_some()
            {
                self.terminal.scroll_to_bottom();
                bytes.extend(encode_paste(text, self.terminal.key_mode()));
                continue;
            }

            match translate(event, held, self.terminal.key_mode()) {
                Input::Bytes(typed) => {
                    self.terminal.scroll_to_bottom();
                    bytes.extend(typed);
                }
                Input::Copy => self.copy(ui),
                Input::Paste => {
                    ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
                    asked = Some(now);
                }
                Input::Leave(_) => break,
                Input::Nothing => {}
            }
        }

        if let Some(at) = asked {
            ui.ctx().data_mut(|data| data.insert_temp(asked_id, at));
        }

        bytes
    }

    fn copy(&self, ui: &Ui) {
        if let Some((start, end)) = self.terminal.selection() {
            let text = self.terminal.selection_text(start, end);
            ui.ctx()
                .copy_text(OutsideText::of_output(&text).into_string());
        }
    }
}

/// Whether the keys belong to a program, which app shortcuts must leave
/// alone: a terminal that runs one has the focus.
///
/// egui drops the focus of a widget that is no longer drawn, so a closed
/// terminal owns nothing.
pub fn owns_keys(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Option<Id>>(owner_id()))
        .flatten()
        .is_some_and(|id| ctx.memory(|memory| memory.has_focus(id)))
}

pub(super) fn owner_id() -> Id {
    Id::unique("toolbox_gui_kit::terminal_view::owner")
}
