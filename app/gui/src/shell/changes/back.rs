//! The focus once Escape closed the popover, or the keyboard removed the
//! last change and the popover went with it: back on what held it before
//! the popover opened, as a dialog gives it back, or on the page's first
//! control once that is gone.

use egui::{Context, Id, Rect};

use super::super::focus_back::focus_back;
use super::{ChangesState, apply_focus, popover_id};

/// What held the focus when the popover first showed since it opened.
#[derive(Clone, Copy, Default)]
struct Opener(Option<Id>);

/// The frame in which the keyboard left the popover, which is gone from
/// the next one on.
#[derive(Clone, Copy, Default)]
struct Left(u64);

/// Notes the focus the first time the popover shows since it opened,
/// before the keyboard moves into it.
pub(super) fn popover_shown(ctx: &Context) {
    let focused = ctx.memory(egui::Memory::focused);
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(opener_id(), || Opener(focused));
    });
}

pub(super) fn left_by_keyboard(ctx: &Context) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| data.insert_temp(left_id(), Left(frame)));
}

/// After the page drew in `page`: hands the focus back once the keyboard
/// left the popover, and forgets the opener and a waiting Apply once the
/// popover closed.
pub fn give_back(ctx: &Context, page: Rect, state: &ChangesState) {
    let frame = ctx.cumulative_frame_nr();
    let left = ctx.data(|data| data.get_temp::<Left>(left_id()));
    if state.open || left.is_some_and(|Left(at)| at == frame) {
        return;
    }

    apply_focus::forget(ctx);
    let opener = ctx.data_mut(|data| {
        data.remove_temp::<Left>(left_id());
        data.remove_temp::<Opener>(opener_id())
    });

    if left.is_some() {
        focus_back(ctx, page, opener.and_then(|Opener(id)| id));
    }
}

fn opener_id() -> Id {
    popover_id().with("opener")
}

fn left_id() -> Id {
    popover_id().with("left")
}
