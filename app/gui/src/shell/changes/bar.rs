//! The footer under the page: the count, Review and Apply on a rule, as the
//! footer of a KDE settings module.

pub(super) mod arrival;

use egui::{
    Area, Context, CornerRadius, Id, Label, Order, Pos2, Rect, RichText, Stroke, TextStyle,
    TextWrapMode, Ui, UiBuilder, WidgetText,
};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{icon_button, icon_button_width, rich};
use toolbox_gui_kit::{icons, tokens};

use super::buttons::{Look, Toggle, apply_button, review_button, show_console_button};
use super::{ChangesState, Queued, count_words, overlays};
use crate::command::{CommandSender, UiCommand};
use crate::i18n;

/// Under the dialogs' layer, so a dialog's scrim covers the footer as it
/// covers the page. egui raises an area in the first frame it shows, which
/// on the dialogs' layer put a returning footer over a dialog's buttons.
const LAYER: Order = Order::Middle;

/// The least of the count worth drawing, its number and a letter or two.
const COUNT_LEAST: f32 = 32.0;

/// `KCMUtils` footer margin on every side of the buttons.
const MARGIN: f32 = 6.0;

/// In `band`, the footer under the page, while the Console is closed. Its
/// area is the band, so the page above it never lies under it.
pub fn footer(
    ctx: &Context,
    band: Rect,
    queued: Queued<'_>,
    state: &mut ChangesState,
    commands: &CommandSender,
) {
    if queued.changes.is_empty() {
        *state = ChangesState::default();
        return;
    }

    let id = Id::unique("toolbox_gui::changes::footer");
    let shown = Area::new(id)
        .order(LAYER)
        .fixed_pos(band.min)
        .movable(false)
        .show(ctx, |ui| bar(ui, band, queued, state, commands));

    let layer = shown.response.layer_id;
    ctx.move_to_top(layer);
    overlays(ctx, (shown.inner, layer), queued, state, commands);
}

/// The footer's row under a rule: the count at the left, Review and Apply
/// at the right, with `KCMUtils` margins. Review is the popover's anchor.
fn bar(
    ui: &mut Ui,
    band: Rect,
    queued: Queued<'_>,
    state: &mut ChangesState,
    commands: &CommandSender,
) -> Rect {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    ui.set_min_size(band.size());
    ui.painter()
        .rect_filled(band, CornerRadius::ZERO, tokens.band);
    ui.painter().hline(
        band.x_range(),
        band.top() + 0.5,
        Stroke::new(1.0, tokens.separator),
    );

    let inner = row_rect(band, f32::from(tokens.sizes.page_padding.left));
    let mut anchor = inner;

    // A child does not advance the footer's cursor, so the footer's area
    // keeps the band's size and no more.
    let mut row = ui.new_child(UiBuilder::new().max_rect(inner));
    row.horizontal_centered(|line| {
        // Open, the list carries the one Apply.
        let apply_shown = !state.open;
        let gap = line.spacing().item_spacing.x;
        let toggle = if queued.running && !queued.console_open {
            Toggle::Show
        } else {
            Toggle::Review
        };

        let look = Look::fitting(line, toggle, apply_shown);
        let group = look.group_width(line, toggle, apply_shown);
        let beside = line.available_width() - group - gap;

        // The Console opens from its shortcut and the menu too, so its icon
        // is the first to leave where Apply would not fit.
        let icon = icon_button_width() + gap;
        let opens_console = !queued.console_open && !queued.running && icon <= beside;
        let count_room = if opens_console { beside - icon } else { beside };
        if count_room >= COUNT_LEAST {
            count_label(line, queued, count_room);
        }

        if opens_console {
            let name = i18n::text(&ctx, "changes-open-console");
            if icon_button(line, icons::UTILITIES_TERMINAL, &name).clicked() {
                commands.send(UiCommand::ToggleConsole);
            }
        }

        let room = line.available_width() - group;
        line.add_space(room.max(0.0));

        // Review comes before Apply, so the keyboard reaches them in the
        // order they show.
        let drawn = match toggle {
            Toggle::Show => show_console_button(line, commands, look),
            Toggle::Review => review_button(line, state, look),
        };

        anchor = drawn.rect;

        if apply_shown {
            apply_button(line, queued.held, commands);
        }
    });

    arrival::shield(ui, band, "footer");
    anchor
}

/// The row inside the band. Its sides are the page body's, so the count and
/// Apply sit on the same edges as the cards above.
fn row_rect(band: Rect, side: f32) -> Rect {
    Rect::from_min_max(
        Pos2::new(band.left() + side, band.top() + 1.0 + MARGIN),
        Pos2::new(band.right() - side, band.bottom() - MARGIN),
    )
}

#[cfg(test)]
mod tests;

/// The least room the Console's header gives the count. While a run goes on
/// the state beside it says nearly the same, so there the count is not worth
/// cutting either of them.
pub(super) fn count_least(ui: &Ui, queued: Queued<'_>) -> f32 {
    if queued.running {
        let words = WidgetText::from(count_text(ui, queued));
        let whole = words.into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        );

        whole.size().x * 2.0
    } else {
        COUNT_LEAST
    }
}

fn count_text(ui: &Ui, queued: Queued<'_>) -> RichText {
    let ctx = ui.ctx();
    let words = count_words(ctx, queued.changes.len(), queued.applying);
    rich(ui, &words, Weight::Regular, BODY, tokens::current(ctx).text)
}

/// "2 changes queued" cut to `room`, as plain text, since a count is no state.
pub(super) fn count_label(ui: &mut Ui, queued: Queued<'_>, room: f32) {
    ui.scope(|ui| {
        ui.set_max_width(room);
        let text = count_text(ui, queued);
        ui.add(Label::new(text).truncate());
    });
}
