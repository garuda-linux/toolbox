//! The headings and dividers that part the groups of the list.

use egui::Ui;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    EdgeFade, NavDensity, group_label, group_label_height, nav_divider, nav_divider_height,
};

use super::density::Density;
use super::edges::section_hides;
use crate::i18n;
use crate::page::Group;

/// Draws what starts `group` and returns where the list stops for it.
pub(super) fn section_stop(
    ui: &mut Ui,
    fade: &EdgeFade,
    group: Group,
    density: Density,
    above: Option<(f32, f32)>,
) -> Option<f32> {
    let hidden = section_hides(ui, fade, ui.cursor().top(), group, density);
    let middle = section_start(ui, fade, group, density, hidden)?;
    heading_stop(middle, above, density)
}

/// Where the list stops for a heading or divider with its middle at `middle`.
/// It stands where an entry's middle would, so it keeps the room the entries
/// keep. In a packed list that would cut the entry `above`, given as its
/// bottom and that room, so it is no stop.
fn heading_stop(middle: f32, above: Option<(f32, f32)>, density: Density) -> Option<f32> {
    let floor = above.map_or(f32::MIN, |(bottom, gap)| bottom + gap - 1.5);
    Some(middle - density.row / 2.0).filter(|top| *top >= floor)
}

/// A heading above a named group, or a little room while collapsed, at
/// its opacity in the `fade`, or not at all when `hidden`. Returns the
/// middle of the heading or divider it drew.
fn section_start(
    ui: &mut Ui,
    fade: &EdgeFade,
    group: Group,
    density: Density,
    hidden: bool,
) -> Option<f32> {
    let opacity = |at: &Ui, height: f32| {
        let top = at.cursor().top();
        if hidden {
            0.0
        } else {
            fade.opacity(top, top + height)
        }
    };

    match group.heading_id() {
        Some(heading) if density.expanded => {
            ui.add_space(density.label_room);
            let height = group_label_height(ui, density.nav);
            let middle = ui.faded(opacity(ui, height), |ui| {
                group_label(ui, &i18n::text(ui.ctx(), heading), density.nav);

                // Only a packed list scrolls, and packed the heading's row
                // is its text alone.
                let text = group_label_height(ui, NavDensity::Compact);
                Some(ui.min_rect().bottom() - text / 2.0)
            });

            ui.add_space(density.label_below);
            middle
        }
        Some(_) => {
            let height = nav_divider_height(density.divider);
            ui.faded(opacity(ui, height), |ui| {
                nav_divider(ui, density.divider);
                Some(ui.min_rect().center().y)
            })
        }
        None => fade.show(ui, density.group_gap, |ui| {
            ui.add_space(density.group_gap);
            None
        }),
    }
}
