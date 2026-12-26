//! Page Up, Page Down, Home and End in what a page scrolls. egui scrolls by
//! the wheel and the drag of a bar only.

use core::ops::Range;

use egui::scroll_area::{ScrollArea, ScrollAreaOutput};
use egui::{Context, Key, Modifiers, Popup, PopupKind, Rect, Ui, Vec2, vec2};

use crate::theme::{show_scroll, show_scroll_rows};

/// The share of the view one page moves. The rest stays in sight, so the
/// reader finds the line again.
const STEP: f32 = 0.9;

/// Scrolls the area around `content`, which shows it in `view`, by the keys
/// pressed this frame. Called after the content is drawn, so a list or a
/// row of chips in it takes Home and End first.
pub fn scroll_by_page_keys(content: &Ui, view: Rect) {
    if let Some(moved) = moved_by_keys(content, content.min_rect(), view) {
        content.scroll_with_delta(moved);
    }
}

/// [`show_scroll`] that the page keys scroll too, for an area inside
/// something that scrolls.
///
/// That one goes first until it shows all of `area` or the top of `area` has
/// reached the top of the room. `area` comes back into sight as it moves.
pub fn show_paged<R>(
    ui: &mut Ui,
    area: ScrollArea,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> ScrollAreaOutput<R> {
    paged(ui, |ui| show_scroll(ui, area, add_contents))
}

/// [`show_paged`] for rows of one height, as [`show_scroll_rows`].
pub fn show_paged_rows<R>(
    ui: &mut Ui,
    area: ScrollArea,
    row_height: f32,
    total_rows: usize,
    add_contents: impl FnOnce(&mut Ui, Range<usize>) -> R,
) -> ScrollAreaOutput<R> {
    paged(ui, |ui| {
        show_scroll_rows(ui, area, row_height, total_rows, add_contents)
    })
}

fn paged<R>(ui: &mut Ui, show: impl FnOnce(&mut Ui) -> ScrollAreaOutput<R>) -> ScrollAreaOutput<R> {
    // egui knows the size of the area once it is drawn, and gives the way to
    // go to the first area drawn after.
    let kept = ui.scope_id().with("moved by keys");
    if let Some(moved) = ui.data_mut(|data| data.remove_temp::<Vec2>(kept)) {
        ui.scroll_with_delta(moved);
    }

    let shown = show(ui);
    let view = shown.inner_rect;
    let whole = Rect::from_min_size(view.min - shown.state.clamped_offset(), shown.content_size);
    let clip = ui.clip_rect();
    let at_top = view.top() <= clip.top() + 1.0;
    if (at_top || clip.expand(1.0).contains_rect(view))
        && let Some(moved) = moved_by_keys(ui, whole, view)
    {
        ui.data_mut(|data| data.insert_temp(kept, moved));

        // What stands below the area can have pushed it out of sight.
        ui.scroll_to_rect(view, None);

        ui.ctx().request_repaint();
    }

    shown
}

/// How far the keys pressed this frame move `whole` in `view`. A key with
/// nowhere to go is left for what scrolls around it.
fn moved_by_keys(ui: &Ui, whole: Rect, view: Rect) -> Option<Vec2> {
    if !free(ui, view) {
        return None;
    }

    let above = (view.top() - whole.top()).max(0.0);
    let below = (whole.bottom() - view.bottom()).max(0.0);
    let page = view.intersect(ui.clip_rect()).height().max(0.0) * STEP;

    ui.input_mut(|input| {
        [
            (Key::Home, above),
            (Key::End, -below),
            (Key::PageUp, page.min(above)),
            (Key::PageDown, -page.min(below)),
        ]
        .into_iter()
        .find(|&(key, moved)| moved != 0.0 && input.consume_key(Modifiers::NONE, key))
        .map(|(_, moved)| vec2(0.0, moved))
    })
}

/// Whether the keys are the page's: no text field, menu or dialog has them
/// but a popup whose own content this is, and the focus is not in something
/// that lies over the page, as the Console, which scrolls itself. The page's
/// header lies above the view.
fn free(content: &Ui, view: Rect) -> bool {
    let ctx = content.ctx();
    let popup = PopupKind::Popup.order();
    let taken = ctx.text_edit_focused()
        || (Popup::is_any_open(ctx) && content.layer_id().order != popup)
        || ctx.memory(|memory| {
            let top = memory.top_modal_layer();
            top.is_some_and(|dialog| dialog != content.layer_id())
        });

    !taken
        && focus_response(ctx).is_none_or(|focus| {
            let above = focus.layer_id.order != popup && focus.rect.bottom() <= view.top();
            focus.layer_id == content.layer_id() || above
        })
}

/// Whether the focus is in the column `rect`, also on something scrolled
/// out of its top or bottom, of which nothing shows. A chip above the column
/// shows and is not in it.
pub(super) fn focus_in(ctx: &Context, rect: Rect) -> bool {
    focus_response(ctx).is_some_and(|focus| {
        let hidden = !focus.interact_rect.is_positive();
        rect.x_range().contains(focus.rect.center().x) && (hidden || rect.intersects(focus.rect))
    })
}

fn focus_response(ctx: &Context) -> Option<egui::Response> {
    ctx.read_response(ctx.memory(egui::Memory::focused)?)
}
