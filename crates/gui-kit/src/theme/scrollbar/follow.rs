//! Scrolls to the control a key moved the focus to, as egui moves the focus
//! without a look at what the area around it shows.

use egui::style::ScrollAnimation;
use egui::{Id, Rect, Ui};

use crate::widgets::keyboard_focus;

/// Draws `add_contents` in the scroll area's `content` and scrolls to the
/// focus once a key brought it to a control in there. The wheel then moves
/// on from it.
pub(super) fn following<R>(content: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    // A page paints on under its header, and egui would count the part of
    // the clip it opens there as in view.
    let view = content.clip_rect();
    let elsewhere = drawn(content).is_some();
    let around = covered(content, core::mem::take);
    let shown = add_contents(content);
    content.set_clip_rect(view);

    let reached = drawn(content).filter(|_| !elsewhere);
    let kept_id = content.scope_id().with("scrolled to focus");
    let kept = content.data(|data| data.get_temp::<Id>(kept_id));
    if kept != reached.map(|(id, _)| id) {
        if let Some((id, rect)) = reached {
            scroll_clear(content, rect, ScrollAnimation::none());
            content.data_mut(|data| data.insert_temp(kept_id, id));
        } else {
            content.data_mut(|data| data.remove::<Id>(kept_id));
        }
    }

    covered(content, |height| *height = around);
    shown
}

/// Tells the scroll area around `ui` that something `height` tall covers its
/// top edge, such as a heading that stays there.
pub fn cover_top(ui: &Ui, height: f32) {
    covered(ui, |known| *known = known.max(height));
}

/// Scrolls the area around `ui` until `rect` shows below what covers the
/// area's top edge.
pub fn scroll_clear(ui: &Ui, rect: Rect, animation: ScrollAnimation) {
    let covered = covered(ui, |height| *height);
    let clear = rect.with_min_y(rect.top() - covered);
    ui.scroll_to_rect_animation(clear, None, animation);
}

/// The height at the top edge of the area that draws that is under something
/// else.
fn covered<R>(ui: &Ui, access: impl FnOnce(&mut f32) -> R) -> R {
    let id = Id::unique("toolbox_gui_kit::scrollbar::covered top");
    ui.data_mut(|data| access(data.get_temp_mut_or_default(id)))
}

/// The control a key moved the focus to and its place, if this pass drew it
/// on the layer of `content` by now.
fn drawn(content: &Ui) -> Option<(Id, Rect)> {
    let focus = keyboard_focus(content.ctx())?;
    content
        .ctx()
        .viewport(|viewport| viewport.this_pass.widgets.get(focus).copied())
        .filter(|widget| widget.layer_id == content.layer_id())
        .map(|widget| (focus, widget.rect))
}
