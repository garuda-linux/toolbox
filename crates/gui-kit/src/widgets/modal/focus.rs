//! The keyboard's way into a dialog and back: a dialog that opens takes
//! the focus, and once it is gone the focus goes back to what opened it.

use std::sync::Arc;

use egui::{Context, Id, Key, Modifiers, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use super::super::focus::{first_time, focus_as_keyboard};
use super::super::held::wait_for_release;

/// A dialog with nothing to focus stops trying after so many passes, and
/// so does the way back to an opener that does not show again.
const TRIES: u8 = 3;

/// A dialog on screen: what had the focus when it opened, whether it
/// showed in this pass, and whether the focus still has to come in.
#[derive(Clone)]
struct Entry {
    dialog: Id,
    opener: Option<Id>,
    shown: bool,
    /// Whether a key that answers a dialog came in the last pass it showed
    /// in, so the opener shows the focus it gets back.
    keyed: bool,
    /// Passes left to bring the focus in, none once it is there.
    tries: u8,
    /// The frame it opened in, whose Enter may be the one that opened it.
    opened: u64,
}

/// The opener of a dialog that is gone, until it shows and can take the
/// focus. A popover that stepped aside for the dialog comes back a pass or
/// two later.
#[derive(Clone, Copy)]
struct Returning {
    opener: Id,
    keyed: bool,
    tries: u8,
}

#[derive(Clone, Default)]
struct Open {
    dialogs: Vec<Entry>,
    returning: Option<Returning>,
}

fn open_id() -> Id {
    Id::unique("toolbox_gui_kit::modal::focus")
}

/// Marks `dialog` as shown in this pass. A dialog that was not on screen
/// before takes the focus from what had it, onto its [`holder`]. A new
/// area sizes itself in its first pass without taking focus, so the
/// request repeats until it lands.
pub(super) fn shown(ctx: &Context, dialog: Id) {
    install(ctx);

    let focused = ctx.memory(egui::Memory::focused);
    let frame = ctx.cumulative_frame_nr();
    let keyed = ctx.input(|input| {
        [Key::Escape, Key::Enter, Key::Space]
            .into_iter()
            .any(|key| input.key_pressed(key))
    });

    let entry = ctx.data_mut(|data| {
        let open = data.get_temp_mut_or_default::<Open>(open_id());
        if let Some(entry) = open.dialogs.iter_mut().find(|entry| entry.dialog == dialog) {
            entry.shown = true;
            entry.keyed = keyed;
            if focused.is_some() && focused != entry.opener {
                entry.tries = 0;
            }

            entry.tries = entry.tries.saturating_sub(1);

            return entry.clone();
        }

        let entry = Entry {
            dialog,
            opener: focused,
            shown: true,
            keyed,
            tries: TRIES,
            opened: frame,
        };

        open.dialogs.push(entry.clone());
        entry
    });

    if entry.opened == frame {
        wait_for_release(ctx);
    }

    if entry.tries == 0 {
        return;
    }

    ctx.memory_mut(|memory| memory.request_focus(holder_id(dialog)));
    ctx.request_repaint();
}

/// Whether Enter was pressed for the dialog as a whole: the focus rests
/// on the dialog or on nothing, as after Enter in a one-line field. A
/// focused button or a field of many lines takes its own Enter.
pub(super) fn enter_answers(ui: &Ui) -> bool {
    let dialog = ui.layer_id().id;
    let frame = ui.ctx().cumulative_frame_nr();
    let on_top_since = ui.data(|data| {
        data.get_temp::<Open>(open_id())
            .and_then(|open| open.dialogs.last().cloned())
            .filter(|entry| entry.dialog == dialog)
            .map(|entry| entry.opened)
    });

    let rests = ui
        .memory(egui::Memory::focused)
        .is_none_or(|focused| focused == holder_id(dialog));

    on_top_since.is_some_and(|opened| frame > opened)
        && rests
        && ui.input(|input| input.modifiers == Modifiers::NONE && input.key_pressed(Key::Enter))
}

/// Moves the focus an opening dialog takes on from its [`holder`] to
/// `field` if that is the dialog's first text field, so a form is ready to
/// be filled in. A search over what a question shows is no field of a form
/// and leaves the focus on the dialog.
pub(in crate::widgets) fn field_shown(ui: &Ui, field: &Response) {
    let holder = holder_id(ui.layer_id().id);
    if ui.is_enabled() && coming_in(ui) && ui.memory(|memory| memory.has_focus(holder)) {
        field.request_focus();
        field.scroll_to_me(None);
    }
}

/// Whether the dialog `ui` lies in still waits for the focus.
fn coming_in(ui: &Ui) -> bool {
    let dialog = ui.layer_id().id;
    ui.data(|data| {
        data.get_temp::<Open>(open_id())
            .and_then(|open| {
                open.dialogs
                    .into_iter()
                    .find(|entry| entry.dialog == dialog)
            })
            .is_some_and(|entry| entry.tries > 0)
    })
}

fn holder_id(dialog: Id) -> Id {
    dialog.with("focus_holder")
}

/// Where an opened dialog keeps the focus: on the dialog, not on a
/// control, so no answer is a stray Enter away. It comes after the title
/// bar and is a stop for Tab only while the focus comes in or stays on it,
/// so Tab moves on to the first control of the content, a question's
/// answer, and never comes back to it.
pub(super) fn holder(ui: &Ui, dialog: Id, name: &str) {
    let id = holder_id(dialog);
    let sense = if coming_in(ui) || ui.memory(|memory| memory.has_focus(id)) {
        Sense::focusable_noninteractive()
    } else {
        Sense::hover()
    };

    // At the dialog's corner, as a scroll area it lay in would light its bar.
    let rect = Rect::from_min_size(ui.min_rect().min, Vec2::ZERO);
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::GenericContainer, true, name));
}

fn install(ctx: &Context) {
    if first_time(ctx, "toolbox_gui_kit::modal::focus::installed") {
        ctx.on_end_pass("toolbox-dialog-focus", Arc::new(|ui| hand_back(ui.ctx())));
    }
}

/// A dialog that did not show in this pass is gone: its opener gets the
/// focus back.
fn hand_back(ctx: &Context) {
    let focused = ctx.memory(egui::Memory::focused);
    let returning = ctx.data_mut(|data| {
        let open = data.get_temp_mut_or_default::<Open>(open_id());
        let waiting = open
            .returning
            .take()
            .filter(|waiting| focused.is_none_or(|focused| focused == waiting.opener));

        let mut gone = None;
        open.dialogs.retain_mut(|entry| {
            if entry.shown {
                entry.shown = false;
                true
            } else {
                gone = entry.opener.map(|opener| (opener, entry.keyed)).or(gone);
                false
            }
        });

        gone.map(|(opener, keyed)| Returning {
            opener,
            keyed,
            tries: TRIES,
        })
        .or(waiting)
    });

    let Some(returning) = returning else {
        return;
    };

    if returning.keyed {
        focus_as_keyboard(ctx, returning.opener);
    } else {
        ctx.memory_mut(|memory| memory.request_focus(returning.opener));
    }

    let shows = ctx.viewport(|viewport| {
        let widget = viewport.this_pass.widgets.get(returning.opener);
        widget.is_some_and(|widget| widget.enabled)
    });

    if !shows && returning.tries > 0 {
        let again = Returning {
            tries: returning.tries - 1,
            ..returning
        };

        ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<Open>(open_id()).returning = Some(again);
        });

        ctx.request_repaint();
    }
}
