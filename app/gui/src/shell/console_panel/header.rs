use egui::{
    Align, Id, Label, Layout, Rect, RichText, Sense, TextStyle, TextWrapMode, Ui, UiBuilder,
    WidgetText, vec2,
};
use toolbox_gui_kit::fonts::{SECTION, SMALL, Weight};
use toolbox_gui_kit::terminal_view::owns_keys;
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{push_height, rich, status_dot_width, status_word};
use toolbox_plan::protocol::Mode;

use super::controls::{Controls, review_hint};
use super::state;
use crate::command::CommandSender;
use crate::console::Console;
use crate::i18n;

/// The mark of the state and the dots of its cut words, which it keeps in the
/// narrowest sheet.
const STATE_LEAST: f32 = 40.0;

/// The mark and the first word of a state. Below it a cut state no longer
/// tells how a run ended, so the queue goes under it first.
const STATE_READABLE: f32 = 72.0;

/// The line above the output: what runs or how it ended, the queue and the
/// controls. The queue, at least `queue_least` wide, and Stop go under it
/// where the title and a readable state leave them no room, as the controls
/// of a page's header do.
///
/// It never grows past the sheet, as the terminal below would grow with it
/// and wrap its lines anew.
pub(super) fn show(
    ui: &mut Ui,
    console: &Console,
    mode: Mode,
    commands: &CommandSender,
    (queue_least, queue): (f32, impl FnOnce(&mut Ui)),
) {
    review_hint(ui, console, commands);

    let mut line = button_line(ui);
    let row = line.max_rect();
    let shown = Controls { console, commands };
    let most = status(&mut line, console, mode, shown.sheet_width(ui));

    let gap = tokens::current(ui.ctx()).sizes.caption_gap;
    let state_end = line.cursor().min.x + gap;
    let controls = if shown.fit(&line, most, queue_least) {
        shown.one_line(&mut line, most, queue)
    } else {
        let mut below = button_line(ui);
        shown.two_lines(&mut line, &mut below, queue)
    };

    remember_controls(ui, line.min_rect().right() - controls);

    if owns_keys(ui.ctx()) {
        let room = state_end..=(controls - gap).max(state_end);
        leave_hint(&mut line, Rect::from_x_y_ranges(room, row.y_range()));
    }

    ui.add_space(tokens::current(ui.ctx()).sizes.heading_gap);
}

/// A row as tall as the push buttons it holds, so the title, the status and
/// the buttons share one middle.
fn button_line(ui: &mut Ui) -> Ui {
    let size = vec2(ui.available_width(), push_height(ui));
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let builder = UiBuilder::new()
        .max_rect(row)
        .layout(Layout::left_to_right(Align::Center));

    ui.new_child(builder)
}

/// The title and the state. The controls after them keep their width, so a
/// state too long for the rest is cut. The title goes where the cut state
/// would push the menu and Close, `least` wide, out of the sheet. Returns
/// the room the state leaves the controls at most while it can be read.
fn status(line: &mut Ui, console: &Console, mode: Mode, least: f32) -> f32 {
    let ctx = line.ctx().clone();
    let tokens = tokens::current(&ctx);
    let title = i18n::text(&ctx, "console-title");

    let gap = tokens.sizes.caption_gap + line.spacing().item_spacing.x;
    let words = rich(line, &title, Weight::Bold, SECTION, tokens.text);
    let beside = STATE_LEAST + gap + least;
    if whole_width(line, words.clone()) + gap + beside <= line.available_width() {
        line.label(words);
        line.add_space(tokens.sizes.caption_gap);
    }

    let (state, tone) = state::state_words(&ctx, console, mode);
    let free = line.available_width() - gap;
    let room = (free - controls_were(line)).max(STATE_LEAST);
    let size = vec2(room, line.available_height());
    let readable = status_dot_width(line, &state).clamp(STATE_LEAST, STATE_READABLE);

    line.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        status_word(ui, &state, tone);
    });

    free - readable
}

/// The controls are drawn after the state, so it goes by the width they
/// had in the last frame.
fn controls_were(ui: &Ui) -> f32 {
    ui.data(|data| data.get_temp(controls_id())).unwrap_or(0.0)
}

fn remember_controls(ui: &Ui, width: f32) {
    if (width - controls_were(ui)).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(controls_id(), width));
        ui.ctx().request_repaint();
    }
}

fn controls_id() -> Id {
    Id::unique("toolbox_gui::console::controls_width")
}

/// In `room`, whole or not at all: a cut hint reads as a broken sentence.
fn leave_hint(line: &mut Ui, room: Rect) {
    let hint = i18n::text(line.ctx(), "console-leave-hint");
    let secondary = tokens::current(line.ctx()).secondary;
    let words = rich(line, &hint, Weight::Regular, SMALL, secondary);

    if whole_width(line, words.clone()) <= room.width() {
        let builder = UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center));

        line.scope_builder(builder, |ui| ui.add(Label::new(words)));
    }
}

fn whole_width(ui: &Ui, words: RichText) -> f32 {
    let galley = WidgetText::from(words).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    );

    galley.size().x
}
