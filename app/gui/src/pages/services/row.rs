//! One unit: its name with tags for its state, its description, the
//! boot switch and the menu of what runs at once or waits. One caption
//! above the list names the switches' column.

use std::sync::Arc;

use egui::{Label, Rect, Sense, Ui, pos2, vec2};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{
    RowState, Tone, Wrap, line, rich, row_height, row_menu, split_row_in, status_dot, status_word,
    tag, text_block_height,
};

use super::unit_row::{UnitRow, UnitRows};
use crate::command::ServiceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{MENU_AND_SWITCH, SWITCH_WIDTH, actions, row_switch};
use crate::pages::setting_row::Switch;

/// Every row's height in the fonts in use: the name and one line of
/// description.
pub fn height(ui: &Ui) -> f32 {
    row_height(ui, text_block_height(ui, 1))
}

/// Whether screen readers hear the unit's state change: on the row the
/// keyboard is on, and on a failure wherever it shows. Every row live
/// would read the whole list at each relist.
fn announced(state: &RowState, tone: Tone) -> bool {
    tone == Tone::Error || state.response.has_focus()
}

/// "At boot" centred over the switches at the rows' right edge.
pub(super) fn column_caption(ui: &mut Ui) {
    let caption = i18n::text(ui.ctx(), "services-at-boot");
    let secondary = ui.tokens().secondary;
    let size = line(ui, &caption, Weight::Regular, SMALL, secondary).size();
    let inset = ui.tokens().sizes.row_padding.x;
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());

    // A caption wider than the switches' column stays inside the room, or it
    // reaches past the row's edge and widens the list beside it.
    let middle = room.right() - inset - SWITCH_WIDTH / 2.0;
    let left = (middle - size.x / 2.0)
        .min(room.right() - inset - size.x)
        .max(room.left());

    let at = Rect::from_min_size(pos2(left, room.top()), size);

    ui.put(
        at,
        Label::new(rich(ui, &caption, Weight::Regular, SMALL, secondary)).selectable(false),
    );
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, row: &UnitRow, state: &RowState) {
    let live = announced(state, row.state.1);

    split_row_in(
        ui,
        state.row,
        MENU_AND_SWITCH,
        |ui| {
            toolbox_gui_kit::widgets::title_line(ui, Wrap::OneLine, |ui| {
                ui.add(Label::new(Arc::clone(&row.title)).truncate());
                if live {
                    status_word(ui, &row.state.0, row.state.1);
                } else {
                    status_dot(ui, &row.state.0, row.state.1);
                }

                if let Some((file, hint)) = &row.file {
                    // The focused row shows it too, so the keyboard reaches
                    // what the pointer does.
                    let shown = tag(ui, file, Tone::Neutral).on_hover_text(hint.as_ref());
                    if state.response.has_focus() {
                        shown.show_tooltip_text(hint.as_ref());
                    }
                }

                for queued in &row.queued {
                    status_dot(ui, queued, Tone::Accent);
                }
            });

            ui.add(Label::new(Arc::clone(&row.description)).truncate());
        },
        |ui| {
            // Menu before switch, as in the App Catalog and in Tab order.
            let busy = i18n::text(ui.ctx(), "services-why-busy");
            ui.enabled_ui(!context.busy, |ui| {
                row_menu(ui, state, &row.menu, |ui| {
                    actions::menu::<UnitRows>(ui, row, context.commands);
                })
            })
            .inner
            .on_disabled_hover_text(busy);

            ui.add_space(ui.tokens().sizes.control_gap);

            let name = i18n::text_with(
                ui.ctx(),
                "services-start-at-boot",
                &[("unit", Arg::from(row.unit.as_str()))],
            );

            let toggle = Switch {
                on: row.enabled,
                enabled: row.switchable,
            };

            if row_switch(ui, state, toggle, &name) {
                context.commands.send(ServiceCommand::Enable {
                    scope: row.scope,
                    unit: row.unit.clone(),
                    on: toolbox_plan::Toggle::from_on(!row.enabled),
                });
            }
        },
    );
}
