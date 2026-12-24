//! The keyboard on the list's Apply once an Apply opened the list to show a
//! removal, as the Apply that was pressed lies under it or was a key.
//!
//! egui takes the focus from a disabled button, so an Apply that waits for
//! a read gets it once it is free, unless the keyboard moved on by then.

use egui::{Context, Id, Memory, Response};
use toolbox_gui_kit::widgets::{focus_as_keyboard, keyboard_focus, wait_for_release};

use super::{Hold, rows};

#[derive(Clone, Copy, Default)]
struct Asked {
    /// After a key the focus shows.
    by_key: bool,
    /// Apply was disabled when it was to take the focus.
    waits: bool,
}

pub fn focus_apply_on_open(ctx: &Context) {
    let asked = Asked {
        by_key: keyboard_focus(ctx).is_some(),
        waits: false,
    };

    ctx.data_mut(|data| data.insert_temp(asked_id(), asked));

    // Held, the key would apply the removal before anybody read the list.
    wait_for_release(ctx);
}

/// A key opened the list: its Apply takes the keyboard if an Apply opened
/// it, else its first row.
pub(super) fn focus_inside(ctx: &Context) {
    ctx.data_mut(|data| {
        if let Some(asked) = data.get_temp::<Asked>(asked_id()) {
            data.insert_temp(
                asked_id(),
                Asked {
                    by_key: true,
                    ..asked
                },
            );
        } else {
            data.insert_temp(rows::focused_id(), 0_usize);
        }
    });
}

/// Gives `apply` the focus it was asked to take.
pub(super) fn take(ctx: &Context, apply: &Response, held: Option<&Hold>) {
    let Some(asked) = ctx.data_mut(|data| data.remove_temp::<Asked>(asked_id())) else {
        return;
    };

    let elsewhere = ctx
        .memory(Memory::focused)
        .is_some_and(|focused| focused != apply.id);

    if asked.waits && elsewhere {
        return;
    }

    if held.is_some() {
        let waiting = Asked {
            waits: true,
            ..asked
        };

        ctx.data_mut(|data| data.insert_temp(asked_id(), waiting));

        // The page behind the list keeps no focus while Apply waits.
        if !asked.waits {
            apply.request_focus();
        }
    } else if asked.by_key {
        focus_as_keyboard(ctx, apply.id);
    } else {
        apply.request_focus();
    }
}

/// The list closed, so nothing waits for its Apply any more.
pub(super) fn forget(ctx: &Context) {
    ctx.data_mut(|data| data.remove_temp::<Asked>(asked_id()));
}

fn asked_id() -> Id {
    Id::unique("toolbox_gui::changes::focus_apply")
}
