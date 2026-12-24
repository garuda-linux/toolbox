//! Page Up, Page Down, Home and End in what a page scrolls. egui scrolls by
//! the wheel and the drag of a bar only.

use egui::{Context, Key, Modifiers, Popup, PopupKind, Rect, Ui, vec2};

/// The share of the view one page moves. The rest stays in sight, so the
/// reader finds the line again.
const STEP: f32 = 0.9;

/// Scrolls the area around `content`, which shows it in `view`, by the keys
/// pressed this frame. Called after the content is drawn, so a list or a
/// row of chips in it takes Home and End first.
pub fn scroll_by_page_keys(content: &Ui, view: Rect) {
    if !free(content, view) {
        return;
    }

    let [up, down, home, end] = content.input_mut(|input| {
        [Key::PageUp, Key::PageDown, Key::Home, Key::End]
            .map(|key| input.consume_key(Modifiers::NONE, key))
    });

    let whole = content.min_rect();
    let above = (view.top() - whole.top()).max(0.0);
    let below = (whole.bottom() - view.bottom()).max(0.0);
    let page = view.height() * STEP;

    let moved = if home {
        above
    } else if end {
        -below
    } else if up {
        page.min(above)
    } else if down {
        -page.min(below)
    } else {
        return;
    };

    content.scroll_with_delta(vec2(0.0, moved));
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
        || ctx.memory(|memory| memory.top_modal_layer().is_some());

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
