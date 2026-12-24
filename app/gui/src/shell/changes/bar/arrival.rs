//! Buttons that come in under a resting pointer take no click until the
//! pointer moves, as a second click on what lay there would press Apply.

use egui::{Context, Id, Pos2, Rect, Sense, Ui};

#[derive(Clone, Copy, Debug)]
struct Seen {
    frame: u64,
    /// Where the pointer lay as the buttons came in, until it moves.
    rested: Option<Pos2>,
}

/// Lies over the drawn buttons in `area`, so the keyboard and screen readers
/// still reach them.
pub(in crate::shell::changes) fn shield(ui: &Ui, area: Rect, place: &str) {
    let id = Id::unique("toolbox_gui::changes::arrival").with(place);
    if resting(ui.ctx(), id).is_some_and(|at| area.contains(at)) {
        ui.interact(area, id, Sense::CLICK);
    }
}

fn resting(ctx: &Context, id: Id) -> Option<Pos2> {
    let frame = ctx.cumulative_frame_nr();
    let pointer = ctx.input(|input| input.pointer.latest_pos());
    let slack = ctx.options(|options| options.input_options.max_click_dist);

    let before = ctx
        .data(|data| data.get_temp::<Seen>(id))
        .filter(|seen| seen.frame + 1 >= frame);

    let rested = before.map_or(pointer, |seen| {
        seen.rested
            .filter(|at| pointer.is_some_and(|now| now.distance(*at) <= slack))
    });

    ctx.data_mut(|data| data.insert_temp(id, Seen { frame, rested }));
    rested
}
