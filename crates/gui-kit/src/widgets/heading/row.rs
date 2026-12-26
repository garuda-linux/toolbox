//! A page header's row: its title with the controls at either end.

use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::super::layout::remember;
use super::toolbar::{toolbar_fits, toolbar_room_id};
use super::{Actions, run, title_heading};
use crate::tokens;

/// The measures of a title row, as [`super::PageHeader::show`] works them out.
pub(super) struct Row<'a> {
    pub(super) title: &'a str,
    pub(super) full: f32,
    /// The leading control and its gap to the title, zero without one.
    pub(super) lead: f32,
    pub(super) leading_width: f32,
    pub(super) title_width: f32,
    pub(super) title_room: f32,
    pub(super) trailing_width: f32,
    /// The room between the toolbar and the trailing controls' rects.
    pub(super) trailing_gap: f32,
}

/// What stands around a title on its row.
pub(super) struct RowActions<'a> {
    pub(super) leading: Option<Actions<'a>>,
    pub(super) toolbar: Option<Actions<'a>>,
    pub(super) trailing: Option<Actions<'a>>,
}

/// The controls stacked under the title, in their order.
pub(super) fn stacked(
    ui: &mut Ui,
    row: &Row<'_>,
    leading: Option<Actions<'_>>,
    trailing: Option<Actions<'_>>,
) {
    let tokens = tokens::current(ui.ctx());
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = tokens.sizes.tight_gap;
        ui.allocate_ui_with_layout(
            vec2(row.full, tokens.sizes.toolbar_height),
            Layout::left_to_right(Align::Center),
            |ui| {
                if row.lead > 0.0 {
                    run(leading, ui);
                    ui.add_space(tokens.sizes.text_to_control);
                }

                title_heading(ui, row.title);
            },
        );
        ui.allocate_ui_with_layout(
            vec2(row.trailing_width.min(row.full), 0.0),
            Layout::left_to_right(Align::Center),
            |ui| run(trailing, ui),
        );
    });
}

/// The title and its controls on one row, the title's free room kept for
/// the search and sort that come after it.
///
/// The toolbar comes before the trailing controls when it fits in that
/// room, as Tab follows the order they are drawn in.
pub(super) fn beside(
    ui: &mut Ui,
    row: &Row<'_>,
    RowActions {
        leading,
        toolbar,
        trailing,
    }: RowActions<'_>,
) {
    let tokens = tokens::current(ui.ctx());
    let row_height = tokens.sizes.toolbar_height;
    let (bar, _) = ui.allocate_exact_size(vec2(row.full, row_height), Sense::hover());
    if row.lead > 0.0 {
        // Laid out from the row's top, so the caller centres what needs it.
        let at = Rect::from_min_size(bar.min, vec2(row.leading_width, row_height));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(at)
                .layout(Layout::left_to_right(Align::Min)),
            |ui| run(leading, ui),
        );
    }

    let gap = tokens.sizes.text_to_control;
    let title_rect = Rect::from_min_size(
        pos2(bar.left() + row.lead, bar.top()),
        vec2(row.title_room, row_height),
    );

    let free = Rect::from_min_max(
        pos2(
            bar.left() + row.lead + row.title_width.min(row.title_room) + gap,
            bar.top(),
        ),
        pos2(
            bar.right() - row.trailing_width - row.trailing_gap,
            bar.bottom(),
        ),
    );

    ui.ctx()
        .data_mut(|data| data.insert_temp(toolbar_room_id(), free));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| title_heading(ui, row.title),
    );

    let (inline, below) = if toolbar_fits(ui, free) {
        (toolbar, None)
    } else {
        (None, toolbar)
    };

    run(inline, ui);

    trailing_slot(ui, bar, bar.right(), row.trailing_width, |ui| {
        run(trailing, ui);
    });

    // The title's own scope moves the cursor up to its words, so the row
    // is passed again for what comes below it.
    ui.advance_cursor_after_rect(bar);
    run(below, ui);
}

/// The header's controls in reading order, ending at `right` and centred on
/// the `title`'s line. Last frame's size places them, `width` until then.
fn trailing_slot(
    ui: &mut Ui,
    title_rect: Rect,
    right: f32,
    width: f32,
    trailing: impl FnOnce(&mut Ui),
) {
    let measured_id = ui.scope_id().with("header controls size");
    let measured = ui
        .data(|data| data.get_temp::<egui::Vec2>(measured_id))
        .unwrap_or_else(|| vec2(width, 0.0));

    let height = measured.y.max(title_rect.height());
    let slot = Rect::from_center_size(
        pos2(right - measured.x / 2.0, title_rect.center().y),
        vec2(measured.x, height),
    );

    // The kept size is the last header's, also another page's. A control that
    // fills its room would stay that narrow, so the room is at least the
    // width asked for.
    let room = slot.with_max_x(slot.left() + measured.x.max(width));
    let controls = ui
        .scope_builder(
            UiBuilder::new()
                // The toolbar comes before or after, so a counted id would move.
                .scope_id(ui.scope_id().with("header controls"))
                .max_rect(room)
                .layout(Layout::left_to_right(Align::Center)),
            trailing,
        )
        .response
        .rect;

    let reason = "the header controls changed their size";
    remember(ui, measured_id, Some(measured), controls.size(), reason);
}
