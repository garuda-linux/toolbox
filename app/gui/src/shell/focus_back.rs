//! Where the keyboard goes once what held it over the page is gone, as a
//! dialog gives the focus back.

use egui::{Context, Id, LayerId, Rect};
use toolbox_gui_kit::widgets::focus_as_keyboard;

/// After the page drew in `page`: focuses `opener`, or the page's first
/// control once that is gone.
pub(super) fn focus_back(ctx: &Context, page: Rect, opener: Option<Id>) {
    let target = ctx.viewport(|viewport| {
        let widgets = &viewport.this_pass.widgets;
        opener.filter(|id| widgets.contains(*id)).or_else(|| {
            widgets
                .get_layer(LayerId::background())
                .find(|widget| {
                    widget.enabled
                        && widget.interact_rect.is_positive()
                        && widget.sense.is_focusable()
                        && page.contains(widget.interact_rect.center())
                })
                .map(|widget| widget.id)
        })
    });

    if let Some(id) = target {
        focus_as_keyboard(ctx, id);
    }
}
