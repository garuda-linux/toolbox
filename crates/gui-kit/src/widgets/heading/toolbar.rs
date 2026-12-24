//! The toolbar row's search and sort, drawn in the room a page header leaves
//! beside its title.

use egui::{Align, Layout, Rect, Ui, UiBuilder};

use super::super::layout::remember;
use super::super::page::strip_to_come;
use super::SEARCH_LEAST;
use crate::theme::CONTROL_FRAME;
use crate::tokens;

/// A page's search (`left`) and sort (`right`) in the toolbar row of the
/// [`page_header`] just drawn.
///
/// The sort sits last at the row's right end, as in Discover and Dolphin.
/// Where the title leaves too little room, they take a row of their own
/// under it.
pub fn page_toolbar<P>(
    ui: &mut Ui,
    page: &mut P,
    left: impl FnOnce(&mut P, &mut Ui),
    right: impl FnOnce(&mut P, &mut Ui),
) {
    let room = ui.ctx().data_mut(|data| {
        let room = data.get_temp::<Rect>(toolbar_room_id());
        data.remove::<Rect>(toolbar_room_id());
        room
    });

    // The same in both rows, or a move to the other one would take the
    // focus from the field while someone types in it.
    let toolbar_id = toolbar_id(ui);
    let width_id = toolbar_id.with("width");
    let layout = Layout::right_to_left(Align::Center);
    let sort = if let Some(room) = room.filter(|room| toolbar_fits(ui, *room)) {
        ui.scope_builder(
            UiBuilder::new()
                .scope_id(toolbar_id)
                .max_rect(room)
                .layout(layout),
            |ui| search_and_sort(ui, page, left, right),
        )
        .inner
    } else {
        ui.add_space(tokens::current(ui.ctx()).sizes.card_gap);
        ui.horizontal(|ui| {
            let builder = UiBuilder::new().scope_id(toolbar_id).layout(layout);
            ui.scope_builder(builder, |ui| search_and_sort(ui, page, left, right))
                .inner
        })
        .inner
    };

    // What the title must leave, not what was drawn: a row drawn into less
    // room would fit there for good.
    remember(
        ui,
        width_id,
        ui.data(|data| data.get_temp(width_id)),
        sort + SEARCH_LEAST,
        "the toolbar's least width changed",
    );
}

/// Draws the search, then the sort at its right, for Tab to take them in that
/// order, and returns the sort's room with its gap, zero without one. The
/// search leaves the room the sort took last frame.
///
/// The field paints its outline [`CONTROL_FRAME`] inside its rect and the
/// sort's caption starts at its own edge, so the search moves that much
/// closer.
fn search_and_sort<P>(
    ui: &mut Ui,
    page: &mut P,
    left: impl FnOnce(&mut P, &mut Ui),
    right: impl FnOnce(&mut P, &mut Ui),
) -> f32 {
    let room = ui.available_rect_before_wrap();
    let sort_id = ui.scope_id().with("sort");
    let kept = ui.data(|data| data.get_temp::<f32>(sort_id.with("width")));
    let part = |id, max_rect| {
        UiBuilder::new()
            .scope_id(id)
            .max_rect(max_rect)
            .layout(Layout::right_to_left(Align::Center))
    };

    let beside = room.with_max_x(room.right() - kept.unwrap_or(0.0));
    ui.scope_builder(part(ui.scope_id().with("search"), beside), |ui| {
        left(page, ui);
    });

    let sort = ui
        .scope_builder(part(sort_id, room), |ui| {
            let start = ui.cursor().max.x;
            right(page, ui);
            start - ui.cursor().max.x
        })
        .inner;

    let sort = if sort > 0.0 {
        sort - CONTROL_FRAME
    } else {
        0.0
    };

    remember(
        ui,
        sort_id.with("width"),
        kept,
        sort,
        "the toolbar's sort changed its width",
    );
    sort
}

/// Whether the toolbar, as wide as it was last frame, has its place in the
/// `room` a title leaves.
pub(super) fn toolbar_fits(ui: &Ui, room: Rect) -> bool {
    let needed = ui
        .data(|data| data.get_temp::<f32>(toolbar_id(ui).with("width")))
        .unwrap_or_else(|| tokens::current(ui.ctx()).sizes.search_width);

    room.width() - strip_to_come(ui.ctx()) >= needed
}

fn toolbar_id(ui: &Ui) -> egui::Id {
    ui.scope_id().with("page_toolbar")
}

/// How far inside the toolbar's right end its last control paints.
///
/// That is the sort's pill, or the search's outline where a page has no sort.
pub const fn toolbar_end_inset() -> f32 {
    CONTROL_FRAME
}

/// The room between the toolbar's rects and the trailing controls' rects.
///
/// With an `inset` both paint inside them, the room shrinks by both, so the
/// eye sees `gap` between what they paint. Never below zero, so the rects
/// do not overlap.
pub(super) fn trailing_gap(width: f32, inset: f32, gap: f32) -> f32 {
    if width <= 0.0 {
        0.0
    } else if inset > 0.0 {
        (gap - inset - toolbar_end_inset()).max(0.0)
    } else {
        gap
    }
}

/// The free part of the toolbar row a [`page_header`] left this frame,
/// between the title and its own controls.
pub(super) fn toolbar_room_id() -> egui::Id {
    egui::Id::unique("toolbox_gui_kit::heading::toolbar_room")
}
