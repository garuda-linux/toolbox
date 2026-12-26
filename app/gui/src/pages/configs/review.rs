//! Closing the review keeps the changes, and the page offers it again.

mod lines;

use egui::accesskit::Role;
use egui::{
    Align2, Context, FontId, Id, Label, Painter, Rect, ScrollArea, Sense, Stroke, TextStyle, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
pub use lines::Measured;
use toolbox_core::features::configs::diff::{Covered, Kind, Row};
use toolbox_core::features::configs::session::{Changes, Edited, EditedFile, Problem};
use toolbox_gui_kit::fonts::{self, SMALL, Weight};
use toolbox_gui_kit::theme::shows_new_subject;
use toolbox_gui_kit::tokens::Tokens;
use toolbox_gui_kit::widgets::{
    Asked, ButtonKind, DialogWidth, Modal, Pending, PillButton, Question, Tone, banner, mono_small,
    pill_width, pill_width_with_icon, question, right_buttons, show_paged_rows,
};
use toolbox_gui_kit::{UiExt as _, icons};

use super::texts;
use crate::command::ConfigsCommand;
use crate::configs::Configs;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

/// Room above and below a diff line, so the tints of neighbouring rows
/// do not touch the text.
const ROW_PADDING: f32 = 2.0;
/// The diff keeps so many rows in a window too low for the words above it.
const LEAST_ROWS: f32 = 5.0;

struct Look {
    font: FontId,
    /// The width of one character of the fixed font.
    column: f32,
    /// The width of one gutter's numbers.
    numbers: f32,
    gap: f32,
    height: f32,
    /// The width the widest line needs, so the sideways scroll reaches it
    /// before it is in sight.
    extent: f32,
}

/// A button of the review. Cancel closes the review and keeps the
/// changes, as the title's close does.
enum Choice {
    Command(ConfigsCommand),
    Cancel,
}

/// Whether the user closed the review without an answer, which keeps
/// the changes.
pub fn show(
    ctx: &Context,
    context: &PageContext<'_>,
    edited: &Edited,
    problem: Option<&Problem>,
    measured: &mut Measured,
) -> bool {
    let path = edited.edit.path.to_string();
    let title = i18n::text_with(ctx, "configs-review-title", &[("path", Arg::from(&path))]);
    let close = i18n::text(ctx, "configs-review-close");
    let outcome = Modal::new(Id::unique("toolbox_gui::configs::review"), &title)
        .title_bar(&close)
        .width(DialogWidth::Wide)
        .show_answered(
            ctx,
            |ui| {
                words(ui, edited, problem, &path);
                let comparison = context.service::<Configs>().compared();
                diff(ui, &edited.changes, &path, comparison, measured);
            },
            |ui| buttons(ui, context, problem),
        );

    let cancelled = match outcome.inner {
        Some(Choice::Command(command)) => {
            context.commands.send(command);
            false
        }
        Some(Choice::Cancel) => true,
        None => false,
    };

    if discard_question().get(ctx).is_some() {
        ask_discard(ctx, context, &path);
    }

    outcome.closed || cancelled
}

fn discard_question() -> Pending<()> {
    Pending::new(Id::unique("toolbox_gui::configs::review::discard"))
}

/// Drops an open question, as when the page is left.
pub fn forget(ctx: &Context) {
    discard_question().release(ctx);
}

/// Asks whether the user's edits go, where `body` says which.
pub(in crate::pages) fn discard_edits(ctx: &Context, id: Id, body: &str) -> Asked {
    let title = i18n::text(ctx, "configs-discard-title");
    let close = i18n::text(ctx, "dialog-close");
    let cancel = i18n::text(ctx, "configs-discard-keep");
    let confirm = i18n::text(ctx, "configs-discard");

    question(
        ctx,
        id,
        Question::danger(&title, &close, body, &cancel, &confirm),
    )
}

fn ask_discard(ctx: &Context, context: &PageContext<'_>, path: &str) {
    let body = i18n::text_with(
        ctx,
        "configs-discard-question",
        &[("path", Arg::from(path))],
    );

    let asked = discard_edits(ctx, discard_question().dialog(), &body);
    if asked.is_confirmed() {
        context.commands.send(ConfigsCommand::Discard);
    }

    if asked.is_done() {
        discard_question().release(ctx);
    }
}

fn words(ui: &mut Ui, edited: &Edited, problem: Option<&Problem>, path: &str) {
    let ctx = ui.ctx().clone();
    let Edited { edit, changes } = edited;
    let target = edit.target.to_string();
    if target != path {
        let text = i18n::text_with(
            &ctx,
            "configs-review-link",
            &[("path", Arg::from(path)), ("target", Arg::from(&target))],
        );

        ui.add(Label::new(text).wrap());
        ui.add_space(ui.tokens().sizes.card_gap);
    }

    let backup = edit.target.backup();
    let (added, removed) = (changes.added, changes.removed);
    let words = [
        ("added", Arg::from(added)),
        ("removed", Arg::from(removed)),
        ("backup", Arg::from(backup.as_str())),
    ];

    // A file of the user is written as the user, without a password.
    let id = match edit.target {
        EditedFile::Home(_) => "configs-review-summary-home",
        EditedFile::Root(_) => "configs-review-summary",
    };

    let summary = i18n::text_with(&ctx, id, &words);
    ui.add(Label::new(summary).wrap());
    ui.add_space(ui.tokens().sizes.card_gap);

    let Some(problem) = problem else {
        return;
    };

    let text = texts::review_problem(&ctx, problem.code, path);

    banner(ui, Tone::Error, &text, &[]);
    if let Some(detail) = texts::detail(problem) {
        ui.add(Label::new(mono_small(ui, &detail, ui.tokens().text)).wrap());
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// A unified diff with both files' line numbers in a gutter and tinted
/// added and removed rows. A rewrite near the size cap has tens of
/// thousands of lines, so only the rows in sight are painted.
fn diff(ui: &mut Ui, changes: &Changes, path: &str, comparison: u64, measured: &mut Measured) {
    let ctx = ui.ctx().clone();
    let rows = measured.get(&[], comparison, || lines::Rows::of(&changes.rows));
    let font = TextStyle::Monospace.resolve(ui.style());
    let (line_height, column) =
        ctx.fonts_mut(|atlas| (atlas.row_height(&font), atlas.glyph_width(&font, ' ')));

    let gap = ui.tokens().sizes.control_gap;
    let numbers = column * f32::from(rows.digits);
    let text_left = numbers.mul_add(2.0, gap * 3.0);
    let look = Look {
        font,
        column,
        numbers,
        gap,
        height: ROW_PADDING.mul_add(2.0, line_height),
        extent: column.mul_add(f32::from(rows.columns) + 2.0, text_left + gap),
    };

    let name = i18n::text(&ctx, "configs-review-diff");
    let mut area = ScrollArea::both()
        .min_scrolled_height(look.height * LEAST_ROWS)
        .auto_shrink([false, true]);

    if shows_new_subject(ui, "configs-review-diff", path) {
        area = area.scroll_offset(Vec2::ZERO);
    }

    let area = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            show_paged_rows(ui, area, look.height, rows.lines.len(), |ui, range| {
                ui.set_min_width(look.extent);
                let width = look.extent.max(ui.available_width());
                for row in rows.lines.get(range).unwrap_or_default() {
                    paint_row(ui, row, &look, width);
                }
            })
        })
        .inner;

    ctx.accesskit_node_builder(area.id, |node| node.set_label(name));
}

fn paint_row(ui: &mut Ui, row: &Row, look: &Look, width: f32) {
    let tokens = ui.tokens();
    let (rect, response) = ui.allocate_exact_size(vec2(width, look.height), Sense::hover());
    let (fill, mark) = match row.kind {
        Kind::Added => (Some(tokens.banner_wash(tokens.success)), tokens.success),
        Kind::Removed => (Some(tokens.banner_wash(tokens.error)), tokens.error),
        Kind::Same | Kind::Note | Kind::Hunk(_) => (None, tokens.secondary),
    };

    let painter = ui.painter();
    if let Some(fill) = fill {
        painter.rect_filled(rect, 0.0, fill);
    }

    let middle = rect.center().y;
    let left = paint_numbers(painter, rect, row, look, &tokens);

    let at = pos2(left, middle);
    let heard = match row.kind {
        // Diff markup is jargon: the hunk header becomes the lines it
        // covers, in words.
        Kind::Hunk(covered) => {
            let words = lines_in_words(ui.ctx(), covered);
            let small = fonts::font(ui.style(), Weight::Plain, SMALL);
            painter.text(at, Align2::LEFT_CENTER, &words, small, tokens.secondary);
            words
        }
        Kind::Same | Kind::Added | Kind::Removed => {
            let marked = row.line.get(..1).unwrap_or_default();
            painter.text(at, Align2::LEFT_CENTER, marked, look.font.clone(), mark);
            let text_at = pos2(look.column.mul_add(2.0, left), middle);
            let text = row.text();
            painter.text(
                text_at,
                Align2::LEFT_CENTER,
                text,
                look.font.clone(),
                tokens.text,
            );
            row.line.to_string()
        }
        Kind::Note => {
            painter.text(
                at,
                Align2::LEFT_CENTER,
                &row.line,
                look.font.clone(),
                tokens.secondary,
            );
            row.line.to_string()
        }
    };

    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &heard));
}

/// The old and the new line number and the gutter's line after them.
/// Returns where the line's own text starts.
fn paint_numbers(painter: &Painter, rect: Rect, row: &Row, look: &Look, tokens: &Tokens) -> f32 {
    let middle = rect.center().y;
    let mut left = rect.left() + look.gap;
    for number in [row.old, row.new] {
        left += look.numbers;
        if let Some(number) = number {
            let at = pos2(left, middle);
            painter.text(
                at,
                Align2::RIGHT_CENTER,
                number,
                look.font.clone(),
                tokens.secondary,
            );
        }

        left += look.gap;
    }

    let edge = left - look.gap / 2.0;
    painter.vline(edge, rect.y_range(), Stroke::new(1.0, tokens.outline));
    left
}

fn lines_in_words(ctx: &Context, covered: Covered) -> String {
    let count = covered.last - covered.first + 1;
    let (first, last) = (covered.first, covered.last);
    i18n::text_with(
        ctx,
        "configs-review-lines",
        &[
            ("first", Arg::from(first)),
            ("last", Arg::from(last)),
            ("count", Arg::from(count)),
        ],
    )
    .into_owned()
}

fn buttons(ui: &mut Ui, context: &PageContext<'_>, problem: Option<&Problem>) -> Option<Choice> {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let (save, compare_again, discard, cancel) = (
        text("configs-save"),
        text("configs-compare-again"),
        text("configs-discard-ask"),
        text("common-cancel"),
    );

    let widths: Vec<f32> = core::iter::once(pill_width_with_icon(ui, &save))
        .chain(problem.map(|_| pill_width(ui, &compare_again)))
        .chain([
            pill_width_with_icon(ui, &discard),
            pill_width_with_icon(ui, &cancel),
        ])
        .collect();

    ui.add_space(ui.tokens().sizes.dialog_gap);
    right_buttons(ui, &widths, |ui| {
        let mut chosen = None;
        let saved = ui
            .enabled_ui(!context.busy, |ui| {
                PillButton::new(&save, ButtonKind::Primary)
                    .icon(icons::SYSTEM_RUN)
                    .show(ui)
            })
            .inner;

        if saved.clicked() {
            chosen = Some(Choice::Command(ConfigsCommand::Apply));
        }

        if problem.is_some()
            && PillButton::new(&compare_again, ButtonKind::Soft)
                .show(ui)
                .clicked()
        {
            chosen = Some(Choice::Command(ConfigsCommand::Reread));
        }

        if PillButton::new(&discard, ButtonKind::Soft)
            .icon(icons::EDIT_DELETE)
            .show(ui)
            .clicked()
        {
            discard_question().hold(ui.ctx(), ());
        }

        if PillButton::new(&cancel, ButtonKind::Soft)
            .icon(icons::DIALOG_CANCEL)
            .show(ui)
            .clicked()
        {
            chosen = Some(Choice::Cancel);
        }

        chosen
    })
}
