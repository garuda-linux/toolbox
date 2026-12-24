//! One unit: its name with tags for its state, its description, the
//! boot switch and the menu of what runs at once or waits. One caption
//! above the list names the switches' column.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{Context, Label, Rect, Sense, Ui, pos2, vec2};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::theme::PILL_HEIGHT;
use toolbox_gui_kit::widgets::{
    RowState, Tone, Wrap, line, live_status_dot, rich, row_menu, split_row_height, split_row_in,
    status_dot, status_dot_width, tag_in_line, tag_width, text_block_height, title_beside,
    title_line,
};
use toolbox_plan::{Toggle, UnitScope};

use super::ask;
use super::unit_row::{UnitRow, UnitRows};
use crate::command::ServiceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{MENU_AND_SWITCH, SWITCH_WIDTH, actions, row_switch};
use crate::pages::setting_row::Switch;

/// The least of the file state's tag worth drawing beside a queued change.
const TAG_LEAST: f32 = 40.0;

/// Every row's height in the fonts in use: the name and one line of
/// description.
pub fn height(ui: &Ui) -> f32 {
    let controls = vec2(MENU_AND_SWITCH, PILL_HEIGHT);
    split_row_height(ui, text_block_height(ui, 1), controls)
}

/// Whether screen readers hear the unit's state change: on the row the
/// keyboard is on, and on a failure wherever it shows. Every row live
/// would read the whole list at each relist.
fn announced(state: &RowState, tone: Tone) -> bool {
    tone == Tone::Error || state.response.has_focus()
}

/// "At boot", or "At login" for an account's units, centred over the switches
/// at the rows' right edge.
pub(super) fn column_caption(ui: &mut Ui, scope: UnitScope) {
    let caption = i18n::text(
        ui.ctx(),
        match scope {
            UnitScope::System => "services-at-boot",
            UnitScope::User => "services-at-login",
        },
    );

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

/// The width of what stands after the name: the state, the tag, then what
/// waits for Apply. A tag the line has no room for is cut before the others.
fn beside_name(ui: &Ui, row: &UnitRow) -> [f32; 3] {
    let gap = ui.spacing().item_spacing.x;
    let dot = |label: &str| gap + status_dot_width(ui, label);
    let tag = row
        .file
        .as_ref()
        .map_or(0.0, |(file, _)| gap + tag_width(ui, file));

    [
        dot(&row.state.0),
        tag,
        row.queued.iter().map(|queued| dot(queued)).sum(),
    ]
}

/// The file state's tag, which leaves `beside` of the line free. The focused
/// row shows its tooltip too, so the keyboard reaches what the pointer does.
fn file_tag(ui: &mut Ui, row: &UnitRow, beside: f32, focused: bool) {
    let Some((file, hint)) = &row.file else {
        return;
    };

    let room = ui.available_width() - beside;
    if beside > 0.0 && room < TAG_LEAST {
        return;
    }

    ui.scope(|ui| {
        ui.set_max_width(room);
        let shown = tag_in_line(ui, file).on_hover_text(hint.as_ref());
        if focused {
            shown.show_tooltip_text(hint.as_ref());
        }
    });
}

/// The name, the state and the tag on one line, the description under it.
/// What waits for Apply ends the first line, or takes the second one where
/// the name would leave it no room.
fn words(ui: &mut Ui, row: &UnitRow, state: &RowState) {
    let [state_width, tag_width, queued_width] = beside_name(ui, row);

    // The name keeps a third of the line, see `title_beside`.
    let fits = state_width + queued_width <= ui.available_width() * 2.0 / 3.0;
    let queued = |line: &mut Ui| {
        for waits in &row.queued {
            status_dot(line, waits, Tone::Accent);
        }
    };

    title_line(ui, Wrap::OneLine, |ui| {
        let after = if fits { queued_width } else { 0.0 };
        title_beside(ui, Arc::clone(&row.title), state_width + tag_width + after);

        if announced(state, row.state.1) {
            live_status_dot(ui, &row.state.0, row.state.1);
        } else {
            status_dot(ui, &row.state.0, row.state.1);
        }

        file_tag(ui, row, after, state.response.has_focus());
        if fits {
            queued(ui);
        }
    });

    if fits {
        description(ui, &row.description);
    } else {
        // As tall as the description, or the row grows.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(queued);
    }
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, row: &UnitRow, state: &RowState) {
    split_row_in(
        ui,
        state.row,
        MENU_AND_SWITCH,
        |ui| words(ui, row, state),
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
                match row.scope {
                    UnitScope::System => "services-start-at-boot",
                    UnitScope::User => "services-start-at-login",
                },
                &[("unit", Arg::from(row.unit.as_str()))],
            );

            let toggle = Switch {
                on: row.enabled,
                enabled: row.switchable,
            };

            if row_switch(ui, state, toggle, &name) {
                flip_boot(ui.ctx(), context, row);
            }
        },
    );
}

/// The unit's description on one line, more of it under the pointer. A unit
/// file may hold any length, and egui's own tooltip would fill the window.
fn description(ui: &mut Ui, text: &Arc<LayoutJob>) {
    const TOOLTIP_LINES: usize = 12;

    let line = Label::new(Arc::clone(text))
        .truncate()
        .show_tooltip_when_elided(false);

    let shown = ui.add(line);
    let whole = shown.intrinsic_size().map_or(0.0, |size| size.x);
    if whole <= shown.rect.width() + 0.5 {
        return;
    }

    shown.on_hover_ui(|tip| {
        tip.set_max_width(tip.spacing().tooltip_width);
        let mut more = LayoutJob::clone(text);
        more.wrap.max_rows = TOOLTIP_LINES;
        tip.add(Label::new(more));
    });
}

/// Queues the other boot state, after a question where the unit would stop
/// with the next Apply and the session lives on it.
fn flip_boot(ctx: &Context, context: &PageContext<'_>, row: &UnitRow) {
    if let Some(question) = &row.before_disable {
        ask::hold(ctx, question.clone());
        return;
    }

    context.commands.send(ServiceCommand::Enable {
        scope: row.scope,
        unit: row.unit.clone(),
        on: Toggle::from_on(!row.enabled),
    });
}
