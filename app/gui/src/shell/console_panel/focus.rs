//! Where the keyboard goes as the Console opens, a run in it ends and it
//! hides again. The control that held the focus is gone each time, and the
//! next Tab would start over at the sidebar.

use egui::{Context, Id, Rect, Response};
use toolbox_core::features::console::run::RunName;
use toolbox_gui_kit::widgets::{focus_as_keyboard, keyboard_focus, wait_for_release};

use super::super::focus_back::focus_back;
use crate::apply::PlanId;
use crate::console::Console;

/// Apply opened the Console, whose header takes the focus. After a key
/// the focus shows, after a click it does not.
#[derive(Clone, Copy, Default)]
struct Opening {
    by_key: bool,
}

/// What held the focus when the Console opened.
#[derive(Clone, Copy, Default)]
struct Opener(Option<Id>);

/// The header control that held the focus while a run went on.
#[derive(Clone, Copy)]
struct Held {
    control: Id,
    by_key: bool,
}

pub fn on_open(ctx: &Context) {
    let by_key = keyboard_focus(ctx).is_some();
    ctx.data_mut(|data| data.insert_temp(opening_id(), Opening { by_key }));
    wait_for_release(ctx);
}

/// The Apply of [`on_open`] was a shortcut or came from the palette.
pub fn opened_by_key(ctx: &Context) {
    ctx.data_mut(|data| {
        if data.get_temp::<Opening>(opening_id()).is_some() {
            data.insert_temp(opening_id(), Opening { by_key: true });
        }
    });
}

pub fn take(ctx: &Context, target: &Response) {
    if let Some(Opening { by_key }) = ctx.data_mut(|data| data.remove_temp(opening_id())) {
        focus(ctx, target, by_key);
    }
}

fn focus(ctx: &Context, target: &Response, by_key: bool) {
    if by_key {
        focus_as_keyboard(ctx, target.id);
    } else {
        // toolbox-lint: allow(raw-focus) A click led here.
        target.request_focus();
    }
}

/// An editor is there to be typed in, so its `terminal` takes the focus
/// once as it starts.
pub(super) fn give_to_editor(ctx: &Context, console: &Console, terminal: &Response) {
    if !console.running() || !matches!(console.run_name(), RunName::Edit { file: _ }) {
        return;
    }

    let run = console.run_id();
    let last = ctx.data(|data| data.get_temp::<PlanId>(editor_id()));
    if last != Some(run) {
        ctx.data_mut(|data| data.insert_temp(editor_id(), run));
        // toolbox-lint: allow(raw-focus) The editor shows its own cursor.
        terminal.request_focus();
        wait_for_release(ctx);
    }
}

/// Before the Console draws.
pub fn note_opener(ctx: &Context, open: bool) {
    if open {
        let focused = ctx.memory(egui::Memory::focused);
        ctx.data_mut(|data| {
            data.get_temp_mut_or_insert_with(opener_id(), || Opener(focused));
        });
    }
}

pub fn closed_by_key(ctx: &Context) {
    ctx.data_mut(|data| data.insert_temp(closed_id(), true));
}

/// After the page drew in `page`: hands the focus back once a key hid the
/// Console, unless it is on something outside it.
pub fn give_back(ctx: &Context, page: Rect, open: bool) {
    if open {
        return;
    }

    let (opener, by_key) = ctx.data_mut(|data| {
        let opener = data.remove_temp::<Opener>(opener_id());
        let by_key = data.remove_temp::<bool>(closed_id()).is_some();
        (opener, by_key)
    });

    let elsewhere = ctx.memory(egui::Memory::focused).is_some_and(|focused| {
        ctx.viewport(|viewport| {
            let widget = viewport.this_pass.widgets.get(focused);
            widget.is_some_and(|widget| widget.layer_id != super::sheet::layer())
        })
    });

    if by_key && !elsewhere {
        focus_back(ctx, page, opener.and_then(|Opener(id)| id));
    }
}

/// Keeps the keyboard in the header as the run ends. Cancel goes then, and
/// the header's controls change, which drops the focus. Close, the one
/// control that is always there, takes it back rather than the sidebar on
/// the next Tab. Only at that moment: a focus the user moves or clears
/// later stays as they left it. `cancel` is the Cancel drawn this frame.
pub(super) fn keep_in_header(
    ctx: &Context,
    running: bool,
    cancel: Option<&Response>,
    close: &Response,
) {
    let drawn: Vec<&Response> = cancel.into_iter().chain([close]).collect();
    let shown = keyboard_focus(ctx);
    let held = drawn
        .iter()
        .find(|control| control.has_focus())
        .map(|control| Held {
            control: control.id,
            by_key: shown == Some(control.id),
        });

    let before = ctx.data_mut(|data| {
        let before = data.get_temp::<Option<Held>>(held_id()).flatten();
        data.insert_temp(held_id(), held.filter(|_| running));
        before
    });

    let Some(before) = before else {
        return;
    };

    // Egui still names a control that is gone as focused in that frame.
    let focused = ctx.memory(egui::Memory::focused);
    let still_there = drawn.iter().any(|control| control.id == before.control);
    if !running && (focused.is_none() || (focused == Some(before.control) && !still_there)) {
        focus(ctx, close, before.by_key);
    }
}

fn opening_id() -> Id {
    Id::unique("toolbox_gui::console::focus_on_open")
}

fn editor_id() -> Id {
    Id::unique("toolbox_gui::console::focused_editor")
}

fn opener_id() -> Id {
    Id::unique("toolbox_gui::console::opener")
}

fn closed_id() -> Id {
    Id::unique("toolbox_gui::console::closed_by_key")
}

fn held_id() -> Id {
    Id::unique("toolbox_gui::console::header_focus")
}
